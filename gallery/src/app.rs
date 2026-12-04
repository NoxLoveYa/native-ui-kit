//! Gallery state: the models behind the pages, kept in step with the `ThemeStore`, and the windows that show them.
//!
//! Rust owns the models and pushes the same ones into every window (the main window and, in compare mode, a
//! second `GalleryWindow` that shows another theme). The Slint side only reads them and raises callbacks.

use crate::pages;
use crate::shell;
use crate::ui::{DiagRow, Gallery, GalleryWindow, ThemeRow, TrayTheme};
use nuk::theme::{GlassQuality, Mode, Origin, Severity, ThemeEvent, ThemeId, ThemeInfo, ThemeStatus, ThemeStore, WatchGuard, WindowBackdrop};
use nuk_shell::autostart::Autostart;
use nuk_shell::chrome::{Chrome, ChromeOptions};
use nuk_shell::quiet;
use serde_json::{Value, json};
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, PhysicalPosition, PhysicalSize, VecModel, Weak};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Name of the autostart value the Shell page toggles.
pub(crate) const AUTOSTART_VALUE: &str = "nuk-gallery";

/// JSON lines of what happened (`--log <file>`), for scripted runs: theme applies with their time, list changes,
/// activations, dialog results. Every line carries the Unix time in ms.
pub(crate) struct Log {
    path: Option<PathBuf>,
}

impl Log {
    pub(crate) fn new(path: Option<PathBuf>) -> Log {
        Log { path }
    }

    fn line(&self, ev: &str, data: Value) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let mut v = json!({ "t": now, "ev": ev });
        if let (Some(o), Value::Object(extra)) = (v.as_object_mut(), data) {
            o.extend(extra);
        }
        let text = v.to_string();
        println!("{text}");
        if let Some(p) = &self.path
            && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p)
        {
            let _ = writeln!(f, "{text}");
        }
    }
}

/// What a page's live demo reported (`Gallery.demo-event`), for the `events` command.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DemoEvent {
    pub(crate) page: String,
    pub(crate) name: String,
    pub(crate) value: String,
}

/// Older events are dropped past this many (a script clears them; a manual session never does).
const MAX_EVENTS: usize = 500;

struct Entry {
    ui: Weak<GalleryWindow>,
    /// `Some` for the compare window: it shows this theme for good.
    fixed: Option<ThemeId>,
}

/// Everything the windows share. Lives as long as the app; the store holds it weakly (no cycle).
pub(crate) struct App {
    me: std::rc::Weak<App>,
    store: ThemeStore,
    log: Log,
    windows: RefCell<Vec<Entry>>,
    pages: Rc<VecModel<crate::ui::SidebarItem>>,
    themes: Rc<VecModel<ThemeRow>>,
    diagnostics: Rc<VecModel<DiagRow>>,
    tray_themes: Rc<VecModel<TrayTheme>>,
    /// The theme whose diagnostics show; `None` follows the selected theme.
    inspected: RefCell<Option<ThemeId>>,
    last_selected: RefCell<ThemeId>,
    last_apply: Cell<Option<Duration>>,
    /// Shown in the footer until the next apply ("fallback: ...").
    note: RefCell<String>,
    watch: RefCell<Option<WatchGuard>>,
    /// The compare window, kept (hidden) after it was closed until the next one replaces it.
    compare: RefCell<Option<GalleryWindow>>,
    pub(crate) close_to_tray: Rc<Cell<bool>>,
    pub(crate) autostart: Option<Autostart>,
    /// `--quiet`: nothing takes the focus or the foreground, windows go to the quiet monitor (`nuk_shell::quiet`).
    quiet: bool,
    /// The logical size of the windows (the layout of a quiet run is computed from it).
    size: (f32, f32),
    /// The lines the demos reported since the last `events clear` (main window only).
    events: RefCell<Vec<DemoEvent>>,
    /// The rectangles the pages reported (`Gallery.report-rect`), logical px in window coordinates (main window only).
    rects: RefCell<HashMap<String, (f32, f32, f32, f32)>>,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn mode_text(m: Mode) -> &'static str {
    match m {
        Mode::Dark => "dark",
        Mode::Light => "light",
    }
}

impl App {
    pub(crate) fn new(store: ThemeStore, log: Log, quiet: bool, size: (f32, f32)) -> Rc<App> {
        let autostart = match Autostart::new(AUTOSTART_VALUE, &[]) {
            Ok(a) => Some(a),
            Err(e) => {
                log.line("autostart-unavailable", json!({ "error": e.to_string() }));
                None
            }
        };
        let selected = store.selected();
        let pages = Rc::new(VecModel::from(pages::rows()));
        Rc::new_cyclic(|me| App {
            me: me.clone(),
            store,
            log,
            windows: RefCell::new(Vec::new()),
            pages,
            themes: Rc::new(VecModel::default()),
            diagnostics: Rc::new(VecModel::default()),
            tray_themes: Rc::new(VecModel::default()),
            inspected: RefCell::new(None),
            last_selected: RefCell::new(selected),
            last_apply: Cell::new(None),
            note: RefCell::new(String::new()),
            watch: RefCell::new(None),
            compare: RefCell::new(None),
            close_to_tray: Rc::new(Cell::new(false)),
            autostart,
            quiet,
            size,
            events: RefCell::new(Vec::new()),
            rects: RefCell::new(HashMap::new()),
        })
    }

    /// `--quiet`: dialogs, the tray, the foreground and the explorer window are off.
    pub(crate) fn quiet(&self) -> bool {
        self.quiet
    }

    /// Show the window and ask for the foreground (single-instance activation, the tray's Show). With `--quiet` it
    /// only writes a log line.
    pub(crate) fn bring_to_front(&self, ui: &GalleryWindow, why: &str) {
        if self.quiet {
            self.log("bring-to-front-suppressed", json!({ "why": why }));
        } else {
            nuk_shell::window::bring_to_front(ui.window());
        }
    }

    /// Show a window. A quiet run shows it without activation (`quiet::show`).
    pub(crate) fn show(&self, ui: &GalleryWindow) -> Result<(), slint::PlatformError> {
        if self.quiet {
            let app = self.me.clone();
            quiet::show(ui, Rc::new(move |ev, data| {
                if let Some(app) = app.upgrade() {
                    app.log(ev, data);
                }
            }));
            Ok(())
        } else {
            ui.show()
        }
    }

    /// Chrome options and hooks of a new window (shared by the main and the compare window).
    pub(crate) fn chrome_installed(&self, chrome: &Chrome) {
        if self.quiet {
            quiet::install(chrome);
        }
    }

    pub(crate) fn store(&self) -> &ThemeStore {
        &self.store
    }

    pub(crate) fn tray_model(&self) -> ModelRc<TrayTheme> {
        ModelRc::from(self.tray_themes.clone())
    }

    pub(crate) fn log(&self, ev: &str, data: Value) {
        self.log.line(ev, data);
    }

    /// The apply time shown in the footer before the first switch: how long attaching the first window took.
    pub(crate) fn note_first_apply(&self, d: Duration) {
        if self.last_apply.get().is_none() {
            self.last_apply.set(Some(d));
        }
    }

    // -- windows ----------------------------------------------------------------------------

    fn live_windows(&self) -> Vec<(GalleryWindow, Option<ThemeId>)> {
        let mut list = self.windows.borrow_mut();
        list.retain(|e| e.ui.upgrade().is_some());
        list.iter().filter_map(|e| e.ui.upgrade().map(|u| (u, e.fixed.clone()))).collect()
    }

    /// The main window (the first one without a fixed theme).
    pub(crate) fn main_window(&self) -> Option<GalleryWindow> {
        self.live_windows().into_iter().find(|(_, f)| f.is_none()).map(|(u, _)| u)
    }

    /// Give a window the shared models and wire its callbacks. `fixed`: the compare window's theme.
    pub(crate) fn bind(self: &Rc<Self>, ui: &GalleryWindow, fixed: Option<ThemeId>) {
        let g = ui.global::<Gallery>();
        g.set_pages(ModelRc::from(self.pages.clone()));
        g.set_themes(ModelRc::from(self.themes.clone()));
        g.set_diagnostics(ModelRc::from(self.diagnostics.clone()));
        g.set_themes_dir(self.store.user_dir().map(|p| p.display().to_string()).unwrap_or_default().into());
        g.set_fixed_theme(fixed.is_some());
        g.set_close_to_tray(self.close_to_tray.get());

        g.on_page_changed({
            let app = self.me.clone();
            move |id| {
                if let Some(app) = app.upgrade() {
                    app.show_page(&id);
                }
            }
        });
        g.on_select_theme({
            let app = self.me.clone();
            move |id| {
                if let Some(app) = app.upgrade() {
                    app.select(&id);
                }
            }
        });
        g.on_inspect_theme({
            let app = self.me.clone();
            move |id| {
                if let Some(app) = app.upgrade() {
                    app.inspect(&id);
                }
            }
        });
        g.on_reload_themes({
            let app = self.me.clone();
            move || {
                if let Some(app) = app.upgrade() {
                    app.reload();
                }
            }
        });
        g.on_open_themes_folder({
            let app = self.me.clone();
            move || {
                if let Some(app) = app.upgrade() {
                    app.open_themes_folder();
                }
            }
        });
        g.on_toggle_compare({
            let app = self.me.clone();
            move || {
                if let Some(app) = app.upgrade() {
                    app.toggle_compare();
                }
            }
        });
        shell::wire(self, ui);
        // The demos report from the main window only: the compare window shows the same page in the other theme, and
        // would repeat every line.
        if fixed.is_none() {
            g.on_demo_event({
                let app = self.me.clone();
                move |page, name, value| {
                    if let Some(app) = app.upgrade() {
                        app.demo_event(&page, &name, &value);
                    }
                }
            });
            g.on_report_rect({
                let app = self.me.clone();
                move |name, x, y, w, h| {
                    if let Some(app) = app.upgrade() {
                        app.rects.borrow_mut().insert(name.to_string(), (x, y, w, h));
                    }
                }
            });
        }
        crate::demo::wire(self, ui);

        self.windows.borrow_mut().push(Entry { ui: ui.as_weak(), fixed });
        self.refresh_lists();
    }

    fn for_each_window(&self, mut f: impl FnMut(&GalleryWindow, Option<&ThemeId>)) {
        for (ui, fixed) in self.live_windows() {
            f(&ui, fixed.as_ref());
        }
    }

    // -- user actions -----------------------------------------------------------------------

    /// Show a page in every window (the pages of the two windows move together).
    pub(crate) fn show_page(&self, id: &str) {
        let Some(id) = pages::known(id) else { return };
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_page(id.into()));
        // The theme editor's live preview restyles the whole app: it stays on its own page.
        crate::demo::theme_editor::on_page(id);
    }

    /// Set the demo state of the page in every window (`Gallery.demo`).
    pub(crate) fn set_demo(&self, state: &str) {
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_demo(state.into()));
    }

    /// A demo reported something (`Gallery.demo-event`).
    pub(crate) fn demo_event(&self, page: &str, name: &str, value: &str) {
        self.log("demo-event", json!({ "page": page, "name": name, "value": value }));
        let mut events = self.events.borrow_mut();
        events.push(DemoEvent { page: page.into(), name: name.into(), value: value.into() });
        if events.len() > MAX_EVENTS {
            let extra = events.len() - MAX_EVENTS;
            events.drain(..extra);
        }
    }

    /// The events since the last clear; with `clear` they are dropped as well.
    pub(crate) fn take_events(&self, clear: bool) -> Vec<DemoEvent> {
        let mut events = self.events.borrow_mut();
        if clear { std::mem::take(&mut *events) } else { events.clone() }
    }

    /// The rectangle a page reported under `name` (logical px, window coordinates): `(x, y, w, h)`.
    pub(crate) fn rect(&self, name: &str) -> Option<(f32, f32, f32, f32)> {
        self.rects.borrow().get(name).copied()
    }

    /// The scale factor of the main window.
    pub(crate) fn scale(&self) -> f32 {
        self.main_window().map_or(1.0, |ui| ui.window().scale_factor())
    }

    /// The window material switch of the Shell page and the `material` control command: the app's override of every
    /// theme's `window-backdrop` (`none`, `acrylic`, `mica`, `mica-alt`); the store re-applies at once and the main
    /// window's chrome follows.
    pub(crate) fn set_material(&self, id: &str) -> Result<(), String> {
        let m = match id {
            "none" => WindowBackdrop::None,
            "acrylic" => WindowBackdrop::Acrylic,
            "mica" => WindowBackdrop::Mica,
            "mica-alt" => WindowBackdrop::MicaAlt,
            other => return Err(format!("unknown window material '{other}' (none, acrylic, mica or mica-alt)")),
        };
        self.store.set_effective_backdrop(Some(m));
        self.log("material", json!({ "material": id }));
        self.refresh_all();
        Ok(())
    }

    /// The material the windows show now, as the id the switch uses.
    fn material_id(&self) -> &'static str {
        match self.store.resolved().backdrop {
            WindowBackdrop::None => "none",
            WindowBackdrop::Acrylic => "acrylic",
            WindowBackdrop::Mica => "mica",
            WindowBackdrop::MicaAlt => "mica-alt",
        }
    }

    /// Set the glass quality ceiling and re-apply the theme in every window. Returns how long that took, in ms.
    pub(crate) fn set_glass_quality(&self, q: GlassQuality) -> f64 {
        let t0 = std::time::Instant::now();
        self.store.set_glass_quality(q);
        let took = ms(t0.elapsed());
        self.log("glass-quality", json!({ "quality": format!("{q:?}"), "ms": took }));
        took
    }

    fn select(&self, id: &str) {
        let _ = self.try_select(id);
    }

    /// Select a theme; the error text is also the status line.
    pub(crate) fn try_select(&self, id: &str) -> Result<(), String> {
        let id = id.parse::<ThemeId>().map_err(|e| {
            self.set_status(e.to_string());
            e.to_string()
        })?;
        self.store.select(&id).map_err(|e| {
            self.log("select-failed", json!({ "id": id.to_string(), "error": e.to_string() }));
            self.set_status(format!("cannot select {id}: {e}"));
            e.to_string()
        })
    }

    /// A click on a row of the theme list: show its diagnostics, and select it when it is usable.
    pub(crate) fn inspect(&self, id: &str) {
        let Ok(id) = id.parse::<ThemeId>() else { return };
        *self.inspected.borrow_mut() = Some(id.clone());
        let broken = self.store.themes().iter().any(|t| t.id == id && matches!(t.status, ThemeStatus::Broken(_)));
        if !broken {
            self.select(id.as_str());
        }
        self.refresh_lists();
    }

    /// Rescan the theme folder. Returns the time the store took, in ms.
    pub(crate) fn reload(&self) -> f64 {
        let t0 = std::time::Instant::now();
        self.store.reload();
        let took = ms(t0.elapsed());
        self.log("reload", json!({ "ms": took }));
        self.start_watch();
        took
    }

    /// The page of the main window.
    pub(crate) fn page(&self) -> String {
        self.main_window().map(|ui| ui.global::<Gallery>().get_page().to_string()).unwrap_or_default()
    }

    /// The apply time shown in the footer, in ms.
    pub(crate) fn last_apply_ms(&self) -> Option<f64> {
        self.last_apply.get().map(ms)
    }

    /// The `path` of every row of the diagnostics list the windows show now.
    pub(crate) fn shown_diagnostic_paths(&self) -> Vec<String> {
        self.diagnostics.iter().map(|d| d.path.to_string()).collect()
    }

    /// The theme whose diagnostics the Themes page shows.
    pub(crate) fn inspected_id(&self) -> ThemeId {
        self.inspected.borrow().clone().unwrap_or_else(|| self.store.selected())
    }

    /// Switch "Start with Windows" like the Shell page does. Returns what Windows reports afterwards.
    pub(crate) fn set_autostart_enabled(&self, on: bool) -> Result<bool, String> {
        let Some(a) = self.autostart.as_ref() else {
            self.set_status("autostart is not available".into());
            return Err("autostart is not available".into());
        };
        match a.set_enabled(on) {
            Ok(()) => {
                // What Windows reports now: Task Manager can have switched the entry off.
                let now = a.is_enabled().unwrap_or(on);
                self.set_autostart(now);
                self.log("autostart", json!({ "value": AUTOSTART_VALUE, "enabled": now }));
                self.set_status(format!("autostart {} (HKCU Run value \"{AUTOSTART_VALUE}\")", if now { "on" } else { "off" }));
                Ok(now)
            }
            Err(e) => {
                self.set_autostart(a.is_enabled().unwrap_or(false));
                self.set_status(format!("autostart failed: {e}"));
                Err(e.to_string())
            }
        }
    }

    /// Start (or restart) the folder watcher: a deleted folder ends a watch, and `reload` recreates the folder.
    pub(crate) fn start_watch(&self) {
        self.watch.borrow_mut().take();
        match self.store.watch() {
            Ok(g) => *self.watch.borrow_mut() = Some(g),
            Err(e) => self.log("watch-failed", json!({ "error": e.to_string() })),
        }
    }

    fn open_themes_folder(&self) {
        if self.quiet {
            self.set_status("opening a folder is off in quiet mode".into());
            return;
        }
        let Some(dir) = self.store.user_dir() else {
            self.set_status("this run has no theme folder".into());
            return;
        };
        let _ = std::fs::create_dir_all(&dir);
        // The path is one argument, never through a shell.
        if let Err(e) = std::process::Command::new("explorer.exe").arg(&dir).spawn() {
            self.set_status(format!("cannot open {}: {e}", dir.display()));
        }
    }

    // -- compare mode -----------------------------------------------------------------------

    pub(crate) fn compare_open(&self) -> bool {
        self.main_window().is_some_and(|m| m.global::<Gallery>().get_compare_open())
    }

    fn toggle_compare(self: &Rc<Self>) {
        let _ = self.set_compare(!self.compare_open());
    }

    /// Open or close the compare window (a no-op when it is already so).
    pub(crate) fn set_compare(self: &Rc<Self>, on: bool) -> Result<(), String> {
        if self.compare_open() == on {
            return Ok(());
        }
        if on {
            self.open_compare().map_err(|e| {
                self.set_status(format!("cannot open the compare window: {e}"));
                e.to_string()
            })
        } else {
            if let Some(w) = self.compare.borrow().as_ref() {
                let _ = w.hide();
            }
            self.set_compare_open(false);
            Ok(())
        }
    }

    /// The native handle of every visible gallery window: `(hwnd, is the compare window)`.
    pub(crate) fn window_handles(&self) -> Vec<(isize, bool)> {
        self.live_windows()
            .into_iter()
            .filter(|(ui, _)| ui.window().is_visible())
            .filter_map(|(ui, fixed)| quiet::hwnd_value(ui.window()).map(|h| (h, fixed.is_some())))
            .collect()
    }

    fn set_compare_open(&self, on: bool) {
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_compare_open(on));
    }

    /// Open a second window beside the main one. It shows the other built-in theme (Liquid Light when the main
    /// window is dark, and the reverse) and follows the page of the main window.
    pub(crate) fn open_compare(self: &Rc<Self>) -> Result<(), Box<dyn std::error::Error>> {
        let Some(main) = self.main_window() else { return Ok(()) };
        let selected = self.store.selected();
        let main_mode = self.store.themes().iter().find(|t| t.id == selected).map(|t| t.mode);
        let (other, other_mode) = if main_mode == Some(Mode::Light) {
            (ThemeId::builtin("liquid-dark"), Mode::Dark)
        } else {
            (ThemeId::builtin("liquid-light"), Mode::Light)
        };

        let w2 = GalleryWindow::new()?;
        w2.global::<Gallery>().set_page(main.global::<Gallery>().get_page());
        self.store.attach_fixed(&w2, &other)?;
        let chrome = Chrome::install(&w2, ChromeOptions { dark: other_mode == Mode::Dark, ..ChromeOptions::default() });
        self.chrome_installed(&chrome);
        w2.window().on_close_requested({
            let app = self.me.clone();
            move || {
                if let Some(app) = app.upgrade() {
                    app.set_compare_open(false);
                }
                CloseRequestResponse::HideWindow
            }
        });
        self.bind(&w2, Some(other.clone()));

        if self.quiet {
            // The quiet layout (second monitor) decides; the main window may not exist yet, so its geometry is not read.
            let l = quiet::layout(self.size);
            w2.window().set_size(PhysicalSize::new(l.size.0, l.size.1));
            w2.window().set_position(PhysicalPosition::new(l.compare.0, l.compare.1));
        } else {
            let (size, pos) = (main.window().size(), main.window().position());
            w2.window().set_size(PhysicalSize::new(size.width, size.height));
            let gap = (8.0 * main.window().scale_factor()) as i32;
            w2.window().set_position(PhysicalPosition::new(pos.x + size.width as i32 + gap, pos.y));
        }
        self.show(&w2)?;

        self.log("compare-open", json!({ "main": selected.to_string(), "other": other.to_string() }));
        // Replacing the old window drops it (hidden since it was closed).
        self.compare.replace(Some(w2));
        self.set_compare_open(true);
        Ok(())
    }

    // -- store events -----------------------------------------------------------------------

    /// Called for every `ThemeEvent`. Registered first, so a startup `Fallback` reaches it.
    pub(crate) fn on_event(&self, ev: &ThemeEvent) {
        match ev {
            ThemeEvent::ListChanged => {
                let list: Vec<Value> =
                    self.store.themes().iter().map(|t| json!({ "id": t.id.to_string(), "status": format!("{:?}", t.status) })).collect();
                self.log("list-changed", json!({ "themes": list }));
                let inspected_gone = self.inspected.borrow().as_ref().is_some_and(|i| !self.store.themes().iter().any(|t| &t.id == i));
                if inspected_gone {
                    *self.inspected.borrow_mut() = None;
                }
                self.refresh_lists();
            }
            ThemeEvent::Applied { id, elapsed } => {
                self.last_apply.set(Some(*elapsed));
                self.note.borrow_mut().clear();
                if *self.last_selected.borrow() != *id {
                    *self.last_selected.borrow_mut() = id.clone();
                    *self.inspected.borrow_mut() = None;
                }
                self.log("applied", json!({ "id": id.to_string(), "ms": ms(*elapsed) }));
                self.refresh_lists();
            }
            ThemeEvent::Fallback { wanted, used } => {
                *self.note.borrow_mut() = format!(" · fallback: {wanted} is not available, showing {used}");
                self.log("fallback", json!({ "wanted": wanted.to_string(), "used": used.to_string() }));
                self.refresh_lists();
            }
            // `Previewed` (the theme editor's live preview) is the editor page's own report (WP4).
            _ => {}
        }
    }

    // -- refreshing -------------------------------------------------------------------------

    fn theme_row(t: &ThemeInfo, selected: &ThemeId) -> ThemeRow {
        let (status, level): (String, i32) = match t.status {
            ThemeStatus::Ok => ("ok".into(), 0),
            ThemeStatus::Warnings(n) => (format!("{n} warning{}", if n == 1 { "" } else { "s" }), 1),
            ThemeStatus::Broken(n) => (format!("broken ({n} error{})", if n == 1 { "" } else { "s" }), 2),
        };
        ThemeRow {
            id: t.id.to_string().into(),
            name: t.name.clone().into(),
            mode: mode_text(t.mode).into(),
            origin: match &t.origin {
                Origin::Builtin => "built-in".to_string(),
                Origin::User(p) => file_name(p),
                Origin::Memory => "memory".to_string(),
            }
            .into(),
            status: status.into(),
            level,
            selected: &t.id == selected,
        }
    }

    /// Rebuild the theme list, the diagnostics and the tray menu, then the windows' own strings.
    fn refresh_lists(&self) {
        let selected = self.store.selected();
        let themes = self.store.themes();
        self.themes.set_vec(themes.iter().map(|t| Self::theme_row(t, &selected)).collect::<Vec<_>>());
        self.tray_themes.set_vec(
            themes
                .iter()
                .map(|t| TrayTheme {
                    title: t.name.clone().into(),
                    checked: t.id == selected,
                    enabled: !matches!(t.status, ThemeStatus::Broken(_)),
                })
                .collect::<Vec<_>>(),
        );

        let inspected = self.inspected.borrow().clone().unwrap_or_else(|| selected.clone());
        let rows: Vec<DiagRow> = self
            .store
            .diagnostics(&inspected)
            .into_iter()
            .map(|d| DiagRow {
                is_error: d.severity == Severity::Error,
                severity: d.severity.as_str().into(),
                file: d.file.as_deref().map(file_name).unwrap_or_default().into(),
                path: d.path.into(),
                message: d.message.into(),
            })
            .collect();
        self.diagnostics.set_vec(rows);
        let inspected_name = themes.iter().find(|t| t.id == inspected).map(|t| t.name.clone()).unwrap_or_else(|| inspected.to_string());

        self.for_each_window(|ui, _| ui.global::<Gallery>().set_inspected_name(inspected_name.clone().into()));
        self.refresh_all();
    }

    /// Set the per-window theme name and footer.
    fn refresh_all(&self) {
        let selected = self.store.selected();
        let themes = self.store.themes();
        let find = |id: &ThemeId| themes.iter().find(|t| &t.id == id);
        let applied = match self.last_apply.get() {
            Some(d) => format!("applied in {:.1} ms", ms(d)),
            None => "not applied yet".to_string(),
        };
        // A note (a version 1 file) is not a diagnostic of the footer.
        let diag_count = self.store.diagnostics(&selected).iter().filter(|d| d.severity != Severity::Info).count();
        let note = self.note.borrow().clone();
        let material = self.material_id();

        self.for_each_window(|ui, fixed| {
            let g = ui.global::<Gallery>();
            g.set_material(material.into());
            match fixed {
                Some(id) => {
                    let (name, mode) = find(id).map_or((id.to_string(), ""), |t| (t.name.clone(), mode_text(t.mode)));
                    g.set_theme_id(id.to_string().into());
                    g.set_footer(format!("{name} · {mode} · fixed theme of the compare window").into());
                    g.set_theme_name(name.into());
                }
                None => {
                    let (name, mode) = find(&selected).map_or((selected.to_string(), ""), |t| (t.name.clone(), mode_text(t.mode)));
                    g.set_theme_id(selected.to_string().into());
                    g.set_footer(format!("{name} · {mode} · {applied} · diagnostics: {diag_count}{note}").into());
                    g.set_theme_name(name.into());
                }
            }
        });
    }

    // -- shell page state -------------------------------------------------------------------

    /// The result line of the Shell page, in every window.
    pub(crate) fn set_status(&self, text: String) {
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_status(text.clone().into()));
    }

    pub(crate) fn set_activation(&self, text: String) {
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_activation(text.clone().into()));
    }

    pub(crate) fn set_autostart(&self, on: bool) {
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_autostart(on));
    }

    pub(crate) fn set_close_to_tray(&self, on: bool) {
        self.close_to_tray.set(on);
        self.for_each_window(|ui, _| ui.global::<Gallery>().set_close_to_tray(on));
    }
}

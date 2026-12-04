//! App state: the theme store, the settings, the toast queue and the window, kept in step with `AppState` (ui/state.slint).
//!
//! `App` lives in an `Rc` on the UI thread. The store and the pages hold it weakly, so there is no cycle.

use crate::Args;
use crate::meta;
use crate::settings::{self, Material, Pane, Settings};
use crate::ui::{AppState, AppWindow, SelectOption};
use nuk::platform::Platform;
use nuk::theme::{ThemeEvent, ThemeId, ThemeInfo, ThemeStatus, ThemeStore, WatchGuard};
use nuk::toast::ToastQueue;
{%- if autostart %}
use nuk_shell::autostart::Autostart;
{%- endif %}
{%- if theme_editor %}
use nuk::color::ColorTarget;
use nuk::theme::edit::{EditorEvent, ThemeEditor};
{%- endif %}
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

/// JSON lines of what happened, for scripted runs (`--log <file>`, test-control builds) and, in a debug build, stderr.
/// Every line carries the Unix time in ms.
pub(crate) struct Log {
    path: Option<PathBuf>,
}

impl Log {
    pub(crate) fn new(path: Option<PathBuf>) -> Log {
        Log { path }
    }

    fn line(&self, ev: &str, data: Value) {
        if self.path.is_none() && !cfg!(debug_assertions) {
            return;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let mut v = json!({ "t": now, "ev": ev });
        if let (Some(o), Value::Object(extra)) = (v.as_object_mut(), data) {
            o.extend(extra);
        }
        let text = v.to_string();
        if cfg!(debug_assertions) {
            eprintln!("{text}");
        }
        if let Some(p) = &self.path
            && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p)
        {
            let _ = writeln!(f, "{text}");
        }
    }
}

/// The pages `show_page` knows.
fn known_page(id: &str) -> Option<&'static str> {
    match id {
        "home" => Some("home"),
        "settings" => Some("settings"),
        {%- if theme_editor %}
        "themes" => Some("themes"),
        {%- endif %}
        _ => None,
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

pub(crate) struct App {
    me: std::rc::Weak<App>,
    store: ThemeStore,
    log: Log,
    quiet: bool,
    app_id: String,
    settings: RefCell<Settings>,
    settings_path: Option<PathBuf>,
    window: RefCell<Option<slint::Weak<AppWindow>>>,
    toasts: ToastQueue,
    watch: RefCell<Option<WatchGuard>>,
    page: RefCell<String>,
    themes: Rc<VecModel<SelectOption>>,
    /// Read by the close handler of the window (`nuk_shell::tray::close_to_tray`); an app without the tray never reads it.
    #[allow(dead_code)]
    pub(crate) close_to_tray: Rc<Cell<bool>>,
    /// The tray icon exists (never in a quiet run, unless `--quiet-tray`).
    pub(crate) tray_shown: Cell<bool>,
    {%- if autostart %}
    autostart: Option<Autostart>,
    {%- endif %}
    {%- if theme_editor %}
    editor: RefCell<Option<ThemeEditor>>,
    {%- endif %}
}

impl App {
    /// Loads the settings and applies the window material override to the store, so the first apply has it.
    pub(crate) fn new(store: ThemeStore, args: &Args, quiet: bool, app_id: &str) -> Rc<App> {
        let log = Log::new(args.log_path());
        let settings_path = Settings::path(app_id);
        let (settings, problem) = settings_path.as_deref().map_or((Settings::default(), None), Settings::load);
        if let Some(problem) = problem {
            log.line("settings-problem", json!({ "problem": problem }));
        }
        store.set_effective_backdrop(settings.material.backdrop());
        {%- if autostart %}
        // A test run (`--app-id`) must never touch the real entry: it uses the test id as the value name.
        let autostart_name = if app_id == meta::APP_ID { meta::DISPLAY_NAME } else { app_id };
        {%- if tray %}
        let autostart_args: &[&str] = &["--background"];
        {%- else %}
        let autostart_args: &[&str] = &[];
        {%- endif %}
        let autostart = match Autostart::new(autostart_name, autostart_args) {
            Ok(a) => Some(a),
            Err(e) => {
                log.line("autostart-unavailable", json!({ "error": e.to_string() }));
                None
            }
        };
        {%- endif %}
        let close_to_tray = Rc::new(Cell::new(settings.close_to_tray));
        Rc::new_cyclic(|me| App {
            me: me.clone(),
            store,
            log,
            quiet,
            app_id: app_id.to_string(),
            settings: RefCell::new(settings),
            settings_path,
            window: RefCell::new(None),
            toasts: ToastQueue::new(),
            watch: RefCell::new(None),
            page: RefCell::new("home".into()),
            themes: Rc::new(VecModel::default()),
            close_to_tray,
            tray_shown: Cell::new(false),
            {%- if autostart %}
            autostart,
            {%- endif %}
            {%- if theme_editor %}
            editor: RefCell::new(None),
            {%- endif %}
        })
    }

    pub(crate) fn store(&self) -> &ThemeStore {
        &self.store
    }

    pub(crate) fn quiet(&self) -> bool {
        self.quiet
    }

    pub(crate) fn app_id(&self) -> &str {
        &self.app_id
    }

    pub(crate) fn log(&self, ev: &str, data: Value) {
        self.log.line(ev, data);
    }

    /// The window, while it exists.
    pub(crate) fn window(&self) -> Option<AppWindow> {
        self.window.borrow().as_ref().and_then(slint::Weak::upgrade)
    }

    pub(crate) fn page(&self) -> String {
        self.page.borrow().clone()
    }

    pub(crate) fn settings(&self) -> Settings {
        self.settings.borrow().clone()
    }

    pub(crate) fn settings_path(&self) -> Option<&Path> {
        self.settings_path.as_deref()
    }

    pub(crate) fn toast(&self, text: impl Into<String>) {
        self.toasts.show(text);
    }

    // -- binding the window ----------------------------------------------------------------------------------------

    /// Give the window its models and callbacks: toasts, the theme editor, the settings page. Call once, after the
    /// store is attached.
    pub(crate) fn bind(self: &Rc<Self>, ui: &AppWindow) {
        *self.window.borrow_mut() = Some(ui.as_weak());
        self.toasts.attach(ui);
        {%- if theme_editor %}
        self.bind_editor(ui);
        {%- endif %}

        let s = ui.global::<AppState>();
        s.set_display_name(meta::DISPLAY_NAME.into());
        s.set_version(env!("CARGO_PKG_VERSION").into());
        s.set_copyright(Self::copyright().into());
        s.set_licence(meta::LICENSE_NOTICE.into());
        s.set_notices(nuk::notices::THIRD_PARTY.into());
        s.set_themes(ModelRc::from(self.themes.clone()));
        let materials: Vec<SelectOption> = Material::ALL
            .into_iter()
            .map(|m| SelectOption { value: m.id().into(), label: m.label().into(), disabled: false, reason: "".into() })
            .collect();
        s.set_materials(ModelRc::from(Rc::new(VecModel::from(materials))));
        s.set_themes_dir(self.store.user_dir().map(|p| p.display().to_string()).unwrap_or_default().into());
        s.set_has_dialogs({% if dialogs %}true{% else %}false{% endif %});
        s.set_has_autostart({% if autostart %}true{% else %}false{% endif %});
        s.set_has_tray({% if tray %}true{% else %}false{% endif %});
        settings::wire(self, ui);
        self.refresh();
    }

    fn copyright() -> String {
        if meta::PUBLISHER.is_empty() { format!("© {}", meta::YEAR) } else { format!("© {} {}", meta::YEAR, meta::PUBLISHER) }
    }

    {%- if theme_editor %}

    /// The editor works on the store's theme folder, so it exists only when the store has one.
    fn bind_editor(self: &Rc<Self>, ui: &AppWindow) {
        match ThemeEditor::new(&self.store) {
            Ok(ed) => {
                ed.attach(ui);
                // Without it every hex typed in a colour field is refused.
                ui.wire_color();
                let app = Rc::downgrade(self);
                ed.on_event(move |ev| {
                    // "Open the file in its folder": the editor cannot open Explorer, the app does.
                    if let EditorEvent::Reveal(path) = ev
                        && let Some(app) = app.upgrade()
                    {
                        app.reveal(path);
                    }
                });
                *self.editor.borrow_mut() = Some(ed);
                ui.global::<AppState>().set_has_editor(true);
            }
            Err(e) => self.log("theme-editor-unavailable", json!({ "error": e.to_string() })),
        }
    }

    pub(crate) fn editor(&self) -> Option<ThemeEditor> {
        self.editor.borrow().clone()
    }
    {%- endif %}

    // -- pages -------------------------------------------------------------------------------------------------------

    /// Show a page. Leaving the theme editor asks first when the draft has unsaved changes (the editor's own dialog),
    /// and ends the editor's live preview: the preview restyles the whole app, so it stays on its own page.
    pub(crate) fn show_page(self: &Rc<Self>, id: &str) {
        let Some(id) = known_page(id) else { return };
        let current = self.page();
        if current == id {
            return;
        }
        {%- if theme_editor %}
        if current == "themes"
            && let Some(ed) = self.editor()
        {
            let app = self.me.clone();
            ed.request_close(move |done| {
                if done && let Some(app) = app.upgrade() {
                    app.set_page(id);
                }
            });
            return;
        }
        if id == "themes" {
            let Some(ed) = self.editor() else { return };
            // The selected theme opens as the draft (a built-in is read-only; Duplicate is the way to edit it).
            if let Err(e) = ed.open(&self.store.selected()) {
                self.toast(format!("Cannot open the theme editor: {e}"));
                return;
            }
        }
        {%- endif %}
        self.set_page(id);
    }

    fn set_page(&self, id: &str) {
        *self.page.borrow_mut() = id.to_string();
        if let Some(ui) = self.window() {
            ui.global::<AppState>().set_page(id.into());
        }
        self.log("page", json!({ "page": id }));
    }

    // -- the window ----------------------------------------------------------------------------------------------------

    /// Show the window. A quiet run shows it without activation.
    pub(crate) fn show(&self, ui: &AppWindow) -> Result<(), slint::PlatformError> {
        #[cfg(feature = "test-control")]
        if self.quiet {
            let app = self.me.clone();
            nuk_shell::quiet::show(
                ui,
                Rc::new(move |ev, data| {
                    if let Some(app) = app.upgrade() {
                        app.log(ev, data);
                    }
                }),
            );
            return Ok(());
        }
        ui.show()
    }

    /// Bring the window to the front (the tray's Show, a second launch). A quiet run only logs: a window hidden by
    /// close-to-tray must not be shown again there, because the second show would activate it.
    #[allow(dead_code)] // an app with neither the tray nor single instance never calls it
    pub(crate) fn bring_to_front(&self, why: &str) {
        if self.quiet {
            self.log("bring-to-front-suppressed", json!({ "why": why }));
        } else if let Some(ui) = self.window() {
            nuk_shell::window::bring_to_front(ui.window());
        }
    }

    {%- if tray %}

    /// What the tray's Show does.
    pub(crate) fn on_show(&self, why: &str) {
        self.bring_to_front(why);
    }
    {%- endif %}

    // -- themes --------------------------------------------------------------------------------------------------------

    /// Start (or restart) the folder watcher: a deleted folder ends a watch, and `reload` recreates it.
    pub(crate) fn start_watch(&self) {
        self.watch.borrow_mut().take();
        match self.store.watch() {
            Ok(g) => *self.watch.borrow_mut() = Some(g),
            Err(e) => self.log("watch-failed", json!({ "error": e.to_string() })),
        }
    }

    /// Select a theme from the picker; a failure is a toast, and the picker goes back to what is selected.
    pub(crate) fn select_theme(&self, id: &str) {
        if let Err(e) = self.try_select(id) {
            self.toast(e);
            self.refresh();
        }
    }

    /// `select` with the error as text.
    pub(crate) fn try_select(&self, id: &str) -> Result<(), String> {
        let id = id.parse::<ThemeId>().map_err(|e| e.to_string())?;
        self.store.select(&id).map_err(|e| {
            self.log("select-failed", json!({ "id": id.to_string(), "error": e.to_string() }));
            format!("Cannot select {id}: {e}")
        })
    }

    /// Rescan the theme folder. Returns the time the store took, in ms.
    pub(crate) fn reload(&self) -> f64 {
        let t0 = std::time::Instant::now();
        self.store.reload();
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.start_watch();
        self.log("reload", json!({ "ms": ms }));
        ms
    }

    /// The window material row (and the `material` command): the app's override of every theme's `window-backdrop`.
    pub(crate) fn set_material(&self, m: Material) {
        self.settings.borrow_mut().material = m;
        self.save_settings();
        self.store.set_effective_backdrop(m.backdrop());
        self.log("material", json!({ "material": m.id() }));
        self.refresh();
    }

    pub(crate) fn choose_material(&self, id: &str) {
        match Material::parse(id) {
            Some(m) => self.set_material(m),
            None => self.toast(format!("Unknown window material {id}")),
        }
    }

    /// The General pane has rows only with the autostart or the tray service; a build with neither has no such pane.
    const HAS_GENERAL: bool = {% if autostart or tray %}true{% else %}false{% endif %};

    /// The Settings pane that shows: the one that was open last, or the first pane this build has.
    pub(crate) fn pane(&self) -> Pane {
        match self.settings.borrow().last_pane {
            Pane::General if !Self::HAS_GENERAL => Pane::Appearance,
            p => p,
        }
    }

    /// The toolbar's pane picker: show the pane and remember it for the next start. An unknown id, or General in a build
    /// without it, is refused (the picker goes back to the pane that shows).
    pub(crate) fn set_pane(&self, id: &str) -> Result<Pane, String> {
        let result = match Pane::parse(id) {
            Some(Pane::General) if !Self::HAS_GENERAL => Err("this build has no General pane".to_string()),
            Some(p) => Ok(p),
            None => Err(format!("unknown Settings pane '{id}' (general, appearance or about)")),
        };
        if let Ok(p) = result {
            if self.settings.borrow().last_pane != p {
                self.settings.borrow_mut().last_pane = p;
                self.save_settings();
            }
            self.log("pane", json!({ "pane": p.id() }));
        }
        self.refresh();
        result
    }

    fn save_settings(&self) {
        let Some(path) = &self.settings_path else { return };
        if let Err(e) = self.settings.borrow().save(path) {
            self.log("settings-save-failed", json!({ "error": e.to_string() }));
            self.toast(format!("Cannot save the settings: {e}"));
        }
    }

    /// Open the theme folder in Explorer (created first). A quiet run only logs: Explorer takes the foreground.
    pub(crate) fn open_themes_folder(&self) {
        let Some(dir) = self.store.user_dir() else {
            self.toast("This run has no theme folder.");
            return;
        };
        let _ = std::fs::create_dir_all(&dir);
        self.open_folder(&dir);
    }

    fn open_folder(&self, dir: &Path) {
        if self.quiet {
            self.log("open-folder-suppressed", json!({ "path": dir.display().to_string() }));
            return;
        }
        // The path is one argument, never through a shell.
        if let Err(e) = std::process::Command::new("explorer.exe").arg(dir).spawn() {
            self.toast(format!("Cannot open {}: {e}", dir.display()));
        }
    }
    {%- if theme_editor %}

    /// "Open the file in its folder" of the theme editor.
    fn reveal(&self, file: &Path) {
        match file.parent() {
            Some(dir) => self.open_folder(dir),
            None => self.toast(format!("Cannot show {}", file.display())),
        }
    }
    {%- endif %}
    {%- if dialogs %}

    /// "Import…": a file dialog, then a copy into the theme folder under a free name. The watcher lists it.
    pub(crate) fn import_theme(self: &Rc<Self>) {
        use nuk_shell::dialogs::{FileFilter, FileOptions, pick_file};
        if self.quiet {
            // A dialog takes the foreground, so a quiet run never builds one.
            self.log("dialog-suppressed", json!({ "kind": "import-theme" }));
            return;
        }
        let Some(ui) = self.window() else { return };
        let filters = [FileFilter { name: "Theme file (*.json)", extensions: &["json"] }];
        let picked = pick_file(ui.window(), FileOptions { title: Some("Import a Theme File"), filters: &filters, ..FileOptions::default() });
        let app = self.me.clone();
        let _ = slint::spawn_local(async move {
            if let Some(path) = picked.await
                && let Some(app) = app.upgrade()
            {
                app.import_file(&path);
            }
        });
    }

    /// The store reads files up to 256 KiB.
    const MAX_THEME_BYTES: u64 = 256 * 1024;

    pub(crate) fn import_file(&self, path: &Path) {
        let result = (|| -> Result<String, String> {
            let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
            if len > Self::MAX_THEME_BYTES {
                return Err("the file is larger than 256 KiB".into());
            }
            let dir = self.store.user_dir().ok_or("this run has no theme folder")?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let wanted = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let stem = settings::free_stem(&dir, &wanted).ok_or("too many files with that name")?;
            std::fs::copy(path, dir.join(format!("{stem}.json"))).map_err(|e| e.to_string())?;
            Ok(stem)
        })();
        match result {
            Ok(stem) => {
                self.log("theme-imported", json!({ "stem": stem }));
                self.toast(format!("Imported {stem}"));
            }
            Err(e) => self.toast(format!("Cannot import {}: {e}", path.display())),
        }
    }
    {%- endif %}

    /// Called for every `ThemeEvent`. Registered before the window exists, so a startup `Fallback` reaches it.
    pub(crate) fn on_theme_event(&self, ev: &ThemeEvent) {
        match ev {
            ThemeEvent::ListChanged => {
                self.log("list-changed", json!({ "themes": self.store.themes().iter().map(|t| json!({ "id": t.id.to_string(), "status": format!("{:?}", t.status) })).collect::<Vec<_>>() }));
                self.refresh();
            }
            ThemeEvent::Applied { id, elapsed } => {
                self.log("applied", json!({ "id": id.to_string(), "ms": elapsed.as_secs_f64() * 1000.0 }));
                self.refresh();
            }
            ThemeEvent::Fallback { wanted, used } => {
                self.log("fallback", json!({ "wanted": wanted.to_string(), "used": used.to_string() }));
                self.toast(format!("{wanted} is not available; showing {used}"));
                self.refresh();
            }
            // `Previewed` is the theme editor's live preview, and the enum may grow.
            _ => {}
        }
    }

    // -- services ----------------------------------------------------------------------------------------------------
    {%- if autostart %}

    /// "Start with Windows". Reads the state back: Task Manager can have switched the entry off.
    pub(crate) fn set_autostart(&self, on: bool) {
        let Some(a) = &self.autostart else { return };
        if let Err(e) = a.set_enabled(on) {
            self.log("autostart-failed", json!({ "error": e.to_string() }));
            self.toast(format!("Cannot change \"Start with Windows\": {e}"));
        }
        self.refresh();
    }

    /// `(enabled, stale)` as the registry says; `None` without the service.
    pub(crate) fn autostart_state(&self) -> Option<(bool, bool)> {
        let a = self.autostart.as_ref()?;
        Some((a.is_enabled().unwrap_or(false), a.is_stale().unwrap_or(false)))
    }

    /// The command the Run value holds, as the app would write it now.
    pub(crate) fn autostart_command(&self) -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        {%- if tray %}
        Some(format!("\"{}\" --background", exe.display()))
        {%- else %}
        Some(format!("\"{}\"", exe.display()))
        {%- endif %}
    }
    {%- endif %}
    {%- if tray %}

    /// The close button: hide to the tray (true) or quit (false). Saved.
    pub(crate) fn set_close_to_tray(&self, on: bool) {
        self.close_to_tray.set(on);
        self.settings.borrow_mut().close_to_tray = on;
        self.save_settings();
        self.log("close-to-tray", json!({ "on": on }));
        self.refresh();
    }
    {%- endif %}

    // -- AppState ----------------------------------------------------------------------------------------------------

    fn theme_option(t: &ThemeInfo, has_editor: bool) -> SelectOption {
        let (label, disabled, reason) = match t.status {
            ThemeStatus::Ok => (t.name.clone(), false, String::new()),
            ThemeStatus::Warnings(n) => (format!("{} · {n} warning{}", t.name, plural(n)), false, String::new()),
            ThemeStatus::Broken(n) => {
                let fix = if has_editor { "Fix the file, or open it in the theme editor." } else { "Fix the file in the theme folder." };
                (format!("{} · broken", t.name), true, format!("Broken: {n} error{}. {fix}", plural(n)))
            }
        };
        SelectOption { value: t.id.to_string().into(), label: label.into(), disabled, reason: reason.into() }
    }

    /// Write `AppState` from the store, the settings and the services. Cheap: call it after anything changed.
    pub(crate) fn refresh(&self) {
        let has_editor = {% if theme_editor %}self.editor.borrow().is_some(){% else %}false{% endif %};
        let themes = self.store.themes();
        self.themes.set_vec(themes.iter().map(|t| Self::theme_option(t, has_editor)).collect::<Vec<_>>());
        let selected = self.store.selected();
        let problem = themes
            .iter()
            .find(|t| t.id == selected)
            .and_then(|t| match t.status {
                ThemeStatus::Warnings(n) => Some(format!("{} has {n} problem{}.", t.name, plural(n))),
                _ => None,
            })
            .unwrap_or_default();
        let settings = self.settings();
        let Some(ui) = self.window() else { return };
        let s = ui.global::<AppState>();
        s.set_settings_pane(self.pane().id().into());
        s.set_theme_id(selected.to_string().into());
        s.set_theme_problem(problem.into());
        s.set_material(settings.material.id().into());
        let transparent = Platform::transparent_ok();
        s.set_material_enabled(transparent);
        s.set_material_reason(if transparent { "" } else { "This PC cannot show window materials." }.into());
        s.set_close_to_tray(settings.close_to_tray);
        {%- if autostart %}
        if let Some((enabled, stale)) = self.autostart_state() {
            s.set_autostart(enabled);
            {%- if tray %}
            let normal = "Starts in the tray.";
            {%- else %}
            let normal = "Starts with the window open.";
            {%- endif %}
            let hint = if stale {
                // The Run value starts another copy (a debug build, a moved exe). The app never rewrites it by itself:
                // a development build would steal the installed app's entry.
                "Starts another copy of this app. Switch off and on to point it here."
            } else {
                normal
            };
            s.set_autostart_hint(hint.into());
        }
        {%- endif %}
    }
}

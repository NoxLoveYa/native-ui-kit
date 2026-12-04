//! Frameless window chrome (feature `chrome`): Mica, rounded corners, shadow, drag, caption buttons and the
//! Windows 11 snap layouts flyout.
//!
//! Split of duties (spec 9.5):
//!
//! - Slint does the frameless window (`no-frame`), the resize band (`resize-border-width`), the drag
//!   (`WindowMoveArea`) and the caption button visuals (`title-bar.slint`).
//! - winit sets the DWM backdrop, the corners and the shadow; a direct DWM call here sets the dark tint
//!   (`DWMWA_USE_IMMERSIVE_DARK_MODE`, which winit does not set) ([`dwm`]). The frame is **not** extended into
//!   the client area: that makes DWM draw its own caption buttons through the translucent title bar.
//! - A Win32 subclass answers `WM_NCHITTEST` with `HTMAXBUTTON` over the maximize button, which makes the snap
//!   layouts flyout appear ([`subclass`], [`hit_test`]).
//!
//! The app's `.slint` file re-exports the global (`export { WindowChrome } from "@nuk/chrome.slint";`), and the
//! app's Rust module that holds the generated code calls [`chrome_glue!`](crate::chrome_glue).

mod dwm;
mod hit_test;
mod subclass;

use slint::ComponentHandle;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;
use windows::Win32::Foundation::HWND;

/// The window's system backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// Mica.
    Mica,
    /// Mica Alt (the tabbed variant).
    MicaAlt,
    /// Acrylic.
    Acrylic,
    /// No system backdrop: the window is opaque unless the app draws otherwise.
    None,
}

impl From<nuk::theme::WindowBackdrop> for Backdrop {
    fn from(b: nuk::theme::WindowBackdrop) -> Self {
        match b {
            nuk::theme::WindowBackdrop::Mica => Backdrop::Mica,
            nuk::theme::WindowBackdrop::MicaAlt => Backdrop::MicaAlt,
            nuk::theme::WindowBackdrop::Acrylic => Backdrop::Acrylic,
            nuk::theme::WindowBackdrop::None => Backdrop::None,
        }
    }
}

/// What [`Chrome::install`] starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeOptions {
    /// The system backdrop. Falls back to [`Backdrop::None`] when `Platform::init` had to give up Direct3D
    /// (a transparent window then shows black).
    pub backdrop: Backdrop,
    /// Dark title-bar tint (`DWMWA_USE_IMMERSIVE_DARK_MODE`): the Mica tint follows it.
    pub dark: bool,
    /// Show the maximize button and allow maximizing. Turn it off for fixed-size windows.
    pub maximizable: bool,
    /// Answer `WM_NCHITTEST` with `HTMAXBUTTON` over the maximize button (snap layouts flyout). Needs
    /// `maximizable`.
    pub snap_layouts: bool,
}

impl Default for ChromeOptions {
    fn default() -> Self {
        ChromeOptions { backdrop: Backdrop::Mica, dark: true, maximizable: true, snap_layouts: true }
    }
}

/// The values the chrome pushes into the `WindowChrome` global of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromeState {
    /// The window is maximized.
    pub maximized: bool,
    /// The window has focus.
    pub active: bool,
    /// The maximize button shows.
    pub maximizable: bool,
    /// The pointer is over the maximize button (Win32 reports it).
    pub max_hover: bool,
    /// The primary button is down on the maximize button.
    pub max_pressed: bool,
}

/// What the `TitleBar` asks the window to do.
pub trait ChromeActions {
    /// Minimize the window.
    fn minimize(&self);
    /// Maximize, or restore when maximized.
    fn toggle_maximize(&self);
    /// Request closing: the app's close handler (close-to-tray) runs.
    fn close(&self);
    /// Show the system menu at a window-relative logical position.
    fn system_menu(&self, x: f32, y: f32);
}

/// Implemented in the app crate by [`chrome_glue!`](crate::chrome_glue): the bridge to the `WindowChrome` global.
pub trait ChromeTarget {
    /// Write the five state properties of `WindowChrome`.
    fn set_chrome_state(&self, s: ChromeState);
    /// Wire the four callbacks of `WindowChrome` to `a`.
    fn on_chrome_actions(&self, a: Rc<dyn ChromeActions>);
}

/// Connect `WindowChrome` (declared in `@nuk/chrome.slint` and re-exported by the app's main `.slint` file) to
/// [`Chrome`]. Use it in the module that holds the generated code, once per window type:
///
/// ```ignore
/// mod ui {
///     slint::include_modules!();
///     nuk_shell::chrome_glue!(AppWindow);
/// }
/// ```
#[macro_export]
macro_rules! chrome_glue {
    ($ui:ident) => {
        impl $crate::chrome::ChromeTarget for $ui {
            fn set_chrome_state(&self, s: $crate::chrome::ChromeState) {
                let g = <$ui as $crate::__private::slint::ComponentHandle>::global::<WindowChrome>(self);
                g.set_maximized(s.maximized);
                g.set_active(s.active);
                g.set_maximizable(s.maximizable);
                g.set_max_hover(s.max_hover);
                g.set_max_pressed(s.max_pressed);
            }
            fn on_chrome_actions(&self, a: ::std::rc::Rc<dyn $crate::chrome::ChromeActions>) {
                let g = <$ui as $crate::__private::slint::ComponentHandle>::global::<WindowChrome>(self);
                g.on_minimize({
                    let a = a.clone();
                    move || a.minimize()
                });
                g.on_toggle_maximize({
                    let a = a.clone();
                    move || a.toggle_maximize()
                });
                g.on_close({
                    let a = a.clone();
                    move || a.close()
                });
                g.on_system_menu({
                    let a = a.clone();
                    move |x, y| a.system_menu(x, y)
                });
            }
        }
    };
}

/// Diagnostic (`NUK_CHROME_TRACE=1`): print a milestone with the time in ms since the Unix epoch, to place it next to
/// a screen capture when looking for a startup flash.
fn trace(what: &str) {
    if std::env::var_os("NUK_CHROME_TRACE").is_some() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        eprintln!("nuk-shell chrome: {what} at {now} ms");
    }
}

type UserFilter = Box<dyn FnMut(&slint::Window, &WindowEvent) -> EventResult>;

/// The window behind a chrome, reached through a weak handle (non-generic, so `Shared` is not generic).
trait Host {
    fn with_window(&self, f: &mut dyn FnMut(&slint::Window));
    fn set_state(&self, s: ChromeState);
}

struct UiHost<T: ComponentHandle + ChromeTarget + 'static>(slint::Weak<T>);

impl<T: ComponentHandle + ChromeTarget + 'static> Host for UiHost<T> {
    fn with_window(&self, f: &mut dyn FnMut(&slint::Window)) {
        if let Some(ui) = self.0.upgrade() {
            f(ui.window());
        }
    }
    fn set_state(&self, s: ChromeState) {
        if let Some(ui) = self.0.upgrade() {
            ui.set_chrome_state(s);
        }
    }
}

/// Caption metrics in logical px, normally fed from the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metrics {
    caption_button_w: f32,
    titlebar_h: f32,
}

struct Shared {
    me: Weak<Shared>,
    host: Box<dyn Host>,
    snap_layouts: bool,
    tuning: dwm::Tuning,
    backdrop: Cell<Backdrop>,
    dark: Cell<bool>,
    state: Cell<ChromeState>,
    metrics: Cell<Metrics>,
    /// The `HWND` the DWM attributes and the subclass were applied to (0 = none yet).
    hwnd: Cell<isize>,
    push_scheduled: Cell<bool>,
    user_filter: RefCell<Option<UserFilter>>,
    /// Events printed by `trace` so far (diagnostics only).
    traced: Cell<u32>,
}

impl Shared {
    fn effective_backdrop(&self) -> Backdrop {
        if nuk::platform::Platform::transparent_ok() { self.backdrop.get() } else { Backdrop::None }
    }

    /// Push the state to the window now (UI thread, outside a window procedure).
    fn push_state(&self) {
        self.host.set_state(self.state.get());
    }

    /// Push the state from a zero-delay timer: for changes made inside the window procedure, where no Slint code
    /// may run (a nested Win32 message would re-enter it).
    fn schedule_push(&self) {
        if self.push_scheduled.replace(true) {
            return;
        }
        let me = self.me.clone();
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(s) = me.upgrade() {
                s.push_scheduled.set(false);
                s.push_state();
            }
        });
    }

    fn update_state(&self, f: impl FnOnce(&mut ChromeState)) -> bool {
        let mut s = self.state.get();
        f(&mut s);
        let changed = s != self.state.get();
        self.state.set(s);
        changed
    }

    // --- called by the subclass (inside the window procedure) ---

    fn is_max_button(&self, x: i32, y: i32, client_w: i32, scale: f32) -> bool {
        if !self.snap_layouts {
            return false;
        }
        let m = self.metrics.get();
        let s = self.state.get();
        hit_test::is_max_button(
            x,
            y,
            &hit_test::Geometry {
                client_w,
                caption_button_w: m.caption_button_w,
                titlebar_h: m.titlebar_h,
                scale,
                maximized: s.maximized,
                maximizable: s.maximizable,
            },
        )
    }

    fn set_max_hover(&self, on: bool) {
        if self.update_state(|s| s.max_hover = on) {
            self.schedule_push();
        }
    }

    fn set_max_pressed(&self, on: bool) {
        if self.update_state(|s| s.max_pressed = on) {
            self.schedule_push();
        }
    }

    /// `WM_NCLBUTTONUP` over the maximize button: a click when the button went down on it.
    fn max_button_released(&self) {
        let was_pressed = self.state.get().max_pressed;
        self.set_max_pressed(false);
        if was_pressed {
            let me = self.me.clone();
            slint::Timer::single_shot(Duration::ZERO, move || {
                if let Some(s) = me.upgrade() {
                    s.toggle_maximize();
                }
            });
        }
    }

    /// `WM_NCDESTROY` of `hwnd`: forget it. A destroyed window's handle value can be handed to a new window, which
    /// must then get the DWM attributes and the subclass again.
    fn hwnd_destroyed(&self, hwnd: isize) {
        if self.hwnd.get() == hwnd {
            self.hwnd.set(0);
        }
    }

    // --- window actions ---

    fn minimize(&self) {
        self.host.with_window(&mut |w| w.set_minimized(true));
    }

    fn toggle_maximize(&self) {
        if !self.state.get().maximizable {
            return;
        }
        self.host.with_window(&mut |w| w.set_maximized(!w.is_maximized()));
    }

    fn close(&self) {
        self.host.with_window(&mut |w| w.dispatch_event(slint::platform::WindowEvent::CloseRequested));
    }

    fn system_menu(&self, x: f32, y: f32) {
        use slint::winit_030::winit::dpi::LogicalPosition;
        self.host.with_window(&mut |w| {
            w.with_winit_window(|ww| ww.show_window_menu(LogicalPosition::new(f64::from(x), f64::from(y))));
        });
    }

    // --- the winit window ---

    fn hwnd_of(window: &slint::Window) -> Option<HWND> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        window
            .with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
                _ => None,
            })
            .flatten()
            .map(|h| HWND(h as *mut _))
    }

    /// Apply the DWM attributes and install the subclass on the winit window, once per `HWND` (a recreated
    /// window gets them again).
    fn ensure_init(&self, window: &slint::Window) {
        let Some(hwnd) = Self::hwnd_of(window) else { return };
        if self.hwnd.get() == hwnd.0 as isize {
            return;
        }
        self.hwnd.set(hwnd.0 as isize);
        trace("DWM attributes applied");
        let (backdrop, dark) = (self.effective_backdrop(), self.dark.get());
        window.with_winit_window(|w| dwm::apply_all(w, hwnd, backdrop, dark, self.tuning));
        subclass::install(hwnd, self.me.clone());
    }

    fn with_winit(&self, f: impl Fn(&slint::winit_030::winit::window::Window, HWND)) {
        self.host.with_window(&mut |w| {
            if let Some(hwnd) = Self::hwnd_of(w) {
                w.with_winit_window(|ww| f(ww, hwnd));
            }
        });
    }

    /// The window event filter. winit allows one per window, so chrome owns it and chains the app's.
    fn on_event(&self, window: &slint::Window, event: &WindowEvent) -> EventResult {
        if std::env::var_os("NUK_CHROME_TRACE").is_some() && !matches!(event, WindowEvent::CursorMoved { .. }) {
            let n = self.traced.get();
            if n < 24 {
                self.traced.set(n + 1);
                trace(&format!("window event {event:?}"));
            }
        }
        if !matches!(event, WindowEvent::CursorMoved { .. } | WindowEvent::AxisMotion { .. }) {
            self.ensure_init(window);
        }
        match event {
            WindowEvent::Resized(_) => {
                // winit reports a minimized window as not maximized; keep the last state meanwhile.
                let maximized = window
                    .with_winit_window(|w| (w.is_minimized() != Some(true)).then(|| w.is_maximized()))
                    .flatten();
                if let Some(maximized) = maximized
                    && self.update_state(|s| s.maximized = maximized)
                {
                    self.push_state();
                }
            }
            WindowEvent::Focused(active) if self.update_state(|s| s.active = *active) => self.push_state(),
            _ => {}
        }
        match self.user_filter.try_borrow_mut() {
            Ok(mut f) => f.as_mut().map_or(EventResult::Propagate, |f| f(window, event)),
            Err(_) => EventResult::Propagate,
        }
    }
}

struct Actions(Rc<Shared>);

impl ChromeActions for Actions {
    fn minimize(&self) {
        self.0.minimize();
    }
    fn toggle_maximize(&self) {
        self.0.toggle_maximize();
    }
    fn close(&self) {
        self.0.close();
    }
    fn system_menu(&self, x: f32, y: f32) {
        self.0.system_menu(x, y);
    }
}

/// The chrome of one window: a cheap handle. The window keeps the chrome alive through its callbacks and event
/// filter, so dropping the handle does not undo anything. Needed only to call the setters.
pub struct Chrome {
    shared: Rc<Shared>,
}

impl Chrome {
    /// Wire `WindowChrome` to the window, install the winit event filter, and apply the DWM attributes and the
    /// subclass as soon as the winit window exists (on its first event, which arrives in the same event-loop turn
    /// that shows the window: measured, no startup flash).
    ///
    /// Thin generic: it boxes the weak handle and calls non-generic code.
    pub fn install<T>(ui: &T, opts: ChromeOptions) -> Chrome
    where
        T: ChromeTarget + ComponentHandle + 'static,
    {
        install_inner(Box::new(UiHost(ui.as_weak())), ui.window(), opts, |a| ui.on_chrome_actions(a), |s| ui.set_chrome_state(s))
    }

    /// Change the system backdrop now.
    pub fn set_backdrop(&self, b: Backdrop) {
        self.shared.backdrop.set(b);
        let (b, tuning) = (self.shared.effective_backdrop(), self.shared.tuning);
        self.shared.with_winit(|w, hwnd| dwm::set_backdrop(w, hwnd, b, tuning));
    }

    /// Change the dark tint of the backdrop now.
    pub fn set_dark(&self, dark: bool) {
        self.shared.dark.set(dark);
        self.shared.with_winit(|_, hwnd| dwm::set_dark(hwnd, dark));
    }

    /// Show or hide the maximize button (and its snap layouts area).
    pub fn set_maximizable(&self, on: bool) {
        if self.shared.update_state(|s| s.maximizable = on) {
            self.shared.push_state();
        }
    }

    /// Logical px; normally fed from the theme (`size.caption-button`, `size.titlebar`). The snap layouts area
    /// follows these.
    pub fn set_caption_metrics(&self, caption_button_width: f32, titlebar_height: f32) {
        self.shared.metrics.set(Metrics { caption_button_w: caption_button_width, titlebar_h: titlebar_height });
    }

    /// Subscribe to a [`ThemeStore`](nuk::theme::ThemeStore): the backdrop, the dark/light tint and the caption
    /// metrics follow what the window shows, and take effect now: every `Applied` event (the selection, also when a
    /// preview ends and the selection is shown again) and every `Previewed` one (the theme editor's live preview, which
    /// restyles the windows that follow the selection, backdrop included).
    ///
    /// When the platform cannot do transparency this chrome draws no backdrop, so the store is told (it composes `bg`
    /// opaque for every theme: `ThemeStore::set_effective_backdrop`).
    ///
    /// The store keeps a handle to this chrome weakly, and this call keeps a handle to the store (the app's
    /// `ThemeStore` lives as long as the app anyway).
    pub fn follow_theme(&self, store: &nuk::theme::ThemeStore) {
        if !nuk::platform::Platform::transparent_ok() {
            store.set_effective_backdrop(Some(nuk::theme::WindowBackdrop::None));
        }
        let weak = Rc::downgrade(&self.shared);
        let handle = store.clone();
        let apply = move || {
            let Some(shared) = weak.upgrade() else { return };
            // What the windows that follow the selection show now: the draft while one is previewed.
            let resolved = handle.resolved();
            let size = resolved.slint.size.clone();
            Chrome { shared }.apply_theme(resolved.backdrop.into(), resolved.mode == nuk::theme::Mode::Dark, size.caption_button, size.titlebar);
        };
        apply();
        store.on_changed(move |ev| {
            if matches!(ev, nuk::theme::ThemeEvent::Applied { .. } | nuk::theme::ThemeEvent::Previewed { .. }) {
                apply();
            }
        });
    }

    fn apply_theme(&self, backdrop: Backdrop, dark: bool, caption_button_w: f32, titlebar_h: f32) {
        self.set_caption_metrics(caption_button_w, titlebar_h);
        if self.shared.backdrop.get() != backdrop {
            self.set_backdrop(backdrop);
        }
        if self.shared.dark.get() != dark {
            self.set_dark(dark);
        }
    }

    /// winit allows one window event filter per window; chrome owns it and chains this one after its own work.
    pub fn on_window_event(&self, f: impl FnMut(&slint::Window, &WindowEvent) -> EventResult + 'static) {
        *self.shared.user_filter.borrow_mut() = Some(Box::new(f));
    }
}

fn new_shared(host: Box<dyn Host>, opts: ChromeOptions) -> Rc<Shared> {
    let state = ChromeState { maximized: false, active: true, maximizable: opts.maximizable, max_hover: false, max_pressed: false };
    Rc::new_cyclic(|me| Shared {
        me: me.clone(),
        host,
        snap_layouts: opts.snap_layouts,
        tuning: dwm::Tuning::from_env(),
        backdrop: Cell::new(opts.backdrop),
        dark: Cell::new(opts.dark),
        state: Cell::new(state),
        // The kit defaults (size.caption-button, size.titlebar); `follow_theme` and `set_caption_metrics` replace them.
        metrics: Cell::new(Metrics { caption_button_w: 46.0, titlebar_h: 48.0 }),
        hwnd: Cell::new(0),
        push_scheduled: Cell::new(false),
        user_filter: RefCell::new(None),
        traced: Cell::new(0),
    })
}

fn install_inner(
    host: Box<dyn Host>,
    window: &slint::Window,
    opts: ChromeOptions,
    wire_actions: impl FnOnce(Rc<dyn ChromeActions>),
    set_state: impl FnOnce(ChromeState),
) -> Chrome {
    let shared = new_shared(host, opts);
    let state = shared.state.get();
    wire_actions(Rc::new(Actions(shared.clone())));
    set_state(state);

    let filter = Rc::downgrade(&shared);
    window.on_winit_window_event(move |w, ev| match filter.upgrade() {
        Some(s) => s.on_event(w, ev),
        None => EventResult::Propagate,
    });
    // The window may exist already (install after show): apply now.
    shared.ensure_init(window);
    if window.has_winit_window() {
        let maximized = window.is_maximized();
        if shared.update_state(|s| s.maximized = maximized) {
            shared.push_state();
        }
    }
    Chrome { shared }
}

#[cfg(test)]
mod follow_tests {
    use super::*;
    use nuk::theme::edit::{EditPhase, EditValue, MetaEdit, ThemeEditor};
    use nuk::theme::{Mode, Persist, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};

    struct NoHost;

    impl Host for NoHost {
        fn with_window(&self, _f: &mut dyn FnMut(&slint::Window)) {}
        fn set_state(&self, _s: ChromeState) {}
    }

    /// Before a theme is followed the chrome's caption metrics are the kit's own (`size.caption-button` and `size.titlebar` of the
    /// built-in themes): the maximize hit test of a window that has not applied a theme yet is the 48 px bar's, not v1's 44 px one.
    #[test]
    fn the_default_caption_metrics_are_the_kit_tokens() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = ThemeStoreConfig::new("dev.nuk.tests").user_dir(UserDir::Custom(tmp.path().join("themes"))).persist(Persist::None);
        let kit = ThemeStore::new(cfg).unwrap().kit();
        let chrome = Chrome { shared: new_shared(Box::new(NoHost), ChromeOptions::default()) };
        let m = chrome.shared.metrics.get();
        assert_eq!((m.caption_button_w, m.titlebar_h), (kit.size.caption_button, kit.size.titlebar));
    }

    /// Each window's backdrop follows what the window shows: the theme editor's live preview switches it, and the end of
    /// the preview brings the selected theme's back.
    #[test]
    fn the_backdrop_follows_a_preview_and_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = ThemeStoreConfig::new("dev.nuk.tests").user_dir(UserDir::Custom(tmp.path().join("themes"))).persist(Persist::None);
        let store = ThemeStore::new(cfg).unwrap();
        let chrome = Chrome { shared: new_shared(Box::new(NoHost), ChromeOptions::default()) };
        chrome.follow_theme(&store);
        assert_eq!((chrome.shared.backdrop.get(), chrome.shared.dark.get()), (Backdrop::Mica, true));

        let editor = ThemeEditor::new(&store).unwrap();
        editor.duplicate(&ThemeId::builtin("liquid-dark")).unwrap(); // opens the copy: the preview is on
        assert_eq!(chrome.shared.backdrop.get(), Backdrop::Mica);
        editor.set("kit.window-backdrop", EditValue::Text("acrylic".into()), EditPhase::Commit).unwrap();
        assert_eq!(chrome.shared.backdrop.get(), Backdrop::Acrylic, "Previewed switches the backdrop");
        editor.set("kit.window-backdrop", EditValue::Text("none".into()), EditPhase::Commit).unwrap();
        assert_eq!(chrome.shared.backdrop.get(), Backdrop::None);
        editor.set_meta(MetaEdit::Mode(Mode::Light)).unwrap();
        assert!(!chrome.shared.dark.get(), "and the dark tint follows the draft's mode");
        assert_eq!(store.selected().as_str(), "builtin:liquid-dark", "the selection never moved");

        editor.set_preview(false);
        assert_eq!((chrome.shared.backdrop.get(), chrome.shared.dark.get()), (Backdrop::Mica, true), "the end of a preview restores the selection's");
        editor.set_preview(true);
        assert_eq!(chrome.shared.backdrop.get(), Backdrop::None);
        editor.close();
        assert_eq!((chrome.shared.backdrop.get(), chrome.shared.dark.get()), (Backdrop::Mica, true));
    }
}
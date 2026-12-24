//! One look and one set of widgets for desktop apps in Rust and Slint. `docs/ARCHITECTURE.md` says how it is built.
//!
//! ```ignore
//! slint::include_modules!();
//! nuk::glue!(MainWindow);
//!
//! fn main() -> Result<(), slint::PlatformError> {
//!     nuk::install_backend(); // before the first window
//!     let window = MainWindow::new()?;
//!     let kit = nuk::attach(&window);
//!     kit.toast("Saved");
//!     window.run()
//! }
//! ```

#![warn(missing_docs)]

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use slint::{
    ComponentHandle, winit_030::EventResult, winit_030::WinitWindowAccessor, winit_030::winit,
};

pub use slint;
pub use winit::event::WindowEvent;
#[doc(hidden)]
pub use winit::window::ResizeDirection;
use winit::window::Theme as SystemTheme;

mod frame;
mod glue;
pub mod look;
mod os;
mod theme;
mod toast;

#[cfg(feature = "testing")]
pub mod testing;

pub use frame::{install_backend, install_backend_with};
#[doc(hidden)]
pub use glue::{Glue, Message, Request};
pub use os::{system_dark, system_reduced_motion};
pub use theme::Theme;

type With = Box<dyn Fn(&mut dyn FnMut(&dyn Glue, &slint::Window))>;
/// A callback an app may set.
type Slot<F> = RefCell<Option<Rc<F>>>;

/// The kit at work in one window: theme, messages and what the window is doing. Clones share the same state, and the
/// window keeps it alive, so the handle may be dropped.
#[derive(Clone)]
pub struct Kit(Rc<Inner>);

struct Inner {
    /// Reaches the window, unless it is gone.
    window: With,
    theme: Cell<Theme>,
    reduced_motion: Cell<bool>,
    visible: Cell<bool>,
    on_visible: Slot<dyn Fn(bool)>,
    on_window_event: Slot<dyn Fn(&WindowEvent)>,
    messages: RefCell<toast::Queue>,
    toast_timer: slint::Timer,
}

/// Connects the kit to `window`: the frame, the theme (that of the system until [`Kit::set_theme`]), reduced motion
/// and messages. Call it before the window shows.
///
/// The kit takes the one `on_winit_window_event` hook of the window: an app uses [`Kit::on_window_event`] instead.
pub fn attach<W: Glue + ComponentHandle + 'static>(window: &W) -> Kit {
    let weak = window.as_weak();
    let kit = Kit(Rc::new(Inner {
        window: Box::new(move |f| {
            if let Some(window) = weak.upgrade() {
                f(&window, window.window());
            }
        }),
        theme: Cell::new(Theme::System),
        reduced_motion: Cell::new(false),
        visible: Cell::new(true),
        on_visible: RefCell::new(None),
        on_window_event: RefCell::new(None),
        messages: RefCell::default(),
        toast_timer: slint::Timer::default(),
    }));

    if frame::is_custom() {
        window.set_custom_frame();
    }
    let requests = kit.clone();
    window.connect(Rc::new(move |request| requests.request(request)));
    let events = kit.clone();
    window.window().on_winit_window_event(move |_, event| {
        events.window_event(event);
        EventResult::Propagate
    });
    kit.apply_theme();
    kit.read_reduced_motion();
    kit
}

impl Kit {
    /// Follows the system, or stays light or dark.
    pub fn set_theme(&self, theme: Theme) {
        self.0.theme.set(theme);
        self.apply_theme();
    }

    /// The system asks for no animation. Read at the start and whenever the window gets focus.
    pub fn reduced_motion(&self) -> bool {
        self.0.reduced_motion.get()
    }

    /// Calls `f` when the window is minimised (`false`) or restored (`true`), so an app can stop drawing. Replaces
    /// an earlier one.
    pub fn on_visible(&self, f: impl Fn(bool) + 'static) {
        // Dropped after the borrow: what it holds may call the kit.
        drop(self.0.on_visible.replace(Some(Rc::new(f))));
    }

    /// Calls `f` with every winit event of the window. Replaces an earlier one.
    pub fn on_window_event(&self, f: impl Fn(&WindowEvent) + 'static) {
        drop(self.0.on_window_event.replace(Some(Rc::new(f))));
    }

    /// What the hook of the window calls. Public so tests can send events to a window without a screen.
    #[doc(hidden)]
    pub fn window_event(&self, event: &WindowEvent) {
        match event {
            WindowEvent::Focused(true) => {
                self.read_reduced_motion();
                // The window may be new (shown again), and a change of any system setting resets its theme.
                self.apply_theme();
            }
            WindowEvent::ThemeChanged(system) => match self.0.theme.get() {
                Theme::System => {
                    let dark = *system == SystemTheme::Dark;
                    self.with(|glue, _| glue.set_dark(dark));
                }
                Theme::Light | Theme::Dark => self.apply_theme(),
            },
            // A minimised window is moved off screen, not sized to zero, and Slint learns of it from this same
            // event, after this hook: look in the next turn of the loop.
            WindowEvent::Resized(_) => {
                let kit = self.clone();
                slint::Timer::single_shot(Duration::ZERO, move || kit.check_visible());
            }
            WindowEvent::MouseWheel { .. } => self.with(|glue, _| glue.wheel()),
            _ => {}
        }
        // Not borrowed during the call: it may set another handler.
        let handler = self.0.on_window_event.borrow().clone();
        if let Some(handler) = handler {
            handler(event);
        }
    }

    fn with(&self, mut f: impl FnMut(&dyn Glue, &slint::Window)) {
        (self.0.window)(&mut f);
    }

    fn request(&self, request: Request) {
        if let Request::ToastClicked = request {
            return self.toast_clicked();
        }
        self.with(|_, window| frame::request(window, request));
    }

    /// Writes the theme into the tokens, and tells the OS window.
    fn apply_theme(&self) {
        let theme = self.0.theme.get();
        self.with(|glue, window| {
            let system = window
                .with_winit_window(|os| {
                    os.set_theme(theme.of_window());
                    os.theme()
                })
                .flatten();
            // Before the OS window exists, and so before the first frame, the OS is asked directly.
            let system = system
                .map(|t| t == SystemTheme::Dark)
                .or_else(os::apps_dark);
            if let Some(dark) = theme.dark(system) {
                glue.set_dark(dark);
            }
        });
    }

    fn read_reduced_motion(&self) {
        let reduced = os::reduced_motion();
        self.0.reduced_motion.set(reduced);
        self.with(|glue, _| glue.set_reduced_motion(reduced));
    }

    fn check_visible(&self) {
        let mut visible = None;
        self.with(|_, window| {
            let size = window.size();
            visible = Some(size.width > 0 && size.height > 0 && !window.is_minimized());
        });
        let Some(visible) = visible else { return };
        if self.0.visible.replace(visible) == visible {
            return;
        }
        let handler = self.0.on_visible.borrow().clone();
        if let Some(handler) = handler {
            handler(visible);
        }
    }
}

//! A Slint platform with the software renderer and no OS window, so nothing is shown on the desktop, and a clock of
//! its own for every test. Each test runs on a thread of its own and so has its own platform.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use slint::{
    ComponentHandle as _, PhysicalSize,
    platform::{
        Platform, PlatformError, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};

/// The smallest app: what its `.slint` file exports, and the glue where the generated types are.
pub mod ui {
    slint::slint! {
        #[edition = "1.19"]
        import { Tokens } from "../../ui/tokens.slint";
        import { Frame, Shell } from "../../ui/shell/state.slint";
        import { ResizeEdge } from "../../ui/resize-edges.slint";
        export { Tokens, Frame, Shell, ResizeEdge }
        export component MainWindow inherits Window {}
    }

    nuk::glue!(MainWindow);
}

use ui::{MainWindow, Shell};

thread_local! {
    static ADAPTER: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
    static CLOCK_MS: Cell<u64> = const { Cell::new(0) };
    static HAS_PLATFORM: Cell<bool> = const { Cell::new(false) };
}

struct OffScreen;

impl Platform for OffScreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        ADAPTER.with(|a| *a.borrow_mut() = Some(adapter.clone()));
        Ok(adapter)
    }

    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK_MS.get())
    }
}

/// A new window, not yet shown.
pub fn new_window() -> MainWindow {
    if !HAS_PLATFORM.replace(true) {
        slint::platform::set_platform(Box::new(OffScreen)).expect("first platform of the thread");
    }
    MainWindow::new().unwrap()
}

/// The size of the last window, in physical pixels.
pub fn resize(width: u32, height: u32) {
    ADAPTER
        .with(|a| a.borrow().clone().expect("a window was created"))
        .set_size(PhysicalSize::new(width, height));
}

/// Moves the clock and runs what is due.
pub fn advance(ms: u64) {
    CLOCK_MS.set(CLOCK_MS.get() + ms);
    slint::platform::update_timers_and_animations();
}

pub fn shell(window: &MainWindow) -> Shell<'_> {
    window.global::<Shell<'_>>()
}

/// The open message and its button; empty when none is open.
pub fn message(window: &MainWindow) -> (String, String) {
    let shell = shell(window);
    if !shell.get_toast_open() {
        return Default::default();
    }
    (
        shell.get_toast_text().into(),
        shell.get_toast_action().into(),
    )
}

pub fn text(window: &MainWindow) -> String {
    message(window).0
}

/// What an action of a message did: clone it into the action, then count.
#[derive(Clone, Default)]
pub struct Count(Rc<Cell<u32>>);

impl Count {
    pub fn action(&self) -> impl FnOnce() + 'static {
        let count = self.0.clone();
        move || count.set(count.get() + 1)
    }

    pub fn get(&self) -> u32 {
        self.0.get()
    }
}

//! The smallest app of the kit for `nuk::testing`, and what these tests ask of it.

use std::{cell::Cell, rc::Rc};

pub use nuk::testing::{advance, resize};
use slint::ComponentHandle as _;

/// The smallest app: what its `.slint` file exports, and the glue where the generated types are.
pub mod ui {
    slint::slint! {
        #[edition = "1.19"]
        import { Tokens } from "../../ui/tokens.slint";
        import { Frame, Shell } from "../../ui/shell/state.slint";
        import { ResizeEdge } from "../../ui/resize-edges.slint";
        import { Texts } from "../../ui/texts.slint";
        export { Tokens, Frame, Shell, ResizeEdge, Texts }
        export component MainWindow inherits Window {}
    }

    nuk::glue!(MainWindow);
}

use ui::{MainWindow, Shell};

/// A new window, not yet shown.
pub fn new_window() -> MainWindow {
    let window = nuk::testing::open(MainWindow::new, 800, 600);
    window.hide().unwrap();
    window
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

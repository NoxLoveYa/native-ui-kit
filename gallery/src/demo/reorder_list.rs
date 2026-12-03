//! STUB (WP5): the demo of the ReorderList page (`Gallery.demo` states, `demo-cmd` commands, `demo-event` lines).
//! Replace this file; keep the two functions.

use crate::app::App;
use serde_json::Value;
use std::rc::Rc;

/// Wire the page's callbacks into the window of `ui`. Called once per window.
pub(crate) fn wire(_app: &Rc<App>, _ui: &crate::ui::GalleryWindow) {}

/// `demo-cmd reorder-list <args>`.
pub(crate) fn command(_app: &Rc<App>, _args: &[&str]) -> Result<Value, String> {
    Err("not implemented".into())
}
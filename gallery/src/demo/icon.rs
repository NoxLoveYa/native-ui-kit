//! The Icon page: a static sheet of every glyph. Demo state: `default`. No commands.

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::Value;
use std::rc::Rc;

/// Nothing to wire: the page has no callbacks.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd icon <args>`: none.
pub(crate) fn command(_app: &Rc<App>, _args: &[&str]) -> Result<Value, String> {
    Err("the icon page has no commands".into())
}

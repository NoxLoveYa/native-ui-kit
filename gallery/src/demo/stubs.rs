//! The pages that a later package of the HIG redesign builds (checkbox, radio, search-field, sheet, sidebar, tooltip, settings):
//! their slot exists, shows what is planned, and has no commands yet. The package that builds a page gives it a module of its
//! own (and removes its arm from `demo::command`).

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::Value;
use std::rc::Rc;

/// Nothing to wire: the stub pages have no callbacks.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd <page> <args>` of a stub page: none.
pub(crate) fn command(page: &str, _args: &[&str]) -> Result<Value, String> {
    Err(format!("the {page} page is a stub of the HIG redesign and has no commands yet"))
}

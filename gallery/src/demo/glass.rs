//! The Glass page: the material and flag grid, the measurement board and the `perf` boards (`demo glass <state>`:
//! `default`, `measure`, `perf-regular-6`, `perf-regular-6-flat`, `perf-lite-20`). The measurements themselves are
//! control-channel commands (`geom`, `stats`, `profile`, `perf`, `glass`); this page only has the states.

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::{Value, json};
use std::rc::Rc;

/// The demo states of the page.
pub(crate) const STATES: &[&str] = &["default", "measure", "perf-regular-6", "perf-regular-6-flat", "perf-regular-30", "perf-lite-20"];

/// Nothing to wire: the page has no callbacks.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd glass states`: the demo states.
pub(crate) fn command(_app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["states"] => Ok(json!({ "states": STATES })),
        _ => Err("glass: demo-cmd glass states".into()),
    }
}

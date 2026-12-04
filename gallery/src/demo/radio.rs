//! The Radio page: the live groups report `selected` events (`<group>:<value>`); `demo-cmd radio select <mode|side> <value>`
//! chooses an option of a live group from code.

use crate::app::App;
use crate::ui::{DemoRadio, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd radio select mode <auto|manual|off>` and `demo-cmd radio select side <left|right>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let valid = match args {
        ["select", "mode", v @ ("auto" | "manual" | "off")] => Some(("mode", *v)),
        ["select", "side", v @ ("left" | "right")] => Some(("side", *v)),
        _ => None,
    };
    let (group, value) = valid.ok_or("radio: demo-cmd radio select mode <auto|manual|off> | select side <left|right>")?;
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoRadio>();
    d.set_select_target(group.into());
    d.set_select_value(value.into());
    d.set_select_seq(d.get_select_seq() + 1);
    Ok(json!({ "group": group, "selected": value }))
}

//! The Checkbox page: the live boxes report `toggled` events (`<name>:<on|off|mixed>`); `demo-cmd checkbox toggle
//! <mute|all|a|b|c>` toggles one from code.

use crate::app::App;
use crate::ui::{DemoCheckbox, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd checkbox toggle <mute|all|a|b|c>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["toggle", name @ ("mute" | "all" | "a" | "b" | "c")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoCheckbox>();
            d.set_toggle_target((*name).into());
            d.set_toggle_seq(d.get_toggle_seq() + 1);
            Ok(json!({ "toggled": name }))
        }
        _ => Err("checkbox: demo-cmd checkbox toggle <mute|all|a|b|c>".into()),
    }
}

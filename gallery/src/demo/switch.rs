//! The Switch page: the live switches report `toggled` events (`<name>:<on|off>`); `demo-cmd switch flip
//! <denoise|gate>` flips one from code.

use crate::app::App;
use crate::ui::{DemoSwitch, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd switch flip <denoise|gate>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["flip", name @ ("denoise" | "gate")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoSwitch>();
            d.set_flip_target((*name).into());
            d.set_flip_seq(d.get_flip_seq() + 1);
            Ok(json!({ "flipped": name }))
        }
        _ => Err("switch: demo-cmd switch flip <denoise|gate>".into()),
    }
}
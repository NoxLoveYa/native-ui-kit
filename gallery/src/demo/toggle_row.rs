//! The ToggleRow page: the live rows report `toggled` events (`<name>:<on|off>`); `demo-cmd toggle-row flip
//! <startup|tray>` flips one from code.

use crate::app::App;
use crate::ui::{DemoToggleRow, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd toggle-row flip <startup|tray>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["flip", name @ ("startup" | "tray")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoToggleRow>();
            d.set_flip_target((*name).into());
            d.set_flip_seq(d.get_flip_seq() + 1);
            Ok(json!({ "flipped": name }))
        }
        _ => Err("toggle-row: demo-cmd toggle-row flip <startup|tray>".into()),
    }
}
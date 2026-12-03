//! The Button page: the live buttons report `clicked` / `toggled` events; `demo-cmd button click <save|toggle>`
//! clicks one from code.

use crate::app::App;
use crate::ui::{DemoButton, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd button click <save|toggle>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["click", name @ ("save" | "toggle")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoButton>();
            d.set_click_target((*name).into());
            d.set_click_seq(d.get_click_seq() + 1);
            Ok(json!({ "clicked": name }))
        }
        _ => Err("button: demo-cmd button click <save|toggle>".into()),
    }
}

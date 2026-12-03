//! The Slider page: the live sliders report `changed` and `released` events (`<name>:<shown text>`);
//! `demo-cmd slider set <gain|mix> <value>` sets one from code and reports `set`.

use crate::app::App;
use crate::ui::{DemoSlider, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd slider set <gain|mix> <value>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["set", name @ ("gain" | "mix"), value] => {
            let v: f32 = value.parse().map_err(|_| format!("slider: '{value}' is not a number"))?;
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoSlider>();
            d.set_set_target((*name).into());
            d.set_set_value(v);
            d.set_set_seq(d.get_set_seq() + 1);
            Ok(json!({ "set": name, "value": v }))
        }
        _ => Err("slider: demo-cmd slider set <gain|mix> <value>".into()),
    }
}
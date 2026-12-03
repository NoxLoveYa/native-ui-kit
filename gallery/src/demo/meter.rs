//! The Meter page: `demo-cmd meter level <0..1>` moves the live In meter. The page has no events (a meter is display
//! only).

use crate::app::App;
use crate::ui::{DemoMeter, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd meter level <0..1>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["level", value] => {
            let v: f32 = value.parse().map_err(|_| format!("meter: '{value}' is not a number"))?;
            if !(0.0..=1.0).contains(&v) {
                return Err("meter: the level is a fraction from 0 to 1".into());
            }
            let ui = app.main_window().ok_or("no main window")?;
            ui.global::<DemoMeter>().set_level(v);
            Ok(json!({ "level": v }))
        }
        _ => Err("meter: demo-cmd meter level <0..1>".into()),
    }
}
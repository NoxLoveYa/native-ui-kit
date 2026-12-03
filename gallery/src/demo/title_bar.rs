//! The TitleBar page: a mock bar with actions and a settings popover. It reports `clicked:<preview|mute|run>` and
//! `opened` / `closed` for the settings popover; `demo-cmd title-bar toggle` toggles the popover from code.

use crate::app::App;
use crate::ui::{DemoTitleBar, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd title-bar toggle`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["toggle"] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoTitleBar>();
            d.set_toggle_seq(d.get_toggle_seq() + 1);
            Ok(json!({ "toggled": "settings" }))
        }
        _ => Err("title-bar: demo-cmd title-bar toggle".into()),
    }
}

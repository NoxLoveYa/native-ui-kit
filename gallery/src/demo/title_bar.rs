//! The TitleBar page: a mock unified bar (sidebar header, toggle, page title, a toolbar group, a prominent action and a settings
//! popover) and a bar without a header. It reports `clicked:<undo|redo|run|toggle-sidebar>` and `opened` / `closed` for the settings
//! popover; `demo-cmd title-bar toggle` toggles the popover from code and `demo-cmd title-bar sidebar` the sidebar header.

use crate::app::App;
use crate::ui::{DemoTitleBar, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd title-bar <toggle|sidebar>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["toggle"] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoTitleBar>();
            d.set_toggle_seq(d.get_toggle_seq() + 1);
            Ok(json!({ "toggled": "settings" }))
        }
        ["sidebar"] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoTitleBar>();
            d.set_sidebar_seq(d.get_sidebar_seq() + 1);
            Ok(json!({ "toggled": "sidebar" }))
        }
        _ => Err("title-bar: demo-cmd title-bar <toggle|sidebar>".into()),
    }
}

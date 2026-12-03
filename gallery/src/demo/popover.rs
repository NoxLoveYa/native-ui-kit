//! The Popover page: `opened` / `closed` events per popover (`start`, `end`, `flip`); `demo-cmd popover toggle
//! <start|end|flip>` toggles one from code.

use crate::app::App;
use crate::ui::{DemoPopover, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd popover toggle <start|end|flip>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["toggle", which @ ("start" | "end" | "flip")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoPopover>();
            d.set_toggle_target((*which).into());
            d.set_toggle_seq(d.get_toggle_seq() + 1);
            Ok(json!({ "toggled": which }))
        }
        _ => Err("popover: demo-cmd popover toggle <start|end|flip>".into()),
    }
}

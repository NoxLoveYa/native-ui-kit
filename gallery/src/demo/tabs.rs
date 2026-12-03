//! The Tabs page: the live bar reports `changed` events (a tab was chosen) and `clicked:settings`;
//! `demo-cmd tabs select <live|latency|firmware|log>` chooses a tab from code.

use crate::app::App;
use crate::ui::{DemoTabs, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd tabs select <live|latency|firmware|log>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["select", id @ ("live" | "latency" | "firmware" | "log")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoTabs>();
            d.set_select_target((*id).into());
            d.set_select_seq(d.get_select_seq() + 1);
            Ok(json!({ "selected": id }))
        }
        _ => Err("tabs: demo-cmd tabs select <live|latency|firmware|log>".into()),
    }
}

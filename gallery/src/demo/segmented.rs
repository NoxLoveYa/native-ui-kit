//! The Segmented page: the live group reports `selected` events (`mode:<value>`); `demo-cmd segmented select
//! <auto|low|high>` chooses a segment from code.

use crate::app::App;
use crate::ui::{DemoSegmented, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd segmented select <auto|low|high>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["select", value @ ("auto" | "low" | "high")] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoSegmented>();
            d.set_select_value((*value).into());
            d.set_select_seq(d.get_select_seq() + 1);
            Ok(json!({ "selected": value }))
        }
        _ => Err("segmented: demo-cmd segmented select <auto|low|high>".into()),
    }
}
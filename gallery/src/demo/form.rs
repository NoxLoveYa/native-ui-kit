//! The Form page: FormSection, FormRow (normal, with description, stacked) and LinkRow. Demo state: `default`. The live link
//! row reports `activated` through `Gallery.demo-event`; `demo-cmd form click` activates it from code (a quiet window cannot
//! click).

use crate::app::App;
use crate::ui::{DemoForm, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd form click`: activate the live link row.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["click"] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoForm>();
            d.set_click_seq(d.get_click_seq() + 1);
            Ok(json!({ "clicked": "link" }))
        }
        _ => Err("form: demo-cmd form click".into()),
    }
}

//! The SearchField page: the live field reports `text` (`query:<text>`, per edit and per command) and `accepted` events;
//! `demo-cmd search-field type <text>` puts text in it and `demo-cmd search-field clear` clears it, as the Clear button does.

use crate::app::App;
use crate::ui::{DemoSearchField, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd search-field type <text>` and `demo-cmd search-field clear`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoSearchField>();
    match args {
        ["type", words @ ..] if !words.is_empty() => {
            let text = words.join(" ");
            d.set_command("type".into());
            d.set_text(text.as_str().into());
            d.set_seq(d.get_seq() + 1);
            Ok(json!({ "typed": text }))
        }
        ["clear"] => {
            d.set_command("clear".into());
            d.set_seq(d.get_seq() + 1);
            Ok(json!({ "cleared": true }))
        }
        _ => Err("search-field: demo-cmd search-field type <text> | clear".into()),
    }
}

//! The TextField page: the live fields report `text` (every change, also from code) and `accepted` events
//! (`<name>:<text>`); `demo-cmd text-field set <search|name> <text>` sets the text of one from code.

use crate::app::App;
use crate::ui::{DemoTextField, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd text-field set <search|name> <text...>` (the words after the name are joined with spaces).
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["set", name @ ("search" | "name"), words @ ..] => {
            let text = words.join(" ");
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoTextField>();
            d.set_set_target((*name).into());
            d.set_set_text(text.as_str().into());
            d.set_set_seq(d.get_set_seq() + 1);
            Ok(json!({ "set": name, "text": text }))
        }
        _ => Err("text-field: demo-cmd text-field set <search|name> <text>".into()),
    }
}
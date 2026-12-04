//! The Dialog page: `opened` / `closed` / `accepted` / `cancelled` events (the value is the dialog's kind: `pair`,
//! `danger`, `busy`); `demo-cmd dialog open <kind>` opens one, `close`, `accept` and `cancel` answer it. `cancel` closes and reports, as the Cancel button does;
//! `accept` only reports (the page closes the dialog in its handler).

use crate::app::App;
use crate::ui::{DemoDialog, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd dialog open <pair|danger|busy>` and `demo-cmd dialog close|accept|cancel`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let (cmd, arg) = match args {
        ["open", kind @ ("pair" | "danger" | "busy" | "three")] => ("open", *kind),
        ["close"] => ("close", ""),
        ["accept"] => ("accept", ""),
        ["cancel"] => ("cancel", ""),
        _ => return Err("dialog: demo-cmd dialog open <pair|danger|busy|three> | close | accept | cancel".into()),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoDialog>();
    d.set_cmd(cmd.into());
    d.set_arg(arg.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "cmd": cmd, "arg": arg }))
}

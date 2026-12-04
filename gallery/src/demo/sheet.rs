//! The Sheet page: `opened` / `closed` / `done` / `cancelled` events (the value is the sheet's kind: `short`, `tall`, `busy`);
//! `demo-cmd sheet open <kind>` opens one, `close`, `done` and `cancel` answer it. `cancel` closes and reports, as the Cancel
//! button does; `done` only reports (the page closes the sheet in its handler).

use crate::app::App;
use crate::ui::{DemoSheet, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd sheet open <short|tall|busy>` and `demo-cmd sheet close|done|cancel`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let (cmd, arg) = match args {
        ["open", kind @ ("short" | "tall" | "busy")] => ("open", *kind),
        ["close"] => ("close", ""),
        ["done"] => ("done", ""),
        ["cancel"] => ("cancel", ""),
        _ => return Err("sheet: demo-cmd sheet open <short|tall|busy> | close | done | cancel".into()),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoSheet>();
    d.set_cmd(cmd.into());
    d.set_arg(arg.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "cmd": cmd, "arg": arg }))
}

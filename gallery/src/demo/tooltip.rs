//! The Tooltip page: `shown` / `hidden` events (the value is the bubble's text); `demo-cmd tooltip show <text|icon|above>` shows the
//! tooltip of one of the live buttons without a pointer, `demo-cmd tooltip hide` takes it down.

use crate::app::App;
use crate::ui::{DemoTooltip, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd tooltip show <text|icon|above>` and `demo-cmd tooltip hide`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let (cmd, arg) = match args {
        ["show", which @ ("text" | "icon" | "above")] => ("show", *which),
        ["hide"] => ("hide", ""),
        _ => return Err("tooltip: demo-cmd tooltip show <text|icon|above> | hide".into()),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoTooltip>();
    d.set_cmd(cmd.into());
    d.set_arg(arg.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "cmd": cmd, "arg": arg }))
}

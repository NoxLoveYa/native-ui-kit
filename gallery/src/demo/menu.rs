//! The Menu page: `activated` / `opened` / `closed` events of the live menu; `demo-cmd menu toggle` opens or closes
//! it from code, `demo-cmd menu activate <id>` activates an item.

use crate::app::App;
use crate::ui::{DemoMenu, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd menu toggle` and `demo-cmd menu activate <id>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let (cmd, arg) = match args {
        ["toggle"] => ("toggle", ""),
        ["activate", id] => ("activate", *id),
        _ => return Err("menu: demo-cmd menu toggle | activate <id>".into()),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoMenu>();
    d.set_cmd(cmd.into());
    d.set_arg(arg.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "cmd": cmd, "arg": arg }))
}

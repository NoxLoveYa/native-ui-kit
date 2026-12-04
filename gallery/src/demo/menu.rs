//! The Menu page: `activated` / `opened` / `closed` events of the live menu (the value `menu`) and of the pull-down button (`pulldown`;
//! its `activated` value is `pulldown:<id>`); `demo-cmd menu toggle` opens or closes the live menu from code, `demo-cmd menu activate
//! <id>` activates an item; `demo-cmd menu pulldown toggle` and `demo-cmd menu pulldown activate <id>` do the same for the pull-down
//! button.

use crate::app::App;
use crate::ui::{DemoMenu, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd menu toggle | activate <id> | pulldown toggle | pulldown activate <id>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let (cmd, arg) = match args {
        ["toggle"] => ("toggle", ""),
        ["activate", id] => ("activate", *id),
        ["pulldown", "toggle"] => ("pd-toggle", ""),
        ["pulldown", "activate", id] => ("pd-activate", *id),
        _ => return Err("menu: demo-cmd menu toggle | activate <id> | pulldown toggle | pulldown activate <id>".into()),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoMenu>();
    d.set_cmd(cmd.into());
    d.set_arg(arg.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "cmd": cmd, "arg": arg }))
}

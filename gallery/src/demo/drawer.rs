//! The Drawer page: `opened` / `closed` events (the value is the mode the drawer was in: `docked` or `overlay`);
//! `demo-cmd drawer open|close|toggle` drives the live drawer from code.

use crate::app::App;
use crate::ui::{DemoDrawer, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd drawer open|close|toggle`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let cmd = match args {
        [c @ ("open" | "close" | "toggle")] => *c,
        _ => return Err("drawer: demo-cmd drawer open | close | toggle".into()),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoDrawer>();
    d.set_cmd(cmd.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "cmd": cmd }))
}

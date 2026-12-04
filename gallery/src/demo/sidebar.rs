//! The Sidebar page: a docked sidebar with its content, and the overlay of a narrow window. It reports `selected:<id>`,
//! `expanded` / `collapsed` and `dismissed`; `demo-cmd sidebar <select <id>|collapse|expand|menu|menu-close>` drives it from code.

use crate::app::App;
use crate::ui::{DemoSidebar, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// The ids of the demo sidebar's rows.
const ROWS: [&str; 6] = ["chain", "devices", "log", "appearance", "settings", "startup"];

/// `demo-cmd sidebar <select <id>|collapse|expand|menu|menu-close>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let cmd = match args {
        ["select", id] if ROWS.contains(id) => (*id).to_string(),
        [c @ ("collapse" | "expand" | "menu" | "menu-close")] => (*c).to_string(),
        _ => return Err(format!("sidebar: demo-cmd sidebar <select <{}>|collapse|expand|menu|menu-close>", ROWS.join("|"))),
    };
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoSidebar>();
    d.set_cmd(cmd.as_str().into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "sidebar": cmd }))
}

//! The Banner page: `action` / `dismissed` / `reset` events per banner; `demo-cmd banner <action|dismiss> <info|warn|error>`
//! presses a live banner's button from code (`action warn`, `dismiss info` ...), `demo-cmd banner reset` brings them back.

use crate::app::App;
use crate::ui::{DemoBanner, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// The commands a page understands, as the page spells them.
fn page_command(args: &[&str]) -> Option<&'static str> {
    match args {
        ["action", "info"] => Some("action info"),
        ["dismiss", "info"] => Some("dismiss info"),
        ["action", "warn"] => Some("action warn"),
        ["action", "error"] => Some("action error"),
        ["dismiss", "error"] => Some("dismiss error"),
        ["reset"] => Some("reset"),
        _ => None,
    }
}

/// `demo-cmd banner <action|dismiss> <info|warn|error>` or `demo-cmd banner reset`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let cmd = page_command(args).ok_or("banner: demo-cmd banner <action info|dismiss info|action warn|action error|dismiss error|reset>")?;
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoBanner>();
    d.set_cmd(cmd.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "ran": cmd }))
}

#[cfg(test)]
mod tests {
    use super::page_command;

    #[test]
    fn commands_map_to_the_page_spelling() {
        assert_eq!(page_command(&["action", "warn"]), Some("action warn"));
        assert_eq!(page_command(&["dismiss", "error"]), Some("dismiss error"));
        assert_eq!(page_command(&["reset"]), Some("reset"));
        assert_eq!(page_command(&["dismiss", "warn"]), None, "the warn banner has no Dismiss");
        assert_eq!(page_command(&[]), None);
    }
}

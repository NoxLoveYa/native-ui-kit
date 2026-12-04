//! The Settings page: the panes of the template's Settings with demo data. It reports `pane:<id>`, `page:<id>`, `theme:<v>`,
//! `material:<v>`, `glass:<v>`, `toggled:<name>:<on|off>`, `chosen:startup:<v>`, `checked:<name>:<on|off>` and `link:edit-themes`;
//! `demo-cmd settings <pane <general|appearance>|page <home|settings>>` drives the pane picker and the sidebar from code.

use crate::app::App;
use crate::ui::{DemoSettings, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// The word the page's `changed seq` handler reads: a pane id, or a page id.
fn word(args: &[&str]) -> Option<&'static str> {
    match args {
        ["pane", "general"] => Some("general"),
        ["pane", "appearance"] => Some("appearance"),
        ["page", "home"] => Some("home"),
        ["page", "settings"] => Some("settings"),
        _ => None,
    }
}

/// `demo-cmd settings <pane <general|appearance>|page <home|settings>>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let cmd = word(args).ok_or("settings: demo-cmd settings <pane <general|appearance>|page <home|settings>>")?;
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoSettings>();
    d.set_cmd(cmd.into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "settings": cmd }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_and_pages_are_known_and_the_rest_is_refused() {
        assert_eq!(word(&["pane", "general"]), Some("general"));
        assert_eq!(word(&["page", "home"]), Some("home"));
        assert_eq!(word(&["pane", "about"]), None);
        assert_eq!(word(&["page", "general"]), None);
        assert_eq!(word(&[]), None);
    }
}

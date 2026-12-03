//! The Card page: `toggled` / `switched` / `action` / `clicked` events per card; `demo-cmd card toggle <name>` folds or
//! unfolds a live card from code (the same call a click makes), `collapse-all` and `expand-all` do what the page's
//! buttons do.

use crate::app::App;
use crate::ui::{DemoCard, GalleryWindow};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

/// The cards of the page, by the name the commands use.
const CARDS: &[&str] = &["denoise", "gate", "output", "warn", "active", "locked"];

/// Nothing to wire: the page reports through `Gallery.demo-event` itself.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// The command a page understands, as the page spells it.
fn page_command(args: &[&str]) -> Option<String> {
    match args {
        ["toggle", name] if CARDS.contains(name) => Some(format!("toggle {name}")),
        ["collapse-all"] => Some("collapse-all".into()),
        ["expand-all"] => Some("expand-all".into()),
        _ => None,
    }
}

/// `demo-cmd card toggle <denoise|gate|output|warn|active|locked>`, `collapse-all`, `expand-all`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let cmd = page_command(args).ok_or("card: demo-cmd card toggle <denoise|gate|output|warn|active|locked> | collapse-all | expand-all")?;
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoCard>();
    d.set_cmd(cmd.as_str().into());
    d.set_seq(d.get_seq() + 1);
    Ok(json!({ "ran": cmd }))
}

#[cfg(test)]
mod tests {
    use super::page_command;

    #[test]
    fn commands_map_to_the_page_spelling() {
        assert_eq!(page_command(&["toggle", "gate"]).as_deref(), Some("toggle gate"));
        assert_eq!(page_command(&["collapse-all"]).as_deref(), Some("collapse-all"));
        assert_eq!(page_command(&["toggle", "nope"]), None);
        assert_eq!(page_command(&["toggle"]), None);
    }
}

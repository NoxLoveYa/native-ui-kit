//! The menu on screen, kept equal to the model.

use tray_icon::menu::{
    self, CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
};

use super::Entry;

#[derive(Default)]
pub struct MenuView {
    /// The same menu for the life of the tray; its items are replaced.
    pub root: Menu,
    shown: Vec<Entry>,
    checks: Vec<Check>,
}

struct Check {
    id: String,
    item: CheckMenuItem,
    checked: bool,
}

impl MenuView {
    /// Rebuilds the menu when `entries` differ from what it shows.
    pub fn apply(&mut self, entries: &[Entry]) -> menu::Result<()> {
        if self.shown == entries {
            return Ok(());
        }
        while self.root.remove_at(0).is_some() {}
        self.checks.clear();
        // Stays different from any model if a line below fails, so the next change tries again.
        self.shown = vec![Entry::Separator];
        for item in items(entries, &mut self.checks)? {
            self.root.append(item.as_ref())?;
        }
        self.shown = entries.to_vec();
        Ok(())
    }

    /// A click flips a check mark by itself; this puts back the one the model asks for.
    pub fn restore(&self, id: &str) {
        for check in self.checks.iter().filter(|c| c.id == id) {
            check.item.set_checked(check.checked);
        }
    }
}

/// `&` marks a shortcut letter and a tab starts the shortcut column; a model text has neither.
fn label(text: &str) -> String {
    text.replace('&', "&&").replace('\t', " ")
}

fn items(entries: &[Entry], checks: &mut Vec<Check>) -> menu::Result<Vec<Box<dyn IsMenuItem>>> {
    let mut items: Vec<Box<dyn IsMenuItem>> = Vec::new();
    for entry in entries {
        items.push(match entry {
            Entry::Command { id, text, enabled } => {
                Box::new(MenuItem::with_id(id.as_str(), label(text), *enabled, None))
            }
            Entry::Check {
                id,
                text,
                checked,
                enabled,
            } => {
                let item =
                    CheckMenuItem::with_id(id.as_str(), label(text), *enabled, *checked, None);
                checks.push(Check {
                    id: id.clone(),
                    item: item.clone(),
                    checked: *checked,
                });
                Box::new(item)
            }
            Entry::Submenu { text, entries } => {
                let submenu = Submenu::new(label(text), !entries.is_empty());
                for item in self::items(entries, checks)? {
                    submenu.append(item.as_ref())?;
                }
                Box::new(submenu)
            }
            Entry::Separator => Box::new(PredefinedMenuItem::separator()),
        });
    }
    Ok(items)
}

/// Building a menu shows nothing, so these run on a real one.
#[cfg(test)]
mod tests {
    use tray_icon::menu::MenuItemKind;

    use super::*;

    fn command(id: &str, text: &str, enabled: bool) -> Entry {
        Entry::Command {
            id: id.into(),
            text: text.into(),
            enabled,
        }
    }

    fn check(id: &str, checked: bool) -> Entry {
        Entry::Check {
            id: id.into(),
            text: id.into(),
            checked,
            enabled: true,
        }
    }

    /// One line per item: kind, id, text, then `on` and `off` for check mark and enabled.
    fn lines(items: Vec<MenuItemKind>) -> Vec<String> {
        let mut lines = Vec::new();
        for item in items {
            match item {
                MenuItemKind::MenuItem(i) => lines.push(format!(
                    "item {} {}{}",
                    i.id().0,
                    i.text(),
                    if i.is_enabled() { "" } else { " off" }
                )),
                MenuItemKind::Check(i) => lines.push(format!(
                    "check {}{}",
                    i.id().0,
                    if i.is_checked() { " on" } else { "" }
                )),
                MenuItemKind::Submenu(s) => {
                    let off = if s.is_enabled() { "" } else { " off" };
                    lines.push(format!("sub {}{off}", s.text()));
                    lines.extend(self::lines(s.items()).into_iter().map(|l| format!("> {l}")));
                }
                MenuItemKind::Predefined(_) => lines.push("-".into()),
                MenuItemKind::Icon(_) => panic!("no icon items"),
            }
        }
        lines
    }

    #[test]
    fn the_menu_follows_the_model() {
        let mut view = MenuView::default();
        view.apply(&[
            command("status", "Rock & Roll\tnow", false),
            Entry::Separator,
            Entry::Submenu {
                text: "Looks".into(),
                entries: vec![check("a", true), check("b", false)],
            },
            Entry::Submenu {
                text: "Empty".into(),
                entries: vec![],
            },
        ])
        .unwrap();
        assert_eq!(
            lines(view.root.items()),
            [
                "item status Rock && Roll now off",
                "-",
                "sub Looks",
                "> check a on",
                "> check b",
                "sub Empty off",
            ]
        );

        view.apply(&[command("quit", "Quit", true)]).unwrap();
        assert_eq!(lines(view.root.items()), ["item quit Quit"]);
        view.apply(&[]).unwrap();
        assert!(view.root.items().is_empty());
    }

    #[test]
    fn an_equal_model_leaves_the_items_alone() {
        let mut view = MenuView::default();
        let entries = [check("a", false)];
        view.apply(&entries).unwrap();
        // Marks the item, to see whether it is built again.
        view.checks[0].item.set_text("same item");
        view.apply(&entries).unwrap();
        assert_eq!(view.checks[0].item.text(), "same item");
    }

    #[test]
    fn a_click_leaves_no_mark_the_model_did_not_ask_for() {
        let mut view = MenuView::default();
        view.apply(&[
            check("off", false),
            Entry::Submenu {
                text: "s".into(),
                entries: vec![check("on", true)],
            },
        ])
        .unwrap();
        for check in &view.checks {
            // What the click does.
            check.item.set_checked(!check.item.is_checked());
        }
        view.restore("off");
        view.restore("on");
        assert_eq!(
            lines(view.root.items()),
            ["check off", "sub s", "> check on on"]
        );
    }
}

//! The menu on screen, kept equal to the model.

use tray_icon::menu::{
    self, CheckMenuItem, IsMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu,
};

use super::Entry;

#[derive(Default)]
pub struct MenuView {
    /// The same menu for the life of the tray; its items are replaced.
    pub root: Menu,
    /// What the items show; `None` before the first build and after a failed one, so the next change tries again.
    shown: Option<Vec<Entry>>,
}

impl MenuView {
    /// Writes texts, check marks and greys into the items that are there. `false` when `entries` needs other
    /// items: then [`Self::rebuild`], after which a click on an old item is unknown.
    pub fn update(&mut self, entries: &[Entry]) -> bool {
        let Some(shown) = &self.shown else {
            return false;
        };
        if shown != entries {
            if !same_items(shown, entries) {
                return false;
            }
            write(self.root.items(), entries);
            self.shown = Some(entries.to_vec());
        }
        true
    }

    /// Whether there is no item a click could still be on the way from.
    pub fn is_empty(&self) -> bool {
        self.root.items().is_empty()
    }

    /// Replaces every item.
    pub fn rebuild(&mut self, entries: &[Entry]) -> menu::Result<()> {
        while self.root.remove_at(0).is_some() {}
        self.shown = None;
        for item in items(entries)? {
            self.root.append(item.as_ref())?;
        }
        self.shown = Some(entries.to_vec());
        Ok(())
    }

    /// A click flips a check mark by itself; this puts back the ones the model asks for.
    pub fn restore(&self) {
        if let Some(shown) = &self.shown {
            write(self.root.items(), shown);
        }
    }
}

/// Whether the items built for `a` can show `b`: the same kinds and ids, nested the same way.
fn same_items(a: &[Entry], b: &[Entry]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|pair| match pair {
            (Entry::Command { id: a, .. }, Entry::Command { id: b, .. })
            | (Entry::Check { id: a, .. }, Entry::Check { id: b, .. }) => a == b,
            (Entry::Submenu { entries: a, .. }, Entry::Submenu { entries: b, .. }) => {
                same_items(a, b)
            }
            (Entry::Separator, Entry::Separator) => true,
            _ => false,
        })
}

fn write(items: Vec<MenuItemKind>, entries: &[Entry]) {
    for (item, entry) in items.iter().zip(entries) {
        match (item, entry) {
            (MenuItemKind::MenuItem(item), Entry::Command { text, enabled, .. }) => {
                item.set_text(label(text));
                item.set_enabled(*enabled);
            }
            (
                MenuItemKind::Check(item),
                Entry::Check {
                    text,
                    checked,
                    enabled,
                    ..
                },
            ) => {
                item.set_text(label(text));
                item.set_enabled(*enabled);
                item.set_checked(*checked);
            }
            (MenuItemKind::Submenu(submenu), Entry::Submenu { text, entries }) => {
                submenu.set_text(label(text));
                write(submenu.items(), entries);
            }
            _ => {}
        }
    }
}
/// `&` marks a shortcut letter and a tab starts the shortcut column; a model text has neither.
fn label(text: &str) -> String {
    text.replace('&', "&&").replace('\t', " ")
}

fn items(entries: &[Entry]) -> menu::Result<Vec<Box<dyn IsMenuItem>>> {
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
            } => Box::new(CheckMenuItem::with_id(
                id.as_str(),
                label(text),
                *enabled,
                *checked,
                None,
            )),
            Entry::Submenu { text, entries } => {
                let submenu = Submenu::new(label(text), !entries.is_empty());
                for item in self::items(entries)? {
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
pub(super) mod tests {
    use std::{
        ptr,
        sync::{Arc, Mutex, MutexGuard, mpsc},
    };

    use tray_icon::menu::{ContextMenu, MenuEvent};
    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GetMenuItemID, HWND_MESSAGE, MSG,
            PM_REMOVE, PeekMessageW, PostMessageW, WM_COMMAND,
        },
        w,
    };

    use super::*;

    /// The menu handler is one per process: a test that takes it holds this.
    pub fn menu_handler() -> MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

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

    fn sub(text: &str, entries: Vec<Entry>) -> Entry {
        Entry::Submenu {
            text: text.into(),
            entries,
        }
    }

    fn apply(view: &mut MenuView, entries: &[Entry]) {
        if !view.update(entries) {
            view.rebuild(entries).unwrap();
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
                    "check {}{}{}",
                    i.id().0,
                    if i.is_checked() { " on" } else { "" },
                    if i.is_enabled() { "" } else { " off" }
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

    /// The command ids `WM_COMMAND` reports, from the top.
    fn command_ids(view: &MenuView) -> Vec<u32> {
        (0..view.root.items().len() as i32)
            // SAFETY: the menu lives in `view`.
            .map(|i| unsafe { GetMenuItemID(view.root.hpopupmenu() as _, i) })
            .collect()
    }

    #[test]
    fn the_menu_follows_the_model() {
        let mut view = MenuView::default();
        apply(
            &mut view,
            &[
                command("status", "Rock & Roll\tnow", false),
                Entry::Separator,
                sub("Looks", vec![check("a", true), check("b", false)]),
                sub("Empty", vec![]),
            ],
        );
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

        apply(&mut view, &[command("quit", "Quit", true)]);
        assert_eq!(lines(view.root.items()), ["item quit Quit"]);
        apply(&mut view, &[]);
        assert!(view.root.items().is_empty());
    }

    #[test]
    fn a_change_of_texts_and_marks_keeps_the_items() {
        let model = |status: &str, on: bool| {
            vec![
                command("status", status, on),
                Entry::Separator,
                sub(status, vec![check("a", on)]),
                command("quit", "Quit", true),
            ]
        };
        let mut view = MenuView::default();
        apply(&mut view, &model("12:00", false));
        let ids = command_ids(&view);

        assert!(view.update(&model("12:01", true)));
        assert_eq!(command_ids(&view), ids);
        assert_eq!(
            lines(view.root.items()),
            [
                "item status 12:01",
                "-",
                "sub 12:01",
                "> check a on",
                "item quit Quit",
            ]
        );
    }

    #[test]
    fn other_kinds_ids_or_nesting_take_a_rebuild() {
        let mut view = MenuView::default();
        let model = [command("a", "A", true), sub("s", vec![check("b", false)])];
        assert!(!view.update(&model));
        view.rebuild(&model).unwrap();
        for other in [
            vec![command("a", "A", true)],
            vec![command("z", "A", true), sub("s", vec![check("b", false)])],
            vec![check("a", false), sub("s", vec![check("b", false)])],
            vec![command("a", "A", true), sub("s", vec![check("c", false)])],
            vec![command("a", "A", true), sub("s", vec![])],
        ] {
            assert!(!view.update(&other), "{other:?}");
        }
        assert!(view.update(&model));
    }

    /// Windows posts a choice as `WM_COMMAND`, so the model may change before it is handled.
    #[test]
    fn a_choice_on_its_way_survives_a_change_of_the_texts() {
        let _handler = menu_handler();
        let (tx, rx) = mpsc::channel();
        let before = MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let _ = tx.send(event.id.0);
        })));
        let mut view = MenuView::default();
        apply(
            &mut view,
            &[
                command("status", "12:00", true),
                command("quit", "Quit", true),
            ],
        );
        // SAFETY: a message-only window of a system class.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null());
        // SAFETY: the window is alive until it is detached below.
        unsafe { view.root.attach_menu_subclass_for_hwnd(window as _) };
        let quit = command_ids(&view)[1];
        // SAFETY: a live window of this thread; no pointers.
        unsafe { PostMessageW(window, WM_COMMAND, quit as usize, 0) };
        assert!(view.update(&[
            command("status", "12:01", true),
            command("quit", "Quit", true),
        ]));
        // SAFETY: MSG is plain data and `message` a valid out pointer.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, window, 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            view.root.detach_menu_subclass_from_hwnd(window as _);
            DestroyWindow(window);
        }
        MenuEvent::set_event_handler(before);
        assert_eq!(rx.try_recv().as_deref(), Ok("quit"));
    }

    #[test]
    fn an_equal_model_leaves_the_items_alone() {
        let mut view = MenuView::default();
        let entries = [check("a", false)];
        apply(&mut view, &entries);
        // Marks the item, to see whether it is written again.
        let MenuItemKind::Check(item) = &view.root.items()[0] else {
            panic!("the check item");
        };
        item.set_text("same item");
        apply(&mut view, &entries);
        assert_eq!(item.text(), "same item");
    }

    #[test]
    fn a_click_leaves_no_mark_the_model_did_not_ask_for() {
        let mut view = MenuView::default();
        apply(
            &mut view,
            &[check("off", false), sub("s", vec![check("on", true)])],
        );
        let items = view.root.items();
        let (MenuItemKind::Check(off), MenuItemKind::Submenu(s)) = (&items[0], &items[1]) else {
            panic!("a check item and a submenu");
        };
        // What the click does.
        off.set_checked(true);
        let MenuItemKind::Check(on) = &s.items()[0] else {
            panic!("the check item");
        };
        on.set_checked(false);
        view.restore();
        assert_eq!(
            lines(view.root.items()),
            ["check off", "sub s", "> check on on"]
        );
    }
}

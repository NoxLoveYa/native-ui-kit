//! MN1 to MN7: Menu (a frosted list of actions under an anchor); MB1 and MB2: MenuButton (the pull-down).

use super::{Check, Entry, advance, click_at, ensure, find, find_role, key, settle, type_text};
use i_slint_backend_testing::AccessibleRole;
use nuk_tests::ui::{MenuProbe, Theme};
use slint::platform::Key;
use slint::{Color, ComponentHandle, LogicalPosition};

pub fn checks() -> Vec<Entry> {
    vec![
        ("MN1", "opened by keyboard the first item has the focus; by pointer the list has it", mn1_focus),
        ("MN2", "Down/Up wrap and skip separators, headings and disabled items; Home/End", mn2_walk),
        ("MN3", "Enter and Space activate and close; the anchor has the focus", mn3_activate),
        ("MN4", "Escape and Tab close without activating; a click picks; outside closes", mn4_close),
        ("MN5", "roles: list, button items with index and count, text headings", mn5_roles),
        ("MN6", "an auto-repeated Enter or Space does not activate in a menu opened by the keyboard", mn6_repeat),
        ("MN7", "rows are 24 high, concentric 8; a checked item is a checked button; the shortcut is read; a destructive item is red; the active row is the accent highlight", mn7_rows),
        ("MB1", "a MenuButton opens by click and by Down, Up, Enter and Space (first item focused); Escape gives the focus back; disabled it does not open; sizes", mb1_open),
        ("MB2", "an item of a MenuButton reports its id, closes the list and gives the focus back, by key and by click", mb2_activate),
    ]
}

/// The probe's menus: the second, `marks`, is anchored at (20, 160) and its popup is asked at (20, 160 + 32 + 6); the
/// pull-down button is at (20, 100), 28 high, so its popup is at (20, 134).
fn at_popup(item: &i_slint_backend_testing::ElementHandle, popup_x: f32, popup_y: f32) -> (f32, f32) {
    let (p, s) = (item.absolute_position(), item.size());
    (popup_x + p.x + s.width / 2.0, popup_y + p.y + s.height / 2.0)
}

fn rgb(c: Color) -> (u8, u8, u8, u8) {
    (c.red(), c.green(), c.blue(), c.alpha())
}

/// MN7: the row skins draw what HIG Menus asks: a 24 px row (39 with a detail line), the concentric radius 8, the label in the
/// label colour, the active row an accent fill with an on-accent label, a destructive row a system-red label (red fill and
/// on-red label when active), a disabled row never lit. In a live menu a checked item is a checked, checkable button, an
/// unchecked one is not, the shortcut and the detail are in the description, headings are text and a click on a checked item
/// activates it.
fn mn7_rows() -> Check {
    let ui = probe()?;
    let t = ui.global::<Theme>().get_t();
    let same = |what: &str, got: Color, want: Color| ensure(rgb(got) == rgb(want), || format!("{what}: {got:?}, expected {want:?}"));
    same("rest label", ui.get_rest_label(), t.label_on_glass)?;
    same("rest fill", ui.get_rest_fill(), Color::from_argb_u8(0, 0, 0, 0))?;
    same("active label", ui.get_hot_label(), t.on_accent)?;
    same("active fill", ui.get_hot_fill(), t.accent)?;
    same("destructive label", ui.get_bad_label(), t.system_red)?;
    same("destructive fill", ui.get_bad_fill(), Color::from_argb_u8(0, 0, 0, 0))?;
    same("active destructive label", ui.get_bad_hot_label(), t.on_system_red)?;
    same("active destructive fill", ui.get_bad_hot_fill(), t.system_red)?;
    same("disabled row fill", ui.get_off_fill(), Color::from_argb_u8(0, 0, 0, 0))?;
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    ensure(near(ui.get_rest_height(), t.size.control_small), || format!("row height {}, expected {}", ui.get_rest_height(), t.size.control_small))?;
    let two = t.size.control_small + t.font.subheadline + t.space.xs;
    ensure(near(ui.get_two_height(), two), || format!("two-line row height {}, expected {two}", ui.get_two_height()))?;
    ensure(near(ui.get_row_radius(), t.radius.surface - t.space.xs), || {
        format!("row radius {}, expected the panel's {} less its padding {}", ui.get_row_radius(), t.radius.surface, t.space.xs)
    })?;

    // a live menu
    ui.invoke_show_marks();
    settle();
    advance(50);
    ensure(ui.get_marks_open(), || "show() did not open the menu".into())?;
    let grid = find(&ui, "Show Grid").ok_or("no Show Grid item")?;
    ensure(grid.accessible_role() == Some(AccessibleRole::Button), || format!("role {:?}", grid.accessible_role()))?;
    ensure(grid.accessible_checkable() == Some(true) && grid.accessible_checked() == Some(true), || {
        format!("checked item: checkable {:?} checked {:?}", grid.accessible_checkable(), grid.accessible_checked())
    })?;
    ensure(grid.accessible_description().as_deref() == Some("Ctrl+G"), || format!("shortcut in the description: {:?}", grid.accessible_description()))?;
    ensure(near(grid.size().height, t.size.control_small), || format!("a one-line row is {} high", grid.size().height))?;
    let snap = find(&ui, "Snap to Guides").ok_or("no Snap item")?;
    ensure(snap.accessible_checkable() != Some(true) && snap.accessible_checked() != Some(true), || "an unchecked item says it is checkable".into())?;
    ensure(snap.accessible_description().as_deref() == Some("Aligns while you drag"), || format!("detail {:?}", snap.accessible_description()))?;
    ensure(near(snap.size().height, two), || format!("a two-line row is {} high, expected {two}", snap.size().height))?;
    let del = find(&ui, "Delete Layer…").ok_or("no Delete item")?;
    ensure(del.accessible_description().as_deref() == Some("Del"), || format!("destructive item description {:?}", del.accessible_description()))?;
    let view = find(&ui, "View").ok_or("no heading")?;
    ensure(view.accessible_role() == Some(AccessibleRole::Text), || format!("heading role {:?}", view.accessible_role()))?;
    // a click on the checked item activates it
    let (x, y) = at_popup(&grid, 20.0, 198.0);
    click_at(&ui, x, y);
    settle();
    ensure(!ui.get_marks_open() && ui.get_marks_last() == "grid" && ui.get_marks_activated() == 1, || {
        format!("click: open {} last {:?} activated {}", ui.get_marks_open(), ui.get_marks_last(), ui.get_marks_activated())
    })
}

fn open_mb_by_key(ui: &MenuProbe, k: Key) -> Check {
    ui.invoke_focus_mb();
    settle();
    ensure(ui.get_mb_focus(), || "the pull-down button did not take the focus".into())?;
    press(ui, k);
    advance(50);
    ensure(ui.get_mb_open(), || format!("{k:?} did not open the pull-down list"))
}

/// MB1: a click opens the list (a second press, outside the popup, closes it); Down, Up, Enter and Space open it from the
/// keyboard with the first item active; Escape closes and the button has the focus again; disabled it does not open; the sizes
/// are the Button sizes.
fn mb1_open() -> Check {
    let ui = probe()?;
    ensure(!ui.get_mb_open(), || "open before any click".into())?;
    let button = find(&ui, "Actions").ok_or("no pull-down button")?;
    ensure(button.accessible_role() == Some(AccessibleRole::Button), || format!("role {:?}", button.accessible_role()))?;
    ensure(button.accessible_expandable() == Some(true) && button.accessible_expanded() == Some(false), || "expandable / expanded before open".into())?;
    let (x, y) = {
        let (p, s) = (button.absolute_position(), button.size());
        (p.x + s.width / 2.0, p.y + s.height / 2.0)
    };
    click_at(&ui, x, y);
    settle();
    advance(50);
    ensure(ui.get_mb_open() && ui.get_mb_active() == -1, || format!("a click: open {} active {}", ui.get_mb_open(), ui.get_mb_active()))?;
    let button = find_role(&ui, AccessibleRole::Button).and_then(|_| find(&ui, "Actions")).ok_or("no button while open")?;
    ensure(button.accessible_expanded() == Some(true), || "expanded is not true while open".into())?;
    let list = find_role(&ui, AccessibleRole::List).ok_or("no list")?;
    ensure(list.accessible_label().as_deref() == Some("Actions"), || format!("list label {:?}", list.accessible_label()))?;
    click_at(&ui, 40.0, 355.0);
    settle();
    ensure(!ui.get_mb_open(), || "a press outside did not close the list".into())?;

    for k in [Key::DownArrow, Key::UpArrow, Key::Return, Key::Space] {
        open_mb_by_key(&ui, k)?;
        ensure(ui.get_mb_active() == 1, || format!("{k:?}: the first item is not active ({})", ui.get_mb_active()))?;
        press(&ui, Key::Escape);
        ensure(!ui.get_mb_open() && ui.get_mb_focus(), || format!("{k:?}: Escape did not close it and give the focus back"))?;
    }

    // disabled: nothing opens it
    ui.set_mb_enabled(false);
    settle();
    ui.invoke_show_mb();
    settle();
    ensure(!ui.get_mb_open(), || "show() opened a disabled pull-down button".into())?;
    click_at(&ui, x, y);
    settle();
    ensure(!ui.get_mb_open(), || "a click opened a disabled pull-down button".into())?;
    ui.set_mb_enabled(true);
    settle();

    // the Button sizes
    let t = ui.global::<Theme>().get_t();
    for (code, want) in [(0, t.size.control_mini), (1, t.size.control_small), (2, t.size.control), (3, t.size.control_large), (4, t.size.control_xl)] {
        ui.set_mb_size_code(code);
        settle();
        ensure((ui.get_mb_height() - want).abs() < 0.01, || format!("size code {code}: height {}, expected {want}", ui.get_mb_height()))?;
    }
    Ok(())
}

/// MB2: Down, Down, Enter on the pull-down button activates the second item with its id and closes the list, and the focus is
/// on the button; a click on an item does the same; the callback is called once each time.
fn mb2_activate() -> Check {
    let ui = probe()?;
    open_mb_by_key(&ui, Key::DownArrow)?;
    press(&ui, Key::DownArrow); // Compressor
    ensure(ui.get_mb_active() == 4, || format!("active {}, expected 4", ui.get_mb_active()))?;
    press(&ui, Key::Return);
    ensure(!ui.get_mb_open() && ui.get_mb_last() == "comp" && ui.get_mb_activated() == 1, || {
        format!("Enter: open {} last {:?} activated {}", ui.get_mb_open(), ui.get_mb_last(), ui.get_mb_activated())
    })?;
    ensure(ui.get_mb_focus(), || "the focus did not return to the pull-down button".into())?;
    // a click on Limiter: the popup is 6 px under the 28 px button at (20, 100)
    ui.invoke_show_mb();
    settle();
    advance(50);
    let limiter = find(&ui, "Limiter").ok_or("no Limiter item")?;
    let (x, y) = at_popup(&limiter, 20.0, 134.0);
    click_at(&ui, x, y);
    settle();
    ensure(!ui.get_mb_open() && ui.get_mb_last() == "lim" && ui.get_mb_activated() == 2, || {
        format!("click: open {} last {:?} activated {}", ui.get_mb_open(), ui.get_mb_last(), ui.get_mb_activated())
    })?;
    // a disabled item of the list does nothing
    ui.invoke_show_mb();
    settle();
    advance(50);
    let off = find(&ui, "Unavailable").ok_or("no disabled item")?;
    let (x, y) = at_popup(&off, 20.0, 134.0);
    click_at(&ui, x, y);
    settle();
    ensure(ui.get_mb_activated() == 2, || "a disabled item was activated".into())
}

/// MN6 (audit AU10): the Enter that opened the menu is still down when the list takes the focus; its auto-repeats must not
/// activate the first item. A fresh press does.
fn mn6_repeat() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    for k in [Key::Return, Key::Return, Key::Space] {
        ui.window().dispatch_event(slint::platform::WindowEvent::KeyPressRepeated { text: k.into() });
        settle();
    }
    ensure(ui.get_open() && ui.get_activated_count() == 0, || {
        format!("a held key: open {} activated {} x ({:?})", ui.get_open(), ui.get_activated_count(), ui.get_last_id())
    })?;
    press(&ui, Key::Return);
    ensure(!ui.get_open() && ui.get_activated_count() == 1 && ui.get_last_id() == "gate", || {
        format!("a fresh Enter did not activate: open {} activated {} x ({:?})", ui.get_open(), ui.get_activated_count(), ui.get_last_id())
    })
}

/// Entry indexes: 0 heading, 1 Noise gate, 2 separator, 3 Unavailable (disabled), 4 Compressor, 5 heading,
/// 6 Limiter, 7 Last one. The items that can be reached are 1, 4, 6, 7.
fn probe() -> Result<MenuProbe, String> {
    let ui = MenuProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn press(ui: &MenuProbe, k: Key) {
    key(ui, k);
    settle();
}

/// Open from the keyboard with the anchor focused, as a Down on the anchor would.
fn open_by_key(ui: &MenuProbe) -> Check {
    ui.invoke_focus_anchor();
    settle();
    ensure(ui.get_anchor_focus(), || "the anchor did not take the focus".into())?;
    ui.invoke_show_by_key();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show(true) did not open the menu".into())
}

/// MN1: opened by keyboard the first ITEM (not the heading) takes the focus; opened by pointer no item has it, the list
/// does, and the first Down goes to the first item, the first Up to the last.
fn mn1_focus() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    ensure(ui.get_active() == 1, || format!("active = {}, expected the first item (1)", ui.get_active()))?;
    ensure(ui.get_focused_row() == 1, || format!("the focused row is {}, expected 1", ui.get_focused_row()))?;
    press(&ui, Key::Escape);
    ensure(!ui.get_open(), || "Escape did not close it".into())?;

    ui.invoke_show_by_pointer();
    settle();
    advance(50);
    ensure(ui.get_open() && ui.get_active() == -1 && ui.get_focused_row() == -1, || {
        format!("a pointer-opened menu: active {}, focused row {}", ui.get_active(), ui.get_focused_row())
    })?;
    press(&ui, Key::DownArrow);
    ensure(ui.get_active() == 1, || format!("the first Down went to {}, expected 1", ui.get_active()))?;
    advance(50);
    ensure(ui.get_focused_row() == 1, || format!("the focused row is {} after Down", ui.get_focused_row()))?;
    press(&ui, Key::Escape);
    ui.invoke_show_by_pointer();
    settle();
    advance(50);
    press(&ui, Key::UpArrow);
    ensure(ui.get_active() == 7, || format!("the first Up went to {}, expected the last item (7)", ui.get_active()))
}

/// MN2: Down and Up wrap and skip the separator, the headings and the disabled item.
fn mn2_walk() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    let mut seen = Vec::new();
    for _ in 0..5 {
        press(&ui, Key::DownArrow);
        seen.push(ui.get_active());
    }
    ensure(seen == vec![4, 6, 7, 1, 4], || format!("Down walked {seen:?}, expected [4, 6, 7, 1, 4] (wraps, skips 0, 2, 3, 5)"))?;
    let mut seen = Vec::new();
    for _ in 0..5 {
        press(&ui, Key::UpArrow);
        seen.push(ui.get_active());
    }
    ensure(seen == vec![1, 7, 6, 4, 1], || format!("Up walked {seen:?}, expected [1, 7, 6, 4, 1]"))?;
    press(&ui, Key::End);
    ensure(ui.get_active() == 7, || format!("End -> {}", ui.get_active()))?;
    press(&ui, Key::Home);
    ensure(ui.get_active() == 1, || format!("Home -> {}", ui.get_active()))?;
    advance(50);
    ensure(ui.get_focused_row() == 1, || format!("the focused row is {}", ui.get_focused_row()))
}

/// MN3: Enter activates the active item with its id and closes; the anchor has the focus again; Space does the same.
fn mn3_activate() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    press(&ui, Key::DownArrow); // Compressor
    press(&ui, Key::Return);
    ensure(!ui.get_open(), || "Enter did not close the menu".into())?;
    ensure(ui.get_activated_count() == 1 && ui.get_last_id() == "comp", || {
        format!("activated {} x {:?}, expected 1 x comp", ui.get_activated_count(), ui.get_last_id())
    })?;
    ensure(ui.get_anchor_focus(), || "the focus did not return to the anchor".into())?;
    ui.invoke_show_by_key();
    settle();
    advance(50);
    type_text(&ui, " ");
    settle();
    ensure(!ui.get_open() && ui.get_activated_count() == 2 && ui.get_last_id() == "gate", || {
        format!("Space: open {}, activated {} x {:?}", ui.get_open(), ui.get_activated_count(), ui.get_last_id())
    })?;
    // activate(): as a click on that item; a disabled, unknown or non-item id does nothing
    ui.invoke_activate_id("lim".into());
    settle();
    ensure(ui.get_activated_count() == 3 && ui.get_last_id() == "lim", || format!("activate(lim): {} x {:?}", ui.get_activated_count(), ui.get_last_id()))?;
    for id in ["off", "nope", ""] {
        ui.invoke_activate_id(id.into());
        settle();
    }
    ensure(ui.get_activated_count() == 3, || format!("activate() of a disabled or unknown id fired: {}", ui.get_activated_count()))
}

/// MN4: Escape closes (anchor focused, nothing activated); Tab closes; a click on an item activates it; a click
/// outside only closes.
fn mn4_close() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    press(&ui, Key::Escape);
    ensure(!ui.get_open() && ui.get_anchor_focus() && ui.get_activated_count() == 0, || "Escape".into())?;
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    ensure(!ui.get_open() && ui.get_activated_count() == 0, || "Tab did not close the menu".into())?;
    ensure(ui.get_anchor_focus(), || "the focus did not stay on the anchor after Tab".into())?;

    // a click on Limiter: the popup is 6 px under the anchor (x 200, y 20 + 32 + 6); positions inside are relative to it
    ui.invoke_show_by_pointer();
    settle();
    advance(50);
    let limiter = find(&ui, "Limiter").ok_or("no Limiter item")?;
    let (p, s) = (limiter.absolute_position(), limiter.size());
    let (x, y) = (200.0 + p.x + s.width / 2.0, 58.0 + p.y + s.height / 2.0);
    ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    settle();
    ensure(ui.get_active() == 6, || format!("hover over Limiter: active = {}, expected 6", ui.get_active()))?;
    click_at(&ui, x, y);
    settle();
    ensure(!ui.get_open() && ui.get_last_id() == "lim" && ui.get_activated_count() == 1, || {
        format!("click: open {}, last {:?}, activated {}", ui.get_open(), ui.get_last_id(), ui.get_activated_count())
    })?;

    // a click outside closes and activates nothing
    ui.invoke_show_by_pointer();
    settle();
    advance(50);
    click_at(&ui, 40.0, 355.0);
    settle();
    ensure(!ui.get_open() && ui.get_activated_count() == 1, || "an outside click did not just close the menu".into())
}

/// MN5: the panel is a list named by the label; the items are buttons with their label, description (the detail),
/// index and count (over every entry); the disabled item is not enabled; headings are text; no item for the separator.
fn mn5_roles() -> Check {
    let ui = probe()?;
    ui.invoke_show_by_pointer();
    settle();
    advance(50);
    let list = find_role(&ui, AccessibleRole::List).ok_or("no list")?;
    ensure(list.accessible_label().as_deref() == Some("Add filter"), || format!("list label {:?}", list.accessible_label()))?;
    for (label, index, enabled) in [("Noise gate", 1, true), ("Unavailable", 3, false), ("Compressor", 4, true), ("Limiter", 6, true), ("Last one", 7, true)] {
        let item = find(&ui, label).ok_or_else(|| format!("no item {label}"))?;
        ensure(item.accessible_role() == Some(AccessibleRole::Button), || format!("{label}: role {:?}", item.accessible_role()))?;
        ensure(item.accessible_item_index() == Some(index) && item.accessible_item_count() == Some(8), || {
            format!("{label}: index {:?} count {:?}", item.accessible_item_index(), item.accessible_item_count())
        })?;
        ensure(item.accessible_enabled() == Some(enabled), || format!("{label}: enabled {:?}", item.accessible_enabled()))?;
    }
    let gate = find(&ui, "Noise gate").ok_or("no gate")?;
    ensure(gate.accessible_description().as_deref() == Some("Cuts quiet sound"), || format!("detail {:?}", gate.accessible_description()))?;
    for heading in ["Group A", "Group B"] {
        let h = find(&ui, heading).ok_or_else(|| format!("no heading {heading}"))?;
        ensure(h.accessible_role() == Some(AccessibleRole::Text), || format!("{heading}: role {:?}", h.accessible_role()))?;
    }
    // activating through the accessibility default action works like a click
    gate.invoke_accessible_default_action();
    settle();
    ensure(!ui.get_open() && ui.get_last_id() == "gate", || "the default action did not activate the item".into())
}

//! MN1 to MN5: Menu (a frosted list of actions under an anchor).

use super::{Check, Entry, advance, click_at, ensure, find, find_role, key, settle, type_text};
use i_slint_backend_testing::AccessibleRole;
use nuk_tests::ui::MenuProbe;
use slint::platform::Key;
use slint::{ComponentHandle, LogicalPosition};

pub fn checks() -> Vec<Entry> {
    vec![
        ("MN1", "opened by keyboard the first item has the focus; by pointer the list has it", mn1_focus),
        ("MN2", "Down/Up wrap and skip separators, headings and disabled items; Home/End", mn2_walk),
        ("MN3", "Enter and Space activate and close; the anchor has the focus", mn3_activate),
        ("MN4", "Escape and Tab close without activating; a click picks; outside closes", mn4_close),
        ("MN5", "roles: list, button items with index and count, text headings", mn5_roles),
        ("MN6", "an auto-repeated Enter or Space does not activate in a menu opened by the keyboard", mn6_repeat),
    ]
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

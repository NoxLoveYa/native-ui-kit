//! SG1 to SG3: Segmented.

use super::{Check, Entry, advance, chord, click_at, ensure, find, find_role, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{KitFocus, SegmentedProbe};
use slint::ComponentHandle;
use slint::platform::Key;

pub fn checks() -> Vec<Entry> {
    vec![
        ("SG1", "arrows move the choice with the focus, wrap and skip state-only; selected only on change", sg1_arrows),
        ("SG2", "only one segment is a Tab stop: the checked one (else the first choosable)", sg2_roving),
        ("SG3", "roles radio-group and radio-button, checked, enabled, description, position", sg3_a11y),
        ("SG4", "focus() and a KitFocus request put the focus on the Tab-stop segment", sg4_focus),
    ]
}

/// SG4 (audit, spec section 4.4 and 4.9): `focus()` on the group did nothing; it must land on the Tab-stop segment (the
/// checked one, else the first choosable), and so must a `KitFocus.request` by the group's `focus-id`.
fn sg4_focus() -> Check {
    let ui = probe()?;
    ui.set_mode("high".into());
    settle();
    ui.invoke_focus_seg();
    advance(20);
    ensure(ui.get_seg_focus() && ui.get_focused_index() == 3, || {
        format!("focus() on the group: group focus {} index {}, expected the checked segment 3", ui.get_seg_focus(), ui.get_focused_index())
    })?;
    ensure(ui.get_picks() == 0, || "focus() chose a segment".into())?;
    ui.invoke_focus_before();
    settle();
    ui.global::<KitFocus>().invoke_request("probe-seg".into());
    advance(20);
    ensure(ui.get_seg_focus() && ui.get_focused_index() == 3, || format!("a KitFocus request: group focus {} index {}", ui.get_seg_focus(), ui.get_focused_index()))?;
    // the state-only segment is checked: the first choosable one takes it
    ui.set_mode("custom".into());
    settle();
    ui.invoke_focus_before();
    settle();
    ui.invoke_focus_seg();
    advance(20);
    ensure(ui.get_seg_focus() && ui.get_focused_index() == 0, || format!("with Custom checked, focus() landed on {}", ui.get_focused_index()))
}

fn probe() -> Result<SegmentedProbe, String> {
    let ui = SegmentedProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// Tab into the group from the button before it.
fn tab_in(ui: &SegmentedProbe) -> Check {
    ui.invoke_focus_before();
    settle();
    key(ui, Key::Tab);
    settle();
    ensure(ui.get_seg_focus(), || "Tab did not enter the group".into())
}

/// SG1: Auto, Low, (Custom: state-only), High. The choice moves with the focus.
fn sg1_arrows() -> Check {
    let ui = probe()?;
    tab_in(&ui)?;
    ensure(ui.get_focused_index() == 0, || format!("Tab entered at {}", ui.get_focused_index()))?;
    ensure(ui.get_picks() == 0, || "entering the group chose something".into())?;
    let expect = [
        (Key::RightArrow, "low", 1),
        (Key::RightArrow, "high", 3), // skips Custom
        (Key::RightArrow, "auto", 0), // wraps
        (Key::LeftArrow, "high", 3),  // wraps back, skipping Custom
        (Key::DownArrow, "auto", 0),
        (Key::UpArrow, "high", 3),
        (Key::LeftArrow, "low", 1),
    ];
    for (n, (k, value, index)) in expect.into_iter().enumerate() {
        key(&ui, k);
        settle();
        ensure(ui.get_mode() == value && ui.get_picked() == value, || format!("step {n} {k:?}: mode {:?} picked {:?}, expected {value}", ui.get_mode(), ui.get_picked()))?;
        ensure(ui.get_focused_index() == index, || format!("step {n} {k:?}: focus on {}, expected {index}", ui.get_focused_index()))?;
        ensure(ui.get_picks() == n as i32 + 1, || format!("step {n}: selected called {} times", ui.get_picks()))?;
    }
    // a click on the checked segment and on the state-only one choose nothing; a click on another one does
    let picks = ui.get_picks();
    let low = find(&ui, "Low").ok_or("no segment Low")?;
    let (p, s) = (low.absolute_position(), low.size());
    click_at(&ui, p.x + s.width / 2.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_picks() == picks && ui.get_mode() == "low", || "a click on the checked segment chose again".into())?;
    let custom = find(&ui, "Custom").ok_or("no segment Custom")?;
    let (p, s) = (custom.absolute_position(), custom.size());
    click_at(&ui, p.x + s.width / 2.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_picks() == picks && ui.get_mode() == "low", || "a click on a state-only segment chose it".into())?;
    let high = find(&ui, "High").ok_or("no segment High")?;
    let (p, s) = (high.absolute_position(), high.size());
    click_at(&ui, p.x + s.width / 2.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_mode() == "high" && ui.get_picks() == picks + 1, || format!("a click did not choose High: {:?}", ui.get_mode()))?;
    ensure(ui.get_focused_index() == 3, || "a click did not focus the segment".into())
}

/// SG2: Tab enters at the checked segment and leaves the group; Shift+Tab comes back to it.
fn sg2_roving() -> Check {
    let ui = probe()?;
    ui.set_mode("high".into());
    settle();
    tab_in(&ui)?;
    ensure(ui.get_focused_index() == 3, || format!("Tab entered at {}, expected the checked segment 3", ui.get_focused_index()))?;
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_seg_focus() && ui.get_after_focus(), || "Tab did not leave the group in one step".into())?;
    chord(&ui, &[Key::Shift], Key::Tab);
    settle();
    ensure(ui.get_seg_focus() && ui.get_focused_index() == 3, || format!("Shift+Tab: group focus {} index {}", ui.get_seg_focus(), ui.get_focused_index()))?;

    // the checked segment is state-only (a state that cannot be chosen): the first choosable one is the stop
    ui.set_mode("custom".into());
    settle();
    ui.invoke_focus_before();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_seg_focus() && ui.get_focused_index() == 0, || format!("with Custom checked, Tab entered at {}", ui.get_focused_index()))
}

/// SG3.
fn sg3_a11y() -> Check {
    let ui = probe()?;
    let group = find_role(&ui, testing::AccessibleRole::RadioGroup).ok_or("no radio-group")?;
    ensure(group.accessible_label().as_deref() == Some("Mode"), || format!("group label {:?}", group.accessible_label()))?;
    ensure(group.accessible_description().as_deref() == Some("How levels are matched"), || format!("group description {:?}", group.accessible_description()))?;

    let auto = find(&ui, "Auto").ok_or("no segment Auto")?;
    ensure(auto.accessible_role() == Some(testing::AccessibleRole::RadioButton), || format!("role {:?}", auto.accessible_role()))?;
    ensure(auto.accessible_checkable() == Some(true) && auto.accessible_checked() == Some(true), || "Auto is the checked radio button".into())?;
    ensure(auto.accessible_description().as_deref() == Some("Pick automatically"), || format!("tooltip as description: {:?}", auto.accessible_description()))?;
    ensure(auto.accessible_item_index() == Some(0) && auto.accessible_item_count() == Some(4), || format!("position {:?} of {:?}", auto.accessible_item_index(), auto.accessible_item_count()))?;
    let low = find(&ui, "Low").ok_or("no segment Low")?;
    ensure(low.accessible_checked() == Some(false) && low.accessible_enabled() == Some(true), || "Low is unchecked and enabled".into())?;
    let custom = find(&ui, "Custom").ok_or("no segment Custom")?;
    ensure(custom.accessible_enabled() == Some(false), || "a state-only segment is not enabled".into())?;

    low.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mode() == "low" && low.accessible_checked() == Some(true) && auto.accessible_checked() == Some(false), || "the default action did not choose Low".into())?;
    custom.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mode() == "low", || "the default action chose a state-only segment".into())
}

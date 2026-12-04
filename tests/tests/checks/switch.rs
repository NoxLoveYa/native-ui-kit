//! SW1 to SW3, TR1 to TR4: Switch and ToggleRow. CB1 to CB4 and RA1 to RA3: Checkbox and RadioGroup (HIG redesign WP2: the
//! three toggles of owner answer Q9 share this file).

use super::{Check, Entry, advance, chord, click_at, ensure, find, find_role, key, settle, type_text};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{CheckState, CheckboxProbe, KitFocus, RadioProbe, SwitchProbe, SwitchSizesProbe, ToggleRowSqueezeProbe};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("SW1", "Space, Enter, a click and the default action flip the switch; toggled gets the value", sw1_flip),
        ("SW2", "role switch, checkable, checked, label, description; disabled does nothing; the ring is for keys", sw2_a11y),
        ("SW3", "mini 32 x 18 with a 14 px knob, regular 40 x 24 with a 20 px knob; the knob springs to its end", sw3_sizes),
        ("TR1", "a click on the row's text flips the switch", tr1_row_click),
        ("TR2", "label and description sit on the switch; the texts are not nodes; one Tab stop", tr2_a11y),
        ("TR3", "rows in a Flickable shorter than they are keep their content height: no overlap", tr3_no_squeeze),
        ("TR4", "a ToggleRow is a form row: at least 40 px high, with a mini switch", tr4_form_row),
        ("CB1", "a click toggles off, on, off; mixed becomes on; toggled gets the state; the default action toggles", cb1_states),
        ("CB2", "Space toggles and Enter does not; a click focuses without the ring, a key shows it", cb2_keys),
        ("CB3", "a click on the text toggles", cb3_text_click),
        ("CB4", "role checkbox, checkable, checked, name, description (mixed adds \"mixed\"); a disabled box is dead; Tab stops", cb4_a11y),
        ("RA1", "arrows move the choice with the focus, skip state-only options; selected only on change", ra1_arrows),
        ("RA2", "the arrows wrap; one Tab stop (the checked option); a click chooses and focuses; focus() and KitFocus land on it", ra2_roving),
        ("RA3", "roles radio-group and radio-button, checked, position, description; a disabled group is dead", ra3_a11y),
    ]
}

/// The switch with this name: a ToggleRow's own label text is listed by the testing backend under the same name (role none).
fn find_switch(ui: &impl testing::ElementRoot, label: &str) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_label(label).match_accessible_role(testing::AccessibleRole::Switch).find_first()
}

fn probe() -> Result<SwitchProbe, String> {
    let ui = SwitchProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// SW1: every way to flip it changes `on` and calls `toggled` once with the new value.
fn sw1_flip() -> Check {
    let ui = probe()?;
    ui.invoke_focus_switch();
    settle();
    ensure(ui.get_switch_focus(), || "the switch did not take the focus".into())?;

    type_text(&ui, " ");
    ensure(ui.get_on() && ui.get_toggles() == 1 && ui.get_last(), || format!("Space: on {} toggles {} last {}", ui.get_on(), ui.get_toggles(), ui.get_last()))?;
    key(&ui, Key::Return);
    ensure(!ui.get_on() && ui.get_toggles() == 2 && !ui.get_last(), || format!("Enter: on {} toggles {} last {}", ui.get_on(), ui.get_toggles(), ui.get_last()))?;

    let sw = find(&ui, "Denoise enabled").ok_or("no switch named Denoise enabled")?;
    sw.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_on() && ui.get_toggles() == 3 && ui.get_last(), || format!("click: on {} toggles {}", ui.get_on(), ui.get_toggles()))?;
    sw.invoke_accessible_default_action();
    settle();
    ensure(!ui.get_on() && ui.get_toggles() == 4 && !ui.get_last(), || format!("default action: on {} toggles {}", ui.get_on(), ui.get_toggles()))?;
    ensure(sw.accessible_checked() == Some(false), || "accessible-checked did not follow".into())
}

/// SW2: the accessibility tree; a disabled switch is dead; a click focuses without the ring, a key shows it.
fn sw2_a11y() -> Check {
    let ui = probe()?;
    let sw = find(&ui, "Denoise enabled").ok_or("no switch named Denoise enabled")?;
    ensure(sw.accessible_role() == Some(testing::AccessibleRole::Switch), || format!("role {:?}", sw.accessible_role()))?;
    ensure(sw.accessible_checkable() == Some(true), || "a switch is checkable".into())?;
    ensure(sw.accessible_checked() == Some(false), || "starts unchecked".into())?;
    ensure(sw.accessible_description().as_deref() == Some("Removes background noise"), || format!("description {:?}", sw.accessible_description()))?;

    sw.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_switch_focus() && !ui.get_switch_visible(), || "a click focuses without the ring".into())?;
    ensure(sw.accessible_checked() == Some(true), || "checked after the click".into())?;
    type_text(&ui, " ");
    ensure(ui.get_switch_visible(), || "a key press did not show the ring".into())?;

    let off = find(&ui, "Disabled switch").ok_or("no disabled switch")?;
    ensure(off.accessible_enabled() == Some(false), || format!("accessible-enabled {:?}", off.accessible_enabled()))?;
    off.mock_single_click(PointerEventButton::Left);
    off.invoke_accessible_default_action();
    settle();
    ensure(ui.get_disabled_toggles() == 0, || "a disabled switch was toggled".into())?;
    ensure(!ui.get_off_focus(), || "a click focused a disabled switch".into())
}

/// TR1: a click on the label side of the row flips the switch, once, and the switch has the focus (no ring).
fn tr1_row_click() -> Check {
    let ui = probe()?;
    let sw = find_switch(&ui, "Launch on Windows startup").ok_or("no row switch")?;
    let (p, s) = (sw.absolute_position(), sw.size());
    // a point on the text side of the row: well left of the switch
    super::click_at(&ui, p.x - 120.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_row_on() && ui.get_row_toggles() == 1, || format!("row_on {} toggles {}", ui.get_row_on(), ui.get_row_toggles()))?;
    ensure(ui.get_row_focus(), || "the click did not focus the row's switch".into())?;
    super::click_at(&ui, p.x - 120.0, p.y + s.height / 2.0);
    settle();
    ensure(!ui.get_row_on() && ui.get_row_toggles() == 2, || "the second click did not flip it back".into())?;
    // a click on the switch itself flips it once, not twice (the row must not take it as well)
    sw.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_row_on() && ui.get_row_toggles() == 3, || format!("a click on the switch: toggles {}", ui.get_row_toggles()))
}

/// TR3: the gallery's ToggleRow page overlapped its "Live" rows in a short window, because a row's `min-height` was the
/// bare row height and not its content: a layout that is squeezed (a Flickable shorter than its content) took them down
/// to it. Each row keeps its content height, and the next row starts below it.
fn tr3_no_squeeze() -> Check {
    let ui = ToggleRowSqueezeProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    let (a, b) = ((ui.get_a_y(), ui.get_a_height(), ui.get_a_needs()), (ui.get_b_y(), ui.get_b_height(), ui.get_b_needs()));
    ensure(a.1 >= a.2 && b.1 >= b.2, || format!("a row is squeezed below its content: a {} of {}, b {} of {}", a.1, a.2, b.1, b.2))?;
    ensure(b.0 >= a.0 + a.1 && ui.get_c_y() >= b.0 + b.1, || format!("rows overlap: a {}+{}, b {}+{}, c at {}", a.0, a.1, b.0, b.1, ui.get_c_y()))
}

/// TR2: the Switch carries the label and the hint; the texts are not nodes; the Switch is the only Tab stop.
fn tr2_a11y() -> Check {
    let ui = probe()?;
    let sw = find_switch(&ui, "Launch on Windows startup").ok_or("no row switch")?;
    ensure(sw.accessible_role() == Some(testing::AccessibleRole::Switch), || format!("role {:?}", sw.accessible_role()))?;
    ensure(sw.accessible_description().as_deref() == Some("Starts in the tray"), || format!("description {:?}", sw.accessible_description()))?;
    // The row's texts are KitTexts: the testing backend lists them by label, with no role (the accessibility tree skips them).
    let hints = testing::ElementQuery::from_root(&ui).match_accessible_label("Starts in the tray").find_all();
    ensure(hints.iter().all(|e| e.accessible_role() == Some(testing::AccessibleRole::None) || e.accessible_role() == Some(testing::AccessibleRole::Switch)), || "the hint is a node of its own".into())?;
    ensure(find_role(&ui, testing::AccessibleRole::Text).is_none(), || "a text of the row is a node".into())?;

    ui.invoke_focus_switch();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_row_focus() && !ui.get_off_focus(), || "Tab should skip the disabled switch and land on the row".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_row_focus(), || "the row has more than one Tab stop".into())
}

/// SW3: the two sizes; the knob rests inset 2 px off and slides `width - knob - 4` to the end, with the spring's small overshoot on the way.
fn sw3_sizes() -> Check {
    let ui = SwitchSizesProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    ensure((ui.get_mini_w(), ui.get_mini_h()) == (32.0, 18.0), || format!("mini switch {} x {}", ui.get_mini_w(), ui.get_mini_h()))?;
    ensure((ui.get_regular_w(), ui.get_regular_h()) == (40.0, 24.0), || format!("regular switch {} x {}", ui.get_regular_w(), ui.get_regular_h()))?;
    ensure(ui.get_mini_knob() == 14.0 && ui.get_regular_knob() == 20.0, || format!("knobs {} / {}", ui.get_mini_knob(), ui.get_regular_knob()))?;
    ensure(ui.get_mini_knob_x() == 2.0 && ui.get_regular_knob_x() == 2.0, || format!("off: knob at {} / {}", ui.get_mini_knob_x(), ui.get_regular_knob_x()))?;

    ui.set_mini_on(true);
    ui.set_regular_on(true);
    let mut peak = (0.0f32, 0.0f32);
    for _ in 0..80 {
        advance(5);
        peak = (peak.0.max(ui.get_mini_knob_x()), peak.1.max(ui.get_regular_knob_x()));
    }
    advance(400);
    // mini: 2 + (32 - 14 - 4) = 16; regular: 2 + (40 - 20 - 4) = 18
    ensure((ui.get_mini_knob_x() - 16.0).abs() < 0.01 && (ui.get_regular_knob_x() - 18.0).abs() < 0.01, || {
        format!("on: knob at {} / {}, expected 16 / 18", ui.get_mini_knob_x(), ui.get_regular_knob_x())
    })?;
    ensure(peak.0 > 16.0 && peak.0 < 18.0 && peak.1 > 18.0 && peak.1 < 20.0, || format!("the spring peaks at {} / {}: expected a small overshoot of 16 / 18", peak.0, peak.1))
}

/// TR4: the row is a FormRow in the switch's hands: at least `size.form-row` (40) high, and its switch is the mini one.
fn tr4_form_row() -> Check {
    let ui = ToggleRowSqueezeProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    ensure(ui.get_a_height() >= 40.0 && ui.get_b_height() >= 40.0, || format!("row heights {} / {}", ui.get_a_height(), ui.get_b_height()))?;
    let ui = probe()?;
    let sw = find_switch(&ui, "Launch on Windows startup").ok_or("no row switch")?;
    ensure(sw.size().width == 32.0 && sw.size().height == 18.0, || format!("the row's switch is {:?}", sw.size()))
}

fn cb_probe() -> Result<CheckboxProbe, String> {
    let ui = CheckboxProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// CB1: off, on, off by clicks, each calling `toggled` once with the new state; mixed becomes on; the default action toggles.
fn cb1_states() -> Check {
    let ui = cb_probe()?;
    let mute = find(&ui, "Mute").ok_or("no checkbox named Mute")?;
    ensure(ui.get_mute() == CheckState::Off && mute.accessible_checked() == Some(false), || "Mute starts off".into())?;
    mute.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_mute() == CheckState::On && ui.get_toggles() == 1 && ui.get_last() == CheckState::On, || {
        format!("click: state {:?} toggles {} last {:?}", ui.get_mute(), ui.get_toggles(), ui.get_last())
    })?;
    ensure(mute.accessible_checked() == Some(true), || "accessible-checked did not follow".into())?;
    mute.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_mute() == CheckState::Off && ui.get_toggles() == 2 && ui.get_last() == CheckState::Off, || {
        format!("second click: state {:?} toggles {}", ui.get_mute(), ui.get_toggles())
    })?;

    // mixed becomes on, not off
    let all = find(&ui, "All channels").ok_or("no checkbox named All channels")?;
    ensure(ui.get_all() == CheckState::Mixed && all.accessible_checked() == Some(false), || "Select all starts mixed (not checked)".into())?;
    all.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_all() == CheckState::On && all.accessible_checked() == Some(true), || format!("mixed -> {:?}", ui.get_all()))?;
    all.invoke_accessible_default_action();
    settle();
    ensure(ui.get_all() == CheckState::Off, || format!("default action: {:?}", ui.get_all()))
}

/// CB2: Space toggles (on release); Enter does nothing; a click focuses without the ring, a key shows it.
fn cb2_keys() -> Check {
    let ui = cb_probe()?;
    ui.invoke_focus_mute();
    settle();
    ensure(ui.get_mute_focus(), || "the checkbox did not take the focus".into())?;
    type_text(&ui, " ");
    ensure(ui.get_mute() == CheckState::On && ui.get_toggles() == 1, || format!("Space: {:?}, {} toggles", ui.get_mute(), ui.get_toggles()))?;
    key(&ui, Key::Return);
    ensure(ui.get_mute() == CheckState::On && ui.get_toggles() == 1, || "Enter toggled a checkbox".into())?;
    ensure(ui.get_mute_ring(), || "a key did not show the ring".into())?;

    let ui = cb_probe()?;
    let mute = find(&ui, "Mute").ok_or("no checkbox named Mute")?;
    mute.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_mute_focus() && !ui.get_mute_ring(), || "a click focuses without the ring".into())?;
    type_text(&ui, " ");
    ensure(ui.get_mute_ring() && ui.get_mute() == CheckState::Off, || "a key press after a click shows the ring, and Space toggles back".into())
}

/// CB3: the text is part of the target: a click on it toggles, once.
fn cb3_text_click() -> Check {
    let ui = cb_probe()?;
    let mute = find(&ui, "Mute").ok_or("no checkbox named Mute")?;
    let (p, s) = (mute.absolute_position(), mute.size());
    // 14 px box, 8 px gap: the text starts 22 px in
    click_at(&ui, p.x + 30.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_mute() == CheckState::On && ui.get_toggles() == 1, || format!("a click on the text: {:?}, {} toggles", ui.get_mute(), ui.get_toggles()))?;
    ensure(ui.get_mute_focus(), || "the click did not focus the checkbox".into())
}

/// CB4: the accessibility tree; a disabled box is dead; Tab goes box, box, (the disabled one skipped), button.
fn cb4_a11y() -> Check {
    let ui = cb_probe()?;
    let mute = find(&ui, "Mute").ok_or("no checkbox named Mute")?;
    ensure(mute.accessible_role() == Some(testing::AccessibleRole::Checkbox), || format!("role {:?}", mute.accessible_role()))?;
    ensure(mute.accessible_checkable() == Some(true) && mute.accessible_checked() == Some(false), || "a checkbox is checkable, unchecked at the start".into())?;
    // `label` names it when `text` says something else; the description is the visible second line, plus "mixed" while mixed
    let all = find(&ui, "All channels").ok_or("no checkbox named All channels")?;
    ensure(all.accessible_description().as_deref() == Some("Every channel of the mixer, mixed"), || format!("description {:?}", all.accessible_description()))?;
    all.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(all.accessible_description().as_deref() == Some("Every channel of the mixer"), || format!("description after the click {:?}", all.accessible_description()))?;
    ensure(find(&ui, "Select all").is_none(), || "the visible text is a node of its own".into())?;

    let locked = find(&ui, "Locked").ok_or("no checkbox named Locked")?;
    ensure(locked.accessible_enabled() == Some(false), || "a disabled checkbox is enabled".into())?;
    locked.mock_single_click(PointerEventButton::Left);
    locked.invoke_accessible_default_action();
    settle();
    ensure(ui.get_disabled_toggles() == 0 && !ui.get_off_focus(), || "a disabled checkbox was toggled or focused".into())?;

    ui.invoke_focus_mute();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_all_focus(), || "Tab from the first box did not land on the second".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_after_focus() && !ui.get_off_focus(), || "Tab did not skip the disabled box".into())
}

fn ra_probe() -> Result<RadioProbe, String> {
    let ui = RadioProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// Tab into the first group from the button before it.
fn ra_tab_in(ui: &RadioProbe) -> Check {
    ui.invoke_focus_before();
    settle();
    key(ui, Key::Tab);
    settle();
    ensure(ui.get_radios_focus(), || "Tab did not enter the radio group".into())
}

/// RA1: Auto, Low, (Custom: state-only), High. The choice moves with the focus; `selected` only when the value changes.
fn ra1_arrows() -> Check {
    let ui = ra_probe()?;
    ra_tab_in(&ui)?;
    ensure(ui.get_focused_index() == 0 && ui.get_picks() == 0, || format!("Tab entered at {}, picks {}", ui.get_focused_index(), ui.get_picks()))?;
    let expect = [
        (Key::RightArrow, "low", 1),
        (Key::RightArrow, "high", 3), // skips Custom
        (Key::DownArrow, "auto", 0),  // wraps
        (Key::UpArrow, "high", 3),    // wraps back, skipping Custom
        (Key::LeftArrow, "low", 1),
    ];
    for (n, (k, value, index)) in expect.into_iter().enumerate() {
        key(&ui, k);
        settle();
        ensure(ui.get_mode() == value && ui.get_picked() == value, || format!("step {n} {k:?}: mode {:?} picked {:?}, expected {value}", ui.get_mode(), ui.get_picked()))?;
        ensure(ui.get_focused_index() == index, || format!("step {n} {k:?}: focus on {}, expected {index}", ui.get_focused_index()))?;
        ensure(ui.get_picks() == n as i32 + 1, || format!("step {n}: selected called {} times", ui.get_picks()))?;
    }
    // Space on the focused, checked option chooses nothing new
    let picks = ui.get_picks();
    type_text(&ui, " ");
    ensure(ui.get_picks() == picks && ui.get_mode() == "low", || "Space on the checked option called selected".into())
}

/// RA2: wrap and roving focus. Tab enters at the checked option and leaves in one step; Shift+Tab comes back; clicks; focus requests.
fn ra2_roving() -> Check {
    let ui = ra_probe()?;
    ui.set_mode("high".into());
    settle();
    ra_tab_in(&ui)?;
    ensure(ui.get_focused_index() == 3, || format!("Tab entered at {}, expected the checked option 3", ui.get_focused_index()))?;
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_radios_focus() && ui.get_sides_focus() && ui.get_sides_index() == 0, || "Tab did not leave the group for the next one in one step".into())?;
    chord(&ui, &[Key::Shift], Key::Tab);
    settle();
    ensure(ui.get_radios_focus() && ui.get_focused_index() == 3, || format!("Shift+Tab: focus {} index {}", ui.get_radios_focus(), ui.get_focused_index()))?;

    // a click on the checked option and on the state-only one choose nothing; a click on another one does, and focuses it
    let picks = ui.get_picks();
    let high = find(&ui, "High").ok_or("no option High")?;
    let (p, s) = (high.absolute_position(), high.size());
    click_at(&ui, p.x + 20.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_picks() == picks, || "a click on the checked option chose again".into())?;
    let custom = find(&ui, "Custom").ok_or("no option Custom")?;
    let (p, s) = (custom.absolute_position(), custom.size());
    click_at(&ui, p.x + 20.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_picks() == picks && ui.get_mode() == "high", || "a click on a state-only option chose it".into())?;
    let low = find(&ui, "Low").ok_or("no option Low")?;
    let (p, s) = (low.absolute_position(), low.size());
    click_at(&ui, p.x + 20.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_mode() == "low" && ui.get_picks() == picks + 1 && ui.get_focused_index() == 1, || {
        format!("a click on Low: mode {:?} picks {} focus {}", ui.get_mode(), ui.get_picks(), ui.get_focused_index())
    })?;

    // focus() on the group and a KitFocus request land on the Tab-stop option (the checked one, else the first choosable)
    ui.invoke_focus_before();
    settle();
    ui.invoke_focus_radios();
    advance(20);
    ensure(ui.get_radios_focus() && ui.get_focused_index() == 1, || format!("focus(): index {}", ui.get_focused_index()))?;
    ui.invoke_focus_before();
    settle();
    ui.global::<KitFocus>().invoke_request("probe-radio".into());
    advance(20);
    ensure(ui.get_radios_focus() && ui.get_focused_index() == 1, || format!("a KitFocus request: index {}", ui.get_focused_index()))?;
    // the checked option is state-only: the first choosable one is the stop
    ui.set_mode("custom".into());
    settle();
    ui.invoke_focus_before();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_radios_focus() && ui.get_focused_index() == 0, || format!("with Custom checked, Tab entered at {}", ui.get_focused_index()))?;

    // the horizontal group: a click and the arrows
    let right = find(&ui, "Right").ok_or("no option Right")?;
    let (p, s) = (right.absolute_position(), right.size());
    click_at(&ui, p.x + 20.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_side() == "right" && ui.get_sides_focus(), || format!("a click on Right: side {:?}", ui.get_side()))?;
    key(&ui, Key::RightArrow);
    settle();
    ensure(ui.get_side() == "left" && ui.get_sides_index() == 0, || format!("Right wraps to Left: side {:?} index {}", ui.get_side(), ui.get_sides_index()))
}

/// RA3: roles and names; a disabled group is dead.
fn ra3_a11y() -> Check {
    let ui = ra_probe()?;
    let group = find(&ui, "Mode").ok_or("no radio-group named Mode")?;
    ensure(group.accessible_role() == Some(testing::AccessibleRole::RadioGroup), || format!("group role {:?}", group.accessible_role()))?;
    ensure(group.accessible_description().as_deref() == Some("How levels are matched"), || format!("group description {:?}", group.accessible_description()))?;

    let auto = find(&ui, "Auto").ok_or("no option Auto")?;
    ensure(auto.accessible_role() == Some(testing::AccessibleRole::RadioButton), || format!("role {:?}", auto.accessible_role()))?;
    ensure(auto.accessible_checkable() == Some(true) && auto.accessible_checked() == Some(true), || "Auto is the checked radio button".into())?;
    ensure(auto.accessible_description().as_deref() == Some("Pick automatically"), || format!("tooltip as description: {:?}", auto.accessible_description()))?;
    ensure(auto.accessible_item_index() == Some(0) && auto.accessible_item_count() == Some(4), || format!("position {:?} of {:?}", auto.accessible_item_index(), auto.accessible_item_count()))?;
    let low = find(&ui, "Low").ok_or("no option Low")?;
    ensure(low.accessible_checked() == Some(false) && low.accessible_enabled() == Some(true), || "Low is unchecked and enabled".into())?;
    let custom = find(&ui, "Custom").ok_or("no option Custom")?;
    ensure(custom.accessible_enabled() == Some(false), || "a state-only option is not enabled".into())?;

    low.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mode() == "low" && low.accessible_checked() == Some(true) && auto.accessible_checked() == Some(false), || "the default action did not choose Low".into())?;
    custom.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mode() == "low", || "the default action chose a state-only option".into())?;

    // a disabled group: nothing changes
    ui.set_group_enabled(false);
    settle();
    let picks = ui.get_picks();
    let auto = find(&ui, "Auto").ok_or("no option Auto")?;
    ensure(auto.accessible_enabled() == Some(false), || "an option of a disabled group is enabled".into())?;
    auto.invoke_accessible_default_action();
    let (p, s) = (auto.absolute_position(), auto.size());
    click_at(&ui, p.x + 20.0, p.y + s.height / 2.0);
    settle();
    ensure(ui.get_mode() == "low" && ui.get_picks() == picks, || "a disabled group chose an option".into())
}
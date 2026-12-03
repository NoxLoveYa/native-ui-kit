//! SW1, SW2, TR1, TR2: Switch and ToggleRow.

use super::{Check, Entry, ensure, find, find_role, key, settle, type_text};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{SwitchProbe, ToggleRowSqueezeProbe};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("SW1", "Space, Enter, a click and the default action flip the switch; toggled gets the value", sw1_flip),
        ("SW2", "role switch, checkable, checked, label, description; disabled does nothing; the ring is for keys", sw2_a11y),
        ("TR1", "a click on the row's text flips the switch", tr1_row_click),
        ("TR2", "label and description sit on the switch; the texts are not nodes; one Tab stop", tr2_a11y),
        ("TR3", "rows in a Flickable shorter than they are keep their content height: no overlap", tr3_no_squeeze),
    ]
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
    let sw = find(&ui, "Launch on Windows startup").ok_or("no row switch")?;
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
    let sw = find(&ui, "Launch on Windows startup").ok_or("no row switch")?;
    ensure(sw.accessible_role() == Some(testing::AccessibleRole::Switch), || format!("role {:?}", sw.accessible_role()))?;
    ensure(sw.accessible_description().as_deref() == Some("Starts in the tray"), || format!("description {:?}", sw.accessible_description()))?;
    ensure(find(&ui, "Starts in the tray").is_none(), || "the hint is a node of its own".into())?;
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

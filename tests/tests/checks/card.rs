//! CA1 to CA5: Card.

use super::{Check, Entry, ensure, find, key, settle, type_text};
use i_slint_backend_testing as testing;
use nuk_tests::ui::CardProbe;
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("CA1", "a click, Enter, Space and the default action fold and unfold; toggled once each", ca1_toggle),
        ("CA2", "a locked card ignores the header and says it is not enabled", ca2_locked),
        ("CA3", "a folded body is out of the Tab order and 0 high; unfolding brings it back", ca3_folded_body),
        ("CA4", "the switch and the actions call switched and action; a disabled action does nothing", ca4_switch_actions),
        ("CA5", "roles: group with the title, header button with expandable and expanded, a warning summary in words", ca5_a11y),
        ("CA6", "disclosure look: the chevron starts the header by default, the header row is 36 high, a locked card keeps it", ca6_look),
    ]
}

/// CA6 (HIG disclosure control): `chevron-start` defaults to true (the triangle at the leading edge), the header row is the 36 px of a
/// disclosure group, the card's own header button spans the card's width less the switch and the actions, and the accent
/// `active` bar is a property the app sets (off by default).
fn ca6_look() -> Check {
    let ui = probe()?;
    ensure(ui.get_plain_chevron_start(), || "chevron-start is false by default".into())?;
    ensure(!ui.get_plain_active(), || "a card is active by default".into())?;
    let h = header(&ui, "Plain")?;
    let (p, s) = (h.absolute_position(), h.size());
    ensure((s.height - 36.0).abs() < 0.5, || format!("the header is {} high, expected 36", s.height))?;
    // the header is inset by the probe's padding (8) and the card's own (8) and fills to the card's right edge less both
    ensure((p.x - 16.0).abs() < 0.5 && (p.x + s.width - (520.0 - 16.0)).abs() < 1.5, || format!("the header is at {p:?} {s:?}, expected x 16 to 504"))?;
    // the Full card's header button gives way to its switch and three actions at the right
    let full = header(&ui, "Full")?;
    ensure(full.size().width < s.width - 80.0, || format!("the Full header is {} wide, the plain one {}: the switch and actions take room", full.size().width, s.width))?;
    ensure(full.absolute_position().x == p.x, || "cards are not aligned".into())
}

fn probe() -> Result<CardProbe, String> {
    let ui = CardProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn header(ui: &CardProbe, title: &str) -> Result<testing::ElementHandle, String> {
    testing::ElementQuery::from_root(ui)
        .match_accessible_label(title)
        .match_accessible_role(testing::AccessibleRole::Button)
        .find_first()
        .ok_or_else(|| format!("no header button named {title:?}"))
}

/// CA1: every way to press the header folds or unfolds, and `toggled` fires once per change.
fn ca1_toggle() -> Check {
    let ui = probe()?;
    let h = header(&ui, "Plain")?;
    ensure(ui.get_plain_expanded(), || "starts expanded".into())?;
    h.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(!ui.get_plain_expanded() && ui.get_plain_toggles() == 1, || format!("click: expanded {} toggles {}", ui.get_plain_expanded(), ui.get_plain_toggles()))?;
    ensure(ui.get_plain_focus() && !ui.get_plain_visible(), || "a click focuses the header without the ring".into())?;
    ui.invoke_focus_plain();
    key(&ui, Key::Return);
    settle();
    ensure(ui.get_plain_expanded() && ui.get_plain_toggles() == 2, || format!("Enter: expanded {} toggles {}", ui.get_plain_expanded(), ui.get_plain_toggles()))?;
    ensure(ui.get_plain_visible(), || "the keyboard did not show the ring".into())?;
    type_text(&ui, " ");
    settle();
    ensure(!ui.get_plain_expanded() && ui.get_plain_toggles() == 3, || format!("Space: expanded {} toggles {}", ui.get_plain_expanded(), ui.get_plain_toggles()))?;
    h.invoke_accessible_default_action();
    settle();
    ensure(ui.get_plain_expanded() && ui.get_plain_toggles() == 4, || "the default action did not toggle".into())?;
    h.invoke_accessible_expand_action();
    settle();
    ensure(!ui.get_plain_expanded() && ui.get_plain_toggles() == 5, || "the expand action did not toggle".into())?;
    ui.invoke_toggle_plain();
    settle();
    ensure(ui.get_plain_expanded() && ui.get_plain_toggles() == 6, || "toggle() from code did not toggle".into())
}

/// CA2: locked: no toggle by any route, not enabled.
fn ca2_locked() -> Check {
    let ui = probe()?;
    let h = header(&ui, "Locked")?;
    ensure(h.accessible_enabled() == Some(false), || format!("enabled {:?}", h.accessible_enabled()))?;
    h.mock_single_click(PointerEventButton::Left);
    h.invoke_accessible_default_action();
    h.invoke_accessible_expand_action();
    settle();
    ensure(ui.get_locked_expanded() && ui.get_locked_toggles() == 0, || {
        format!("a locked card moved: expanded {} toggles {}", ui.get_locked_expanded(), ui.get_locked_toggles())
    })?;
    ensure(header(&ui, "Plain")?.accessible_enabled() == Some(true), || "an unlocked card says it is disabled".into())
}

/// CA3: Tab skips what is folded; the body comes back when the card opens.
fn ca3_folded_body() -> Check {
    let ui = probe()?;
    ensure(ui.get_folded_height() < ui.get_plain_height(), || {
        format!("folded card {} high, expanded {}", ui.get_folded_height(), ui.get_plain_height())
    })?;
    ui.invoke_focus_before();
    settle();
    ensure(ui.get_before_focus(), || "the first button did not take the focus".into())?;
    // Plain header, its body button, Full header, the switch, Move up (Move down is disabled), Remove, Folded header, After.
    // The locked header is not a stop, and neither is the folded card's hidden button.
    for step in 1..=8 {
        key(&ui, Key::Tab);
        settle();
        ensure(!ui.get_hidden_focus(), || format!("Tab stop {step} is the folded card's hidden button"))?;
    }
    ensure(ui.get_after_focus(), || "eight Tabs from the first button did not reach the last one".into())?;

    ui.set_folded_expanded(true);
    settle();
    ui.invoke_focus_folded();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_hidden_focus(), || "the body of an unfolded card is not reachable by Tab".into())
}

/// CA4: the header switch and the actions.
fn ca4_switch_actions() -> Check {
    let ui = probe()?;
    let sw = testing::ElementQuery::from_root(&ui)
        .match_accessible_label("Full enabled")
        .match_accessible_role(testing::AccessibleRole::Switch)
        .find_first()
        .ok_or("no switch named Full enabled")?;
    ensure(sw.accessible_checkable() == Some(true) && sw.accessible_checked() == Some(true), || "the switch does not start on".into())?;
    sw.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(!ui.get_full_on() && ui.get_full_switches() == 1, || format!("click: on {} switches {}", ui.get_full_on(), ui.get_full_switches()))?;
    ensure(sw.accessible_checked() == Some(false), || "accessible-checked did not follow".into())?;
    sw.invoke_accessible_default_action();
    settle();
    ensure(ui.get_full_on() && ui.get_full_switches() == 2, || "the default action did not flip the switch".into())?;

    for (label, id) in [("Move up", "up"), ("Remove", "remove")] {
        let before = ui.get_actions_count();
        find(&ui, label).ok_or_else(|| format!("no action named {label}"))?.mock_single_click(PointerEventButton::Left);
        settle();
        ensure(ui.get_actions_count() == before + 1 && ui.get_last_action() == id, || {
            format!("{label}: last action {:?}, count {}", ui.get_last_action(), ui.get_actions_count())
        })?;
    }
    let down = find(&ui, "Move down").ok_or("no Move down")?;
    ensure(down.accessible_enabled() == Some(false), || "a disabled action says it is enabled".into())?;
    let before = ui.get_actions_count();
    down.mock_single_click(PointerEventButton::Left);
    down.invoke_accessible_default_action();
    settle();
    ensure(ui.get_actions_count() == before, || "a disabled action was called".into())
}

/// CA5: roles and states.
fn ca5_a11y() -> Check {
    let ui = probe()?;
    let group = testing::ElementQuery::from_root(&ui)
        .match_accessible_label("Plain")
        .match_accessible_role(testing::AccessibleRole::Groupbox)
        .find_first()
        .ok_or("the card is not a group named by its title")?;
    ensure(group.accessible_role() == Some(testing::AccessibleRole::Groupbox), || "group role".into())?;
    let h = header(&ui, "Plain")?;
    ensure(h.accessible_expandable() == Some(true) && h.accessible_expanded() == Some(true), || {
        format!("expandable {:?} expanded {:?}", h.accessible_expandable(), h.accessible_expanded())
    })?;
    h.invoke_accessible_default_action();
    settle();
    ensure(h.accessible_expanded() == Some(false), || "expanded did not follow the fold".into())?;

    // a summary is for the folded card only, and a warning one is said in words
    let full = header(&ui, "Full")?;
    ensure(full.accessible_description().as_deref().unwrap_or("").is_empty(), || {
        format!("an open card describes its summary: {:?}", full.accessible_description())
    })?;
    full.invoke_accessible_default_action();
    settle();
    ensure(full.accessible_description().as_deref() == Some("warning: A summary"), || format!("description {:?}", full.accessible_description()))?;
    let quiet = header(&ui, "Folded")?;
    ensure(quiet.accessible_description().as_deref() == Some("Quiet summary"), || format!("description {:?}", quiet.accessible_description()))?;
    ensure(quiet.accessible_expanded() == Some(false), || "a folded card says it is expanded".into())
}

//! TA1 to TA3: Tabs.

use super::{Check, Entry, advance, ensure, find, find_role, key, settle};
use i_slint_backend_testing::AccessibleRole;
use nuk_tests::ui::{KitFocus, TabsProbe};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("TA1", "Right and Left wrap, Home and End, changed, the focus follows", ta1_keys),
        ("TA2", "only the current tab is a Tab stop", ta2_roving),
        ("TA3", "roles, item selected, index and count, the panel", ta3_a11y),
        ("TA4", "focus() and a KitFocus request put the focus on the Tab-stop tab", ta4_focus),
        ("TA5", "tab view: the control is centred in the bar, 24 high tabs on a 28 track, the bar is 36 high", ta5_look),
    ]
}

/// TA5 (HIG tab view): the tabs form one segmented-style control centred on the bar (the trailing Settings button does not push it
/// off the centre), each tab is `size.control-small` (24) high on a 28 px track, and the bar is 36 px high.
fn ta5_look() -> Check {
    let ui = probe()?;
    let bar = find(&ui, "Sections").ok_or("no tab list")?;
    ensure((bar.size().height - 36.0).abs() < 0.5, || format!("the bar is {} high, expected 36", bar.size().height))?;
    let first = find(&ui, "Live").ok_or("no Live tab")?;
    let last = find(&ui, "Log").ok_or("no Log tab")?;
    ensure((first.size().height - 24.0).abs() < 0.5, || format!("a tab is {} high, expected 24", first.size().height))?;
    let (l, r) = (first.absolute_position().x, last.absolute_position().x + last.size().width);
    // the control's track has a 2 px padding around the tabs, so its centre is the tabs' centre
    ensure(((l + r) / 2.0 - 300.0).abs() < 1.5, || format!("the tabs span {l} to {r}, their centre is {}, expected the bar's centre (300)", (l + r) / 2.0))?;
    let dy = first.absolute_position().y - bar.absolute_position().y;
    ensure((dy - 6.0).abs() < 0.5, || format!("the tabs start {dy} under the bar's top, expected 6 (4 px margin, 2 px track padding)"))
}

/// TA4 (audit, spec section 4.4 and 4.9): `focus()` on the bar did nothing; it lands on the current tab, and so does a
/// `KitFocus.request` by the bar's `focus-id`.
fn ta4_focus() -> Check {
    let ui = probe()?;
    ui.set_current("firmware".into());
    settle();
    ui.invoke_focus_bar();
    advance(20);
    ensure(ui.get_bar_focus() && ui.get_focused() == 2, || format!("focus() on the bar: focused {}, expected the current tab (2)", ui.get_focused()))?;
    ensure(ui.get_changes() == 0 && ui.get_current() == "firmware", || "focus() changed the current tab".into())?;
    ui.invoke_focus_before();
    settle();
    ui.global::<KitFocus>().invoke_request("probe-tabs".into());
    advance(20);
    ensure(ui.get_bar_focus() && ui.get_focused() == 2, || format!("a KitFocus request: focused {}", ui.get_focused()))
}

fn probe() -> Result<TabsProbe, String> {
    let ui = TabsProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// TA1: a click takes the focus; Right and Left move to the next and previous tab with wrap and the selection follows at
/// once; Home and End go to the ends; `changed` is called once per change (not for the tab that is already current).
fn ta1_keys() -> Check {
    let ui = probe()?;
    find(&ui, "Live").ok_or("no Live tab")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_focused() == 0 && ui.get_bar_focus(), || format!("a click did not focus the tab: focused {}", ui.get_focused()))?;
    ensure(ui.get_changes() == 0, || "a click on the current tab called changed".into())?;

    let step = |k: Key, current: &str, focused: i32| -> Check {
        key(&ui, k);
        settle();
        ensure(ui.get_current() == current, || format!("{k:?}: current {:?}, expected {current:?}", ui.get_current()))?;
        ensure(ui.get_focused() == focused, || format!("{k:?}: focused {}, expected {focused}", ui.get_focused()))
    };
    step(Key::RightArrow, "latency", 1)?;
    ensure(ui.get_changes() == 1 && ui.get_last_changed() == "latency", || format!("changed: {} x, last {:?}", ui.get_changes(), ui.get_last_changed()))?;
    step(Key::LeftArrow, "live", 0)?;
    step(Key::LeftArrow, "log", 3)?; // wrap
    step(Key::RightArrow, "live", 0)?; // wrap
    step(Key::End, "log", 3)?;
    step(Key::Home, "live", 0)?;
    ensure(ui.get_changes() == 6, || format!("changed was called {} times, expected 6", ui.get_changes()))?;
    // End on the last tab changes nothing
    step(Key::End, "log", 3)?;
    let n = ui.get_changes();
    step(Key::End, "log", 3)?;
    ensure(ui.get_changes() == n, || "End on the last tab called changed again".into())?;
    // a click on another tab selects and focuses it
    find(&ui, "Firmware").ok_or("no Firmware tab")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_current() == "firmware" && ui.get_focused() == 2, || format!("click: current {:?} focused {}", ui.get_current(), ui.get_focused()))
}

/// TA2: Tab from the control before the bar lands on the current tab only; the next Tab leaves the bar for the trailing
/// Settings button (the other tabs are skipped), then the one after.
fn ta2_roving() -> Check {
    let ui = probe()?;
    ui.set_current("firmware".into());
    settle();
    ui.invoke_focus_before();
    settle();
    ensure(ui.get_before_focus(), || "the control before the bar did not take the focus".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_focused() == 2, || format!("Tab entered the bar at tab {}, expected the current tab (2)", ui.get_focused()))?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_focused() == -1 && ui.get_settings_focus(), || {
        format!("Tab did not leave the bar for Settings: focused {}, settings {}", ui.get_focused(), ui.get_settings_focus())
    })?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_after_focus(), || "the next Tab did not reach the control after the bar".into())?;

    // `current` names no tab (audit AU8): the bar is still reachable, at its first tab, and focus() lands there too
    ui.set_current("".into());
    settle();
    ui.invoke_focus_before();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_bar_focus() && ui.get_focused() == 0, || {
        format!("current matches no tab: Tab skipped the bar (focused {}, settings {}, after {})", ui.get_focused(), ui.get_settings_focus(), ui.get_after_focus())
    })?;
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_bar_focus() && ui.get_settings_focus(), || "Tab did not leave the bar for Settings".into())?;
    ui.invoke_focus_before();
    settle();
    ui.invoke_focus_bar();
    advance(20);
    ensure(ui.get_bar_focus() && ui.get_focused() == 0, || format!("current matches no tab: focus() landed on {}", ui.get_focused()))?;
    // an arrow key then chooses a real tab
    key(&ui, Key::RightArrow);
    settle();
    ensure(ui.get_current() == "latency" && ui.get_focused() == 1, || format!("Right from the first tab: current {:?} focused {}", ui.get_current(), ui.get_focused()))
}

/// TA3: the bar is a tab list named "Sections"; the tabs have role tab, are selectable, and say selected, index and count;
/// the default action selects; the app's `if` shows the panel of the current tab, role tab-panel, named.
fn ta3_a11y() -> Check {
    let ui = probe()?;
    let bar = find(&ui, "Sections").ok_or("no tab list named Sections")?;
    ensure(bar.accessible_role() == Some(AccessibleRole::TabList), || format!("bar role {:?}", bar.accessible_role()))?;
    for (i, name) in ["Live", "Latency", "Firmware", "Log"].iter().enumerate() {
        let tab = find(&ui, name).ok_or_else(|| format!("no tab {name}"))?;
        ensure(tab.accessible_role() == Some(AccessibleRole::Tab), || format!("{name}: role {:?}", tab.accessible_role()))?;
        ensure(tab.accessible_item_selectable() == Some(true), || format!("{name}: not selectable"))?;
        ensure(tab.accessible_item_selected() == Some(i == 0), || format!("{name}: selected {:?}", tab.accessible_item_selected()))?;
        ensure(tab.accessible_item_index() == Some(i) && tab.accessible_item_count() == Some(4), || {
            format!("{name}: index {:?} count {:?}", tab.accessible_item_index(), tab.accessible_item_count())
        })?;
    }
    let panel = find(&ui, "Live panel").ok_or("no panel for the current tab")?;
    ensure(panel.accessible_role() == Some(AccessibleRole::TabPanel), || format!("panel role {:?}", panel.accessible_role()))?;
    ensure(find(&ui, "Latency panel").is_none(), || "a panel of a tab that is not current exists".into())?;

    find(&ui, "Log").ok_or("no Log tab")?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_current() == "log" && ui.get_last_changed() == "log", || format!("default action: current {:?}", ui.get_current()))?;
    ensure(find(&ui, "Log").and_then(|t| t.accessible_item_selected()) == Some(true), || "the Log tab does not say it is selected".into())?;
    ensure(find(&ui, "Log panel").is_some() && find(&ui, "Live panel").is_none(), || "the panel did not follow the tab".into())?;
    ensure(find_role(&ui, AccessibleRole::TabPanel).is_some(), || "no tab-panel role".into())
}

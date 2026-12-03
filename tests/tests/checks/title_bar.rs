//! P4 (Phase 2, moved here unchanged): the title bar's caption buttons through the accessibility tree.
//! TB1 to TB3 (Phase 3, WP5): the role and name of the bar, the actions and settings popover in its slot, and the
//! caption button geometry that Rust's `HTMAXBUTTON` hit test relies on.

use super::{Check, Entry, ensure, find, find_role, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{ProbeWindow, TitleBarProbe, WindowChrome};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("P4", "title bar via accessibility", p4_title_bar),
        ("TB1", "role window-title-bar named by the title", tb1_role),
        ("TB2", "the actions and the settings popover work in the slot", tb2_slot),
        ("TB3", "caption buttons: full height, 46 wide, flush top-right, in order", tb3_geometry),
    ]
}

fn probe() -> Result<TitleBarProbe, String> {
    let ui = TitleBarProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// TB1: the bar's role is window-title-bar and its name is the title; the caption buttons are still found by name inside it.
fn tb1_role() -> Check {
    let ui = probe()?;
    // the title's own Text has the same label, so the bar is found by its role
    let bar = find_role(&ui, testing::AccessibleRole::WindowTitleBar).ok_or("no element with the role window-title-bar")?;
    ensure(bar.accessible_label().as_deref() == Some("Probe title"), || format!("label {:?}", bar.accessible_label()))?;
    // the title is the bar's name; the visible Text is not a second node that a screen reader reads again
    let named = testing::ElementQuery::from_root(&ui).match_accessible_label("Probe title").find_all().len();
    ensure(named == 1, || format!("{named} accessible nodes carry the title; the bar alone should"))?;
    for name in ["Minimize", "Maximize", "Close"] {
        let b = find(&ui, name).ok_or_else(|| format!("no {name} button"))?;
        ensure(b.accessible_role() == Some(testing::AccessibleRole::Button), || format!("{name}: role {:?}", b.accessible_role()))?;
    }
    Ok(())
}

/// TB2: a kit Button in the actions slot is clicked; the Settings button opens its Popover under the title bar; a button
/// inside the popover is clicked; Escape closes it and the focus is back on Settings.
fn tb2_slot() -> Check {
    let ui = probe()?;
    find(&ui, "Preview").ok_or("no Preview button in the slot")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_preview_clicks() == 1, || format!("Preview clicks {}", ui.get_preview_clicks()))?;

    let settings = find(&ui, "Settings").ok_or("no Settings button")?;
    settings.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_pop_open(), || "the Settings button did not open the popover".into())?;
    let panel = find(&ui, "Settings panel").ok_or("the popover panel is not in the accessibility tree")?;
    ensure(panel.accessible_role() == Some(testing::AccessibleRole::Groupbox), || format!("panel role {:?}", panel.accessible_role()))?;
    find(&ui, "Inside").ok_or("no button inside the popover")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_panel_clicks() == 1, || "a button inside the popover was not clicked".into())?;
    ensure(ui.get_pop_open(), || "a click inside closed the popover".into())?;

    key(&ui, Key::Escape);
    settle();
    ensure(!ui.get_pop_open(), || "Escape did not close the popover".into())?;
    ensure(ui.get_settings_focus(), || "the focus did not return to the Settings button".into())
}

/// TB3: Rust's hit test of the maximize button (`nuk-shell` `chrome/hit_test.rs`) assumes three caption buttons, each
/// `size.caption-button` (46) wide and `size.titlebar` (44) high, flush at the top-right in the order minimize, maximize,
/// close. The v1 title bar must not move them.
fn tb3_geometry() -> Check {
    let ui = probe()?;
    let width = ui.get_bar_width();
    let bar_h = ui.get_bar_height();
    ensure((bar_h - 44.0).abs() < 0.5, || format!("title bar height {bar_h}, expected 44"))?;
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    for (name, slot) in [("Minimize", 3.0), ("Maximize", 2.0), ("Close", 1.0)] {
        let b = find(&ui, name).ok_or_else(|| format!("no {name} button"))?;
        let (p, s) = (b.absolute_position(), b.size());
        ensure(near(s.width, 46.0) && near(s.height, bar_h), || format!("{name}: size {s:?}, expected 46 x {bar_h}"))?;
        ensure(near(p.x, width - 46.0 * slot) && near(p.y, 0.0), || format!("{name}: at {p:?}, expected ({}, 0)", width - 46.0 * slot))?;
    }
    Ok(())
}

/// The one place that uses the testing backend's search API (an internal Slint crate whose API may move).
fn find_by_label(ui: &ProbeWindow, label: &str) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_label(label).find_first()
}

/// P4: TitleBar: the caption buttons are found by accessible label and invoked through their default action;
/// the `WindowChrome` callbacks fire; "Maximize" becomes "Restore" while maximized; with `maximizable = false`
/// no maximize element exists.
fn p4_title_bar() -> Check {
    use std::cell::Cell;
    use std::rc::Rc;

    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let chrome = ui.global::<WindowChrome>();
    let (min, max, close) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    chrome.on_minimize({
        let n = min.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_toggle_maximize({
        let n = max.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_close({
        let n = close.clone();
        move || n.set(n.get() + 1)
    });

    for (label, counter) in [("Minimize", &min), ("Maximize", &max), ("Close", &close)] {
        let button = find_by_label(&ui, label).ok_or_else(|| format!("no element with accessible label {label:?}"))?;
        ensure(button.accessible_label().as_deref() == Some(label), || format!("{label}: wrong accessible label"))?;
        ensure(counter.get() == 0, || format!("{label}: fired before the invoke"))?;
        button.invoke_accessible_default_action();
        ensure(counter.get() == 1, || format!("{label}: default action did not fire its WindowChrome callback"))?;
    }

    chrome.set_maximized(true);
    ensure(find_by_label(&ui, "Restore").is_some(), || "no Restore button while maximized".into())?;
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize still present while maximized".into())?;
    chrome.set_maximized(false);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "no Maximize button after restore".into())?;

    chrome.set_maximizable(false);
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Restore").is_none(), || "Restore exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Minimize").is_some() && find_by_label(&ui, "Close").is_some(), || {
        "Minimize and Close must stay when maximizable is false".into()
    })?;
    chrome.set_maximizable(true);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "Maximize did not come back".into())
}

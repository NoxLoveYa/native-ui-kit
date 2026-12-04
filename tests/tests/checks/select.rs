//! SE1 to SE8: Select (a trigger and a Popover list; the active option takes the real focus).

use super::{Check, Entry, advance, click_at, ensure, find, find_role, key, settle, type_text};
use i_slint_backend_testing::AccessibleRole;
use nuk_tests::ui::{SelectProbe, Theme};
use slint::platform::Key;
use slint::{ComponentHandle, LogicalPosition, SharedString};

pub fn checks() -> Vec<Entry> {
    vec![
        ("SE1", "Down opens with the current option active", se1_open),
        ("SE2", "Down/Up skip disabled options and stop at the ends; Home/End", se2_walk),
        ("SE3", "Enter and Space pick; `selected` fires only on a change", se3_pick),
        ("SE4", "Escape closes; the trigger has the focus", se4_escape),
        ("SE5", "Tab closes and keeps the focus; a second Tab moves on", se5_tab),
        ("SE6", "hover makes an option active; a click picks", se6_pointer),
        ("SE7", "roles, value, expanded; list items selected, index, count", se7_roles),
        ("SE8", "an empty list says so, and Escape and Tab still work", se8_empty),
        ("SE9", "an auto-repeated Enter or Space does not pick in a list opened by the keyboard", se9_repeat),
        ("SE10", "a disabled Select takes neither choose() nor a pick", se10_disabled),
        ("SE11", "pop-up button: the trigger is 28 (small 24) high and a Button's shape; the list rows are 24 high; the current option is a selected item", se11_look),
    ]
}

/// SE11: the trigger has the Button sizes (regular 28, small 24); the list is in the look of a menu, rows 24 high with the
/// concentric radius; the current option is the one `item-selected` says (the check mark column).
fn se11_look() -> Check {
    let ui = probe()?;
    let t = ui.global::<Theme>().get_t();
    let trigger = find(&ui, "Noise model").ok_or("no trigger")?;
    ensure((trigger.size().height - t.size.control).abs() < 0.01, || format!("regular trigger is {} high, expected {}", trigger.size().height, t.size.control))?;
    let small = find(&ui, "Small").ok_or("no small trigger")?;
    ensure((small.size().height - t.size.control_small).abs() < 0.01, || format!("small trigger is {} high, expected {}", small.size().height, t.size.control_small))?;
    ui.set_value("c".into());
    settle();
    ui.invoke_show_list();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show() did not open it".into())?;
    for label in ["Alpha", "Charlie", "Echo"] {
        let row = find(&ui, label).ok_or_else(|| format!("no row {label}"))?;
        ensure((row.size().height - t.size.control_small).abs() < 0.01, || format!("row {label} is {} high, expected {}", row.size().height, t.size.control_small))?;
    }
    let current = find(&ui, "Charlie").ok_or("no Charlie")?;
    ensure(current.accessible_item_selected() == Some(true), || "the current option is not the selected item".into())?;
    let other = find(&ui, "Alpha").ok_or("no Alpha")?;
    ensure(other.accessible_item_selected() == Some(false), || "another option says it is selected".into())
}

fn repeat(ui: &SelectProbe, k: Key) {
    ui.window().dispatch_event(slint::platform::WindowEvent::KeyPressRepeated { text: k.into() });
    settle();
}

/// SE9 (audit AU11): the Enter that opened the list is still down when the list takes the focus, and its auto-repeats
/// must not pick the active option (and so must not close the list); a fresh press does.
fn se9_repeat() -> Check {
    let ui = probe()?;
    ui.invoke_focus_trigger();
    settle();
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_open(), || "setup: Enter did not open the list".into())?;
    repeat(&ui, Key::Return);
    repeat(&ui, Key::Return);
    ensure(ui.get_open() && ui.get_selected_count() == 0, || {
        format!("a held Enter: open {} selected {} x", ui.get_open(), ui.get_selected_count())
    })?;
    repeat(&ui, Key::Space);
    ensure(ui.get_open() && ui.get_selected_count() == 0, || "a held Space picked".into())?;
    type_text(&ui, " ");
    settle();
    ensure(!ui.get_open() && ui.get_selected_count() == 1, || {
        format!("a fresh Space did not pick: open {} selected {} x", ui.get_open(), ui.get_selected_count())
    })
}

/// SE10 (audit review item 10): a Select disabled while its list is open, or asked from code, picks nothing.
fn se10_disabled() -> Check {
    let ui = probe()?;
    ui.set_sel_enabled(false);
    settle();
    ui.invoke_choose_value("c".into());
    settle();
    advance(50);
    ensure(ui.get_selected_count() == 0 && ui.get_value() == "", || {
        format!("choose() on a disabled Select picked: {:?} ({} x)", ui.get_value(), ui.get_selected_count())
    })?;
    ui.set_sel_enabled(true);
    settle();
    open_by_key(&ui)?;
    press(&ui, Key::DownArrow);
    ui.set_sel_enabled(false);
    settle();
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_selected_count() == 0 && ui.get_value() == "", || {
        format!("Enter in a list of a Select disabled meanwhile picked: {:?} ({} x)", ui.get_value(), ui.get_selected_count())
    })?;
    // control: enabled again, choose() picks
    ui.set_sel_enabled(true);
    settle();
    ui.invoke_choose_value("d".into());
    settle();
    advance(50);
    ensure(ui.get_value() == "d" && ui.get_selected_count() == 1, || {
        format!("choose() on an enabled Select: {:?} ({} x)", ui.get_value(), ui.get_selected_count())
    })
}

fn probe() -> Result<SelectProbe, String> {
    let ui = SelectProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// A key and the change handlers that run after it (the walk of the options lands one pass later).
fn press(ui: &SelectProbe, k: Key) {
    key(ui, k);
    settle();
}

/// Open the list from the keyboard and let the focus tick run.
fn open_by_key(ui: &SelectProbe) -> Check {
    ui.invoke_focus_trigger();
    settle();
    ensure(ui.get_trigger_focus(), || "the trigger did not take the focus".into())?;
    press(ui, Key::DownArrow);
    advance(50);
    ensure(ui.get_open(), || "Down did not open the list".into())
}

/// SE1: Down on the trigger opens the list with the current option active; with no current option it is the first
/// enabled one (not the disabled second); a current option that is disabled counts as none.
fn se1_open() -> Check {
    let ui = probe()?;
    ui.set_value("c".into());
    settle();
    open_by_key(&ui)?;
    ensure(ui.get_active() == 2, || format!("active = {}, expected the current option (index 2)", ui.get_active()))?;
    ensure(ui.get_focused_row() == 2, || format!("the focused row is {}, expected 2: the active row takes the real focus", ui.get_focused_row()))?;
    press(&ui, Key::Escape);
    ensure(!ui.get_open(), || "Escape did not close it".into())?;

    ui.set_value("".into());
    settle();
    press(&ui, Key::DownArrow);
    advance(50);
    ensure(ui.get_open() && ui.get_active() == 0, || format!("with no value the active option is {}, expected 0", ui.get_active()))?;
    press(&ui, Key::Escape);

    // a current option that is disabled: the first enabled one
    ui.set_value("b".into());
    settle();
    press(&ui, Key::UpArrow);
    advance(50);
    ensure(ui.get_open() && ui.get_active() == 0, || format!("with a disabled current option the active one is {}, expected 0", ui.get_active()))
}

/// SE2: Down and Up step over the disabled option and stop at the ends (no wrap); Home and End jump.
fn se2_walk() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    ensure(ui.get_active() == 0, || format!("start at {}", ui.get_active()))?;
    let mut seen = Vec::new();
    for _ in 0..5 {
        press(&ui, Key::DownArrow);
        seen.push(ui.get_active());
    }
    ensure(seen == vec![2, 3, 4, 4, 4], || format!("Down walked {seen:?}, expected [2, 3, 4, 4, 4] (skips Bravo, stops at the end)"))?;
    let mut seen = Vec::new();
    for _ in 0..5 {
        press(&ui, Key::UpArrow);
        seen.push(ui.get_active());
    }
    ensure(seen == vec![3, 2, 0, 0, 0], || format!("Up walked {seen:?}, expected [3, 2, 0, 0, 0]"))?;
    press(&ui, Key::End);
    ensure(ui.get_active() == 4, || format!("End -> {}", ui.get_active()))?;
    press(&ui, Key::Home);
    ensure(ui.get_active() == 0, || format!("Home -> {}", ui.get_active()))?;
    advance(50);
    ensure(ui.get_focused_row() == 0, || format!("the focused row is {} after Home", ui.get_focused_row()))
}

/// SE3: Enter picks the active option and closes; `selected` fires once; picking the current value again closes
/// without a callback; Space picks too.
fn se3_pick() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    press(&ui, Key::DownArrow); // Charlie
    press(&ui, Key::Return);
    ensure(!ui.get_open(), || "Enter did not close the list".into())?;
    ensure(ui.get_value() == "c" && ui.get_selected_count() == 1 && ui.get_last_selected() == "c", || {
        format!("value {:?}, selected {} x {:?}", ui.get_value(), ui.get_selected_count(), ui.get_last_selected())
    })?;
    ensure(ui.get_trigger_focus(), || "the focus did not return to the trigger".into())?;
    // open again on the current option and pick it: no change, no callback
    press(&ui, Key::DownArrow);
    advance(50);
    ensure(ui.get_open() && ui.get_active() == 2, || format!("reopened at {}", ui.get_active()))?;
    press(&ui, Key::Return);
    ensure(!ui.get_open() && ui.get_selected_count() == 1, || format!("the same pick called `selected` ({} calls)", ui.get_selected_count()))?;
    // Space picks
    press(&ui, Key::DownArrow);
    advance(50);
    press(&ui, Key::DownArrow); // Delta
    type_text(&ui, " ");
    settle();
    ensure(!ui.get_open() && ui.get_value() == "d" && ui.get_selected_count() == 2, || {
        format!("Space: value {:?}, selected {}", ui.get_value(), ui.get_selected_count())
    })?;
    // choose(): as a click on that option; a disabled or unknown value does nothing, the same value is no change
    ui.invoke_choose_value("e".into());
    settle();
    ensure(ui.get_value() == "e" && ui.get_selected_count() == 3, || format!("choose(e): value {:?}, selected {}", ui.get_value(), ui.get_selected_count()))?;
    for v in ["b", "nope", "e"] {
        ui.invoke_choose_value(v.into());
        settle();
    }
    ensure(ui.get_value() == "e" && ui.get_selected_count() == 3, || {
        format!("choose() of a disabled, unknown or current value changed something: value {:?}, selected {}", ui.get_value(), ui.get_selected_count())
    })
}

/// SE4: Escape closes the list and the trigger has the focus again (Slint gives it back).
fn se4_escape() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    ensure(!ui.get_trigger_focus(), || "the trigger kept the focus while the list is open".into())?;
    press(&ui, Key::Escape);
    ensure(!ui.get_open(), || "Escape did not close it".into())?;
    ensure(ui.get_trigger_focus(), || "the focus did not return to the trigger".into())?;
    ensure(ui.get_selected_count() == 0, || "Escape picked something".into())
}

/// SE5 (owner question 1): Tab closes the list and the focus stays on the trigger; a second Tab moves on to the next
/// control.
fn se5_tab() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    ensure(!ui.get_open(), || "Tab did not close the list".into())?;
    ensure(ui.get_trigger_focus() && !ui.get_after_focus(), || "the focus is not on the trigger after the first Tab".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_after_focus(), || "the second Tab did not move on".into())
}

/// SE6: the pointer. The popup is placed 6 px under the trigger (x 200, y 20 + 32 + 6), and positions inside a popup are
/// relative to it: hover over Delta makes it the active option (and the focus follows), a click picks it.
fn se6_pointer() -> Check {
    let ui = probe()?;
    ui.invoke_show_list();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show() did not open it".into())?;
    let delta = find(&ui, "Delta").ok_or("no Delta row in the accessibility tree")?;
    let (p, s) = (delta.absolute_position(), delta.size());
    let (x, y) = (200.0 + p.x + s.width / 2.0, 58.0 + p.y + s.height / 2.0);
    ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    settle();
    ensure(ui.get_active() == 3, || format!("hover over Delta: active = {}, expected 3", ui.get_active()))?;
    ensure(ui.get_focused_row() == 3, || format!("hover did not move the focus: row {}", ui.get_focused_row()))?;
    // a hover over the disabled option does nothing
    let bravo = find(&ui, "Bravo").ok_or("no Bravo row")?;
    let (p, s) = (bravo.absolute_position(), bravo.size());
    ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved {
        position: LogicalPosition::new(200.0 + p.x + s.width / 2.0, 58.0 + p.y + s.height / 2.0),
    });
    settle();
    ensure(ui.get_active() == 3, || format!("hover over a disabled option changed the active one to {}", ui.get_active()))?;
    click_at(&ui, x, y);
    settle();
    ensure(!ui.get_open() && ui.get_value() == "d" && ui.get_selected_count() == 1, || {
        format!("click: open {}, value {:?}, selected {}", ui.get_open(), ui.get_value(), ui.get_selected_count())
    })?;
    // the trigger click toggles
    let trigger = find(&ui, "Noise model").ok_or("no trigger")?;
    trigger.mock_single_click(slint::platform::PointerEventButton::Left);
    settle();
    ensure(ui.get_open(), || "a click on the trigger did not open the list".into())
}

/// SE7: the trigger is a combobox with its label, the current label as value, `expandable` and `expanded`; the list is
/// a list; the options are list items with `item-selected`, index and count, disabled one with its reason.
fn se7_roles() -> Check {
    let ui = probe()?;
    ui.set_value("c".into());
    settle();
    let trigger = find_role(&ui, AccessibleRole::Combobox).ok_or("no combobox")?;
    ensure(trigger.accessible_label().as_deref() == Some("Noise model"), || format!("label {:?}", trigger.accessible_label()))?;
    ensure(trigger.accessible_value().as_deref() == Some("Charlie"), || format!("value {:?}", trigger.accessible_value()))?;
    ensure(trigger.accessible_expandable() == Some(true) && trigger.accessible_expanded() == Some(false), || "expandable / expanded before open".into())?;
    // the expand action opens it
    trigger.invoke_accessible_expand_action();
    settle();
    advance(50);
    ensure(ui.get_open(), || "the expand action did not open the list".into())?;
    let trigger = find_role(&ui, AccessibleRole::Combobox).ok_or("no combobox while open")?;
    ensure(trigger.accessible_expanded() == Some(true), || "expanded is not true while open".into())?;
    let list = find_role(&ui, AccessibleRole::List).ok_or("no list")?;
    ensure(list.accessible_label().as_deref() == Some("Noise model"), || format!("list label {:?}", list.accessible_label()))?;
    let mut count = 0;
    for (i, (label, selected, enabled)) in [("Alpha", false, true), ("Bravo", false, false), ("Charlie", true, true), ("Delta", false, true), ("Echo", false, true)].iter().enumerate() {
        let row = find(&ui, label).ok_or_else(|| format!("no row {label}"))?;
        ensure(row.accessible_role() == Some(AccessibleRole::ListItem), || format!("{label}: role {:?}", row.accessible_role()))?;
        ensure(row.accessible_item_selectable() == Some(true) && row.accessible_item_selected() == Some(*selected), || {
            format!("{label}: selectable {:?} selected {:?}", row.accessible_item_selectable(), row.accessible_item_selected())
        })?;
        ensure(row.accessible_item_index() == Some(i) && row.accessible_item_count() == Some(5), || {
            format!("{label}: index {:?} count {:?}", row.accessible_item_index(), row.accessible_item_count())
        })?;
        ensure(row.accessible_enabled() == Some(*enabled), || format!("{label}: enabled {:?}", row.accessible_enabled()))?;
        count += 1;
    }
    ensure(count == 5, || "rows".into())?;
    let bravo = find(&ui, "Bravo").ok_or("no Bravo")?;
    ensure(bravo.accessible_description().as_deref() == Some("Not available now"), || format!("reason {:?}", bravo.accessible_description()))
}

/// SE8: an empty list says "Nothing to choose from.", Escape closes it and Tab closes it.
fn se8_empty() -> Check {
    let ui = probe()?;
    ui.invoke_show_empty();
    settle();
    advance(50);
    ensure(ui.get_empty_open(), || "the empty select did not open".into())?;
    ensure(find(&ui, "Nothing to choose from.").is_some(), || "no empty text".into())?;
    ensure(find_role(&ui, AccessibleRole::ListItem).is_none(), || "an empty list has rows".into())?;
    press(&ui, Key::Tab);
    ensure(!ui.get_empty_open(), || "Tab did not close the empty list".into())?;
    ui.invoke_show_empty();
    settle();
    advance(50);
    press(&ui, Key::Escape);
    ensure(!ui.get_empty_open(), || "Escape did not close the empty list".into())?;
    // the options of the first select become empty: the same text
    ui.set_none(true);
    settle();
    ui.invoke_show_list();
    settle();
    advance(50);
    ensure(ui.get_open() && find(&ui, "Nothing to choose from.").is_some(), || "an emptied list does not say so".into())?;
    let _: SharedString = ui.get_value();
    Ok(())
}

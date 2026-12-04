//! TF1 to TF7: TextField. SR1 to SR3: SearchField (HIG redesign WP2).

use super::{Check, Entry, ensure, find, key, settle, type_text};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{SearchProbe, TextFieldProbe};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};

pub fn checks() -> Vec<Entry> {
    vec![
        ("TF1", "typed characters change text and call edited", tf1_typing),
        ("TF2", "Enter calls accepted", tf2_accepted),
        ("TF3", "Escape clears with clear-on-escape and is accepted; otherwise it bubbles", tf3_escape),
        ("TF4", "role text-input, name, placeholder, description is the error or the hint, read-only", tf4_a11y),
        ("TF5", "KitFocus.text-editing follows the focus", tf5_text_editing),
        ("TF6", "a read-only or disabled field ignores the set-value accessibility action", tf6_set_value_guard),
        ("TF7", "a field is as tall as a Button of its size: 28 regular, 24 small", tf7_sizes),
        ("SR1", "the Clear button shows only with text; a click clears, calls edited(\"\") and keeps the focus in the field", sr1_clear),
        ("SR2", "Escape clears first and is accepted; with no text it goes on to the parent", sr2_escape),
        ("SR3", "edited per keystroke; role text-input named Search; Clear is a button and no Tab stop", sr3_edited_and_a11y),
    ]
}

/// TF7.
fn tf7_sizes() -> Check {
    let ui = probe()?;
    let regular = find(&ui, "Search settings").ok_or("no field named Search settings")?;
    let small = find(&ui, "Small field").ok_or("no field named Small field")?;
    ensure(regular.size().height == 28.0 && small.size().height == 24.0, || format!("heights {} / {}", regular.size().height, small.size().height))
}

fn search_probe() -> Result<SearchProbe, String> {
    let ui = SearchProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn search_focused(ui: &SearchProbe) -> Result<(), String> {
    ui.invoke_focus_search();
    settle();
    ensure(ui.get_search_focus(), || "the search field did not take the focus".into())
}

/// SR1: no Clear button while the text is empty; one while it is not; a click empties the text, says so with `edited("")`, and the focus
/// stays in the field (it goes back there after the click).
fn sr1_clear() -> Check {
    let ui = search_probe()?;
    ensure(find(&ui, "Clear").is_none() && !ui.get_clear_shown(), || "a Clear button on an empty field".into())?;
    search_focused(&ui)?;
    type_text(&ui, "abc");
    ensure(ui.get_clear_shown(), || "no Clear button with text".into())?;
    let clear = find(&ui, "Clear").ok_or("no Clear button once there is text")?;
    ensure(clear.accessible_role() == Some(testing::AccessibleRole::Button), || format!("Clear role {:?}", clear.accessible_role()))?;
    ui.invoke_focus_button();
    settle();
    clear.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_query().is_empty(), || format!("the text after Clear: {:?}", ui.get_query()))?;
    ensure(ui.get_edits() == 4 && ui.get_last_edited().is_empty(), || format!("edited(\"\") expected: edits {} last {:?}", ui.get_edits(), ui.get_last_edited()))?;
    ensure(ui.get_search_focus(), || "the focus did not go back to the field".into())?;
    ensure(find(&ui, "Clear").is_none(), || "the Clear button stayed on an empty field".into())?;
    // the default action (a screen reader) does the same
    type_text(&ui, "x");
    find(&ui, "Clear").ok_or("no Clear button")?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_query().is_empty(), || "the default action did not clear".into())
}

/// SR2: Escape clears and does not reach the parent; Escape with no text does.
fn sr2_escape() -> Check {
    let ui = search_probe()?;
    search_focused(&ui)?;
    type_text(&ui, "abc");
    key(&ui, Key::Escape);
    ensure(ui.get_query().is_empty() && ui.get_escapes() == 0, || format!("Escape: text {:?}, {} escapes reached the parent", ui.get_query(), ui.get_escapes()))?;
    ensure(ui.get_last_edited().is_empty() && ui.get_edits() == 4, || format!("edited(\"\") expected: edits {} last {:?}", ui.get_edits(), ui.get_last_edited()))?;
    key(&ui, Key::Escape);
    ensure(ui.get_escapes() == 1, || format!("an Escape with no text should bubble: {}", ui.get_escapes()))
}

/// SR3: `edited` once per key; the field is a text-input named by `label`; Tab goes from the field to the next control (Clear is no stop);
/// Enter calls `accepted`.
fn sr3_edited_and_a11y() -> Check {
    let ui = search_probe()?;
    let f = find(&ui, "Search settings").ok_or("no field named Search settings")?;
    ensure(f.accessible_role() == Some(testing::AccessibleRole::TextInput), || format!("role {:?}", f.accessible_role()))?;
    ensure(f.accessible_placeholder_text().as_deref() == Some("Search"), || format!("placeholder {:?}", f.accessible_placeholder_text()))?;
    search_focused(&ui)?;
    for (n, c) in ["a", "b", "c"].into_iter().enumerate() {
        type_text(&ui, c);
        ensure(ui.get_edits() == n as i32 + 1, || format!("after {c:?}: {} edits", ui.get_edits()))?;
    }
    ensure(ui.get_query() == "abc" && ui.get_last_edited() == "abc", || format!("text {:?} last {:?}", ui.get_query(), ui.get_last_edited()))?;
    key(&ui, Key::Return);
    ensure(ui.get_accepts() == 1 && ui.get_last_accepted() == "abc", || format!("accepts {} last {:?}", ui.get_accepts(), ui.get_last_accepted()))?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_btn_focus() && !ui.get_search_focus(), || "Tab from the field did not go to the button (Clear is a Tab stop?)".into())?;
    // a disabled field shows no Clear button
    ui.set_field_enabled(false);
    settle();
    ensure(!ui.get_clear_shown() && find(&ui, "Clear").is_none(), || "a disabled field shows its Clear button".into())
}

/// TF6 (audit AU9): set-value is the screen reader's way to type; a read-only or disabled field must refuse it as typing does.
fn tf6_set_value_guard() -> Check {
    let ui = probe()?;
    for (label, was) in [("Notes", "fixed"), ("Frozen", "frozen")] {
        let f = find(&ui, label).ok_or_else(|| format!("no field named {label}"))?;
        ensure(f.accessible_value().as_deref() == Some(was), || format!("{label}: setup value {:?}", f.accessible_value()))?;
        f.set_accessible_value("changed by a screen reader");
        settle();
        let now = find(&ui, label).ok_or_else(|| format!("no field named {label}"))?.accessible_value();
        ensure(now.as_deref() == Some(was), || format!("{label} changed through set-value: {was:?} -> {now:?}"))?;
    }
    // and an editable field still takes it, and says so
    let f1 = find(&ui, "Search settings").ok_or("no field named Search settings")?;
    f1.set_accessible_value("ok");
    settle();
    ensure(ui.get_search() == "ok" && ui.get_edits() == 1, || format!("set-value on an editable field: {:?}, {} edits", ui.get_search(), ui.get_edits()))
}

fn probe() -> Result<TextFieldProbe, String> {
    let ui = TextFieldProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn focused(ui: &TextFieldProbe) -> Result<(), String> {
    ui.invoke_focus_search();
    settle();
    ensure(ui.get_search_focus(), || "the search field did not take the focus".into())
}

/// TF1.
fn tf1_typing() -> Check {
    let ui = probe()?;
    focused(&ui)?;
    type_text(&ui, "abc");
    ensure(ui.get_search() == "abc", || format!("text {:?}", ui.get_search()))?;
    ensure(ui.get_edits() == 3 && ui.get_last_edited() == "abc", || format!("edits {} last {:?}", ui.get_edits(), ui.get_last_edited()))?;
    key(&ui, Key::Backspace);
    ensure(ui.get_search() == "ab" && ui.get_edits() == 4, || format!("after Backspace: {:?} edits {}", ui.get_search(), ui.get_edits()))
}

/// TF2.
fn tf2_accepted() -> Check {
    let ui = probe()?;
    focused(&ui)?;
    type_text(&ui, "abc");
    key(&ui, Key::Return);
    ensure(ui.get_accepts() == 1 && ui.get_last_accepted() == "abc", || format!("accepts {} last {:?}", ui.get_accepts(), ui.get_last_accepted()))
}

/// TF3: with `clear-on-escape` and text, Escape clears and does not reach the parent; with no text it does. A field
/// without the option never takes the key.
fn tf3_escape() -> Check {
    let ui = probe()?;
    focused(&ui)?;
    type_text(&ui, "abc");
    key(&ui, Key::Escape);
    ensure(ui.get_search().is_empty(), || format!("Escape did not clear: {:?}", ui.get_search()))?;
    ensure(ui.get_last_edited().is_empty() && ui.get_edits() == 4, || format!("edited(\"\") expected: edits {} last {:?}", ui.get_edits(), ui.get_last_edited()))?;
    ensure(ui.get_escapes() == 0, || "the cleared Escape bubbled".into())?;
    key(&ui, Key::Escape);
    ensure(ui.get_escapes() == 1, || format!("an Escape with no text should bubble: {}", ui.get_escapes()))?;

    ui.invoke_focus_name();
    settle();
    type_text(&ui, "xy");
    key(&ui, Key::Escape);
    ensure(ui.get_name() == "xy", || format!("a field without clear-on-escape cleared: {:?}", ui.get_name()))?;
    ensure(ui.get_escapes() == 2, || format!("Escape should bubble from a plain field: {}", ui.get_escapes()))
}

/// TF4.
fn tf4_a11y() -> Check {
    let ui = probe()?;
    let f1 = find(&ui, "Search settings").ok_or("no field named Search settings")?;
    ensure(f1.accessible_role() == Some(testing::AccessibleRole::TextInput), || format!("role {:?}", f1.accessible_role()))?;
    ensure(f1.accessible_placeholder_text().as_deref() == Some("Search"), || format!("placeholder {:?}", f1.accessible_placeholder_text()))?;
    focused(&ui)?;
    type_text(&ui, "abc");
    ensure(f1.accessible_value().as_deref() == Some("abc"), || format!("value {:?}", f1.accessible_value()))?;
    f1.set_accessible_value("set from outside");
    settle();
    ensure(ui.get_search() == "set from outside", || format!("set-value: {:?}", ui.get_search()))?;

    let f2 = find(&ui, "Preset name").ok_or("no field named Preset name")?;
    ensure(f2.accessible_description().as_deref() == Some("Name already used"), || format!("error as description: {:?}", f2.accessible_description()))?;
    let f3 = find(&ui, "Notes").ok_or("no field named Notes")?;
    ensure(f3.accessible_description().as_deref() == Some("Optional"), || format!("hint as description: {:?}", f3.accessible_description()))?;
    ensure(f3.accessible_read_only() == Some(true), || "read-only".into())?;
    ensure(f1.accessible_read_only() != Some(true), || "the search field is read-only".into())
}

/// TF5: Ctrl+Z belongs to the field while it is focused; any other focus clears the flag.
fn tf5_text_editing() -> Check {
    let ui = probe()?;
    ensure(!ui.get_editing(), || "editing before any focus".into())?;
    focused(&ui)?;
    ensure(ui.get_editing(), || "no editing flag while the field has the focus".into())?;
    ui.invoke_focus_button();
    settle();
    ensure(!ui.get_editing(), || "the flag stayed after the focus left the field".into())?;
    ui.invoke_focus_name();
    settle();
    ensure(ui.get_editing(), || "the second field did not set the flag".into())?;

    // field to field: the handoff leaves exactly one editor, so the flag stays set whichever handler runs first
    ui.invoke_focus_search();
    settle();
    ensure(ui.get_editing() && ui.get_editors() == 1, || format!("field to field: editing {}, editors {}", ui.get_editing(), ui.get_editors()))?;
    ui.invoke_focus_name();
    settle();
    ensure(ui.get_editing() && ui.get_editors() == 1, || format!("field to field, back: editing {}, editors {}", ui.get_editing(), ui.get_editors()))?;
    // the same turn many times over, without settling in between
    for _ in 0..3 {
        ui.invoke_focus_search();
        ui.invoke_focus_name();
    }
    settle();
    ensure(ui.get_editing() && ui.get_editors() == 1, || format!("quick handoffs: editing {}, editors {}", ui.get_editing(), ui.get_editors()))?;
    ui.invoke_focus_button();
    settle();
    ensure(!ui.get_editing() && ui.get_editors() == 0, || format!("field to button: editing {}, editors {}", ui.get_editing(), ui.get_editors()))
}

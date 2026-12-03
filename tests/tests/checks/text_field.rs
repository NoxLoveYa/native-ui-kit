//! TF1 to TF5: TextField.

use super::{Check, Entry, ensure, find, key, settle, type_text};
use i_slint_backend_testing as testing;
use nuk_tests::ui::TextFieldProbe;
use slint::ComponentHandle;
use slint::platform::Key;

pub fn checks() -> Vec<Entry> {
    vec![
        ("TF1", "typed characters change text and call edited", tf1_typing),
        ("TF2", "Enter calls accepted", tf2_accepted),
        ("TF3", "Escape clears with clear-on-escape and is accepted; otherwise it bubbles", tf3_escape),
        ("TF4", "role text-input, name, placeholder, description is the error or the hint, read-only", tf4_a11y),
        ("TF5", "KitFocus.text-editing follows the focus", tf5_text_editing),
        ("TF6", "a read-only or disabled field ignores the set-value accessibility action", tf6_set_value_guard),
    ]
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

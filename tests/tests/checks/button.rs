//! B1 to B5: Button.

use super::{Check, Entry, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::ButtonProbe;
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};

pub fn checks() -> Vec<Entry> {
    vec![
        ("B1", "a click calls clicked once", b1_click),
        ("B2", "Enter clicks on press, Space on release", b2_keys),
        ("B3", "disabled: no callback, not reached by Tab, not enabled", b3_disabled),
        ("B4", "role button, name from text, label overrides, default action", b4_a11y),
        ("B5", "toggle flips checked and accessible-checked", b5_toggle),
    ]
}

fn probe() -> Result<ButtonProbe, String> {
    let ui = ButtonProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// B1: a mouse click on the button calls `clicked` once; a press without a release does not.
fn b1_click() -> Check {
    let ui = probe()?;
    let save = find(&ui, "Save").ok_or("no Save button")?;
    save.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_clicks() == 1, || format!("clicks = {}", ui.get_clicks()))?;
    ensure(ui.get_plain_focus() && !ui.get_plain_visible(), || "a click focuses without the ring".into())?;
    let (x, y) = super::centre(&save);
    let position = slint::LogicalPosition::new(x, y);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    ensure(ui.get_clicks() == 1, || "clicked fired on press".into())?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    ensure(ui.get_clicks() == 2, || "clicked did not fire on release".into())
}

/// B2: Enter clicks when it goes down; Space only when it comes up.
fn b2_keys() -> Check {
    let ui = probe()?;
    ui.invoke_focus_plain();
    settle();
    ensure(ui.get_plain_focus(), || "the button did not take the focus".into())?;

    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Return.into() });
    ensure(ui.get_clicks() == 1, || format!("Enter down: clicks = {}", ui.get_clicks()))?;
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Return.into() });
    ensure(ui.get_clicks() == 1, || "Enter up clicked again".into())?;
    // a held Enter: the auto-repeats do not click again (they would confirm a Dialog that the first click opened)
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Return.into() });
    ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: Key::Return.into() });
    ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: Key::Return.into() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Return.into() });
    ensure(ui.get_clicks() == 2, || format!("a held Enter: clicks = {}, expected 2 (one per press, none per repeat)", ui.get_clicks()))?;

    ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    ensure(ui.get_clicks() == 2, || "Space down clicked".into())?;
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
    ensure(ui.get_clicks() == 3, || format!("Space up: clicks = {}", ui.get_clicks()))?;

    // a key press shows the ring
    ensure(ui.get_plain_visible(), || "keys did not show the ring".into())
}

/// B3: a disabled button gets no click, no key, and Tab skips it; the accessibility tree says so.
fn b3_disabled() -> Check {
    let ui = probe()?;
    let dis = find(&ui, "Disabled").ok_or("no Disabled button")?;
    ensure(dis.accessible_enabled() == Some(false), || format!("accessible-enabled {:?}", dis.accessible_enabled()))?;
    dis.mock_single_click(PointerEventButton::Left);
    dis.invoke_accessible_default_action();
    settle();
    ensure(ui.get_disabled_clicks() == 0, || "a disabled button was clicked".into())?;
    ensure(!ui.get_disabled_focus(), || "a click focused a disabled button".into())?;

    ui.invoke_focus_plain();
    settle();
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_disabled_focus(), || "Tab reached the disabled button".into())?;
    ensure(ui.get_toggle_focus(), || "Tab did not skip to the next enabled button".into())
}

/// B4: the role is button; the name is the text, or `label` when it is set; an icon-only button has the label; the
/// description is the tooltip; the default action clicks.
fn b4_a11y() -> Check {
    let ui = probe()?;
    let save = find(&ui, "Save").ok_or("no element named Save")?;
    ensure(save.accessible_role() == Some(testing::AccessibleRole::Button), || format!("role {:?}", save.accessible_role()))?;
    ensure(find(&ui, "Visible text").is_none(), || "the text is the name even though label is set".into())?;
    let named = find(&ui, "Spoken name").ok_or("label does not override the text")?;
    ensure(named.accessible_description().as_deref() == Some("A hint"), || format!("description {:?}", named.accessible_description()))?;
    let icon = find(&ui, "Add").ok_or("no icon-only button named Add")?;
    ensure(icon.accessible_role() == Some(testing::AccessibleRole::Button), || "icon-only role".into())?;

    save.invoke_accessible_default_action();
    ensure(ui.get_clicks() == 1, || "the default action did not click".into())?;
    icon.invoke_accessible_default_action();
    ensure(ui.get_icon_clicks() == 1, || "the icon button's default action did not click".into())
}

/// B5: a toggle flips `checked` before it calls `clicked`, and says so to the accessibility tree.
fn b5_toggle() -> Check {
    let ui = probe()?;
    let tog = find(&ui, "Preview").ok_or("no Preview button")?;
    ensure(tog.accessible_checkable() == Some(true), || "a toggle is checkable".into())?;
    ensure(tog.accessible_checked() == Some(false), || "starts unchecked".into())?;
    tog.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_toggled() && ui.get_toggle_clicks() == 1, || format!("toggled {} clicks {}", ui.get_toggled(), ui.get_toggle_clicks()))?;
    ensure(tog.accessible_checked() == Some(true), || "accessible-checked did not follow".into())?;
    tog.invoke_accessible_default_action();
    ensure(!ui.get_toggled() && tog.accessible_checked() == Some(false), || "the default action did not flip it back".into())?;
    let plain = find(&ui, "Save").ok_or("no Save button")?;
    ensure(plain.accessible_checkable() == Some(false), || "a plain button is not checkable".into())
}

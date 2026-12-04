//! B1 to B5: Button.

use super::{Check, Entry, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::ButtonProbe;
use slint::{ComponentHandle, Model};
use slint::platform::{Key, PointerEventButton, WindowEvent};

pub fn checks() -> Vec<Entry> {
    vec![
        ("B1", "a click calls clicked once", b1_click),
        ("B2", "Enter clicks on press, Space on release", b2_keys),
        ("B3", "disabled: no callback, not reached by Tab, not enabled", b3_disabled),
        ("B4", "role button, name from text, label overrides, default action", b4_a11y),
        ("B5", "toggle flips checked and accessible-checked", b5_toggle),
        ("B6", "shape by height: rounded up to the regular size, a capsule from radius.capsule-from", b6_shape),
        ("B7", "mini, small, regular, large and xl heights come from the tokens", b7_sizes),
    ]
}

/// The probe with a store attached, so a check can change the tokens.
fn themed_probe() -> Result<(ButtonProbe, nuk::theme::ThemeStore), String> {
    let store = crate::store()?;
    let ui = ButtonProbe::new().map_err(|e| e.to_string())?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok((ui, store))
}

fn radii(ui: &ButtonProbe) -> Vec<f32> {
    ui.get_radii().iter().collect()
}

fn heights(ui: &ButtonProbe) -> Vec<f32> {
    ui.get_heights().iter().collect()
}

/// B6: the shape follows the height. Mini (20), small (24) and regular (28) are rounded rectangles scaled from
/// `radius.control` (7 at 28: 5, 6, 7), large (34) and extra large (44) are capsules (`radius.capsule-from` is 34). A theme
/// can make every control a capsule (`capsule-from: 0`) or none (`999`).
fn b6_shape() -> Check {
    let (ui, store) = themed_probe()?;
    let r = radii(&ui);
    ensure(r == [5.0, 6.0, 7.0, 17.0, 22.0], || format!("radii {r:?}, expected [5, 6, 7, 17, 22]"))?;

    let all = store.add_theme_json("caps", r#"{ "name": "Caps", "mode": "dark", "kit": { "radius": { "capsule-from": 0 } } }"#);
    store.select(&all).map_err(|e| e.to_string())?;
    settle();
    let r = radii(&ui);
    ensure(r == [10.0, 12.0, 14.0, 17.0, 22.0], || format!("capsule-from 0: radii {r:?}, expected a capsule each [10, 12, 14, 17, 22]"))?;

    let none = store.add_theme_json("rects", r#"{ "name": "Rects", "mode": "dark", "kit": { "radius": { "capsule-from": 999 } } }"#);
    store.select(&none).map_err(|e| e.to_string())?;
    settle();
    let r = radii(&ui);
    ensure(r == [5.0, 6.0, 7.0, 8.5, 11.0], || format!("capsule-from 999: radii {r:?}, expected the scaled rectangles [5, 6, 7, 8.5, 11]"))
}

/// B7: the five sizes are 20, 24, 28, 34 and 44 px, read from `size.control-mini`, `-small`, `control`, `-large` and `-xl`.
fn b7_sizes() -> Check {
    let (ui, store) = themed_probe()?;
    let h = heights(&ui);
    ensure(h == [20.0, 24.0, 28.0, 34.0, 44.0], || format!("heights {h:?}, expected [20, 24, 28, 34, 44]"))?;
    let big = store.add_theme_json(
        "big",
        r#"{ "name": "Big", "mode": "dark", "kit": { "size": { "control-mini": 22, "control-small": 26, "control": 32, "control-large": 40, "control-xl": 50 } } }"#,
    );
    store.select(&big).map_err(|e| e.to_string())?;
    settle();
    let h = heights(&ui);
    ensure(h == [22.0, 26.0, 32.0, 40.0, 50.0], || format!("a theme's sizes: heights {h:?}"))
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

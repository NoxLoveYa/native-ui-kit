//! CF1 to CF10: the ColorField (phase-4-themes-editor.md section 10.2): a trigger button and a Popover with a hex field,
//! an SV area, hue and alpha sliders and presets. CF9 records the [U] of F7 (what `hsv()` takes and `to-hsv()` gives).
//!
//! The probe has the field at (16, 16), 28 px high, so the popup starts at (16, 50): positions inside a popup are
//! relative to it, as in the Select checks. Tab order inside the panel: hex field, Was, Now, SV area, hue, alpha, then
//! the presets.

use super::{Check, Entry, advance, click_at, color, ensure, find, find_role, key, settle, type_text};
use i_slint_backend_testing::AccessibleRole;
use nuk::color::ColorTarget;
use nuk_tests::ui::ColorFieldProbe;
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{Color, LogicalPosition};

pub fn checks() -> Vec<Entry> {
    vec![
        ("CF1", "trigger: button, label with the hex, expandable; Enter opens; the panel is a group with the label", cf1_trigger),
        ("CF2", "hex: a full #rrggbb is live; Enter commits, closes, focus back; a bad text shows the error", cf2_hex),
        ("CF3", "without wire_color(): typed hex is refused with the error; presets and the SV keys still work", cf3_unwired),
        ("CF4", "SV area: arrows 1 % (Shift 10 %), one committed per key, value text, hue survives black", cf4_sv_keys),
        ("CF5", "hue and alpha sliders: role, value text, keys, Home/End; no alpha slider with alpha off", cf5_sliders),
        ("CF6", "a drag on the SV area changes the colour live; committed once on release", cf6_drag),
        ("CF7", "presets: a click sets and commits; Was restores the value at open", cf7_presets),
        ("CF8", "Escape closes without applying typed text; focus back; a disabled field neither takes focus nor opens", cf8_escape),
        ("CF9", "F7: hsv() takes degrees and 0..1, to-hsv() gives degrees and 0..1", cf9_hsv_ranges),
        ("CF10", "alpha off: a translucent value keeps its alpha when the hue or the brightness moves (the alpha is only hidden)", cf10_alpha_off_keeps_alpha),
        ("CF11", "the trigger is a 28 px bordered button, as tall as a regular Button", cf11_trigger_size),
    ]
}

/// CF11 (HIG redesign WP2): the trigger is the regular size, 28 px (`size.control`), whatever the alpha.
fn cf11_trigger_size() -> Check {
    let ui = probe()?;
    let t = find(&ui, "Accent: #2ee6d6").ok_or("no trigger labelled \"Accent: #2ee6d6\"")?;
    ensure(t.size().height == 28.0, || format!("the trigger is {} px high", t.size().height))?;
    ui.set_alpha(false);
    settle();
    let t = find(&ui, "Accent: #2ee6d6").ok_or("no trigger")?;
    ensure(t.size().height == 28.0, || format!("with alpha off the trigger is {} px high", t.size().height))
}

fn probe_with(wired: bool) -> Result<ColorFieldProbe, String> {
    let ui = ColorFieldProbe::new().map_err(|e| e.to_string())?;
    if wired {
        ui.wire_color();
    }
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn probe() -> Result<ColorFieldProbe, String> {
    probe_with(true)
}

fn press(ui: &ColorFieldProbe, k: Key) {
    key(ui, k);
    settle();
}

fn tabs(ui: &ColorFieldProbe, n: usize) {
    for _ in 0..n {
        press(ui, Key::Tab);
    }
}

fn shifted(ui: &ColorFieldProbe, k: Key) {
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
    key(ui, k);
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
    settle();
}

/// Focus the trigger and open the panel with Enter; let the popup's timers run.
fn open_by_key(ui: &ColorFieldProbe) -> Check {
    ui.invoke_focus_field();
    settle();
    ensure(ui.get_field_focus(), || "the trigger did not take the focus".into())?;
    press(ui, Key::Return);
    advance(50);
    ensure(ui.get_open(), || "Enter on the trigger did not open the panel".into())
}

/// The window position of the centre of an element of the panel (popup-relative position + the popup's origin).
fn at(ui: &ColorFieldProbe, label: &str, fx: f32, fy: f32) -> Result<(f32, f32), String> {
    let e = find(ui, label).ok_or_else(|| format!("no element labelled {label:?}"))?;
    let (p, s) = (e.absolute_position(), e.size());
    // The popup sits below the 28 px trigger (`size.control`, as in v1; WP1 had made it 24 and the offset 46): window y = 16 + 28 + the gap.
    Ok((16.0 + p.x + s.width * fx, 50.0 + p.y + s.height * fy))
}

fn value_of(ui: &ColorFieldProbe, label: &str) -> Result<String, String> {
    let e = find(ui, label).ok_or_else(|| format!("no element labelled {label:?}"))?;
    Ok(e.accessible_value().map(|v| v.to_string()).unwrap_or_default())
}

fn rgba(c: Color) -> (u8, u8, u8, u8) {
    (c.red(), c.green(), c.blue(), c.alpha())
}

/// CF1: the trigger is a button named "Accent: #2ee6d6", expandable; Enter opens the panel, which is a group named
/// "Accent"; the trigger says it is expanded; Escape closes; a translucent value adds the alpha to the name.
fn cf1_trigger() -> Check {
    let ui = probe()?;
    let t = find(&ui, "Accent: #2ee6d6").ok_or("no trigger labelled \"Accent: #2ee6d6\"")?;
    ensure(t.accessible_role() == Some(AccessibleRole::Button), || format!("role {:?}", t.accessible_role()))?;
    ensure(t.accessible_expandable() == Some(true) && t.accessible_expanded() == Some(false), || {
        format!("expandable {:?} expanded {:?}", t.accessible_expandable(), t.accessible_expanded())
    })?;
    ensure(find_role(&ui, AccessibleRole::Groupbox).is_none(), || "the panel exists before it is opened".into())?;

    open_by_key(&ui)?;
    let t = find(&ui, "Accent: #2ee6d6").ok_or("the trigger lost its name while open")?;
    ensure(t.accessible_expanded() == Some(true), || "expanded is not true while open".into())?;
    let panel = find_role(&ui, AccessibleRole::Groupbox).ok_or("no panel group")?;
    ensure(panel.accessible_label().as_deref() == Some("Accent"), || format!("panel label {:?}", panel.accessible_label()))?;
    ensure(!ui.get_field_focus(), || "the trigger kept the focus while the panel is open".into())?;
    // the first Tab lands in the hex field (it holds the value's text)
    press(&ui, Key::Tab);
    ensure(ui.get_hex_text() == "#2ee6d6", || format!("hex text {:?}", ui.get_hex_text()))?;
    press(&ui, Key::Escape);
    ensure(!ui.get_open() && ui.get_field_focus(), || "Escape did not close and give the focus back".into())?;

    // a translucent value: the alpha is in the name (alpha on) and not (alpha off)
    ui.set_value(color(0x2ee6d680));
    settle();
    ensure(find(&ui, "Accent: #2ee6d680, alpha 50 %").is_some(), || "no trigger labelled \"Accent: #2ee6d680, alpha 50 %\"".into())?;
    ui.set_alpha(false);
    settle();
    ensure(find(&ui, "Accent: #2ee6d6").is_some(), || "with alpha off the name still has the alpha".into())?;
    // a disabled one says so
    ui.set_alpha(true);
    ui.set_field_enabled(false);
    settle();
    let t = find(&ui, "Accent: #2ee6d680, alpha 50 %").ok_or("no trigger while disabled")?;
    ensure(t.accessible_enabled() == Some(false), || "a disabled trigger is enabled".into())
}

/// CF2: with the glue: a full `#rrggbb` applies while typing (`edited`, no `committed`); Enter commits once, closes the
/// panel and the focus is back on the trigger; `zz` and Enter keeps the panel open with the error as the field's
/// description and calls nothing.
fn cf2_hex() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    type_text(&ui, "#ff88");
    settle();
    ensure(ui.get_edits() == 0, || format!("a partial text applied: {} edits", ui.get_edits()))?;
    type_text(&ui, "00");
    settle();
    ensure(ui.get_edits() == 1 && ui.get_last_edited() == color(0xff8800ff), || {
        format!("typing #ff8800: {} edits, last {:?}", ui.get_edits(), rgba(ui.get_last_edited()))
    })?;
    ensure(ui.get_value() == color(0xff8800ff) && ui.get_commits() == 0, || format!("live: value {:?}, {} commits", rgba(ui.get_value()), ui.get_commits()))?;
    ensure(ui.get_hex_text() == "#ff8800", || format!("the typed text was rewritten to {:?}", ui.get_hex_text()))?;
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_commits() == 1 && ui.get_last_committed() == color(0xff8800ff), || {
        format!("Enter: {} commits, last {:?}", ui.get_commits(), rgba(ui.get_last_committed()))
    })?;
    ensure(!ui.get_open(), || "Enter did not close the panel".into())?;
    ensure(ui.get_field_focus(), || "the focus did not return to the trigger".into())?;
    ensure(ui.get_edits() == 1, || format!("Enter edited again: {} edits", ui.get_edits()))?;

    // a short form waits for Enter; the alpha form is applied with its alpha
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    type_text(&ui, "#0f0");
    settle();
    ensure(ui.get_value() == color(0xff8800ff), || "a short form applied before Enter".into())?;
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_value() == color(0x00ff00ff) && ui.get_commits() == 2 && !ui.get_open(), || {
        format!("#0f0 + Enter: {:?}, {} commits, open {}", rgba(ui.get_value()), ui.get_commits(), ui.get_open())
    })?;
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    type_text(&ui, "#11223380");
    settle();
    ensure(ui.get_value() == color(0x11223380), || format!("#11223380 typed: {:?}", rgba(ui.get_value())))?;
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_commits() == 3 && !ui.get_open(), || "the alpha form did not commit and close".into())?;

    // a bad text: the error, the panel stays, nothing is called
    open_by_key(&ui)?;
    let (edits, commits) = (ui.get_edits(), ui.get_commits());
    press(&ui, Key::Tab);
    type_text(&ui, "zz");
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_open() && ui.get_hex_invalid(), || format!("zz + Enter: open {}, invalid {}", ui.get_open(), ui.get_hex_invalid()))?;
    let hex = find(&ui, "Hex color").ok_or("no hex field")?;
    ensure(hex.accessible_description().as_deref() == Some("Use #rrggbb or #rrggbbaa"), || format!("description {:?}", hex.accessible_description()))?;
    ensure(ui.get_edits() == edits && ui.get_commits() == commits, || "a bad text called edited or committed".into())?;
    // typing again clears the error; with alpha off the message is shorter
    type_text(&ui, "x");
    settle();
    ensure(!ui.get_hex_invalid(), || "the error stayed while typing".into())?;
    press(&ui, Key::Escape);
    ui.set_alpha(false);
    settle();
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    type_text(&ui, "#11223380");
    press(&ui, Key::Return);
    advance(50);
    let hex = find(&ui, "Hex color").ok_or("no hex field")?;
    ensure(ui.get_open() && hex.accessible_description().as_deref() == Some("Use #rrggbb"), || {
        format!("alpha off, an alpha form: open {}, description {:?}", ui.get_open(), hex.accessible_description())
    })
}

/// CF3: without `wire_color()` a typed hex is refused with the error (even a good one), and the rest of the panel
/// works: a preset (a click through its default action) and the keys of the SV area.
fn cf3_unwired() -> Check {
    let ui = probe_with(false)?;
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    type_text(&ui, "#ff8800");
    settle();
    ensure(ui.get_edits() == 0, || "an unwired field applied typed text".into())?;
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_open() && ui.get_hex_invalid() && ui.get_commits() == 0 && ui.get_value() == color(0x2ee6d6ff), || {
        format!("unwired Enter: open {}, invalid {}, {} commits", ui.get_open(), ui.get_hex_invalid(), ui.get_commits())
    })?;
    let hex = find(&ui, "Hex color").ok_or("no hex field")?;
    ensure(hex.accessible_description().as_deref() == Some("Use #rrggbb or #rrggbbaa"), || format!("description {:?}", hex.accessible_description()))?;

    let red = find(&ui, "#ff0000").ok_or("no preset #ff0000")?;
    red.invoke_accessible_default_action();
    settle();
    ensure(ui.get_value() == color(0xff0000ff) && ui.get_commits() == 1 && ui.get_edits() == 1, || {
        format!("preset: {:?}, {} edits, {} commits", rgba(ui.get_value()), ui.get_edits(), ui.get_commits())
    })?;
    ensure(ui.get_open(), || "a preset closed the panel".into())?;
    // the hex field blurs on the Tab: the refused text is put back (no error left, nothing applied)
    tabs(&ui, 3); // Was, Now, SV area
    ensure(!ui.get_hex_invalid(), || "the error stayed after the field lost the focus".into())?;
    ensure(value_of(&ui, "Saturation and brightness")? == "saturation 100 %, brightness 100 %", || {
        format!("SV value {:?}", value_of(&ui, "Saturation and brightness"))
    })?;
    press(&ui, Key::LeftArrow);
    ensure(value_of(&ui, "Saturation and brightness")? == "saturation 99 %, brightness 100 %" && ui.get_commits() == 2, || {
        format!("Left on the SV area: {:?}, {} commits", value_of(&ui, "Saturation and brightness"), ui.get_commits())
    })
}

/// CF4: the SV area. The value #2ee6d6 is saturation 80 %, brightness 90 %. Right x3: saturation +3 %, one `committed`
/// each; Shift+Down: brightness -10 %; Home and End: brightness 0 and 100 %, and the hue survives the black (the colour
/// is still teal, not red); increment and decrement actions step the brightness by 1 %.
fn cf4_sv_keys() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    tabs(&ui, 4); // hex, Was, Now, SV area
    let sv = "Saturation and brightness";
    let el = find(&ui, sv).ok_or("no SV area")?;
    ensure(el.accessible_role() == Some(AccessibleRole::Slider), || format!("role {:?}", el.accessible_role()))?;
    ensure(value_of(&ui, sv)? == "saturation 80 %, brightness 90 %", || format!("start: {:?}", value_of(&ui, sv)))?;
    for (i, want) in ["saturation 81 %, brightness 90 %", "saturation 82 %, brightness 90 %", "saturation 83 %, brightness 90 %"].iter().enumerate() {
        press(&ui, Key::RightArrow);
        ensure(value_of(&ui, sv)? == *want, || format!("Right #{}: {:?}, expected {want:?}", i + 1, value_of(&ui, sv)))?;
        ensure(ui.get_commits() == i as i32 + 1 && ui.get_edits() == i as i32 + 1, || {
            format!("Right #{}: {} edits, {} commits (one of each per key)", i + 1, ui.get_edits(), ui.get_commits())
        })?;
    }
    shifted(&ui, Key::DownArrow);
    ensure(value_of(&ui, sv)? == "saturation 83 %, brightness 80 %" && ui.get_commits() == 4, || {
        format!("Shift+Down: {:?}, {} commits", value_of(&ui, sv), ui.get_commits())
    })?;
    shifted(&ui, Key::LeftArrow);
    ensure(value_of(&ui, sv)? == "saturation 73 %, brightness 80 %", || format!("Shift+Left: {:?}", value_of(&ui, sv)))?;
    press(&ui, Key::UpArrow);
    ensure(value_of(&ui, sv)? == "saturation 73 %, brightness 81 %", || format!("Up: {:?}", value_of(&ui, sv)))?;
    press(&ui, Key::Home);
    ensure(value_of(&ui, sv)? == "saturation 73 %, brightness 0 %", || format!("Home: {:?}", value_of(&ui, sv)))?;
    ensure(rgba(ui.get_value()) == (0, 0, 0, 255), || format!("brightness 0 is black: {:?}", rgba(ui.get_value())))?;
    // a key at the end of the range does nothing and calls nothing
    let (e, c) = (ui.get_edits(), ui.get_commits());
    press(&ui, Key::DownArrow);
    ensure(ui.get_edits() == e && ui.get_commits() == c, || "a step past the end called edited or committed".into())?;
    press(&ui, Key::End);
    ensure(value_of(&ui, sv)? == "saturation 73 %, brightness 100 %", || format!("End: {:?}", value_of(&ui, sv)))?;
    let v = ui.get_value();
    ensure(v.red() < v.green() && v.red() < v.blue(), || format!("the hue was lost through the black: {:?}", rgba(v)))?;
    // actions
    let el = find(&ui, sv).ok_or("no SV area")?;
    el.invoke_accessible_decrement_action();
    settle();
    ensure(value_of(&ui, sv)? == "saturation 73 %, brightness 99 %", || format!("decrement: {:?}", value_of(&ui, sv)))?;
    el.invoke_accessible_increment_action();
    settle();
    ensure(value_of(&ui, sv)? == "saturation 73 %, brightness 100 %", || format!("increment: {:?}", value_of(&ui, sv)))
}

/// CF5: the hue slider (degrees, 0 to 360) and the alpha slider (percent). Roles, names, value text, min/max/step; the
/// arrows step 1 (Shift 10), PageUp/PageDown 10 % of the range, Home/End the ends; each key is one `committed`. With
/// `alpha: false` the alpha slider is not there.
fn cf5_sliders() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    tabs(&ui, 5); // hex, Was, Now, SV area, hue
    let hue = find(&ui, "Hue").ok_or("no hue slider")?;
    ensure(hue.accessible_role() == Some(AccessibleRole::Slider), || format!("hue role {:?}", hue.accessible_role()))?;
    ensure(hue.accessible_value_minimum() == Some(0.0) && hue.accessible_value_maximum() == Some(360.0) && hue.accessible_value_step() == Some(1.0), || {
        format!("hue range {:?}..{:?} step {:?}", hue.accessible_value_minimum(), hue.accessible_value_maximum(), hue.accessible_value_step())
    })?;
    let start = value_of(&ui, "Hue")?;
    // #2ee6d6 is at 174.8 degrees
    ensure(start == "175 degrees", || format!("hue starts at {start:?}"))?;
    press(&ui, Key::RightArrow);
    ensure(value_of(&ui, "Hue")? == "176 degrees" && ui.get_commits() == 1, || format!("Right: {:?}, {} commits", value_of(&ui, "Hue"), ui.get_commits()))?;
    press(&ui, Key::LeftArrow);
    press(&ui, Key::LeftArrow);
    ensure(value_of(&ui, "Hue")? == "174 degrees" && ui.get_commits() == 3, || format!("Left x2: {:?}, {} commits", value_of(&ui, "Hue"), ui.get_commits()))?;
    shifted(&ui, Key::RightArrow);
    ensure(value_of(&ui, "Hue")? == "184 degrees", || format!("Shift+Right: {:?}", value_of(&ui, "Hue")))?;
    press(&ui, Key::PageUp);
    ensure(value_of(&ui, "Hue")? == "220 degrees", || format!("PageUp: {:?}", value_of(&ui, "Hue")))?;
    press(&ui, Key::PageDown);
    press(&ui, Key::PageDown);
    ensure(value_of(&ui, "Hue")? == "148 degrees", || format!("PageDown x2: {:?}", value_of(&ui, "Hue")))?;
    press(&ui, Key::Home);
    ensure(value_of(&ui, "Hue")? == "0 degrees", || format!("Home: {:?}", value_of(&ui, "Hue")))?;
    press(&ui, Key::End);
    ensure(value_of(&ui, "Hue")? == "360 degrees", || format!("End: {:?}", value_of(&ui, "Hue")))?;
    // the colour at 360 is the colour at 0 (red hue, same saturation and brightness)
    let v = ui.get_value();
    ensure(v.red() > v.green() && v.red() > v.blue(), || format!("hue 360 is not red: {:?}", rgba(v)))?;

    // alpha: opaque at start
    tabs(&ui, 1);
    let alpha = find(&ui, "Alpha").ok_or("no alpha slider")?;
    ensure(alpha.accessible_role() == Some(AccessibleRole::Slider), || format!("alpha role {:?}", alpha.accessible_role()))?;
    ensure(alpha.accessible_value_minimum() == Some(0.0) && alpha.accessible_value_maximum() == Some(100.0), || "alpha range".into())?;
    ensure(value_of(&ui, "Alpha")? == "100 %", || format!("alpha starts at {:?}", value_of(&ui, "Alpha")))?;
    let c = ui.get_commits();
    press(&ui, Key::LeftArrow);
    ensure(value_of(&ui, "Alpha")? == "99 %" && ui.get_value().alpha() == 252 && ui.get_commits() == c + 1, || {
        format!("alpha Left: {:?}, a={}, {} commits", value_of(&ui, "Alpha"), ui.get_value().alpha(), ui.get_commits())
    })?;
    press(&ui, Key::Home);
    ensure(value_of(&ui, "Alpha")? == "0 %" && ui.get_value().alpha() == 0, || format!("alpha Home: {:?}, a={}", value_of(&ui, "Alpha"), ui.get_value().alpha()))?;
    press(&ui, Key::PageUp);
    ensure(value_of(&ui, "Alpha")? == "10 %", || format!("alpha PageUp: {:?}", value_of(&ui, "Alpha")))?;
    shifted(&ui, Key::RightArrow);
    ensure(value_of(&ui, "Alpha")? == "20 %", || format!("alpha Shift+Right: {:?}", value_of(&ui, "Alpha")))?;
    press(&ui, Key::End);
    ensure(value_of(&ui, "Alpha")? == "100 %" && ui.get_value().alpha() == 255, || format!("alpha End: {:?}", value_of(&ui, "Alpha")))?;
    // the trigger's name follows the alpha, the actions step the slider
    find(&ui, "Alpha").ok_or("no alpha slider")?.set_accessible_value("60");
    settle();
    ensure(value_of(&ui, "Alpha")? == "60 %" && ui.get_value().alpha() == 153, || format!("set-value 60: {:?}, a={}", value_of(&ui, "Alpha"), ui.get_value().alpha()))?;
    press(&ui, Key::Escape);
    ensure(find(&ui, "Accent: #e62e2e99, alpha 60 %").is_some(), || format!("the trigger's name after the close: value {:?}", rgba(ui.get_value())))?;

    // alpha off: no alpha slider, the hue slider is still there
    ui.set_alpha(false);
    settle();
    open_by_key(&ui)?;
    ensure(find(&ui, "Alpha").is_none(), || "an alpha slider with alpha off".into())?;
    ensure(find(&ui, "Hue").is_some(), || "no hue slider with alpha off".into())
}

/// CF6: a press and a drag on the SV area move the marker (`edited` on every move); `committed` fires once, on the
/// release. Position (0.25, 0.25) is saturation 25 %, brightness 75 %; the drag ends at (0.75, 0.5).
fn cf6_drag() -> Check {
    let ui = probe()?;
    ui.invoke_show_panel();
    settle();
    // The panel scales in from 98 % with a spring over `motion.normal` (the popover of the HIG redesign): positions inside it are only
    // exact once it has settled (a first step fires the timer that starts the animation, the second one runs it).
    advance(20);
    advance(400);
    ensure(ui.get_open(), || "show() did not open the panel".into())?;
    let sv = "Saturation and brightness";
    let pos = |x: f32, y: f32| LogicalPosition::new(x, y);
    let (x0, y0) = at(&ui, sv, 0.25, 0.25)?;
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: pos(x0, y0) });
    ui.window().dispatch_event(WindowEvent::PointerPressed { position: pos(x0, y0), button: PointerEventButton::Left });
    settle();
    ensure(ui.get_edits() == 1 && ui.get_commits() == 0, || format!("press: {} edits, {} commits", ui.get_edits(), ui.get_commits()))?;
    ensure(value_of(&ui, sv)? == "saturation 25 %, brightness 75 %", || format!("press: {:?}", value_of(&ui, sv)))?;
    let (x1, y1) = at(&ui, sv, 0.5, 0.4)?;
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: pos(x1, y1) });
    settle();
    let (x2, y2) = at(&ui, sv, 0.75, 0.5)?;
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: pos(x2, y2) });
    settle();
    ensure(ui.get_edits() == 3 && ui.get_commits() == 0, || format!("drag: {} edits, {} commits", ui.get_edits(), ui.get_commits()))?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position: pos(x2, y2), button: PointerEventButton::Left });
    settle();
    ensure(ui.get_commits() == 1 && ui.get_last_committed() == ui.get_value(), || format!("release: {} commits", ui.get_commits()))?;
    ensure(value_of(&ui, sv)? == "saturation 75 %, brightness 50 %", || format!("end of the drag: {:?}", value_of(&ui, sv)))?;
    ensure(ui.get_open(), || "the drag closed the panel".into())?;
    // a drag past the corner clamps (top right: saturation 100 %, brightness 100 %)
    let (x3, y3) = at(&ui, sv, 0.5, 0.5)?;
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: pos(x3, y3) });
    ui.window().dispatch_event(WindowEvent::PointerPressed { position: pos(x3, y3), button: PointerEventButton::Left });
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: pos(x3 + 400.0, y3 - 400.0) });
    settle();
    ensure(value_of(&ui, sv)? == "saturation 100 %, brightness 100 %", || format!("a drag past the corner: {:?}", value_of(&ui, sv)))?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position: pos(x3 + 400.0, y3 - 400.0), button: PointerEventButton::Left });
    settle();
    ensure(ui.get_commits() == 2, || format!("{} commits after the second drag", ui.get_commits()))?;

    // a click on the hue track
    let (hx, hy) = at(&ui, "Hue", 0.5, 0.5)?;
    click_at(&ui, hx, hy);
    settle();
    let t = value_of(&ui, "Hue")?;
    ensure(t == "180 degrees" || t == "179 degrees" || t == "181 degrees", || format!("a click in the middle of the hue track: {t:?}"))?;
    ensure(ui.get_commits() == 3, || format!("{} commits after the hue click", ui.get_commits()))
}

/// CF7: a click on a preset sets the colour and commits (the panel stays open); "Was" restores the value at open and
/// commits; with nothing changed "Was" does nothing.
fn cf7_presets() -> Check {
    let ui = probe()?;
    ui.invoke_show_panel();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show() did not open the panel".into())?;
    ensure(find(&ui, "Was #2ee6d6").is_some() && find(&ui, "Now #2ee6d6").is_some(), || "no Was / Now buttons with their hex".into())?;
    ensure(find(&ui, "Was #2ee6d6").and_then(|e| e.accessible_role()) == Some(AccessibleRole::Button), || "Was is not a button".into())?;
    let (x, y) = at(&ui, "#ff8000", 0.5, 0.5)?;
    click_at(&ui, x, y);
    settle();
    ensure(ui.get_value() == color(0xff8000ff) && ui.get_commits() == 1 && ui.get_edits() == 1 && ui.get_last_committed() == color(0xff8000ff), || {
        format!("preset: {:?}, {} edits, {} commits", rgba(ui.get_value()), ui.get_edits(), ui.get_commits())
    })?;
    ensure(ui.get_open(), || "a preset click closed the panel".into())?;
    ensure(ui.get_hex_text() == "#ff8000", || format!("the hex field shows {:?}", ui.get_hex_text()))?;
    ensure(find(&ui, "Now #ff8000").is_some() && find(&ui, "Was #2ee6d6").is_some(), || "Now did not follow, or Was changed".into())?;
    let chip = find(&ui, "#ff8000").ok_or("no preset #ff8000")?;
    ensure(chip.accessible_checked() == Some(true), || format!("the chosen preset is not marked: {:?}", chip.accessible_checked()))?;
    let other = find(&ui, "#ff0000").ok_or("no preset #ff0000")?;
    ensure(other.accessible_checked() == Some(false), || "another preset is marked".into())?;

    let (x, y) = at(&ui, "Was #2ee6d6", 0.5, 0.5)?;
    click_at(&ui, x, y);
    settle();
    ensure(ui.get_value() == color(0x2ee6d6ff) && ui.get_commits() == 2 && ui.get_last_committed() == color(0x2ee6d6ff), || {
        format!("Was: {:?}, {} commits", rgba(ui.get_value()), ui.get_commits())
    })?;
    let (e, c) = (ui.get_edits(), ui.get_commits());
    let (x, y) = at(&ui, "Was #2ee6d6", 0.5, 0.5)?;
    click_at(&ui, x, y);
    settle();
    ensure(ui.get_edits() == e && ui.get_commits() == c, || "Was with nothing changed called edited or committed".into())?;
    // Was by keyboard: the click above left the focus on the Was button, so Enter presses it again
    find(&ui, "#00ffff").ok_or("no preset #00ffff")?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_value() == color(0x00ffffff), || "preset by action".into())?;
    press(&ui, Key::Return);
    ensure(ui.get_value() == color(0x2ee6d6ff) && ui.get_open(), || format!("Was by Enter: {:?}, open {}", rgba(ui.get_value()), ui.get_open()))?;
    // Now accepts and closes
    find(&ui, "#ff0000").ok_or("no preset #ff0000")?.invoke_accessible_default_action();
    settle();
    let c = ui.get_commits();
    find(&ui, "Now #ff0000").ok_or("no Now button")?.invoke_accessible_default_action();
    settle();
    advance(50);
    ensure(!ui.get_open() && ui.get_value() == color(0xff0000ff) && ui.get_commits() == c, || {
        format!("Now: open {}, {:?}, {} commits (was {c})", ui.get_open(), rgba(ui.get_value()), ui.get_commits())
    })
}

/// CF8: Escape closes the panel without applying a typed text that is not complete; the focus is back on the trigger;
/// a full hex applied live is committed by the close (a change nothing committed is not lost); a disabled field takes
/// no focus and does not open.
fn cf8_escape() -> Check {
    let ui = probe()?;
    open_by_key(&ui)?;
    press(&ui, Key::Tab);
    type_text(&ui, "#12");
    settle();
    press(&ui, Key::Escape);
    advance(50);
    ensure(!ui.get_open(), || "Escape did not close the panel".into())?;
    ensure(ui.get_field_focus(), || "the focus did not return to the trigger".into())?;
    ensure(ui.get_edits() == 0 && ui.get_commits() == 0 && ui.get_value() == color(0x2ee6d6ff), || {
        format!("Escape applied the pending text: {} edits, {} commits, {:?}", ui.get_edits(), ui.get_commits(), rgba(ui.get_value()))
    })?;
    // reopened: the field shows the colour, not the dropped text
    open_by_key(&ui)?;
    ensure(ui.get_hex_text() == "#2ee6d6" && !ui.get_hex_invalid(), || format!("reopened with {:?}", ui.get_hex_text()))?;
    // a bad text and Escape: no error left for the next time
    press(&ui, Key::Tab);
    type_text(&ui, "zz");
    press(&ui, Key::Return);
    ensure(ui.get_hex_invalid(), || "no error to drop".into())?;
    press(&ui, Key::Escape);
    advance(50);
    open_by_key(&ui)?;
    ensure(!ui.get_hex_invalid(), || "the error came back with the panel".into())?;
    // a full text applied live, then Escape: the close commits it
    press(&ui, Key::Tab);
    type_text(&ui, "#abcdef");
    settle();
    ensure(ui.get_edits() == 1 && ui.get_commits() == 0, || format!("{} edits, {} commits before Escape", ui.get_edits(), ui.get_commits()))?;
    press(&ui, Key::Escape);
    advance(50);
    ensure(!ui.get_open() && ui.get_commits() == 1 && ui.get_last_committed() == color(0xabcdefff), || {
        format!("Escape after a live edit: open {}, {} commits, last {:?}", ui.get_open(), ui.get_commits(), rgba(ui.get_last_committed()))
    })?;
    // a click outside closes the panel and does not commit more
    ui.invoke_show_panel();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show() did not open".into())?;
    click_at(&ui, 380.0, 620.0);
    settle();
    ensure(!ui.get_open() && ui.get_commits() == 1, || format!("a click outside: open {}, {} commits", ui.get_open(), ui.get_commits()))?;

    // disabled: no focus (a field disabled while it has the focus keeps it, so this is a fresh window), no opening
    let ui = probe()?;
    ui.set_field_enabled(false);
    settle();
    ui.invoke_focus_field();
    settle();
    ensure(!ui.get_field_focus(), || "a disabled field took the focus".into())?;
    press(&ui, Key::Return);
    advance(50);
    ensure(!ui.get_open(), || "Enter opened a disabled field".into())?;
    ui.invoke_show_panel();
    settle();
    advance(50);
    ensure(!ui.get_open(), || "show() opened a disabled field".into())?;
    ui.invoke_submit_hex("#123456".into());
    settle();
    ensure(!ui.get_open() && ui.get_value() == color(0x2ee6d6ff) && ui.get_commits() == 0, || "submit-hex worked on a disabled field".into())?;
    // enabled again: the same call works
    ui.set_field_enabled(true);
    settle();
    ui.invoke_submit_hex("#123456".into());
    settle();
    advance(50);
    ensure(ui.get_value() == color(0x123456ff) && ui.get_commits() == 1 && !ui.get_open(), || {
        format!("submit-hex: {:?}, {} commits, open {}", rgba(ui.get_value()), ui.get_commits(), ui.get_open())
    })
}

/// CF9 (the [U] of F7): `hsv(h, s, v[, a])` takes the hue in degrees (a plain number or an angle) and s, v, a in 0..1;
/// 360 degrees is 0; `to-hsv()` gives the hue in degrees (0..360) and s, v, a in 0..1.
fn cf9_hsv_ranges() -> Check {
    let ui = probe()?;
    ensure(rgba(ui.get_hsv_green()) == (0, 255, 0, 255), || format!("hsv(120, 1, 1) = {:?}", rgba(ui.get_hsv_green())))?;
    ensure(rgba(ui.get_hsv_wrap()) == (255, 0, 0, 255), || format!("hsv(360, 1, 1) = {:?}", rgba(ui.get_hsv_wrap())))?;
    ensure(rgba(ui.get_hsv_half()) == (64, 64, 127, 127), || format!("hsv(240, 0.5, 0.5, 0.5) = {:?}", rgba(ui.get_hsv_half())))?;
    ensure(rgba(ui.get_hsv_angle()) == (0, 255, 0, 255), || format!("hsv(120deg, 1, 1) = {:?}", rgba(ui.get_hsv_angle())))?;
    let (h, s, v, a) = (ui.get_to_hue(), ui.get_to_saturation(), ui.get_to_value(), ui.get_to_alpha());
    ensure((h - 174.78).abs() < 0.05 && (s - 0.8).abs() < 0.001 && (v - 0.902).abs() < 0.001 && a == 1.0, || {
        format!("#2ee6d6.to-hsv() = hue {h}, saturation {s}, value {v}, alpha {a}")
    })?;
    ui.set_hsv_in(color(0x0000ff80));
    settle();
    let (h, s, v, a) = (ui.get_to_hue(), ui.get_to_saturation(), ui.get_to_value(), ui.get_to_alpha());
    ensure((h - 240.0).abs() < 0.001 && s == 1.0 && v == 1.0 && (a - 0.502).abs() < 0.001, || {
        format!("#0000ff80.to-hsv() = hue {h}, saturation {s}, value {v}, alpha {a}")
    })?;
    ui.set_hsv_in(color(0x808080ff));
    settle();
    ensure(ui.get_to_hue() == 0.0 && ui.get_to_saturation() == 0.0, || format!("a grey has hue {}, saturation {}", ui.get_to_hue(), ui.get_to_saturation()))
}

/// CF10: with `alpha: false` the field hides the alpha slider and digits, but the value keeps its alpha: moving the hue (or
/// the brightness) of a translucent value must not make it opaque. (The state was seeded from the colour only with
/// `alpha: true`, so the first move published `hsv(h, s, v, 1)`.)
fn cf10_alpha_off_keeps_alpha() -> Check {
    let ui = probe()?;
    ui.set_value(color(0x2ee6d680));
    ui.set_alpha(false);
    settle();
    open_by_key(&ui)?;
    ensure(find(&ui, "Alpha").is_none(), || "an alpha slider with alpha off".into())?;
    tabs(&ui, 5); // hex, Was, Now, SV area, hue
    let before = ui.get_value();
    press(&ui, Key::RightArrow);
    let after = ui.get_value();
    ensure(rgba(after) != rgba(before), || format!("the hue key changed nothing: {:?}", rgba(after)))?;
    ensure(after.alpha() == 0x80, || format!("the hue moved a translucent value and made it alpha {}: {:?} -> {:?}", after.alpha(), rgba(before), rgba(after)))?;
    // The SV area (one Shift+Tab back from the hue slider): move the brightness.
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
    key(&ui, Key::Tab);
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
    settle();
    press(&ui, Key::DownArrow);
    ensure(ui.get_value().alpha() == 0x80, || format!("the brightness moved a translucent value and made it alpha {}", ui.get_value().alpha()))
}

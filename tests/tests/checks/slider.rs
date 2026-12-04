//! SL1 to SL7: Slider.

use super::{Check, Entry, advance, click_at, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::SliderProbe;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

pub fn checks() -> Vec<Entry> {
    vec![
        ("SL1", "arrows +-step, PageUp/Down +-10 %, Home/End; clamp; snap", sl1_keys),
        ("SL2", "a drag on the track changes the value; released fires", sl2_drag),
        ("SL3", "double-click resets when has-default", sl3_double_click),
        ("SL4", "value text, min/max/step, increment/decrement/set-value", sl4_a11y),
        ("SL5", "the value box keeps its width while the value changes (no tabular figures in Slint)", sl5_value_box),
        ("SL6", "a disabled slider ignores keys and the accessibility actions", sl6_disabled),
        ("SL7", "the thumb is a 22 x 14 lozenge at rest and a 30 x 20 glass lens only while the pointer holds it", sl7_glass_thumb),
    ]
}

/// SL7: no glass surface exists at rest (the lozenge is a plain fill); a press makes the lens (`thumb-glass`, a GlassSurface, the thumb
/// grows to 30 x 20 with the spring); the release takes both away again.
fn sl7_glass_thumb() -> Check {
    let ui = probe()?;
    let glass = |ui: &SliderProbe| testing::ElementQuery::from_root(ui).match_inherits("GlassSurface").find_all().len();
    ensure(!ui.get_gain_glass() && glass(&ui) == 0, || format!("glass at rest: thumb-glass {}, {} surfaces", ui.get_gain_glass(), glass(&ui)))?;
    ensure(ui.get_gain_thumb_w() == 22.0 && ui.get_gain_thumb_h() == 14.0, || format!("the lozenge is {} x {}", ui.get_gain_thumb_w(), ui.get_gain_thumb_h()))?;

    let el = find(&ui, "Gain").ok_or("no slider named Gain")?;
    let (p, s) = (el.absolute_position(), el.size());
    let position = LogicalPosition::new(p.x + s.width * 0.5, p.y + 12.0);
    ui.window().dispatch_event(WindowEvent::PointerMoved { position });
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    settle();
    ensure(ui.get_gain_pressed() && ui.get_gain_glass() && glass(&ui) == 1, || {
        format!("pressed: pressed {} thumb-glass {} surfaces {}", ui.get_gain_pressed(), ui.get_gain_glass(), glass(&ui))
    })?;
    // the thumb grows (with the spring, it may pass 30 x 20 a little on the way) and ends at 30 x 20
    advance(60);
    ensure(ui.get_gain_thumb_w() > 22.0, || format!("the thumb did not start to grow: {}", ui.get_gain_thumb_w()))?;
    advance(500);
    ensure((ui.get_gain_thumb_w() - 30.0).abs() < 0.01 && (ui.get_gain_thumb_h() - 20.0).abs() < 0.01, || {
        format!("the lens is {} x {}", ui.get_gain_thumb_w(), ui.get_gain_thumb_h())
    })?;

    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    advance(500);
    ensure(!ui.get_gain_glass() && glass(&ui) == 0, || "the glass stayed after the release".into())?;
    ensure((ui.get_gain_thumb_w() - 22.0).abs() < 0.01 && (ui.get_gain_thumb_h() - 14.0).abs() < 0.01, || {
        format!("the thumb did not go back to the lozenge: {} x {}", ui.get_gain_thumb_w(), ui.get_gain_thumb_h())
    })
}

/// SL6 (audit AU4): a disabled slider does not change: not through the actions a screen reader invokes (they reach a
/// disabled element), and not through an arrow key that reaches a slider disabled while it has the focus (a FocusScope
/// does not check `enabled`).
fn sl6_disabled() -> Check {
    let ui = probe()?;
    let locked = find(&ui, "Locked").ok_or("no slider named Locked")?;
    let before = locked.accessible_value();
    locked.invoke_accessible_increment_action();
    locked.invoke_accessible_decrement_action();
    locked.set_accessible_value("5");
    settle();
    let after = find(&ui, "Locked").ok_or("no slider named Locked")?.accessible_value();
    ensure(before == after, || format!("the disabled slider changed through an action: {before:?} -> {after:?}"))?;

    ui.invoke_focus_gain();
    settle();
    ensure(ui.get_gain_focus(), || "the gain slider did not take the focus".into())?;
    ui.set_gain_enabled(false);
    settle();
    let gain = ui.get_gain();
    key(&ui, Key::RightArrow);
    key(&ui, Key::End);
    settle();
    ensure(near(ui.get_gain(), gain) && ui.get_changes() == 0, || format!("an arrow key moved a disabled slider: {gain} -> {}", ui.get_gain()))?;
    let el = find(&ui, "Gain").ok_or("no slider named Gain")?;
    el.invoke_accessible_increment_action();
    el.set_accessible_value("3");
    settle();
    ensure(near(ui.get_gain(), gain) && ui.get_changes() == 0 && ui.get_releases() == 0, || format!("an action moved the disabled gain slider: {gain} -> {}", ui.get_gain()))?;

    // enabled again: it moves
    ui.set_gain_enabled(true);
    settle();
    key(&ui, Key::RightArrow);
    settle();
    ensure(near(ui.get_gain(), gain + 1.0), || format!("the re-enabled slider did not move: {}", ui.get_gain()))
}

/// SL5 (review gap R5): the value column is as wide as the widest text the range can show, so it does not move with the
/// value, and it is never narrower than the 46 px column of the reference (no label above).
fn sl5_value_box() -> Check {
    let ui = probe()?;
    let (gain, mix) = (ui.get_gain_box(), ui.get_mix_box());
    ensure(gain >= 46.0, || format!("the value box is {gain} px, expected at least 46"))?;
    for v in [-20.0, -9.0, 0.0, 7.0, 20.0] {
        ui.set_gain(v);
        settle();
        ensure(ui.get_gain_box() == gain, || format!("the value box went from {gain} to {} px at {v}", ui.get_gain_box()))?;
    }
    for v in [0.0, 0.1, 0.7, 1.0] {
        ui.set_mix(v);
        settle();
        ensure(ui.get_mix_box() == mix, || format!("the labelled slider's value box went from {mix} to {} px at {v}", ui.get_mix_box()))?;
    }
    Ok(())
}

fn probe() -> Result<SliderProbe, String> {
    let ui = SliderProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// SL1: keys. The range is -20..20, step 1, so a page is 4.
fn sl1_keys() -> Check {
    let ui = probe()?;
    ui.invoke_focus_gain();
    settle();
    ensure(ui.get_gain_focus(), || "the slider did not take the focus".into())?;
    let steps: [(Key, f32); 9] = [
        (Key::RightArrow, 13.0),
        (Key::LeftArrow, 12.0),
        (Key::UpArrow, 13.0),
        (Key::DownArrow, 12.0),
        (Key::PageUp, 16.0),
        (Key::PageDown, 12.0),
        (Key::Home, -20.0),
        (Key::End, 20.0),
        (Key::LeftArrow, 19.0),
    ];
    for (k, expect) in steps {
        key(&ui, k);
        ensure(near(ui.get_gain(), expect), || format!("after {k:?}: {} (expected {expect})", ui.get_gain()))?;
    }
    ensure(ui.get_changes() == 9 && ui.get_releases() == 9, || format!("changes {} releases {}", ui.get_changes(), ui.get_releases()))?;

    // clamp: at the end a key changes nothing and calls nothing
    key(&ui, Key::End);
    let (c, r) = (ui.get_changes(), ui.get_releases());
    key(&ui, Key::RightArrow);
    key(&ui, Key::PageUp);
    ensure(near(ui.get_gain(), 20.0) && ui.get_changes() == c && ui.get_releases() == r, || "a step past the end moved or called".into())?;
    ensure(ui.get_gain_visible(), || "keys show the ring".into())?;

    // snap and clamp through the accessibility value
    let el = find(&ui, "Gain").ok_or("no slider named Gain")?;
    el.set_accessible_value("3.4");
    settle();
    ensure(near(ui.get_gain(), 3.0), || format!("3.4 snapped to {}", ui.get_gain()))?;
    el.set_accessible_value("99");
    settle();
    ensure(near(ui.get_gain(), 20.0), || format!("99 clamped to {}", ui.get_gain()))?;
    el.set_accessible_value("-99");
    settle();
    ensure(near(ui.get_gain(), -20.0), || format!("-99 clamped to {}", ui.get_gain()))?;
    el.set_accessible_value("nonsense");
    settle();
    ensure(near(ui.get_gain(), -20.0), || "a text that is not a number changed the value".into())
}

/// SL2: press on the track jumps there, a drag follows; `released` fires with the last value.
fn sl2_drag() -> Check {
    let ui = probe()?;
    let el = find(&ui, "Gain").ok_or("no slider named Gain")?;
    let (p, s) = (el.absolute_position(), el.size());
    let target_x = p.x + s.width * 0.75;
    let target = slint::LogicalPosition::new(target_x, p.y + s.height / 2.0);
    el.mock_drag(target, PointerEventButton::Left);
    settle();
    // The thumb's centre is 11 px (half of the 22 px lozenge) in from each end of the track (7 and 14 for the round thumb of v1).
    let f = ((target_x - p.x - 11.0) / (s.width - 22.0)).clamp(0.0, 1.0);
    let expect = (-20.0 + 40.0 * f).round();
    ensure((ui.get_gain() - expect).abs() <= 1.0, || format!("dragged to {} (expected about {expect})", ui.get_gain()))?;
    ensure(ui.get_changes() >= 2, || format!("changed called {} times", ui.get_changes()))?;
    ensure(ui.get_releases() == 1 && near(ui.get_last_released(), ui.get_gain()), || format!("releases {} last {}", ui.get_releases(), ui.get_last_released()))?;
    ensure(ui.get_gain_focus() && !ui.get_gain_visible(), || "a drag focuses without the ring".into())
}

/// SL3: a double-click resets to the default when the slider has one, and does not when it has none.
fn sl3_double_click() -> Check {
    let ui = probe()?;
    let el = find(&ui, "Gain").ok_or("no slider named Gain")?;
    let (p, s) = (el.absolute_position(), el.size());
    let (x, y) = (p.x + s.width * 0.9, p.y + s.height / 2.0);
    click_at(&ui, x, y);
    ensure(ui.get_gain() > 10.0, || format!("the first click went to {}", ui.get_gain()))?;
    click_at(&ui, x, y);
    settle();
    ensure(near(ui.get_gain(), 0.0), || format!("double-click left {} (expected the default 0)", ui.get_gain()))?;

    let mix = find(&ui, "Mix").ok_or("no slider named Mix")?;
    let (p, s) = (mix.absolute_position(), mix.size());
    let (x, y) = (p.x + s.width * 0.9, p.y + s.height / 2.0);
    click_at(&ui, x, y);
    click_at(&ui, x, y);
    settle();
    ensure(ui.get_mix() > 0.7, || format!("a slider without a default was reset to {}", ui.get_mix()))
}

/// SL4: the accessibility tree.
fn sl4_a11y() -> Check {
    let ui = probe()?;
    let el = find(&ui, "Gain").ok_or("no slider named Gain")?;
    ensure(el.accessible_role() == Some(testing::AccessibleRole::Slider), || format!("role {:?}", el.accessible_role()))?;
    ensure(el.accessible_value().as_deref() == Some("12 dB"), || format!("value {:?}", el.accessible_value()))?;
    ensure(el.accessible_value_minimum() == Some(-20.0) && el.accessible_value_maximum() == Some(20.0), || "min/max".into())?;
    ensure(el.accessible_value_step() == Some(1.0), || format!("step {:?}", el.accessible_value_step()))?;
    ensure(el.accessible_description().as_deref() == Some("Input gain"), || format!("description {:?}", el.accessible_description()))?;

    el.invoke_accessible_increment_action();
    settle();
    ensure(near(ui.get_gain(), 13.0), || format!("increment: {}", ui.get_gain()))?;
    el.invoke_accessible_decrement_action();
    el.invoke_accessible_decrement_action();
    settle();
    ensure(near(ui.get_gain(), 11.0), || format!("decrement: {}", ui.get_gain()))?;
    el.set_accessible_value("7");
    settle();
    ensure(near(ui.get_gain(), 7.0) && el.accessible_value().as_deref() == Some("7 dB"), || format!("set-value: {} / {:?}", ui.get_gain(), el.accessible_value()))?;

    // value text from the step: one decimal for 0.1
    let mix = find(&ui, "Mix").ok_or("no slider named Mix")?;
    ensure(mix.accessible_value().as_deref() == Some("0.5"), || format!("mix value {:?}", mix.accessible_value()))?;
    let locked = find(&ui, "Locked").ok_or("no slider named Locked")?;
    ensure(locked.accessible_enabled() == Some(false), || "a disabled slider is enabled".into())
}

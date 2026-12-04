//! TT1 to TT8: tooltips (review gap R4): the delay, the keyboard, pointer-out, press and Escape, the text, the placement,
//! Switch and Slider, and the reason of a disabled Select option.

use super::{Check, Entry, advance, centre, ensure, find, key, settle};
use nuk_tests::ui::{SelectProbe, Theme, TooltipProbe};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

pub fn checks() -> Vec<Entry> {
    vec![
        ("TT1", "a Button's tooltip shows 500 ms after the pointer rests and its text is the property", tt1_delay),
        ("TT2", "pointer-out hides it, and leaving before the delay shows nothing", tt2_pointer_out),
        ("TT3", "a press hides it and it stays hidden until the pointer has left and come back", tt3_press),
        ("TT4", "Escape hides it and it stays hidden until the pointer has left and come back", tt4_escape),
        ("TT5", "keyboard focus shows it after the delay; moving the focus on hides it", tt5_focus),
        ("TT6", "Switch and Slider show theirs; an empty tooltip shows nothing; the description stays", tt6_others),
        ("TT7", "the bubble goes under the control, flips above near the bottom and stays inside the window", tt7_placement),
        ("TT8", "Select: the reason of a disabled option shows after the delay and goes with the pointer", tt8_select_reason),
        ("TT9", "the bubble goes within 300 ms when its control is destroyed, and stays while the control is there", tt9_anchor_destroyed),
        ("TT10", "the bubble text is Footnote (10 px on a 0.6 em grid) in a 8 x 4 px padding", tt10_footnote),
        ("TT11", "a bubble shown by the keyboard focus of a Drawer's close button goes within 300 ms when a page change destroys the Drawer", tt11_drawer_destroyed),
        ("TT12", "a page destroyed with a Popover, Dialog or Sheet open does not leave the popup count up: tooltips show again within 300 ms", tt12_popup_destroyed),
    ]
}

/// TT12 (WP3's finding): `KitTooltip.popups` is raised when a popup opens and lowered when it closes; a page destroyed while its
/// popup is open never lowers it, and no tooltip showed afterwards. Each open popup pings and the layer resets the count when the
/// pings stop. For each of the three popup kinds: the count is 1 while it is open (and stays 1, the ping keeps it), the page goes,
/// the count is 0 within 300 ms, and the next control's tooltip shows.
fn tt12_popup_destroyed() -> Check {
    for (kind, name) in [(0, "Popover"), (1, "Dialog"), (2, "Sheet")] {
        let ui = probe()?;
        ui.set_holder_kind(kind);
        ui.set_holder_present(true);
        settle();
        ui.set_holder_go(true);
        settle();
        steps(200);
        ensure(ui.get_popups() == 1, || format!("{name}: expected 1 open popup, the count is {}", ui.get_popups()))?;
        steps(5000);
        ensure(ui.get_popups() == 1, || format!("{name}: the count went to {} while the popup was still open", ui.get_popups()))?;
        ui.set_holder_present(false);
        settle();
        steps(350);
        ensure(ui.get_popups() == 0, || format!("{name}: the count is {} after the page with the open popup was destroyed", ui.get_popups()))?;
        move_to(&ui, centre_of(&ui, "Rescan")?);
        advance(500);
        ensure(ui.get_open() && ui.get_text() == "Rescan audio devices", || format!("{name}: no tooltip after the page went: open {} text {:?}", ui.get_open(), ui.get_text()))?;
    }
    Ok(())
}

/// TT11 (bug report of WP4): the Drawer's close button takes the focus when the drawer opens (the ring is drawn, so its tooltip shows
/// after the delay); the page is then destroyed (an `if`, as the gallery's page change does) with the pointer nowhere near. The layer
/// must hide the bubble by itself, as TT9 shows for a hovered control.
fn tt11_drawer_destroyed() -> Check {
    let ui = probe()?;
    ui.set_drawer_present(true);
    settle();
    ui.set_drawer_open(true);
    settle();
    steps(700);
    ensure(ui.get_open() && ui.get_text() == "Close (Esc)", || format!("the close button's tooltip is not up: open {} text {:?}", ui.get_open(), ui.get_text()))?;
    steps(10_000);
    ensure(ui.get_open(), || "the bubble went while the drawer was still there".into())?;
    ui.set_drawer_present(false);
    settle();
    steps(350);
    ensure(!ui.get_open(), || format!("the bubble {:?} stayed after the drawer was destroyed", ui.get_text()))?;
    steps(5000);
    ensure(!ui.get_open(), || "the bubble came back".into())
}

/// TT10: the bubble is set in Footnote (HIG redesign): the text of "Rescan audio devices" (20 characters) is one line high and as
/// wide as 20 characters of the Footnote size; the bubble is the text plus 2 x `space.s` across and 2 x `space.xs` down. The testing
/// backend measures text with a fixed advance of 0.47 em (not the font's 0.6 em: it has no font), which is what the width is
/// calibrated to here; at the old 12 px the same text is 112.8 px, at 10 px 94 px.
fn tt10_footnote() -> Check {
    let ui = probe()?;
    let t = ui.global::<Theme>().get_t();
    let btn = find(&ui, "Rescan").ok_or("no Rescan")?;
    move_to(&ui, centre(&btn));
    advance(500);
    ensure(ui.get_open(), || "not shown".into())?;
    let bubble = find(&ui, "Rescan audio devices").ok_or("no bubble text")?;
    let bs = bubble.size();
    let want = 20.0 * 0.47 * t.font.footnote;
    ensure((bs.width - want).abs() < 1.5, || format!("the text is {} wide, expected {want} (Footnote {} px)", bs.width, t.font.footnote))?;
    ensure(bs.height < 1.2 * t.font.footnote * 1.32, || format!("the text is {} high: it wrapped or is not Footnote", bs.height))?;
    let (bp, p) = (bubble.absolute_position(), btn.absolute_position());
    ensure((bp.y - (p.y + btn.size().height) - 6.0 - t.space.xs).abs() < 1.0, || "the vertical padding is not space.xs".into())
}

const AWAY: (f32, f32) = (430.0, 140.0);
const WINDOW: (f32, f32) = (480.0, 240.0);

fn probe() -> Result<TooltipProbe, String> {
    let ui = TooltipProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn move_to(ui: &impl ComponentHandle, (x, y): (f32, f32)) {
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    settle();
}

fn centre_of(ui: &TooltipProbe, label: &str) -> Result<(f32, f32), String> {
    Ok(centre(&find(ui, label).ok_or_else(|| format!("no element named {label:?}"))?))
}

/// TT1: nothing at 499 ms, the bubble at 500; the text of the property, the bubble's text for the layer.
fn tt1_delay() -> Check {
    let ui = probe()?;
    let at = centre_of(&ui, "Rescan")?;
    move_to(&ui, at);
    ensure(!ui.get_open(), || "the tooltip was there at once".into())?;
    advance(499);
    ensure(!ui.get_open(), || "the tooltip came 1 ms early".into())?;
    advance(1);
    ensure(ui.get_open() && ui.get_button_shown(), || {
        let e = find(&ui, "Rescan");
        format!("not shown at 500 ms: open {} at {at:?}, element {:?} {:?}", ui.get_open(), e.as_ref().map(|e| e.absolute_position()), e.as_ref().map(|e| e.size()))
    })?;
    ensure(ui.get_text() == "Rescan audio devices", || format!("text {:?}", ui.get_text()))?;
    // it stays while the pointer rests
    advance(10_000);
    ensure(ui.get_open(), || "the tooltip went by itself".into())
}

/// TT2: the pointer leaves: gone; it left before the delay: never shown.
fn tt2_pointer_out() -> Check {
    let ui = probe()?;
    let at = centre_of(&ui, "Rescan")?;
    move_to(&ui, at);
    advance(500);
    ensure(ui.get_open(), || "not shown".into())?;
    move_to(&ui, AWAY);
    ensure(!ui.get_open() && !ui.get_button_shown(), || "the tooltip stayed after the pointer left".into())?;

    move_to(&ui, at);
    advance(300);
    move_to(&ui, AWAY);
    advance(2000);
    ensure(!ui.get_open(), || "a pointer that left before the delay still got a tooltip".into())?;
    // the delay starts over on the next visit
    move_to(&ui, at);
    advance(499);
    ensure(!ui.get_open(), || "the delay did not start over".into())?;
    advance(1);
    ensure(ui.get_open(), || "no tooltip on the second visit".into())
}

/// TT3: a press hides it (the click still reaches the button); no tooltip until the pointer has been away.
fn tt3_press() -> Check {
    let ui = probe()?;
    let at = centre_of(&ui, "Rescan")?;
    move_to(&ui, at);
    advance(500);
    ensure(ui.get_open(), || "not shown".into())?;
    let position = LogicalPosition::new(at.0, at.1);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    settle();
    ensure(!ui.get_open(), || "a press did not hide the tooltip".into())?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    settle();
    ensure(ui.get_btn_clicks() == 1, || format!("the click did not reach the button ({})", ui.get_btn_clicks()))?;
    advance(5000);
    ensure(!ui.get_open(), || "the tooltip came back with the pointer still there".into())?;
    move_to(&ui, AWAY);
    move_to(&ui, at);
    advance(500);
    ensure(ui.get_open(), || "no tooltip after the pointer left and came back".into())
}

/// TT4: Escape hides it (it reaches KitRoot through the focused control); the same hold-off as a press.
fn tt4_escape() -> Check {
    let ui = probe()?;
    ui.invoke_focus_plain();
    settle();
    ensure(ui.get_plain_focus(), || "the plain button did not take the focus".into())?;
    let at = centre_of(&ui, "Rescan")?;
    move_to(&ui, at);
    advance(500);
    ensure(ui.get_open(), || "not shown".into())?;
    key(&ui, Key::Escape);
    settle();
    ensure(!ui.get_open() && !ui.get_button_shown(), || "Escape did not hide the tooltip".into())?;
    advance(5000);
    ensure(!ui.get_open(), || "the tooltip came back after Escape".into())?;
    move_to(&ui, AWAY);
    move_to(&ui, at);
    advance(500);
    ensure(ui.get_open(), || "no tooltip after the pointer left and came back".into())
}

/// TT5: the focus from the keyboard (the ring is drawn) shows it after the same delay; the focus moving on hides it.
fn tt5_focus() -> Check {
    let ui = probe()?;
    ui.invoke_focus_button();
    settle();
    advance(499);
    ensure(!ui.get_open(), || "the focus showed it 1 ms early".into())?;
    advance(1);
    ensure(ui.get_open() && ui.get_text() == "Rescan audio devices", || format!("not shown on focus: open {} text {:?}", ui.get_open(), ui.get_text()))?;
    ui.invoke_focus_plain();
    settle();
    ensure(!ui.get_open(), || "the tooltip stayed after the focus moved on".into())?;
    // Escape on a focused control
    ui.invoke_focus_button();
    settle();
    advance(500);
    ensure(ui.get_open(), || "not shown again".into())?;
    key(&ui, Key::Escape);
    settle();
    ensure(!ui.get_open(), || "Escape did not hide the focus tooltip".into())?;
    advance(5000);
    ensure(!ui.get_open(), || "the focus tooltip came back by itself".into())
}

/// TT6: the Switch and the Slider; a control with no tooltip text shows no bubble; the accessible description stays.
fn tt6_others() -> Check {
    let ui = probe()?;
    move_to(&ui, centre_of(&ui, "Denoise")?);
    advance(500);
    ensure(ui.get_open() && ui.get_switch_shown() && ui.get_text() == "Turns the noise filter on", || {
        format!("switch: open {} text {:?}", ui.get_open(), ui.get_text())
    })?;
    move_to(&ui, centre_of(&ui, "Gain")?);
    ensure(!ui.get_open(), || "the switch's tooltip stayed over the slider".into())?;
    advance(500);
    ensure(ui.get_open() && ui.get_slider_shown() && ui.get_text() == "Input gain in decibels", || {
        format!("slider: open {} text {:?}", ui.get_open(), ui.get_text())
    })?;
    let desc = find(&ui, "Gain").and_then(|e| e.accessible_description());
    ensure(desc.as_deref() == Some("Input gain in decibels"), || format!("slider description {desc:?}"))?;
    let desc = find(&ui, "Denoise").and_then(|e| e.accessible_description());
    ensure(desc.as_deref() == Some("Turns the noise filter on"), || format!("switch description {desc:?}"))?;

    move_to(&ui, centre_of(&ui, "Plain")?);
    advance(5000);
    ensure(!ui.get_open(), || "a control with no tooltip text showed a bubble".into())
}

/// TT7: under the control with the bubble inside the window; near the bottom it goes above; never past the left edge.
fn tt7_placement() -> Check {
    let ui = probe()?;
    let btn = find(&ui, "Rescan").ok_or("no Rescan")?;
    let (p, s) = (btn.absolute_position(), btn.size());
    move_to(&ui, centre(&btn));
    advance(500);
    ensure(ui.get_open(), || "not shown".into())?;
    // the bubble is an accessible text node named by the tooltip text
    let bubble = find(&ui, "Rescan audio devices").ok_or("no bubble text in the accessibility tree")?;
    let (b, bs) = (bubble.absolute_position(), bubble.size());
    ensure(bs.width > 0.0 && bs.height > 0.0, || format!("the bubble has no size: {bs:?}"))?;
    // the text sits inside the bubble's vertical padding (`space.xs`): its top is the bubble's top + 4
    let pad = ui.global::<Theme>().get_t().space.xs;
    ensure(b.y > p.y + s.height && (b.y - (p.y + s.height) - 6.0 - pad).abs() < 1.0, || {
        format!("expected the bubble 6 px under the button (bottom {}), text top {}", p.y + s.height, b.y)
    })?;
    ensure(b.x >= 8.0 && b.x + bs.width <= WINDOW.0 - 8.0 && b.y + bs.height <= WINDOW.1 - 8.0, || {
        format!("outside the window: {b:?} {bs:?}")
    })?;

    // the corner button: no room below, so above; clamped at the right edge; wrapped
    move_to(&ui, AWAY);
    let corner = find(&ui, "Corner").ok_or("no Corner")?;
    let p = corner.absolute_position();
    move_to(&ui, centre(&corner));
    advance(500);
    ensure(ui.get_open(), || "the corner tooltip did not show".into())?;
    let text = ui.get_text();
    let bubble = find(&ui, text.as_str()).ok_or("no bubble text for the corner button")?;
    let (b, bs) = (bubble.absolute_position(), bubble.size());
    ensure(b.y + bs.height < p.y, || format!("expected above the button (top {}): text {b:?} {bs:?}", p.y))?;
    ensure(b.x >= 8.0 && b.x + bs.width <= WINDOW.0 - 8.0 + 0.01 && b.y >= 8.0, || format!("outside the window: {b:?} {bs:?}"))?;
    ensure(bs.width <= 280.0 && bs.height > 0.0, || format!("the long text is wider than the bubble allows: {bs:?}"))
}

/// TT9: the control behind the bubble is destroyed (an `if`, as a page change does): the layer hides the bubble by itself.
/// A control that stays keeps its bubble for as long as it likes. (The gallery's Button page left "Rescan audio devices" up
/// after a page change.)
fn tt9_anchor_destroyed() -> Check {
    let ui = probe()?;
    move_to(&ui, centre_of(&ui, "Vanish")?);
    advance(500);
    ensure(ui.get_open() && ui.get_text() == "Goes with the control", || format!("not shown: open {} text {:?}", ui.get_open(), ui.get_text()))?;
    // in steps: one `advance` fires each timer once, and the heartbeat is two timers talking
    steps(30_000);
    ensure(ui.get_open(), || "the bubble went while its control was still there".into())?;
    ui.set_gone_present(false);
    settle();
    // nothing tells the layer, so it notices when the pings stop: two checks of 100 ms, 300 ms at most (it was 900 ms: a picture taken
    // a page change later still showed the old bubble)
    steps(350);
    ensure(!ui.get_open(), || "the bubble stayed after its control was destroyed".into())?;
    steps(5000);
    ensure(!ui.get_open(), || "the bubble came back".into())?;
    // and the next control's tooltip still works
    move_to(&ui, centre_of(&ui, "Rescan")?);
    advance(500);
    ensure(ui.get_open() && ui.get_text() == "Rescan audio devices", || "no tooltip on the next control".into())?;
    steps(10_000);
    ensure(ui.get_open(), || "the next control's bubble went by itself".into())
}

/// Mock time forward by `ms` in 50 ms steps.
fn steps(ms: u64) {
    for _ in 0..ms / 50 {
        advance(50);
    }
}

/// TT8: a disabled option's reason shows in the list after 500 ms of the pointer on it; gone with the pointer, and by a
/// press. (Positions inside a popup are relative to it: the list is 6 px under the trigger at x 200, y 20 + 32.)
fn tt8_select_reason() -> Check {
    let ui = SelectProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    ui.invoke_show_list();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show() did not open it".into())?;
    let at = |label: &str| -> Result<(f32, f32), String> {
        let e = find(&ui, label).ok_or_else(|| format!("no {label} row"))?;
        let (p, s) = (e.absolute_position(), e.size());
        Ok((200.0 + p.x + s.width / 2.0, 58.0 + p.y + s.height / 2.0))
    };
    let (bravo, alpha) = (at("Bravo")?, at("Alpha")?);
    move_to(&ui, bravo);
    advance(499);
    ensure(ui.get_reason_tip().is_empty(), || "the reason came 1 ms early".into())?;
    advance(1);
    ensure(ui.get_reason_tip() == "Not available now", || format!("reason {:?}", ui.get_reason_tip()))?;
    move_to(&ui, alpha);
    ensure(ui.get_reason_tip().is_empty(), || "the reason stayed after the pointer left the row".into())?;
    advance(5000);
    ensure(ui.get_reason_tip().is_empty(), || "an enabled option showed a reason".into())?;

    move_to(&ui, bravo);
    advance(500);
    ensure(ui.get_reason_tip() == "Not available now", || "the reason did not show on the second visit".into())?;
    let position = LogicalPosition::new(bravo.0, bravo.1);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    settle();
    ensure(ui.get_reason_tip().is_empty() && ui.get_open(), || "a press on the disabled row must hide the reason and keep the list".into())?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    settle();
    advance(5000);
    ensure(ui.get_reason_tip().is_empty(), || "the reason came back with the pointer still on the row".into())
}

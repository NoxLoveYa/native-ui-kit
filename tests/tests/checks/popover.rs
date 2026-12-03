//! PO1 to PO7: Popover (a Slint PopupWindow drawn inside the window).

use super::{Check, Entry, advance, centre, click_at, ensure, find, key, settle};
use nuk_tests::ui::PopoverProbe;
use slint::platform::Key;
use slint::{ComponentHandle, LogicalSize};

pub fn checks() -> Vec<Entry> {
    vec![
        ("PO1", "toggle opens; the panel is found by its label", po1_toggle),
        ("PO2", "Escape closes; the anchor has the focus again", po2_escape),
        ("PO3", "a click outside closes", po3_outside),
        ("PO4", "placement: below + 6, end alignment, flip upward, room", po4_placement),
        ("PO5", "a window resize closes it", po5_resize),
        ("PO6", "Tab cycles inside the panel", po6_tab),
        ("PO7", "the children render inside the popup, and only while it is open", po7_children),
    ]
}

fn probe() -> Result<PopoverProbe, String> {
    let ui = PopoverProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

const PANEL: &str = "Probe panel";

/// PO1: `toggle()` opens it, `open` is true and `opened` was called; a second `toggle()` closes it. The panel is
/// found through the accessibility tree by its label (popups are in it).
fn po1_toggle() -> Check {
    let ui = probe()?;
    ensure(!ui.get_open() && find(&ui, PANEL).is_none(), || "open before show".into())?;
    ui.invoke_toggle();
    settle();
    ensure(ui.get_open(), || "toggle() did not open it".into())?;
    ensure(ui.get_opened() == 1 && ui.get_closed() == 0, || format!("opened {} closed {}", ui.get_opened(), ui.get_closed()))?;
    let panel = find(&ui, PANEL).ok_or("the panel is not in the accessibility tree")?;
    ensure(panel.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Groupbox), || format!("role {:?}", panel.accessible_role()))?;
    ui.invoke_toggle();
    settle();
    ensure(!ui.get_open() && ui.get_closed() == 1, || "the second toggle() did not close it".into())
}

/// PO2: Escape closes it and the anchor button has the focus again (Slint gives it back, S3).
fn po2_escape() -> Check {
    let ui = probe()?;
    ui.invoke_focus_anchor();
    settle();
    ensure(ui.get_anchor_focus(), || "the anchor did not take the focus".into())?;
    ui.invoke_show();
    settle();
    ensure(ui.get_open(), || "show() did not open it".into())?;
    ensure(!ui.get_anchor_focus(), || "the anchor kept the focus while the popup is open".into())?;
    key(&ui, Key::Escape);
    settle();
    ensure(!ui.get_open(), || "Escape did not close it".into())?;
    ensure(ui.get_anchor_focus(), || "the focus did not return to the anchor".into())
}

/// PO3: a press outside the popup closes it (and only closes it, S5).
fn po3_outside() -> Check {
    let ui = probe()?;
    ui.invoke_show();
    settle();
    ensure(ui.get_open(), || "show() did not open it".into())?;
    click_at(&ui, 40.0, 355.0);
    settle();
    ensure(!ui.get_open(), || "a click outside did not close it".into())?;
    // `only` closes: the button under that press (the probe's "Outside", at 20..100 x 340..372) was not clicked
    ensure(ui.get_outside_clicks() == 0, || format!("the press that closed the popup also clicked the button under it ({} x)", ui.get_outside_clicks()))?;
    // control: with the popup closed the same spot does click that button (the press really was on it)
    click_at(&ui, 40.0, 355.0);
    settle();
    ensure(ui.get_outside_clicks() == 1, || format!("the button at the pressed spot is not there: {} clicks", ui.get_outside_clicks()))
}

/// PO4: the panel is asked 6 px under the anchor, left-aligned; `align: end` makes the right edges equal; `flip` near
/// the bottom opens it upward; `room` is max(120, the room below or above). The probe reads the placement the Popover
/// asks for, in the anchor's coordinates: positions inside a popup are relative to the popup, and Slint clamps the
/// popup into the window afterwards (S2).
fn po4_placement() -> Check {
    let ui = probe()?;
    let near = |a: f32, b: f32| (a - b).abs() < 0.6;
    // anchor: x 200, y 20, 120 x 32 in a 600 x 400 window
    ui.invoke_show();
    settle();
    advance(400);
    ensure(near(ui.get_panel_y(), 38.0), || format!("panel y = {}, expected anchor height (32) + 6 = 38", ui.get_panel_y()))?;
    ensure(near(ui.get_panel_x(), 0.0), || format!("panel x = {}, expected the anchor's left (0)", ui.get_panel_x()))?;
    ensure(ui.get_panel_width() >= 160.0, || format!("panel width {} is below the minimum 160", ui.get_panel_width()))?;
    ensure(near(ui.get_room(), 400.0 - 52.0 - 14.0), || format!("room = {}, expected 400 - 52 - 14 = 334", ui.get_room()))?;
    let panel = find(&ui, PANEL).ok_or("no panel")?;
    ensure(near(panel.size().width, ui.get_panel_width()) && near(panel.size().height, ui.get_panel_height()), || {
        format!("the popup is {:?}, the Popover asked for {} x {}", panel.size(), ui.get_panel_width(), ui.get_panel_height())
    })?;
    ensure(ui.get_panel_height() > 40.0, || format!("the panel is {} high: the content did not size it", ui.get_panel_height()))?;
    ui.invoke_toggle();
    settle();
    // and where it lands in the window: 6 px under the anchor (200, 20, 120 x 32), left edges equal
    placed(&ui, 200.0, 58.0).map_err(|e| format!("default placement: {e}"))?;

    // end alignment: the right edges are equal
    ui.set_use_end(true);
    settle();
    ensure(near(ui.get_panel_x() + ui.get_panel_width(), 120.0), || {
        format!("right edge {} != the anchor's width 120", ui.get_panel_x() + ui.get_panel_width())
    })?;
    placed(&ui, 320.0 - ui.get_panel_width(), 58.0).map_err(|e| format!("end alignment: {e}"))?;
    ui.set_use_end(false);

    // near the bottom: without flip there is little room, so the room floor applies; with flip it opens upward
    ui.set_anchor_y(340.0);
    settle();
    ensure(near(ui.get_room(), 120.0), || format!("room near the bottom = {}, expected the floor 120", ui.get_room()))?;
    ensure(ui.get_panel_y() > 0.0, || "without flip the panel opens downward".into())?;
    // Slint keeps a popup inside the window: asked at y 378 it is pushed up until its bottom is the window's (400)
    placed(&ui, 200.0, 400.0 - ui.get_panel_height()).map_err(|e| format!("near the bottom, no flip: {e}"))?;
    ui.set_use_flip(true);
    settle();
    ensure(near(ui.get_room(), 326.0), || format!("room upward = {}, expected 340 - 14 = 326", ui.get_room()))?;
    ensure(near(ui.get_panel_y() + ui.get_panel_height(), -6.0), || {
        format!("panel bottom = {}, expected 6 px above the anchor (-6)", ui.get_panel_y() + ui.get_panel_height())
    })?;
    placed(&ui, 200.0, 334.0 - ui.get_panel_height()).map_err(|e| format!("flipped: {e}"))
}

/// Where the popup really lands, which the Popover's own `panel-x` and `panel-y` do not say (Slint places and clamps it
/// afterwards): open it and press 3 px inside two of its corners (it stays open), then 4 px outside each of its four
/// sides (a press outside closes it). `(x, y)` is the expected top left, in window coordinates; the size is the one the
/// Popover asked for.
fn placed(ui: &PopoverProbe, x: f32, y: f32) -> Check {
    let (w, h) = (ui.get_panel_width(), ui.get_panel_height());
    let open = |ui: &PopoverProbe| -> Check {
        ui.invoke_show();
        settle();
        advance(400);
        ensure(ui.get_open(), || "show() did not open it".into())
    };
    for (px, py) in [(x + 3.0, y + 3.0), (x + w - 3.0, y + h - 3.0)] {
        open(ui)?;
        click_at(ui, px, py);
        settle();
        ensure(ui.get_open(), || format!("a press at ({px}, {py}) closed it: the popup is not at ({x}, {y}) {w} x {h}"))?;
        ui.invoke_toggle();
        settle();
    }
    for (side, px, py) in [("left", x - 4.0, y + h / 2.0), ("right", x + w + 4.0, y + h / 2.0), ("top", x + w / 2.0, y - 4.0), ("bottom", x + w / 2.0, y + h + 4.0)] {
        open(ui)?;
        click_at(ui, px, py);
        settle();
        ensure(!ui.get_open(), || format!("a press 4 px outside its {side} side, at ({px}, {py}), did not close it: the popup reaches there, it is not at ({x}, {y}) {w} x {h}"))?;
    }
    Ok(())
}
/// PO5: a `KitWindow.height` change (the window is resized) closes the popup, which Slint does not do by itself.
fn po5_resize() -> Check {
    let ui = probe()?;
    ui.invoke_show();
    settle();
    ensure(ui.get_open(), || "show() did not open it".into())?;
    ensure(ui.get_win_h() == 400.0, || format!("KitWindow.height = {}, expected 400", ui.get_win_h()))?;
    ui.window().set_size(LogicalSize::new(600.0, 300.0));
    settle();
    settle();
    ensure(ui.get_win_h() == 300.0, || format!("KitWindow.height did not follow: {}", ui.get_win_h()))?;
    ensure(!ui.get_open(), || "a resize did not close the popup".into())
}

/// PO6: the first Tab lands on the first control inside, the next on the last, and Tab from the last lands on the
/// first again (the cycle stays inside the popup, S7).
fn po6_tab() -> Check {
    let ui = probe()?;
    ui.invoke_show();
    settle();
    ensure(ui.get_open(), || "show() did not open it".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_first_focus(), || "the first Tab did not land on the first control".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_last_focus(), || "the second Tab did not land on the last control".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_first_focus() && !ui.get_anchor_focus(), || "Tab from the last control did not wrap to the first".into())
}

/// PO7: `@children` inside the popup render: the elements exist while it is open (S12), the buttons inside work, and
/// nothing of the content exists while it is closed (S10).
fn po7_children() -> Check {
    let ui = probe()?;
    ensure(find(&ui, "popup text").is_none() && find(&ui, "First").is_none(), || "the content exists while closed".into())?;
    ui.invoke_show();
    settle();
    advance(400);
    ensure(find(&ui, "popup text").is_some(), || "the text child is not rendered".into())?;
    let first = find(&ui, "First").ok_or("the First button is not in the popup")?;
    let (x, y) = centre(&first);
    // both are in the popup's own coordinates
    let panel = find(&ui, PANEL).ok_or("no panel")?;
    let (pos, size) = (panel.absolute_position(), panel.size());
    let (px, py, pw, ph) = (pos.x, pos.y, size.width, size.height);
    ensure(x > px && x < px + pw && y > py && y < py + ph, || format!("First at ({x}, {y}) is outside the panel ({px}, {py}, {pw}, {ph})"))?;
    first.invoke_accessible_default_action();
    ensure(ui.get_inside_clicks() == 1, || "a button inside the popup did not work".into())?;
    ui.invoke_toggle();
    settle();
    ensure(find(&ui, "popup text").is_none(), || "the content outlives the popup".into())
}

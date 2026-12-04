//! DR1 to DR6: Drawer (docked beside the content, or an overlay with a scrim and a Tab trap made of sentinels).

use super::{Check, Entry, advance, click_at, ensure, find, find_role, key, settle};
use i_slint_backend_testing::AccessibleRole;
use nuk_tests::ui::DrawerProbe;
use slint::platform::Key;
use slint::{ComponentHandle, LogicalSize};

pub fn checks() -> Vec<Entry> {
    vec![
        ("DR1", "`auto` flips between docked and overlay at 980 px", dr1_auto),
        ("DR2", "docked: Escape closes; the opener has the focus", dr2_docked_escape),
        ("DR3", "overlay: a press on the scrim closes it", dr3_scrim),
        ("DR4", "overlay: Tab from Done lands on Close, Shift+Tab from Close on Done (the sentinel hop)", dr4_trap),
        ("DR5", "reserved-width: 300 docked and open, 0 overlay or closed", dr5_reserved),
        ("DR6", "role, labels and the focus-in target", dr6_roles),
        ("DR7", "a wrong initial-focus-id falls back to the close button, and the overlay trap holds", dr7_wrong_initial),
        ("DR8", "the inspector: 300 wide at the trailing edge, a 48 px header with the close button centred in it", dr8_inspector),
    ]
}

/// DR8 (HIG redesign): the docked inspector is 300 px wide against the trailing edge, its header is 48 px high (the height of the bar)
/// with the close button centred in it at the right, and the footer's Done button ends 16 px from the edge.
fn dr8_inspector() -> Check {
    let ui = probe()?;
    open(&ui)?;
    ensure(!ui.get_is_overlay(), || "expected docked at 1000 px".into())?;
    let close = find(&ui, "Close Settings").ok_or("no close button")?;
    let (cp, cs) = (close.absolute_position(), close.size());
    ensure((cp.y + cs.height / 2.0 - 24.0).abs() < 0.5, || format!("the close button is centred at y {}, expected 24 (a 48 px header)", cp.y + cs.height / 2.0))?;
    ensure(cp.x > 700.0 && cp.x + cs.width <= 1000.0, || format!("the close button is at x {}, expected inside the 300 px panel (700 to 1000)", cp.x))?;
    let done = find(&ui, "Done").ok_or("no Done button")?;
    ensure((done.absolute_position().x + done.size().width - 984.0).abs() < 1.5, || format!("Done ends at {}, expected 984", done.absolute_position().x + done.size().width))
}

/// DR7 (audit item 8): `initial-focus-id` names no widget; nobody answers the request, so the focus would stay behind the
/// overlay and the sentinels would never engage. The close button takes it a tick later.
fn dr7_wrong_initial() -> Check {
    let ui = probe()?;
    resize(&ui, 800.0);
    ui.set_wrong_initial(true);
    ui.invoke_focus_opener();
    settle();
    ensure(ui.get_opener_focus(), || "setup: the opener did not take the focus".into())?;
    open(&ui)?;
    ensure(ui.get_is_overlay(), || "expected an overlay at 800 px".into())?;
    // `open` jumps the mock clock by 400 ms at once; the verifying timer starts inside that jump and needs its own 16 ms
    advance(20);
    ensure(ui.get_close_focus() && !ui.get_opener_focus(), || {
        format!("a wrong initial-focus-id: close {} opener {}; the focus must be on the close button", ui.get_close_focus(), ui.get_opener_focus())
    })?;
    // the trap is on: from Done, Tab goes to Close
    press(&ui, Key::Tab);
    press(&ui, Key::Tab);
    ensure(ui.get_done_focus(), || "Tab, Tab from Close did not reach Done".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_close_focus() && !ui.get_opener_focus(), || "the Tab trap does not hold after the fallback".into())
}

fn probe() -> Result<DrawerProbe, String> {
    let ui = DrawerProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    settle();
    Ok(ui)
}

fn press(ui: &DrawerProbe, k: Key) {
    key(ui, k);
    settle();
}

fn resize(ui: &DrawerProbe, w: f32) {
    ui.window().set_size(LogicalSize::new(w, 500.0));
    settle();
    settle();
}

/// Open it through the two-way `open` and let the focus-in tick and the slide run.
fn open(ui: &DrawerProbe) -> Check {
    ui.set_open(true);
    settle();
    advance(400);
    ensure(ui.get_open(), || "open did not stay true".into())
}

/// DR1: with `auto` the drawer is docked at 1000 px and an overlay at 800 px, and the change while open keeps it open.
fn dr1_auto() -> Check {
    let ui = probe()?;
    ensure(ui.get_win_w() == 1000.0 && !ui.get_is_overlay(), || format!("at 1000 px: width {}, overlay {}", ui.get_win_w(), ui.get_is_overlay()))?;
    open(&ui)?;
    resize(&ui, 800.0);
    ensure(ui.get_win_w() == 800.0, || format!("KitWindow.width = {}", ui.get_win_w()))?;
    ensure(ui.get_is_overlay() && ui.get_open(), || "at 800 px it must be an overlay and still open".into())?;
    resize(&ui, 979.0);
    ensure(ui.get_is_overlay(), || "979 px is still an overlay (SC `max-width: 979px`)".into())?;
    resize(&ui, 980.0);
    ensure(!ui.get_is_overlay() && ui.get_open(), || "980 px must be docked, still open".into())
}

/// DR2: docked, opened: the close button has the focus; Escape closes it, `closed` is reported and the opener (by
/// `opener-focus-id`) has the focus.
fn dr2_docked_escape() -> Check {
    let ui = probe()?;
    ui.invoke_focus_opener();
    settle();
    ensure(ui.get_opener_focus(), || "the opener did not take the focus".into())?;
    open(&ui)?;
    ensure(!ui.get_is_overlay(), || "expected docked".into())?;
    ensure(ui.get_close_focus() && !ui.get_opener_focus(), || {
        format!("close {} opener {}: the close button must have the focus after open", ui.get_close_focus(), ui.get_opener_focus())
    })?;
    press(&ui, Key::Escape);
    advance(50);
    ensure(!ui.get_open(), || "Escape did not close the docked drawer".into())?;
    ensure(ui.get_closed_count() == 1, || format!("closed reported {} times", ui.get_closed_count()))?;
    ensure(ui.get_opener_focus(), || "the opener did not get the focus back (opener-focus-id)".into())
}

/// DR3: overlay: a press on the scrim (left of the panel, which is 300 px wide at the right edge) closes it; a press on
/// the panel's own space does not; the stage below the scrim is inert (the opener's click does not arrive).
fn dr3_scrim() -> Check {
    let ui = probe()?;
    resize(&ui, 800.0);
    open(&ui)?;
    ensure(ui.get_is_overlay(), || "expected overlay at 800 px".into())?;
    click_at(&ui, 600.0, 450.0);
    settle();
    ensure(ui.get_open(), || "a press on the panel closed the drawer".into())?;
    click_at(&ui, 60.0, 35.0); // the opener's place: under the scrim
    settle();
    advance(50);
    ensure(!ui.get_open(), || "a press on the scrim did not close the drawer".into())?;
    ensure(ui.get_opener_clicks() == 0, || "the press reached the opener below the scrim".into())
}

/// DR4: the sentinel hop. Tab order in the panel: Close, Body action, Done. Tab from Done goes to the end sentinel,
/// which sends the focus to Close; Shift+Tab from Close goes to the start sentinel, which sends it to Done.
fn dr4_trap() -> Check {
    let ui = probe()?;
    resize(&ui, 800.0);
    open(&ui)?;
    ensure(ui.get_is_overlay() && ui.get_close_focus(), || "overlay, the close button has the focus".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_body_focus(), || {
        format!("Tab from Close did not reach the body button (close {} done {} opener {})", ui.get_close_focus(), ui.get_done_focus(), ui.get_opener_focus())
    })?;
    press(&ui, Key::Tab);
    ensure(ui.get_done_focus(), || "Tab from the body button did not reach Done".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_close_focus() && !ui.get_done_focus(), || {
        format!("Tab from Done: close {} done {} opener {}; expected Close", ui.get_close_focus(), ui.get_done_focus(), ui.get_opener_focus())
    })?;
    press(&ui, Key::Backtab);
    ensure(ui.get_done_focus() && !ui.get_close_focus(), || {
        format!("Shift+Tab from Close: close {} done {} opener {}; expected Done", ui.get_close_focus(), ui.get_done_focus(), ui.get_opener_focus())
    })?;
    // the hop runs once per press: three more rounds stay inside
    for _ in 0..3 {
        press(&ui, Key::Tab);
    }
    ensure(ui.get_close_focus() || ui.get_body_focus() || ui.get_done_focus(), || "the focus left the drawer".into())?;
    ensure(!ui.get_opener_focus(), || "the focus reached the opener behind the overlay".into())?;
    // docked: no trap and the sentinels are not stops; Tab from Done leaves (here: nowhere, or the first item)
    // a closed drawer takes no focus at all
    ui.set_open(false);
    settle();
    advance(50);
    ui.invoke_focus_opener();
    settle();
    press(&ui, Key::Tab);
    ensure(!ui.get_close_focus() && !ui.get_done_focus() && !ui.get_body_focus(), || "a closed drawer took the focus".into())?;

    // docked: no trap. Tab goes Close, Body action, Done, and from Done it LEAVES the drawer (the sentinels are not stops,
    // so it does not hop back to Close)
    resize(&ui, 1000.0);
    open(&ui)?;
    ensure(!ui.get_is_overlay() && ui.get_close_focus(), || {
        format!("docked: overlay {} close-focus {}", ui.get_is_overlay(), ui.get_close_focus())
    })?;
    press(&ui, Key::Tab);
    ensure(ui.get_body_focus(), || "docked: Tab from Close did not reach the body button".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_done_focus(), || "docked: Tab from the body button did not reach Done".into())?;
    press(&ui, Key::Tab);
    ensure(!ui.get_done_focus() && !ui.get_close_focus() && !ui.get_body_focus(), || {
        format!("docked: Tab from Done must leave the drawer (close {} body {} done {})", ui.get_close_focus(), ui.get_body_focus(), ui.get_done_focus())
    })?;
    ensure(ui.get_opener_focus(), || "docked: Tab from Done must go on to the next control (the opener, the first in the window)".into())?;
    // and Shift+Tab from the opener comes back in at Done: nothing sits in between
    press(&ui, Key::Backtab);
    ensure(ui.get_done_focus(), || {
        format!("docked: Shift+Tab from the first control did not wrap to Done (close {} body {} done {})", ui.get_close_focus(), ui.get_body_focus(), ui.get_done_focus())
    })
}

/// DR5: `reserved-width` is the panel width (300; 460 in v1) while docked and open, 0 for an overlay and while closed.
fn dr5_reserved() -> Check {
    let ui = probe()?;
    ensure(ui.get_reserved_width() == 0.0, || format!("closed: {}", ui.get_reserved_width()))?;
    open(&ui)?;
    ensure(ui.get_reserved_width() == 300.0, || format!("docked and open: {}, expected 300 (the inspector's width; v1 was 460)", ui.get_reserved_width()))?;
    resize(&ui, 800.0);
    ensure(ui.get_reserved_width() == 0.0, || format!("overlay: {}, expected 0", ui.get_reserved_width()))?;
    resize(&ui, 1000.0);
    ui.set_open(false);
    settle();
    ensure(ui.get_reserved_width() == 0.0, || format!("docked and closed: {}", ui.get_reserved_width()))
}

/// DR6: the panel is a landmark named by the title (one role for both modes: Slint's role cannot depend on a
/// property); the close button is named "Close Settings" and described "Close (Esc)"; Done is a button; with
/// `initial-focus-id` the focus goes there instead of the close button.
fn dr6_roles() -> Check {
    let ui = probe()?;
    ui.set_use_initial(true);
    settle();
    open(&ui)?;
    ensure(ui.get_body_focus() && !ui.get_close_focus(), || "initial-focus-id: the body button must have the focus".into())?;
    let panel = find_role(&ui, AccessibleRole::Complementary).ok_or("no landmark")?;
    ensure(panel.accessible_label().as_deref() == Some("Settings"), || format!("label {:?}", panel.accessible_label()))?;
    let close = find(&ui, "Close Settings").ok_or("no close button named 'Close Settings'")?;
    ensure(close.accessible_role() == Some(AccessibleRole::Button), || "close role".into())?;
    ensure(close.accessible_description().as_deref() == Some("Close (Esc)"), || format!("close description {:?}", close.accessible_description()))?;
    let done = find(&ui, "Done").ok_or("no Done button")?;
    ensure(done.accessible_role() == Some(AccessibleRole::Button), || "Done role".into())?;
    // Done closes it
    done.invoke_accessible_default_action();
    settle();
    ensure(!ui.get_open(), || "Done did not close the drawer".into())
}

//! DI1 to DI8: Dialog (a modal Slint PopupWindow over the area the app gives it).

use super::{Check, Entry, advance, click_at, ensure, find, find_role, key, settle};
use i_slint_backend_testing::AccessibleRole;
use nuk_tests::ui::DialogProbe;
use slint::platform::Key;
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![
        ("DI1", "show() puts the focus on Cancel (or on the primary button when asked)", di1_focus),
        ("DI2", "Tab and Shift+Tab cycle inside the dialog", di2_cycle),
        ("DI3", "Escape closes and cancels; busy swallows it", di3_escape),
        ("DI4", "a press on the scrim closes and cancels; busy and `dismiss-on-scrim: false` do not; the rest is inert", di4_scrim),
        ("DI5", "the primary button accepts and leaves the dialog open, by pointer action and by keyboard", di5_primary),
        ("DI6", "closing gives the focus back to the opener; opened and closed are reported", di6_return),
        ("DI7", "a group named by the title and described by the text; the body renders", di7_roles),
        ("DI8", "Escape and Cancel close, then `cancelled` once; accept does not close; busy blocks Escape and Cancel", di8_close),
        ("DI9", "a held Enter that opened the dialog does not accept it through the primary button", di9_held_enter),
    ]
}

/// DI9: the dialog is opened by Enter on its opener and the focus goes to the primary button; the Enter is still down, and
/// its auto-repeats must not accept. A fresh Enter does.
fn di9_held_enter() -> Check {
    let ui = probe()?;
    ui.set_primary_first(true);
    settle();
    ui.invoke_focus_opener();
    settle();
    press(&ui, Key::Return);
    advance(50);
    ensure(ui.get_open() && ui.get_primary_focus(), || format!("setup: open {} primary-focus {}", ui.get_open(), ui.get_primary_focus()))?;
    for _ in 0..3 {
        ui.window().dispatch_event(slint::platform::WindowEvent::KeyPressRepeated { text: Key::Return.into() });
        settle();
    }
    ensure(ui.get_accepted_count() == 0, || format!("a held Enter accepted the dialog {} times", ui.get_accepted_count()))?;
    press(&ui, Key::Return);
    ensure(ui.get_accepted_count() == 1, || format!("a fresh Enter: accepted {} times, expected 1", ui.get_accepted_count()))
}

fn probe() -> Result<DialogProbe, String> {
    let ui = DialogProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn press(ui: &DialogProbe, k: Key) {
    key(ui, k);
    settle();
}

fn open(ui: &DialogProbe) -> Check {
    ui.invoke_show_dialog();
    settle();
    advance(50);
    ensure(ui.get_open(), || "show() did not open the dialog".into())
}

/// DI1: after `show()` Cancel has the real focus; with `initial-focus: primary` the primary button has it; busy: neither.
fn di1_focus() -> Check {
    let ui = probe()?;
    open(&ui)?;
    ensure(ui.get_cancel_focus() && !ui.get_primary_focus(), || {
        format!("cancel {} primary {}: Cancel must have the focus", ui.get_cancel_focus(), ui.get_primary_focus())
    })?;
    ui.invoke_close_dialog();
    settle();
    ui.set_primary_first(true);
    settle();
    open(&ui)?;
    ensure(ui.get_primary_focus() && !ui.get_cancel_focus(), || {
        format!("initial-focus primary: cancel {} primary {}", ui.get_cancel_focus(), ui.get_primary_focus())
    })?;
    ui.invoke_close_dialog();
    settle();
    ui.set_busy(true);
    settle();
    open(&ui)?;
    ensure(!ui.get_primary_focus() && !ui.get_cancel_focus(), || "busy: a disabled button took the focus".into())
}

/// DI2: Tab goes Cancel -> primary -> Cancel (the cycle stays inside the dialog, the opener is never reached);
/// Shift+Tab goes back.
fn di2_cycle() -> Check {
    let ui = probe()?;
    open(&ui)?;
    press(&ui, Key::Tab);
    ensure(ui.get_primary_focus(), || "Tab from Cancel did not reach the primary button".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_cancel_focus() && !ui.get_opener_focus(), || "Tab from the last button did not wrap to the first".into())?;
    press(&ui, Key::Backtab);
    ensure(ui.get_primary_focus(), || "Shift+Tab from Cancel did not wrap to the primary button".into())?;
    press(&ui, Key::Backtab);
    ensure(ui.get_cancel_focus(), || "Shift+Tab from the primary button did not reach Cancel".into())
}

/// DI3: Escape closes the dialog and calls `cancelled()` once; while busy it does nothing at all.
fn di3_escape() -> Check {
    let ui = probe()?;
    open(&ui)?;
    press(&ui, Key::Escape);
    ensure(ui.get_cancelled_count() == 1, || format!("Escape: cancelled {} times, expected 1", ui.get_cancelled_count()))?;
    ensure(!ui.get_open(), || "Escape did not close the dialog".into())?;
    ui.set_busy(true);
    settle();
    open(&ui)?;
    press(&ui, Key::Escape);
    ensure(ui.get_cancelled_count() == 1 && ui.get_open(), || "busy: Escape did something".into())
}

/// DI4: the scrim closes and cancels; the top button (the title bar) is inert while open; busy: the scrim does nothing.
fn di4_scrim() -> Check {
    let ui = probe()?;
    open(&ui)?;
    click_at(&ui, 10.0, 100.0);
    settle();
    ensure(ui.get_cancelled_count() == 1 && !ui.get_open(), || {
        format!("scrim click: cancelled {} (expected 1), open {} (expected false)", ui.get_cancelled_count(), ui.get_open())
    })?;
    open(&ui)?;
    // a click on the panel's own space is not a scrim click: the panel is centred, 460 wide, in x 70..530
    click_at(&ui, 300.0, 230.0);
    settle();
    ensure(ui.get_cancelled_count() == 1 && ui.get_open(), || "a click on the panel reached the scrim".into())?;
    // the "title bar" is outside the dialog's area: inert while open
    click_at(&ui, 60.0, 25.0);
    settle();
    ensure(ui.get_top_clicks() == 0, || "a click outside the dialog's area reached the control below".into())?;
    ui.invoke_close_dialog();
    settle();
    click_at(&ui, 60.0, 25.0);
    settle();
    ensure(ui.get_top_clicks() == 1, || "the top button does not work once the dialog is closed".into())?;
    ui.set_busy(true);
    settle();
    open(&ui)?;
    click_at(&ui, 10.0, 100.0);
    settle();
    ensure(ui.get_cancelled_count() == 1, || "busy: a scrim click cancelled".into())?;
    ui.invoke_close_dialog();
    ui.set_busy(false);
    ui.set_scrim_dismiss(false);
    settle();
    open(&ui)?;
    click_at(&ui, 10.0, 100.0);
    settle();
    ensure(ui.get_cancelled_count() == 1 && ui.get_open(), || "dismiss-on-scrim: false: a scrim click cancelled".into())
}

/// DI5: the primary button accepts: through its default accessible action, and from the keyboard (Tab, Enter).
fn di5_primary() -> Check {
    let ui = probe()?;
    open(&ui)?;
    let pair = find(&ui, "Pair").ok_or("no primary button")?;
    pair.invoke_accessible_default_action();
    settle();
    ensure(ui.get_accepted_count() == 1, || format!("accepted {} times", ui.get_accepted_count()))?;
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    ensure(ui.get_accepted_count() == 2, || format!("Tab, Enter: accepted {} times, expected 2", ui.get_accepted_count()))?;
    ensure(ui.get_open(), || "accepting closed the dialog: only the app's close() does".into())?;
    // Cancel button
    let cancel = find(&ui, "Cancel").ok_or("no Cancel button")?;
    cancel.invoke_accessible_default_action();
    settle();
    ensure(ui.get_cancelled_count() == 1, || "the Cancel button did not call cancelled".into())
}

/// DI6: the focus returns to the opener after `close()` (Slint gives it back); `opened` and `closed` are reported once.
fn di6_return() -> Check {
    let ui = probe()?;
    ui.invoke_focus_opener();
    settle();
    ensure(ui.get_opener_focus(), || "the opener did not take the focus".into())?;
    open(&ui)?;
    ensure(!ui.get_opener_focus(), || "the opener kept the focus while the dialog is open".into())?;
    ensure(ui.get_opened_count() == 1 && ui.get_closed_count() == 0, || format!("opened {} closed {}", ui.get_opened_count(), ui.get_closed_count()))?;
    ui.invoke_close_dialog();
    settle();
    ensure(!ui.get_open() && ui.get_closed_count() == 1, || "close() did not close it".into())?;
    ensure(ui.get_opener_focus(), || "the focus did not return to the opener".into())
}

/// DI7: the panel is a group named by the title and described by the text; the extra body (`@children`) is rendered
/// while open and only then.
fn di7_roles() -> Check {
    let ui = probe()?;
    ensure(find(&ui, "extra body").is_none(), || "the body exists while closed".into())?;
    open(&ui)?;
    let panel = find_role(&ui, AccessibleRole::Groupbox).ok_or("no group")?;
    ensure(panel.accessible_label().as_deref() == Some("Pair a new Switch?"), || format!("label {:?}", panel.accessible_label()))?;
    ensure(panel.accessible_description().as_deref() == Some("It will replace the paired one."), || {
        format!("description {:?}", panel.accessible_description())
    })?;
    ensure(find(&ui, "extra body").is_some(), || "the body child did not render".into())?;
    for label in ["Cancel", "Pair"] {
        let b = find(&ui, label).ok_or_else(|| format!("no {label} button"))?;
        ensure(b.accessible_role() == Some(AccessibleRole::Button), || format!("{label}: role {:?}", b.accessible_role()))?;
    }
    ui.invoke_close_dialog();
    settle();
    ensure(find(&ui, "extra body").is_none(), || "the body outlives the dialog".into())
}

/// DI8: Escape closes and fires `cancelled` once; the Cancel button the same; OK fires `accepted` and the dialog stays
/// open until the app calls `close()` (twice is harmless); busy blocks Escape and Cancel (the buttons are disabled).
fn di8_close() -> Check {
    let ui = probe()?;
    // Escape
    open(&ui)?;
    press(&ui, Key::Escape);
    ensure(!ui.get_open() && ui.get_cancelled_count() == 1 && ui.get_closed_count() == 1, || {
        format!("Escape: open {} cancelled {} closed {}, expected false 1 1", ui.get_open(), ui.get_cancelled_count(), ui.get_closed_count())
    })?;
    // Cancel button
    open(&ui)?;
    let cancel = find(&ui, "Cancel").ok_or("no Cancel button")?;
    cancel.invoke_accessible_default_action();
    settle();
    ensure(!ui.get_open() && ui.get_cancelled_count() == 2 && ui.get_closed_count() == 2, || {
        format!("Cancel: open {} cancelled {} closed {}, expected false 2 2", ui.get_open(), ui.get_cancelled_count(), ui.get_closed_count())
    })?;
    // OK accepts and stays open until the app closes it
    open(&ui)?;
    let pair = find(&ui, "Pair").ok_or("no primary button")?;
    pair.invoke_accessible_default_action();
    settle();
    ensure(ui.get_open() && ui.get_accepted_count() == 1 && ui.get_cancelled_count() == 2, || {
        format!("OK: open {} accepted {} cancelled {}, expected true 1 2", ui.get_open(), ui.get_accepted_count(), ui.get_cancelled_count())
    })?;
    ui.invoke_close_dialog();
    settle();
    ui.invoke_close_dialog();
    settle();
    ensure(!ui.get_open() && ui.get_closed_count() == 3 && ui.get_cancelled_count() == 2, || {
        format!("close(): open {} closed {} cancelled {}, expected false 3 2", ui.get_open(), ui.get_closed_count(), ui.get_cancelled_count())
    })?;
    // busy: Escape and Cancel do nothing
    ui.set_busy(true);
    settle();
    open(&ui)?;
    press(&ui, Key::Escape);
    let cancel = find(&ui, "Cancel").ok_or("no Cancel button")?;
    cancel.invoke_accessible_default_action();
    settle();
    ensure(ui.get_open() && ui.get_cancelled_count() == 2, || {
        format!("busy: open {} cancelled {}, expected true 2", ui.get_open(), ui.get_cancelled_count())
    })
}

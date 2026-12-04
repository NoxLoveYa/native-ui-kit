//! DI1 to DI10: Dialog (a modal Slint PopupWindow over the area the app gives it, in the look of a HIG alert); SH1 to SH5: Sheet
//! (built like it). Both live in the `DialogProbe` window.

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
        ("DI10", "alert anatomy: 300 wide; Return is the primary button unless it is destructive; stacked at three buttons or a long label", di10_alert),
        ("SH1", "a sheet opens over the dimmed area: titled group, body, 520 wide, as high as its body up to the area less 48", sh1_open),
        ("SH2", "Tab and Shift+Tab cycle inside the sheet; the area outside is inert; the scrim cancels only when asked", sh2_trap),
        ("SH3", "Escape and Cancel close, then `cancelled` once; busy blocks them; no Cancel button, Escape still cancels", sh3_cancel),
        ("SH4", "Done reports and does NOT close, by pointer action, by Return and by keyboard; busy and a held Return do nothing; close() closes", sh4_done),
        ("SH5", "closing gives the focus back to the opener; opened and closed are reported once", sh5_focus_return),
    ]
}

fn open_sheet(ui: &DialogProbe) -> Check {
    ui.invoke_show_sheet();
    settle();
    advance(50);
    ensure(ui.get_sheet_open(), || "show() did not open the sheet".into())
}

/// SH1: the sheet is a titled group with its body; 520 wide (the area is 600); its height follows the body and stops at the area
/// less 48 px (340 - 48 = 292), where the body scrolls; the focus starts on the panel (none of the buttons or the body).
fn sh1_open() -> Check {
    let ui = probe()?;
    ensure(find(&ui, "sheet body").is_none(), || "the body exists while closed".into())?;
    open_sheet(&ui)?;
    ensure(ui.get_sheet_opened_count() == 1 && ui.get_sheet_closed_count() == 0, || {
        format!("opened {} closed {}", ui.get_sheet_opened_count(), ui.get_sheet_closed_count())
    })?;
    let panel = find_role(&ui, AccessibleRole::Groupbox).ok_or("no group")?;
    ensure(panel.accessible_label().as_deref() == Some("New Profile"), || format!("label {:?}", panel.accessible_label()))?;
    ensure(find(&ui, "sheet body").is_some() && find(&ui, "Field").is_some(), || "the body did not render".into())?;
    for label in ["Cancel", "Done"] {
        let b = find(&ui, label).ok_or_else(|| format!("no {label} button"))?;
        ensure(b.accessible_role() == Some(AccessibleRole::Button), || format!("{label}: role {:?}", b.accessible_role()))?;
    }
    let (w, h) = (ui.get_sheet_w(), ui.get_sheet_h());
    ensure((w - 520.0).abs() < 0.5, || format!("width {w}, expected 520"))?;
    ensure(h > 100.0 && h < 291.0, || format!("height {h}: expected the height of a short body, between 100 and 291"))?;
    let size = panel.size();
    ensure((size.width - w).abs() < 0.5 && (size.height - h).abs() < 0.5, || format!("the panel is {size:?}, the Sheet says {w} x {h}"))?;
    ensure(!ui.get_sheet_cancel_focus() && !ui.get_sheet_done_focus() && !ui.get_body_focus() && !ui.get_opener2_focus(), || {
        "the focus should be on the panel itself".into()
    })?;
    // a tall body: the panel stops at the area less 48 px
    ui.invoke_close_sheet();
    ui.set_sheet_tall(true);
    settle();
    open_sheet(&ui)?;
    ensure((ui.get_sheet_h() - 292.0).abs() < 0.5, || format!("tall body: height {}, expected 292", ui.get_sheet_h()))?;
    ui.invoke_close_sheet();
    settle();
    ensure(find(&ui, "sheet body").is_none(), || "the body outlives the sheet".into())
}

/// SH2: Tab goes body -> Cancel -> Done -> body (the cycle stays inside, the opener is never reached) and Shift+Tab goes back;
/// a press on the title bar stand-in is swallowed; a press on the dimmed area does nothing, unless `dismiss-on-scrim`.
fn sh2_trap() -> Check {
    let ui = probe()?;
    ui.invoke_focus_opener2();
    settle();
    open_sheet(&ui)?;
    press(&ui, Key::Tab);
    ensure(ui.get_body_focus(), || "the first Tab did not land on the body".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_sheet_cancel_focus(), || "the second Tab did not reach Cancel".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_sheet_done_focus(), || "the third Tab did not reach Done".into())?;
    press(&ui, Key::Tab);
    ensure(ui.get_body_focus() && !ui.get_opener2_focus(), || "Tab from the last button did not wrap to the body".into())?;
    press(&ui, Key::Backtab);
    ensure(ui.get_sheet_done_focus(), || "Shift+Tab from the body did not wrap to Done".into())?;
    // the area outside the sheet is inert, and the dimmed area does not cancel by default
    click_at(&ui, 60.0, 25.0);
    settle();
    ensure(ui.get_top_clicks() == 0, || "a click outside the sheet's area reached the control below".into())?;
    click_at(&ui, 10.0, 100.0);
    settle();
    ensure(ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 0, || "a press on the dimmed area closed the sheet".into())?;
    ui.invoke_close_sheet();
    ui.set_sheet_dismiss(true);
    settle();
    open_sheet(&ui)?;
    click_at(&ui, 10.0, 100.0);
    settle();
    ensure(!ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 1, || {
        format!("dismiss-on-scrim: open {} cancelled {}, expected false 1", ui.get_sheet_open(), ui.get_sheet_cancelled_count())
    })?;
    // a click on the panel itself is not a scrim click
    open_sheet(&ui)?;
    click_at(&ui, 300.0, 230.0);
    settle();
    ensure(ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 1, || "a click on the panel reached the scrim".into())
}

/// SH3: Escape and the Cancel button close and report once; busy blocks both; without a Cancel button Escape still cancels.
fn sh3_cancel() -> Check {
    let ui = probe()?;
    open_sheet(&ui)?;
    press(&ui, Key::Escape);
    ensure(!ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 1 && ui.get_sheet_closed_count() == 1, || {
        format!("Escape: open {} cancelled {} closed {}, expected false 1 1", ui.get_sheet_open(), ui.get_sheet_cancelled_count(), ui.get_sheet_closed_count())
    })?;
    open_sheet(&ui)?;
    find(&ui, "Cancel").ok_or("no Cancel button")?.invoke_accessible_default_action();
    settle();
    ensure(!ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 2 && ui.get_sheet_closed_count() == 2, || {
        format!("Cancel: open {} cancelled {} closed {}, expected false 2 2", ui.get_sheet_open(), ui.get_sheet_cancelled_count(), ui.get_sheet_closed_count())
    })?;
    // busy
    ui.set_sheet_busy(true);
    settle();
    open_sheet(&ui)?;
    press(&ui, Key::Escape);
    find(&ui, "Cancel").ok_or("no Cancel button")?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 2, || "busy: Escape or Cancel did something".into())?;
    ui.invoke_close_sheet();
    ui.set_sheet_busy(false);
    // no Cancel button
    ui.set_sheet_cancel(false);
    settle();
    open_sheet(&ui)?;
    ensure(find(&ui, "Cancel").is_none() && find(&ui, "Done").is_some(), || "show-cancel: false still shows Cancel".into())?;
    press(&ui, Key::Escape);
    ensure(!ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 3, || {
        format!("without Cancel, Escape: open {} cancelled {}, expected false 3", ui.get_sheet_open(), ui.get_sheet_cancelled_count())
    })
}

/// SH4: Done reports `done()` through its default action, with Return on the panel and with Return on the focused button, and
/// never closes; the app's `close()` closes without `cancelled`; busy blocks it; a held Return does nothing.
fn sh4_done() -> Check {
    let ui = probe()?;
    open_sheet(&ui)?;
    find(&ui, "Done").ok_or("no Done button")?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_sheet_done_count() == 1 && ui.get_sheet_open() && ui.get_sheet_cancelled_count() == 0, || {
        format!("Done: done {} open {} cancelled {}, expected 1 true 0", ui.get_sheet_done_count(), ui.get_sheet_open(), ui.get_sheet_cancelled_count())
    })?;
    // Return with the focus on the panel
    press(&ui, Key::Return);
    ensure(ui.get_sheet_done_count() == 2 && ui.get_sheet_open(), || format!("Return on the panel: done {}, expected 2", ui.get_sheet_done_count()))?;
    // a held Return does nothing
    ui.window().dispatch_event(slint::platform::WindowEvent::KeyPressRepeated { text: Key::Return.into() });
    settle();
    ensure(ui.get_sheet_done_count() == 2, || format!("a held Return called done(): {}", ui.get_sheet_done_count()))?;
    // Tab, Tab, Tab to Done and Return
    press(&ui, Key::Tab);
    press(&ui, Key::Tab);
    press(&ui, Key::Tab);
    ensure(ui.get_sheet_done_focus(), || "setup: Done has no focus".into())?;
    press(&ui, Key::Return);
    ensure(ui.get_sheet_done_count() == 3 && ui.get_sheet_open(), || format!("Return on Done: done {}, expected 3", ui.get_sheet_done_count()))?;
    // the app closes it
    ui.invoke_close_sheet();
    settle();
    ui.invoke_close_sheet();
    settle();
    ensure(!ui.get_sheet_open() && ui.get_sheet_closed_count() == 1 && ui.get_sheet_cancelled_count() == 0, || {
        format!("close(): open {} closed {} cancelled {}, expected false 1 0", ui.get_sheet_open(), ui.get_sheet_closed_count(), ui.get_sheet_cancelled_count())
    })?;
    // busy
    ui.set_sheet_busy(true);
    settle();
    open_sheet(&ui)?;
    press(&ui, Key::Return);
    find(&ui, "Done").ok_or("no Done button")?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_sheet_done_count() == 3, || format!("busy: done() was called ({} x)", ui.get_sheet_done_count()))
}

/// SH5: the focus returns to the opener after `close()` (Slint gives it back); `opened` and `closed` are reported once.
fn sh5_focus_return() -> Check {
    let ui = probe()?;
    ui.invoke_focus_opener2();
    settle();
    ensure(ui.get_opener2_focus(), || "the opener did not take the focus".into())?;
    open_sheet(&ui)?;
    ensure(!ui.get_opener2_focus(), || "the opener kept the focus while the sheet is open".into())?;
    ensure(ui.get_sheet_opened_count() == 1 && ui.get_sheet_closed_count() == 0, || {
        format!("opened {} closed {}", ui.get_sheet_opened_count(), ui.get_sheet_closed_count())
    })?;
    ui.invoke_close_sheet();
    settle();
    ensure(!ui.get_sheet_open() && ui.get_sheet_closed_count() == 1, || "close() did not close it".into())?;
    ensure(ui.get_opener2_focus(), || "the focus did not return to the opener".into())?;
    // Escape returns it too
    open_sheet(&ui)?;
    press(&ui, Key::Escape);
    ensure(ui.get_opener2_focus() && ui.get_sheet_opened_count() == 2 && ui.get_sheet_closed_count() == 2, || {
        format!("after Escape: opener focus {}, opened {} closed {}", ui.get_opener2_focus(), ui.get_sheet_opened_count(), ui.get_sheet_closed_count())
    })
}

/// DI10: an alert is 300 wide; with the default `initial-focus` the primary button has the focus and Return accepts, unless the
/// primary button is destructive (then Cancel has the focus and Return is Cancel); Return on a part that does not use it (an
/// accessory) is the primary button unless destructive; the buttons sit side by side, and are stacked full width at three
/// buttons or when a label is over 14 characters.
fn di10_alert() -> Check {
    // width
    let ui = probe()?;
    ui.set_auto_focus(true);
    settle();
    open(&ui)?;
    let panel = find_role(&ui, AccessibleRole::Groupbox).ok_or("no group")?;
    ensure((panel.size().width - 300.0).abs() < 0.5, || format!("the alert is {} wide, expected 300", panel.size().width))?;
    // side by side: Cancel leading, the primary trailing, each half of the 260 px inside the padding
    let (cancel, pair) = (find(&ui, "Cancel").ok_or("no Cancel")?, find(&ui, "Pair").ok_or("no Pair")?);
    ensure(!ui.get_stacked(), || "two short labels are stacked".into())?;
    ensure((cancel.absolute_position().y - pair.absolute_position().y).abs() < 0.5 && cancel.absolute_position().x < pair.absolute_position().x, || {
        format!("not side by side: Cancel {:?}, Pair {:?}", cancel.absolute_position(), pair.absolute_position())
    })?;
    ensure((cancel.size().width - 126.0).abs() < 0.5 && (pair.size().width - 126.0).abs() < 0.5, || {
        format!("button widths {} and {}, expected 126 each", cancel.size().width, pair.size().width)
    })?;
    // default focus: the primary button; Return accepts and the dialog stays open
    ensure(ui.get_primary_focus() && !ui.get_cancel_focus(), || {
        format!("auto focus: primary {} cancel {}, expected the primary button", ui.get_primary_focus(), ui.get_cancel_focus())
    })?;
    press(&ui, Key::Return);
    ensure(ui.get_accepted_count() == 1 && ui.get_open() && ui.get_cancelled_count() == 0, || {
        format!("Return: accepted {} open {} cancelled {}, expected 1 true 0", ui.get_accepted_count(), ui.get_open(), ui.get_cancelled_count())
    })?;

    // destructive: Cancel has the focus and Return is Cancel, never the destructive button
    let ui = probe()?;
    ui.set_auto_focus(true);
    ui.set_danger(true);
    settle();
    open(&ui)?;
    ensure(ui.get_cancel_focus() && !ui.get_primary_focus(), || "a destructive primary button took the default focus".into())?;
    press(&ui, Key::Return);
    ensure(ui.get_accepted_count() == 0 && ui.get_cancelled_count() == 1 && !ui.get_open(), || {
        format!("Return, destructive: accepted {} cancelled {} open {}, expected 0 1 false", ui.get_accepted_count(), ui.get_cancelled_count(), ui.get_open())
    })?;

    // Return with the focus on an accessory that does not use it: the primary button, unless destructive
    let ui = probe()?;
    ui.set_auto_focus(true);
    ui.set_accessory(true);
    settle();
    open(&ui)?;
    press(&ui, Key::Backtab); // Cancel
    press(&ui, Key::Backtab); // the accessory
    ensure(ui.get_acc_focus(), || "setup: the accessory has no focus".into())?;
    press(&ui, Key::Return);
    ensure(ui.get_accepted_count() == 1 && ui.get_open(), || format!("Return on an accessory: accepted {}, expected 1", ui.get_accepted_count()))?;
    ui.invoke_close_dialog();
    ui.set_danger(true);
    settle();
    open(&ui)?;
    press(&ui, Key::Backtab); // the accessory (Cancel has the focus)
    ensure(ui.get_acc_focus(), || "setup: the accessory has no focus (destructive)".into())?;
    press(&ui, Key::Return);
    ensure(ui.get_accepted_count() == 1 && ui.get_open(), || "Return on an accessory accepted a destructive primary button".into())?;

    // stacked: a long label
    let ui = probe()?;
    ui.set_long_primary(true);
    settle();
    open(&ui)?;
    ensure(ui.get_stacked(), || "a label over 14 characters did not stack the buttons".into())?;
    let (cancel, pair) = (find(&ui, "Cancel").ok_or("no Cancel")?, find(&ui, "Replace the Paired Switch").ok_or("no primary")?);
    ensure((cancel.absolute_position().x - pair.absolute_position().x).abs() < 0.5 && pair.absolute_position().y < cancel.absolute_position().y, || {
        format!("not stacked with the primary on top: Cancel {:?}, primary {:?}", cancel.absolute_position(), pair.absolute_position())
    })?;
    ensure((cancel.size().width - 260.0).abs() < 0.5 && (pair.size().width - 260.0).abs() < 0.5, || "stacked buttons are not full width (260)".into())?;
    // three buttons: stacked, primary / alternate / Cancel from the top, and the alternate reports without closing
    let ui = probe()?;
    ui.set_alt("Maybe Later".into());
    settle();
    open(&ui)?;
    ensure(ui.get_stacked(), || "three buttons are not stacked".into())?;
    let (cancel, pair, alt) = (find(&ui, "Cancel").ok_or("no Cancel")?, find(&ui, "Pair").ok_or("no Pair")?, find(&ui, "Maybe Later").ok_or("no alternate")?);
    let (cy, py, ay) = (cancel.absolute_position().y, pair.absolute_position().y, alt.absolute_position().y);
    ensure(py < ay && ay < cy && ((ay - py) - 36.0).abs() < 0.5 && ((cy - ay) - 36.0).abs() < 0.5, || {
        format!("order from the top: primary {py}, alternate {ay}, Cancel {cy}; expected 36 px apart")
    })?;
    alt.invoke_accessible_default_action();
    settle();
    ensure(ui.get_alt_count() == 1 && ui.get_open() && ui.get_cancelled_count() == 0, || "the alternate button closed the dialog or did not report".into())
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

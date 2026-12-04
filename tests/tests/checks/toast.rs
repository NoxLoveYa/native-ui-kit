//! TO1 to TO8: the toast (`ToastQueue` into the `KitToast` global of a probe window, the Toast widget, Ctrl+Z).

use super::{Check, Entry, advance, chord, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk::toast::{ToastQueue, ToastView};
use nuk_tests::ui::{KitFocus, KitToast, Theme, ToastBareProbe, ToastProbe};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::cell::Cell;
use std::rc::Rc;

pub fn checks() -> Vec<Entry> {
    vec![
        ("TO1", "duration_for is 4000 ms + 40 ms per character", to1_duration),
        ("TO2", "show opens the toast; it closes at 4000 + 40 n ms to the millisecond", to2_timer),
        ("TO3", "pointer or focus on the toast holds the timer; the release starts it over in full", to3_hold),
        ("TO4", "a new show replaces the text, counts seq and restarts the timer", to4_replace),
        ("TO5", "the Undo button and Ctrl+Z run the undo once; Ctrl+Z is not taken from a text field", to5_undo),
        ("TO6", "the undo outlives the toast; the next show clears it", to6_undo_lifetime),
        ("TO7", "the message is a polite live region; Undo and Dismiss are buttons; a disabled Undo ignores its default action", to7_a11y),
        ("TO8", "Dismiss by a click hides it, and the next toast still times out", to8_dismiss),
        ("TO9", "a bare `Toast { }` compiles and sits at the bottom centre of the window", to9_bare),
        ("TO10", "an Undo that goes away with the focus does not hold later toasts", to10_undo_focus_gone),
        ("TO11", "a one-line toast is a 36 px capsule (two 4 px paddings round the 28 px Dismiss button)", to11_capsule),
        ("TO12", "the Undo link is a Tab stop and runs the undo once by Enter and by Space, never twice on a held Enter", to12_link_keys),
    ]
}

/// TO11: one line of text: the toast is 36 high (`size.control` + 2 x `space.xs`), so its radius, half of that, is a capsule; it
/// is as wide as its content (icon, text, Dismiss) and no wider than `limit-width`.
fn to11_capsule() -> Check {
    let (ui, q) = probe()?;
    q.show("Saved");
    settle();
    advance(300);
    let t = ui.global::<Theme>().get_t();
    let want = t.size.control + 2.0 * t.space.xs;
    ensure((ui.get_toast_height() - want).abs() < 0.01, || format!("height {}, expected {want}", ui.get_toast_height()))?;
    ensure(want == 36.0, || format!("the spec's toast is 36 high, the tokens give {want}"))?;
    ensure(ui.get_toast_width() > 100.0 && ui.get_toast_width() <= 400.0, || format!("width {}", ui.get_toast_width()))?;
    // the Undo link adds its width, not its height
    q.show_with_undo("Saved", || {});
    settle();
    advance(300);
    ensure((ui.get_toast_height() - want).abs() < 0.01, || format!("height with Undo {}, expected {want}", ui.get_toast_height()))
}

/// TO12: Tab, Tab puts the focus on the Undo link (Anchor, Other, Undo); Enter runs the undo once and hides the toast; a held
/// Enter (auto-repeat) runs nothing; Space runs it on release.
fn to12_link_keys() -> Check {
    let (ui, q) = probe()?;
    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    key(&ui, Key::Tab);
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_held(), || "the Undo link did not take the focus on the second Tab".into())?;
    ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: Key::Return.into() });
    settle();
    ensure(ran.get() == 0, || "a held Enter ran the undo".into())?;
    key(&ui, Key::Return);
    settle();
    ensure(ran.get() == 1 && !ui.get_open(), || format!("Enter: ran {} times, open {}", ran.get(), ui.get_open()))?;

    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    ui.invoke_focus_anchor();
    settle();
    key(&ui, Key::Tab);
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_held(), || "setup: the Undo link has no focus".into())?;
    key(&ui, Key::Space);
    settle();
    ensure(ran.get() == 1 && !ui.get_open(), || format!("Space: ran {} times, open {}", ran.get(), ui.get_open()))
}

/// TO9 (review gap R3): `Toast { }` with no `x`, `y` or width used to fail to compile ("Cannot specify both 'width' and
/// 'max-width'"). The probe is one; it floats at the bottom centre, 48 px above the bottom edge.
fn to9_bare() -> Check {
    let ui = ToastBareProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    let size = ui.window().size();
    let (ww, wh) = (size.width as f32, size.height as f32);
    let (x, y, w, h) = (ui.get_toast_x(), ui.get_toast_y(), ui.get_toast_width(), ui.get_toast_height());
    ensure(w > 0.0 && h > 0.0 && w <= 560.0, || format!("size {w} x {h}"))?;
    ensure((x - (ww - w) / 2.0).abs() < 1.0, || format!("x {x}, expected {} (window {ww})", (ww - w) / 2.0))?;
    ensure((y - (wh - h - 48.0)).abs() < 1.0, || format!("y {y}, expected {} (window {wh})", wh - h - 48.0))
}

/// The probe window with a queue attached: what `toast_glue!` writes, spelled out (a trait impl for the generated
/// type would be an orphan impl in a check crate).
fn probe() -> Result<(ToastProbe, ToastQueue), String> {
    let ui = ToastProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    let q = ToastQueue::new();
    let (weak, for_actions) = (ui.as_weak(), ui.as_weak());
    q.attach_with(
        move |v: &ToastView| {
            let Some(ui) = weak.upgrade() else { return false };
            let t = ui.global::<KitToast>();
            t.set_open(v.open);
            t.set_text(v.text.as_str().into());
            t.set_can_undo(v.can_undo);
            t.set_seq(i32::try_from(v.seq).unwrap_or(i32::MAX));
            true
        },
        move |a| {
            let Some(ui) = for_actions.upgrade() else { return };
            let t = ui.global::<KitToast>();
            t.on_dismiss({
                let a = a.clone();
                move || a.dismiss()
            });
            t.on_undo({
                let a = a.clone();
                move || a.undo()
            });
            t.on_hold(move |on| a.hold(on));
        },
    );
    ui.invoke_focus_anchor();
    settle();
    Ok((ui, q))
}

fn counter() -> (Rc<Cell<u32>>, impl FnOnce() + 'static) {
    let n = Rc::new(Cell::new(0));
    let n2 = n.clone();
    (n, move || n2.set(n2.get() + 1))
}

/// The pointer at the middle of the toast.
fn hover_toast(ui: &ToastProbe) {
    let (x, y) = (ui.get_toast_x() + ui.get_toast_width() / 2.0, ui.get_toast_y() + ui.get_toast_height() / 2.0);
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    settle();
}

fn hover_away(ui: &ToastProbe) {
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(600.0, 20.0) });
    settle();
}

/// TO1: the formula, in characters (not bytes).
fn to1_duration() -> Check {
    for (text, ms) in [("", 4000), ("abc", 4120), ("é€", 4080), (&"x".repeat(100), 8000)] {
        let d = ToastQueue::duration_for(text).as_millis();
        ensure(d == ms, || format!("{text:?}: {d} ms, expected {ms}"))?;
    }
    Ok(())
}

/// TO2: `show` reaches `KitToast`; the timer is 4000 + 40 n ms.
fn to2_timer() -> Check {
    let (ui, q) = probe()?;
    ensure(!ui.get_open(), || "open before any toast".into())?;
    q.show("Saved"); // 5 characters: 4200 ms
    settle();
    ensure(ui.get_open() && ui.get_text() == "Saved" && ui.get_seq() == 1, || {
        format!("open {} text {:?} seq {}", ui.get_open(), ui.get_text(), ui.get_seq())
    })?;
    advance(4199);
    ensure(ui.get_open(), || "closed 1 ms early".into())?;
    advance(1);
    ensure(!ui.get_open(), || "still open at 4200 ms".into())?;
    ensure(!q.view().open, || "the queue disagrees".into())
}

/// TO3: the pointer over the toast, or the focus on a button of it, stops the timer; letting go starts it over.
fn to3_hold() -> Check {
    let (ui, q) = probe()?;
    q.show("hold me"); // 7 characters: 4280 ms
    settle();
    advance(3000);
    hover_toast(&ui);
    ensure(ui.get_held(), || "the pointer over the toast did not hold it".into())?;
    advance(120_000);
    ensure(ui.get_open(), || "the toast closed while the pointer was on it".into())?;
    hover_away(&ui);
    ensure(!ui.get_held(), || "still held after the pointer left".into())?;
    advance(4279);
    ensure(ui.get_open(), || "the timer did not start over in full".into())?;
    advance(1);
    ensure(!ui.get_open(), || "did not close 4280 ms after the release".into())?;

    // focus on Dismiss: Anchor, Other, then the toast's buttons in the window's order
    q.show("hold me"); // no undo: the toast's only Tab stop is Dismiss
    settle();
    advance(1000);
    key(&ui, Key::Tab);
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_held(), || "the focus on Dismiss did not hold the toast".into())?;
    advance(120_000);
    ensure(ui.get_open(), || "the toast closed while its Dismiss button had the focus".into())?;
    ui.invoke_focus_anchor();
    settle();
    ensure(!ui.get_held(), || "still held after the focus left".into())?;
    advance(4279);
    ensure(ui.get_open(), || "no full restart after the focus left".into())?;
    advance(1);
    ensure(!ui.get_open(), || "did not close after the focus left".into())?;

    // focus on Undo (Anchor, Other, Undo): holds as well, and the release starts over in full
    q.show_with_undo("hold me", || {}); // 4280 ms
    settle();
    advance(1000);
    key(&ui, Key::Tab);
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_held(), || "the focus on Undo did not hold the toast".into())?;
    advance(120_000);
    ensure(ui.get_open(), || "the toast closed while its Undo button had the focus".into())?;
    ui.invoke_focus_anchor();
    settle();
    ensure(!ui.get_held(), || "still held after the focus left Undo".into())?;
    advance(4279);
    ensure(ui.get_open(), || "no full restart after the focus left Undo".into())?;
    advance(1);
    ensure(!ui.get_open(), || "did not close after the focus left Undo".into())
}

/// TO4: the latest toast wins and runs its own time.
fn to4_replace() -> Check {
    let (ui, q) = probe()?;
    q.show("one");
    settle();
    advance(4000);
    q.show("two"); // 3 characters: 4120 ms from now
    settle();
    ensure(ui.get_text() == "two" && ui.get_seq() == 2 && ui.get_open(), || {
        format!("text {:?} seq {} open {}", ui.get_text(), ui.get_seq(), ui.get_open())
    })?;
    advance(4119);
    ensure(ui.get_open(), || "the first toast's timer closed the second".into())?;
    advance(1);
    ensure(!ui.get_open(), || "the second toast did not close on its own time".into())?;
    q.show("two");
    settle();
    ensure(ui.get_seq() == 3 && ui.get_open(), || "the same text must still count and reopen".into())
}

/// TO5: the Undo button, and Ctrl+Z from the focus anywhere in the window (not in a text field).
fn to5_undo() -> Check {
    let (ui, q) = probe()?;
    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    ensure(ui.get_can_undo(), || "can-undo not set".into())?;
    let button = find(&ui, "Undo").ok_or("no Undo button while an undo is offered")?;
    ensure(button.accessible_description().as_deref() == Some("Undo (Ctrl+Z)"), || format!("description {:?}", button.accessible_description()))?;
    button.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ran.get() == 1, || format!("the Undo button ran the undo {} times", ran.get()))?;
    ensure(!ui.get_open() && !ui.get_can_undo(), || "the toast did not hide and clear the undo".into())?;

    // Ctrl+Z with the focus on the anchor button: KitRoot's binding
    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    ui.invoke_focus_anchor();
    settle();
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 1, || format!("Ctrl+Z ran the undo {} times", ran.get()))?;
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 1, || "Ctrl+Z ran the undo a second time".into())?;

    // not while a text field has the focus
    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    ui.global::<KitFocus>().set_text_editing(true);
    settle();
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 0, || "Ctrl+Z ran the undo while a text field was being edited".into())?;
    ui.global::<KitFocus>().set_text_editing(false);
    settle();
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 1, || "Ctrl+Z did not work once the text field let go".into())?;

    // a real, focused, read-only TextField owns Ctrl+Z as well (the flag is its focus, not its editability)
    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    ui.invoke_focus_notes();
    settle();
    ensure(ui.get_notes_focus() && ui.global::<KitFocus>().get_text_editing(), || {
        format!("setup: the read-only field has the focus {}, text-editing {}", ui.get_notes_focus(), ui.global::<KitFocus>().get_text_editing())
    })?;
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 0, || "Ctrl+Z ran the undo while a read-only text field had the focus".into())?;
    ui.invoke_focus_anchor();
    settle();
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 1, || "Ctrl+Z did not work once the focus left the read-only field".into())
}

/// TO10 (audit AU3): Undo has the focus and goes away (a plain toast replaces its toast); the next undoable toast must
/// still time out, not be held by the focus the destroyed button never reported losing.
fn to10_undo_focus_gone() -> Check {
    let (ui, q) = probe()?;
    q.show_with_undo("Removed Denoise", || {});
    settle();
    key(&ui, Key::Tab); // Other
    key(&ui, Key::Tab); // Undo
    settle();
    ensure(ui.get_held(), || "setup: the focus on Undo did not hold the toast".into())?;
    q.show("Saved"); // Undo goes away while it has the focus
    settle();
    advance(20);
    ensure(!ui.get_held(), || "a toast without an Undo is held by the Undo that went away".into())?;
    advance(ToastQueue::duration_for("Saved").as_millis() as u64);
    ensure(!ui.get_open(), || "the plain toast did not time out".into())?;
    q.show_with_undo("Removed Gate", || {});
    settle();
    advance(20);
    ensure(!ui.get_held(), || "the next undoable toast is held by a stale undo-focus".into())?;
    advance(ToastQueue::duration_for("Removed Gate").as_millis() as u64);
    ensure(!ui.get_open(), || "the next undoable toast never timed out".into())?;
    // and the same after Undo was clicked
    q.show_with_undo("Removed Gate", || {});
    settle();
    find(&ui, "Undo").ok_or("no Undo")?.mock_single_click(PointerEventButton::Left);
    settle();
    advance(20);
    q.show_with_undo("Removed EQ", || {});
    settle();
    advance(20);
    ensure(!ui.get_held(), || "the toast after an Undo click is held".into())?;
    advance(ToastQueue::duration_for("Removed EQ").as_millis() as u64);
    ensure(!ui.get_open(), || "the toast after an Undo click never timed out".into())
}

/// TO6: an undo is for the next Ctrl+Z, not for the toast on screen: it survives the toast, and the next `show` ends it.
fn to6_undo_lifetime() -> Check {
    let (ui, q) = probe()?;
    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    settle();
    advance(ToastQueue::duration_for("Removed Denoise").as_millis() as u64);
    ensure(!ui.get_open() && ui.get_can_undo(), || format!("after the timer: open {} can-undo {}", ui.get_open(), ui.get_can_undo()))?;
    ensure(find(&ui, "Undo").is_none(), || "the Undo button stays on a hidden toast".into())?;
    ui.invoke_focus_anchor();
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 1, || "Ctrl+Z after the toast went did not run the undo".into())?;

    let (ran, undo) = counter();
    q.show_with_undo("Removed Denoise", undo);
    q.dismiss();
    settle();
    ensure(ui.get_can_undo() && !ui.get_open(), || "dismiss must keep the undo".into())?;
    q.show("Saved");
    settle();
    ensure(!ui.get_can_undo(), || "the next show kept the undo".into())?;
    chord(&ui, &[Key::Control], "z");
    settle();
    ensure(ran.get() == 0, || "an undo from before the next show still ran".into())?;
    ensure(!q.undo(), || "the queue still had an undo".into())
}

/// TO7: roles and names: the message is a polite live text; Undo and Dismiss are buttons.
fn to7_a11y() -> Check {
    let (ui, q) = probe()?;
    let (_, undo) = counter();
    q.show_with_undo("Moved to step 2", undo);
    settle();
    let msg = find(&ui, "Moved to step 2").ok_or("no element carries the message")?;
    ensure(msg.accessible_role() == Some(testing::AccessibleRole::Text), || format!("message role {:?}", msg.accessible_role()))?;
    ensure(msg.accessible_live_region() == Some(testing::AccessibleLiveness::Polite), || {
        format!("live region {:?}", msg.accessible_live_region())
    })?;
    let undo = find(&ui, "Undo").ok_or("no Undo")?;
    let dismiss = find(&ui, "Dismiss").ok_or("no Dismiss")?;
    ensure(undo.accessible_role() == Some(testing::AccessibleRole::Button), || "Undo is not a button".into())?;
    ensure(dismiss.accessible_role() == Some(testing::AccessibleRole::Button), || "Dismiss is not a button".into())?;
    ensure(undo.accessible_checkable() != Some(true), || "Undo says it is a toggle".into())?;
    q.show("Saved");
    settle();
    ensure(find(&ui, "Undo").is_none(), || "Undo shows without an undo".into())?;
    ensure(find(&ui, "Saved").is_some() && find(&ui, "Dismiss").is_some(), || "the next message is not in the tree".into())?;

    // A node an assistive technology still holds: while the undo is on offer its default action runs it, once the toast has no undo
    // (the link is disabled) the same node does nothing.
    let hits = Rc::new(Cell::new(0));
    ui.global::<KitToast>().on_undo({
        let hits = hits.clone();
        move || hits.set(hits.get() + 1)
    });
    let (_, undo_fn) = counter();
    q.show_with_undo("Moved to step 3", undo_fn);
    settle();
    let held = find(&ui, "Undo").ok_or("no Undo with an undo on offer")?;
    held.invoke_accessible_default_action();
    settle();
    ensure(hits.get() == 1, || format!("the default action of an enabled Undo ran the undo {} times, expected 1", hits.get()))?;
    q.show("Saved again");
    settle();
    ensure(!ui.get_can_undo(), || "setup: the next show kept the undo".into())?;
    held.invoke_accessible_default_action();
    settle();
    ensure(hits.get() == 1, || format!("the default action of a disabled Undo ran the undo ({} runs, expected 1)", hits.get()))
}

/// TO8: Dismiss by a click hides the toast (the focus stays on the hidden button, which must not hold the next toast).
fn to8_dismiss() -> Check {
    let (ui, q) = probe()?;
    q.show("First");
    settle();
    find(&ui, "Dismiss").ok_or("no Dismiss")?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(!ui.get_open() && !q.view().open, || "Dismiss did not hide the toast".into())?;
    ensure(!ui.get_held(), || "a hidden toast is held".into())?;
    q.show("Second"); // 6 characters: 4240 ms
    settle();
    ensure(!ui.get_held(), || "the new toast is held by the hidden button's focus".into())?;
    advance(4239);
    ensure(ui.get_open(), || "closed early".into())?;
    advance(1);
    ensure(!ui.get_open(), || "the toast after a Dismiss click never timed out".into())
}

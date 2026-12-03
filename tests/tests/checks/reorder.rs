//! RL1 to RL5 and RL7: ReorderList and ReorderRow (RL6, `nuk::reorder::move_in`, is a Rust unit test in
//! `crates/nuk/src/reorder.rs`: `cargo test -p nuk reorder`).

use super::{Check, Entry, advance, centre, chord, ensure, find, key, settle, type_text};
use i_slint_backend_testing::{AccessibleLiveness, AccessibleRole, ElementHandle};
use nuk_tests::ui::ReorderProbe;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

pub fn checks() -> Vec<Entry> {
    vec![
        ("RL1", "ReorderMath: the chainDrag.ts table", rl1_math),
        ("RL2", "keyboard lift, Down twice, Space: moved(1, 3), announcements", rl2_keyboard),
        ("RL3", "Escape, Tab and leaving the grip cancel", rl3_cancel),
        ("RL4", "Alt+Down and Alt+Up on a row move it one step; the ends are no-ops", rl4_alt),
        ("RL5", "a pointer drag of the grip over the next rows: moved, line, cancel", rl5_pointer),
        ("RL7", "roles: list, list-item with index and count, grip button and its label", rl7_a11y),
        ("RL8", "the edge zone scrolls the list while a row is dragged, and only then", rl8_edge_scroll),
        ("RL9", "the list scrolls with the wheel; a mouse drag of its content does not pan it", rl9_wheel_not_pan),
    ]
}

const ROWS: [&str; 4] = ["Denoise", "Gate", "EQ", "Limiter"];

fn probe() -> Result<ReorderProbe, String> {
    let ui = ReorderProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// The grip of row `i` (a button named "Move <row>, step n of 4").
fn grip(ui: &ReorderProbe, i: usize) -> Result<ElementHandle, String> {
    let name = format!("Move {}, step {} of {}", ROWS[i], i + 1, ROWS.len());
    find(ui, &name).ok_or_else(|| format!("no grip named {name:?}"))
}

/// Press the primary button on the grip of row `i` and release it without moving: the grip takes the focus.
fn click_grip(ui: &ReorderProbe, i: usize) -> Check {
    grip(ui, i)?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_grip_focus() == i as i32, || format!("a click on grip {i}: the focus is on grip {}", ui.get_grip_focus()))
}

/// RL1: the pure logic of Better-Cam's `chainDrag.test.ts`, the cases that belong to `ReorderMath`.
fn rl1_math() -> Check {
    let ui = probe()?;
    let eq = |got: i32, want: i32, what: &str| ensure(got == want, || format!("{what}: expected {want}, got {got}"));
    // final-index
    eq(ui.invoke_final_index(0, 3), 2, "card 1 into the gap above card 4 lands at step 3")?;
    eq(ui.invoke_final_index(2, 0), 0, "card 3 to the top")?;
    eq(ui.invoke_final_index(1, 1), 1, "the gap above the source stays")?;
    eq(ui.invoke_final_index(1, 2), 1, "the gap under the source stays")?;
    eq(ui.invoke_final_index(0, 4), 3, "card 1 to the very end")?;
    // gap-for, and the round trip
    eq(ui.invoke_gap_for(0, 2), 3, "to land at index 2 from 0, the gap is above card index 3")?;
    eq(ui.invoke_gap_for(3, 1), 1, "to land at index 1 from 3, the gap is above card index 1")?;
    for from in 0..5 {
        for to in 0..5 {
            eq(ui.invoke_final_index(from, ui.invoke_gap_for(from, to)), to, &format!("round trip {from} to {to}"))?;
        }
    }
    // snap-to-source
    eq(ui.invoke_snap(2, 2), 2, "gap above the source snaps to the source")?;
    eq(ui.invoke_snap(2, 3), 2, "gap under the source snaps to the source")?;
    eq(ui.invoke_snap(2, 1), 1, "a gap further up is kept")?;
    eq(ui.invoke_snap(2, 4), 4, "a gap further down is kept")?;
    // keyboard-gap
    let kg = |from: i32, k: i32, key: &str, n: i32| ui.invoke_kgap(from, k, key.into(), n);
    let fin = |from: i32, k: i32| ui.invoke_final_index(from, k);
    eq(kg(0, 0, "down", 3), 2, "down once: lands at step 2, gap above card index 2")?;
    eq(fin(0, kg(0, 0, "up", 3)), 0, "up at the top stays")?;
    eq(fin(1, kg(1, 1, "up", 3)), 0, "up from the middle")?;
    eq(fin(1, kg(1, 1, "down", 3)), 2, "down from the middle")?;
    eq(fin(2, kg(2, 2, "down", 3)), 2, "down at the bottom stays")?;
    eq(fin(1, kg(1, 1, "end", 3)), 2, "End")?;
    eq(fin(1, kg(1, 1, "home", 3)), 0, "Home")?;
    let g1 = kg(1, 1, "down", 4);
    eq(fin(1, kg(1, g1, "down", 4)), 3, "two presses down from step 2 of 4 land at step 4")?;
    // edge-speed: a 500 px container from y = 100 to y = 600, zone 56, speed 18
    let near = |got: f32, want: f32, what: &str| ensure((got - want).abs() < 1e-3, || format!("{what}: expected {want}, got {got}"));
    let es = |y: f32| ui.invoke_edge(y, 100.0, 600.0);
    near(es(350.0), 0.0, "middle: no scroll")?;
    near(es(100.0 + 56.0), 0.0, "on the zone border: no scroll")?;
    near(es(100.0), -18.0, "on the top edge: full speed up")?;
    near(es(-30.0), -18.0, "above the top edge: capped")?;
    near(es(600.0), 18.0, "on the bottom edge: full speed down")?;
    near(es(700.0), 18.0, "below the bottom edge: capped")?;
    near(es(100.0 + 28.0), -9.0, "half way into the top zone: half speed")?;
    near(es(600.0 - 28.0), 9.0, "half way into the bottom zone: half speed")?;
    ensure(es(120.0) < es(130.0) && es(130.0) < 0.0, || "the speed must grow towards the edge".into())
}

/// The probe with a real model behind it: `moved` moves it with `nuk::reorder::move_in`, as an app does, so the rows are
/// recreated and re-indexed the way they are in use (a probe that leaves its model alone hides the focus hand-off).
fn probe_real() -> Result<(ReorderProbe, Rc<VecModel<SharedString>>), String> {
    let ui = ReorderProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    let model = Rc::new(VecModel::from(ROWS.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>()));
    ui.set_rows(ModelRc::from(model.clone()));
    let for_move = model.clone();
    ui.on_model_moved(move |from, to| nuk::reorder::move_in(&for_move, from as usize, to as usize));
    settle();
    Ok((ui, model))
}

/// The rows of a changed model are rebuilt on the next frame, and the moved row takes the focus when it is: let that frame
/// (and the change handlers it starts) pass.
fn rows_rebuilt(ui: &ReorderProbe) {
    advance(20);
    // a walk over the tree builds the rows that are due (a window that is not drawn does it only when asked)
    let _ = find(ui, "Filters");
    advance(20);
    settle();
}

/// The model's order as one string: "Denoise,Gate,EQ,Limiter".
fn order(model: &VecModel<SharedString>) -> String {
    model.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(",")
}

/// Click the grip of the row `name`, which stands at step `step` (1-based) of the four.
fn click_named(ui: &ReorderProbe, name: &str, step: usize) -> Check {
    find(ui, &format!("Move {name}, step {step} of 4")).ok_or_else(|| format!("no grip of {name} at step {step}"))?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_focused_label() == name, || format!("a click on the grip of {name}: the focus is on {:?}", ui.get_focused_label()))
}

/// The real focus is on the grip of `name`, proved the way a user would: Space lifts exactly that row, at `step`. (The
/// probe's `focused-label` is cleared first and the hand-off given time: it reports a stale row as readily as the right one.)
fn lifts_now(ui: &ReorderProbe, name: &str, step: usize) -> Check {
    ui.set_focused_label("".into());
    advance(20);
    settle();
    type_text(ui, " ");
    settle();
    let want = format!("Lifted {name}, step {step} of 4.");
    ensure(ui.get_announcement().starts_with(&want), || format!("Space did not lift {name}: {:?} (focus on {:?})", ui.get_announcement(), ui.get_focused_label()))?;
    key(ui, Key::Escape);
    settle();
    ensure(ui.get_mode() == 0, || "Escape did not end the check lift".into())
}

/// RL2: Space on the grip lifts the row (the list says how to move it), Down twice moves the gap, Space drops it:
/// `moved(1, 3)`, said as "Gate moved to step 4.", the model really moves, and the focus is on the grip of the moved row
/// at its new place (Space lifts it again: the focus did not land on a neighbour while the list re-indexed).
fn rl2_keyboard() -> Check {
    let (ui, model) = probe_real()?;
    click_named(&ui, "Gate", 2)?;
    ensure(ui.get_mode() == 0, || "a click lifted the row".into())?;
    key(&ui, Key::Return);
    settle();
    ensure(ui.get_mode() == 2 && ui.get_from() == 1, || format!("Enter did not lift row 1: mode {} from {}", ui.get_mode(), ui.get_from()))?;
    ensure(
        ui.get_announcement() == "Lifted Gate, step 2 of 4. Up and down arrows move it, Space drops it, Escape cancels.",
        || format!("lift announcement {:?}", ui.get_announcement()),
    )?;
    // Escape and the first lift are RL3; drop and lift again with Space
    key(&ui, Key::Escape);
    settle();
    ensure(ui.get_mode() == 0, || "Escape did not end the lift".into())?;
    type_text(&ui, " ");
    settle();
    ensure(ui.get_mode() == 2, || "Space did not lift".into())?;
    key(&ui, Key::DownArrow);
    settle();
    ensure(ui.get_announcement() == "Step 3 of 4." && ui.get_gap() == 3, || format!("after Down: {:?}, gap {}", ui.get_announcement(), ui.get_gap()))?;
    key(&ui, Key::DownArrow);
    settle();
    ensure(ui.get_announcement() == "Step 4 of 4." && ui.get_gap() == 4, || format!("after Down, Down: {:?}, gap {}", ui.get_announcement(), ui.get_gap()))?;
    key(&ui, Key::DownArrow);
    settle();
    ensure(ui.get_announcement() == "Step 4 of 4." && ui.get_gap() == 4, || "Down at the end must stay".into())?;
    ensure(ui.get_moves() == 0, || "moved was called before the drop".into())?;
    type_text(&ui, " ");
    settle();
    ensure(ui.get_moves() == 1 && ui.get_last_from() == 1 && ui.get_last_to() == 3, || {
        format!("moved: {} x, ({}, {}), expected once (1, 3)", ui.get_moves(), ui.get_last_from(), ui.get_last_to())
    })?;
    ensure(ui.get_mode() == 0, || "the session did not end after the drop".into())?;
    ensure(ui.get_announcement() == "Gate moved to step 4.", || format!("drop announcement {:?}", ui.get_announcement()))?;
    ensure(order(&model) == "Denoise,EQ,Limiter,Gate", || format!("the model after the drop: {}", order(&model)))?;
    rows_rebuilt(&ui);
    ensure(ui.get_grip_focus() == 3, || format!("the focus is on grip {}, expected the grip at the new place (3)", ui.get_grip_focus()))?;
    // The real focus: Space must lift "Gate" at step 4.
    lifts_now(&ui, "Gate", 4).map_err(|e| format!("after the keyboard drop: {e}"))?;

    // lift and drop where it was: nothing moves
    let mut n = ui.get_moves();
    click_named(&ui, "EQ", 2)?;
    type_text(&ui, " ");
    settle();
    type_text(&ui, " ");
    settle();
    ensure(ui.get_moves() == n && ui.get_announcement() == "EQ stays at step 2.", || format!("drop in place: {} moves, {:?}", ui.get_moves(), ui.get_announcement()))?;
    // Home and End
    type_text(&ui, " ");
    settle();
    key(&ui, Key::Home);
    settle();
    ensure(ui.get_announcement() == "Step 1 of 4.", || format!("Home: {:?}", ui.get_announcement()))?;
    type_text(&ui, " ");
    settle();
    n += 1;
    ensure(ui.get_moves() == n && ui.get_last_from() == 1 && ui.get_last_to() == 0, || format!("Home then drop: ({}, {})", ui.get_last_from(), ui.get_last_to()))?;
    ensure(order(&model) == "EQ,Denoise,Limiter,Gate", || format!("the model after Home: {}", order(&model)))?;
    lifts_now(&ui, "EQ", 1).map_err(|e| format!("after the drop at the top: {e}"))
}

/// RL3: Escape cancels with "Move cancelled."; Tab cancels and the focus goes on; the grip losing the focus cancels. No `moved`.
fn rl3_cancel() -> Check {
    let ui = probe()?;
    click_grip(&ui, 1)?;
    type_text(&ui, " ");
    settle();
    key(&ui, Key::DownArrow);
    settle();
    ensure(ui.get_mode() == 2 && ui.get_gap() == 3, || "the lift did not start".into())?;
    key(&ui, Key::Escape);
    settle();
    ensure(ui.get_mode() == 0 && ui.get_moves() == 0, || format!("Escape: mode {}, moved {} x", ui.get_mode(), ui.get_moves()))?;
    ensure(ui.get_announcement() == "Move cancelled.", || format!("announcement {:?}", ui.get_announcement()))?;
    ensure(ui.get_grip_focus() == 1, || "Escape took the focus off the grip".into())?;

    type_text(&ui, " ");
    settle();
    key(&ui, Key::DownArrow);
    settle();
    ensure(ui.get_mode() == 2, || "the second lift did not start".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_mode() == 0 && ui.get_moves() == 0, || format!("Tab: mode {}, moved {} x", ui.get_mode(), ui.get_moves()))?;
    ensure(ui.get_grip_focus() == 2, || format!("Tab did not move the focus on: grip {}", ui.get_grip_focus()))?;

    type_text(&ui, " ");
    settle();
    ensure(ui.get_mode() == 2 && ui.get_from() == 2, || "the third lift did not start".into())?;
    ui.invoke_focus_after();
    settle();
    ensure(ui.get_mode() == 0 && ui.get_moves() == 0, || format!("leaving the grip: mode {}, moved {} x", ui.get_mode(), ui.get_moves()))?;
    ensure(ui.get_after_focus(), || "the Button after the list did not take the focus".into())
}

/// RL4: Alt+Down and Alt+Up with the focus anywhere in a row (here its grip) move it one step; the first row cannot go up
/// and the last cannot go down.
fn rl4_alt() -> Check {
    let (ui, model) = probe_real()?;
    click_named(&ui, "Denoise", 1)?;
    chord(&ui, &[Key::Alt], Key::DownArrow);
    settle();
    ensure(ui.get_moves() == 1 && ui.get_last_from() == 0 && ui.get_last_to() == 1, || {
        format!("Alt+Down: {} x ({}, {})", ui.get_moves(), ui.get_last_from(), ui.get_last_to())
    })?;
    ensure(order(&model) == "Gate,Denoise,EQ,Limiter", || format!("the model after Alt+Down: {}", order(&model)))?;
    rows_rebuilt(&ui);
    ensure(ui.get_announcement() == "Denoise moved to step 2.", || format!("announcement {:?}", ui.get_announcement()))?;
    ensure(ui.get_grip_focus() == 1, || format!("the focus is on grip {}, expected the row's new place (1)", ui.get_grip_focus()))?;
    // The real focus is on the moved row (Space lifts it), not on the row that took its old place.
    lifts_now(&ui, "Denoise", 2).map_err(|e| format!("after Alt+Down: {e}"))?;
    // A second Alt+Down at once keeps moving the same row.
    chord(&ui, &[Key::Alt], Key::DownArrow);
    settle();
    ensure(order(&model) == "Gate,EQ,Denoise,Limiter", || format!("a second Alt+Down: {}", order(&model)))?;
    lifts_now(&ui, "Denoise", 3).map_err(|e| format!("after the second Alt+Down: {e}"))?;
    chord(&ui, &[Key::Alt], Key::UpArrow);
    settle();
    ensure(ui.get_moves() == 3 && ui.get_last_from() == 2 && ui.get_last_to() == 1, || {
        format!("Alt+Up: {} x ({}, {})", ui.get_moves(), ui.get_last_from(), ui.get_last_to())
    })?;
    ensure(order(&model) == "Gate,Denoise,EQ,Limiter", || format!("the model after Alt+Up: {}", order(&model)))?;
    lifts_now(&ui, "Denoise", 2).map_err(|e| format!("after Alt+Up: {e}"))?;
    // the ends
    click_named(&ui, "Gate", 1)?;
    chord(&ui, &[Key::Alt], Key::UpArrow);
    settle();
    ensure(ui.get_moves() == 3, || "Alt+Up on the first row moved it".into())?;
    click_named(&ui, "Limiter", 4)?;
    chord(&ui, &[Key::Alt], Key::DownArrow);
    settle();
    ensure(ui.get_moves() == 3, || "Alt+Down on the last row moved it".into())?;
    // a plain Down arrow is not a move
    key(&ui, Key::DownArrow);
    settle();
    ensure(ui.get_moves() == 3 && ui.get_mode() == 0, || "a plain arrow key moved a row".into())
}

fn pointer(ui: &ReorderProbe, x: f32, y: f32) {
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
}

/// RL5: `mock_drag` of the grip of the first row to the lower half of the third row: `moved(0, 2)` and nothing else. A
/// manual drag shows the session (mode, the gap under the pointer) and Escape cancels it. A press without a move is no drag.
fn rl5_pointer() -> Check {
    let ui = probe()?;
    let row = |name: &str| find(&ui, name).ok_or_else(|| format!("no row {name}"));
    let (eq_row, gate_row) = (row("EQ")?, row("Gate")?);
    let (ex, ey, eh) = (eq_row.absolute_position().x, eq_row.absolute_position().y, eq_row.size().height);

    // a press and a release on the grip: no drag, no move
    grip(&ui, 0)?.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_mode() == 0 && ui.get_moves() == 0, || "a click on the grip started a drag".into())?;

    // the drop
    let from = grip(&ui, 0)?;
    from.mock_drag(LogicalPosition::new(ex + 60.0, ey + eh * 0.75), PointerEventButton::Left);
    settle();
    ensure(ui.get_moves() == 1 && ui.get_last_from() == 0 && ui.get_last_to() == 2, || {
        format!("drag to the lower half of row 2: {} x ({}, {}), expected once (0, 2)", ui.get_moves(), ui.get_last_from(), ui.get_last_to())
    })?;
    ensure(ui.get_mode() == 0, || "the session did not end at the release".into())?;

    // a drag to the upper half of the row above the grip's own: lands above it
    let (gate_y, gate_h) = (gate_row.absolute_position().y, gate_row.size().height);
    grip(&ui, 3)?.mock_drag(LogicalPosition::new(ex + 60.0, gate_y + gate_h * 0.25), PointerEventButton::Left);
    settle();
    ensure(ui.get_moves() == 2 && ui.get_last_from() == 3 && ui.get_last_to() == 1, || {
        format!("drag to the upper half of row 1: {} x ({}, {}), expected (3, 1)", ui.get_moves(), ui.get_last_from(), ui.get_last_to())
    })?;

    // a manual drag: the session is visible while the button is down, Escape cancels it
    let g = grip(&ui, 1)?;
    let (gx, gy) = centre(&g);
    pointer(&ui, gx, gy);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position: LogicalPosition::new(gx, gy), button: PointerEventButton::Left });
    let target = ey + eh * 0.75;
    let mut y = gy;
    while y < target {
        y = (y + 5.0).min(target);
        pointer(&ui, gx, y);
        advance(16);
    }
    settle();
    ensure(ui.get_mode() == 1 && ui.get_from() == 1, || format!("while dragging: mode {} from {}", ui.get_mode(), ui.get_from()))?;
    ensure(ui.get_gap() == 3, || format!("the pointer is over the lower half of row 2: gap {}, expected 3", ui.get_gap()))?;
    key(&ui, Key::Escape);
    settle();
    ensure(ui.get_mode() == 0 && ui.get_moves() == 2, || format!("Escape during a drag: mode {}, moved {} x", ui.get_mode(), ui.get_moves()))?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position: LogicalPosition::new(gx, target), button: PointerEventButton::Left });
    settle();
    ensure(ui.get_moves() == 2, || "the release after an Escape moved the row".into())
}

/// RL8: with a list too short for its rows, holding the pointer in the bottom edge zone of a drag scrolls it (the rows
/// move up under a still pointer); Escape ends the drag and the scrolling stops with it.
fn rl8_edge_scroll() -> Check {
    let ui = probe()?;
    ui.set_list_max(120.0);
    settle();
    // the second row stays inside the list while it scrolls (a row clipped out of it is not in the accessibility tree)
    let last = || find(&ui, "Gate").map(|r| r.absolute_position().y).ok_or("no row Gate".to_string());
    let y0 = last()?;
    let g = grip(&ui, 0)?;
    let (gx, gy) = centre(&g);
    pointer(&ui, gx, gy);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position: LogicalPosition::new(gx, gy), button: PointerEventButton::Left });
    // down into the bottom zone of the list (the list is 120 high from y = 8: its bottom edge is 128)
    let target = 124.0;
    let mut y = gy;
    while y < target {
        y = (y + 5.0).min(target);
        pointer(&ui, gx, y);
        advance(1);
    }
    settle();
    ensure(ui.get_mode() == 1, || format!("the drag did not start: mode {}", ui.get_mode()))?;
    let before = last()?;
    advance(16 * 10);
    let after = last()?;
    ensure(after < before - 10.0, || format!("the rows did not scroll under a pointer in the edge zone: {before} -> {after} (start {y0})"))?;

    key(&ui, Key::Escape);
    settle();
    ensure(ui.get_mode() == 0, || "Escape did not end the drag".into())?;
    let stopped = last()?;
    advance(16 * 10);
    ensure((last()? - stopped).abs() < 0.01, || "the list kept scrolling after the drag ended".into())?;
    ui.window().dispatch_event(WindowEvent::PointerReleased { position: LogicalPosition::new(gx, target), button: PointerEventButton::Left });
    settle();
    ensure(ui.get_moves() == 0, || "the release after an Escape moved a row".into())
}

/// RL9: the list's `ScrollArea { interactive: false }`: the wheel scrolls it, and a plain mouse drag that starts on a row's
/// content (not the grip) does not pan it.
fn rl9_wheel_not_pan() -> Check {
    let ui = probe()?;
    ui.set_list_max(120.0);
    settle();
    let gate_y = || find(&ui, "Gate").map(|r| r.absolute_position().y).ok_or("no row Gate".to_string());
    let y0 = gate_y()?;
    let list = find(&ui, "Filters").ok_or("no list named Filters")?;
    let (lx, ly) = centre(&list);

    // a drag of the row's content by 40 px: no pan
    pointer(&ui, lx, ly);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position: LogicalPosition::new(lx, ly), button: PointerEventButton::Left });
    let mut y = ly;
    while y > ly - 40.0 {
        y -= 5.0;
        pointer(&ui, lx, y);
        advance(16);
    }
    ui.window().dispatch_event(WindowEvent::PointerReleased { position: LogicalPosition::new(lx, y), button: PointerEventButton::Left });
    settle();
    ensure((gate_y()? - y0).abs() < 0.01, || format!("a mouse drag panned the list: {y0} -> {}", gate_y().unwrap_or(0.0)))?;

    // the wheel scrolls
    ui.window().dispatch_event(WindowEvent::PointerScrolled { position: LogicalPosition::new(lx, ly), delta_x: 0.0, delta_y: -30.0 });
    advance(16 * 4);
    settle();
    let after = gate_y()?;
    ensure(after < y0 - 5.0, || format!("the wheel did not scroll the list: {y0} -> {after}"))
}

/// RL7: the list is a `list` named by its label; each row is a `list-item` with its name, index and count; each grip is a
/// button "Move <row>, step n of N", enabled while there is more than one row.
fn rl7_a11y() -> Check {
    let ui = probe()?;
    let list = find(&ui, "Filters").ok_or("no list named Filters")?;
    ensure(list.accessible_role() == Some(AccessibleRole::List), || format!("list role {:?}", list.accessible_role()))?;
    for (i, name) in ROWS.iter().enumerate() {
        let row = find(&ui, name).ok_or_else(|| format!("no row {name}"))?;
        ensure(row.accessible_role() == Some(AccessibleRole::ListItem), || format!("{name}: role {:?}", row.accessible_role()))?;
        ensure(row.accessible_item_index() == Some(i) && row.accessible_item_count() == Some(4), || {
            format!("{name}: index {:?} count {:?}", row.accessible_item_index(), row.accessible_item_count())
        })?;
        let g = grip(&ui, i)?;
        ensure(g.accessible_role() == Some(AccessibleRole::Button), || format!("grip {i}: role {:?}", g.accessible_role()))?;
        ensure(g.accessible_enabled() == Some(true), || format!("grip {i} is not enabled"))?;
    }
    // the default action of a grip lifts the row (the screen reader's way to start)
    grip(&ui, 2)?.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mode() == 2 && ui.get_from() == 2, || "the grip's default action did not lift the row".into())?;
    // what is said is a polite live region of role text (A3: whether Narrator speaks it is the owner's check)
    let said = find(&ui, "Lifted EQ, step 3 of 4. Up and down arrows move it, Space drops it, Escape cancels.").ok_or("the announcement is not in the accessibility tree")?;
    ensure(said.accessible_role() == Some(AccessibleRole::Text), || format!("announcement role {:?}", said.accessible_role()))?;
    ensure(said.accessible_live_region() == Some(AccessibleLiveness::Polite), || format!("live region {:?}", said.accessible_live_region()))?;
    key(&ui, Key::Escape);
    settle();

    // one row: nothing to reorder
    ui.set_rows(ModelRc::new(VecModel::from(vec![SharedString::from("Only")])));
    settle();
    let g = find(&ui, "Move Only, step 1 of 1").ok_or("no grip for the single row")?;
    ensure(g.accessible_enabled() == Some(false), || "the grip of a single row must be disabled".into())?;
    // and a screen reader's default action on it does nothing (AU5: it lifted the row)
    g.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mode() == 0, || format!("the default action of a disabled grip lifted the row: mode {}", ui.get_mode()))
}

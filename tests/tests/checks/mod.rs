//! The checks of the kit's widgets, one module per family (phase-3-widgets.md section 9.1). `tests/slint.rs` runs
//! them on Slint's testing backend and prints `PASS` / `FAIL` / `SKIP` lines.
//!
//! A module offers `pub fn checks() -> Vec<Entry>`. A family that is not built yet returns one entry that fails with
//! `SKIP: <who>`, which the runner prints as `SKIP`.
//!
//! The helpers here are what every family needs: keys through `Window::dispatch_event`, mock time, and the testing
//! backend's search API (an internal Slint crate whose API may move, so only this file and the check modules use it).

use i_slint_backend_testing as testing;
use slint::platform::{Key, WindowEvent};
use slint::{Color, ComponentHandle, LogicalPosition, SharedString};
use std::time::Duration;

pub mod button;
pub mod focus;
pub mod glass;
pub mod icon;
pub mod motion;
pub mod form;
pub mod scroll;
pub mod spikes;
pub mod stubs;
pub mod type_style;
pub mod popover;
pub mod title_bar;

pub mod color_field;
pub mod glue_editor;
pub mod theme_editor;

pub mod banner;
pub mod card;
pub mod dialog;
pub mod drawer;
pub mod menu;
pub mod meter;
pub mod reorder;
pub mod segmented;
pub mod select;
pub mod slider;
pub mod switch;
pub mod tabs;
pub mod text_field;
pub mod toast;
pub mod tooltip;

/// The result of one check: `Err("SKIP: why")` is a skip, any other `Err` a failure.
pub type Check = Result<(), String>;
/// `(id, name, the check)`.
pub type Entry = (&'static str, &'static str, fn() -> Check);

/// `0xrrggbbaa` to a colour.
pub fn color(rgba: u32) -> Color {
    Color::from_argb_u8((rgba & 0xff) as u8, (rgba >> 24) as u8, (rgba >> 16) as u8, (rgba >> 8) as u8)
}

/// `Ok` when `cond`, else the message.
pub fn ensure(cond: bool, msg: impl FnOnce() -> String) -> Check {
    if cond { Ok(()) } else { Err(msg()) }
}

/// Run the change handlers and the timers that are due (mock time does not move).
pub fn settle() {
    testing::mock_elapsed_time(Duration::ZERO);
}

/// Move mock time forward: animations, timers and change handlers run.
pub fn advance(ms: u64) {
    testing::mock_elapsed_time(Duration::from_millis(ms));
}

/// A key goes down and up on the window (`Window::dispatch_event`); the modifier keys are tracked from their own events.
pub fn key(ui: &impl ComponentHandle, k: Key) {
    text(ui, k);
}

/// `chars` typed as one key press each.
pub fn type_text(ui: &impl ComponentHandle, chars: &str) {
    for c in chars.chars() {
        text(ui, c.to_string());
    }
}

fn text(ui: &impl ComponentHandle, t: impl Into<SharedString>) {
    let t: SharedString = t.into();
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: t.clone() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: t });
}

#[allow(dead_code)] // for the families of wave 2
/// A key with modifiers held: `chord(ui, &[Key::Control], "z")`.
pub fn chord(ui: &impl ComponentHandle, modifiers: &[Key], t: impl Into<SharedString>) {
    for m in modifiers {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: (*m).into() });
    }
    text(ui, t);
    for m in modifiers.iter().rev() {
        ui.window().dispatch_event(WindowEvent::KeyReleased { text: (*m).into() });
    }
}

/// Press the primary mouse button at a logical position and release it.
pub fn click_at(ui: &impl ComponentHandle, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    ui.window().dispatch_event(WindowEvent::PointerMoved { position });
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: slint::platform::PointerEventButton::Left });
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: slint::platform::PointerEventButton::Left });
}

/// The first element with this accessible label (popup content included, once the popup is open).
pub fn find(ui: &impl testing::ElementRoot, label: &str) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_label(label).find_first()
}

/// The first element with this accessible role.
pub fn find_role(ui: &impl testing::ElementRoot, role: testing::AccessibleRole) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_role(role).find_first()
}

/// The centre of an element, in logical window coordinates.
pub fn centre(e: &testing::ElementHandle) -> (f32, f32) {
    let (p, s) = (e.absolute_position(), e.size());
    (p.x + s.width / 2.0, p.y + s.height / 2.0)
}

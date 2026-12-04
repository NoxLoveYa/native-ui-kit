//! SK3 and SK5: the checks the HIG redesign WP1 spikes S3 and S5 leave behind (the spike notes are in
//! `docs/design/phase-hig-notes-wp1.md`).
//!
//! SK3 (S3): in a title bar with a sidebar header, a gap and a toolbar group, a double click on the gap reaches the drag area (it
//! toggles maximize through `WindowChrome`), and a click on a toolbar button reaches the button and not the drag area. The
//! WM_NCHITTEST half of S3 is `gallery/scripts/spike-s3-hittest.ps1` (a real window).
//!
//! SK5 (S5): a `checkbox` role with `checkable` and `checked` reaches the accessibility tree. Narrator itself cannot be run without
//! the focus: it is an owner check.

use super::{Check, Entry, ensure, find, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{SpikeProbe, WindowChrome};
use slint::ComponentHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use std::cell::Cell;
use std::rc::Rc;

pub fn checks() -> Vec<Entry> {
    vec![
        ("SK3", "title bar with a sidebar header and a toolbar group: the gap drags, the buttons click", sk3_title_bar),
        ("SK5", "a checkbox role is checkable and checked in the accessibility tree", sk5_role),
    ]
}

fn probe() -> Result<SpikeProbe, String> {
    let ui = SpikeProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn double_click(ui: &SpikeProbe, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    ui.window().dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..2 {
        ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    }
    settle();
}

fn sk3_title_bar() -> Check {
    let ui = probe()?;
    let toggles = Rc::new(Cell::new(0));
    let t = toggles.clone();
    ui.global::<WindowChrome>().on_toggle_maximize(move || t.set(t.get() + 1));

    // The gap: nothing above the drag area, so a double click reaches it.
    double_click(&ui, ui.get_gap_x(), ui.get_gap_y());
    ensure(toggles.get() == 1, || format!("a double click in the gap toggled maximize {} times, expected 1", toggles.get()))?;

    // A toolbar button: the click is the button's, the drag area never sees it.
    let back = find(&ui, "Back").ok_or("no Back button")?;
    let (x, y) = super::centre(&back);
    double_click(&ui, x, y);
    ensure(toggles.get() == 1, || format!("a double click on a toolbar button toggled maximize ({} in all)", toggles.get()))?;
    ensure(ui.get_back_clicks() == 2, || format!("the toolbar button got {} clicks from the double click, expected 2", ui.get_back_clicks()))?;

    // The sidebar header is decoration: a double click on it is a double click on the bar.
    let header = find(&ui, "Spike").ok_or("no title bar")?;
    let p = header.absolute_position();
    double_click(&ui, p.x + 30.0, p.y + header.size().height / 2.0);
    ensure(toggles.get() == 2, || format!("a double click on the header toggled maximize {} times in all, expected 2", toggles.get()))
}

fn sk5_role() -> Check {
    let ui = probe()?;
    let mute = find(&ui, "Mute").ok_or("no element named Mute")?;
    ensure(mute.accessible_role() == Some(testing::AccessibleRole::Checkbox), || format!("role {:?}", mute.accessible_role()))?;
    ensure(mute.accessible_checkable() == Some(true), || "the checkbox is not checkable".into())?;
    ensure(mute.accessible_checked() == Some(false), || "starts unchecked".into())?;
    mute.invoke_accessible_default_action();
    settle();
    ensure(ui.get_mute() && mute.accessible_checked() == Some(true), || "the default action did not check it".into())
}

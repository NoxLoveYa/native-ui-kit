//! FS1 to FS3: FormSection, FormRow and LinkRow (form.slint).

use super::{Check, Entry, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{FormProbe, FormShrinkProbe};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};

pub fn checks() -> Vec<Entry> {
    vec![
        ("FS1", "FormRow: a hairline above every row but the first; rows keep the form-row height and grow with their text", fs1_separator),
        ("FS2", "FormRow: control trailing, or under the label when stacked", fs2_stacked),
        ("FS3", "FormSection is a groupbox named by its title; LinkRow is a button, Enter and Space activate it", fs3_a11y),
        ("FS4", "FormSection and FormRow keep their content height when a parent is shorter than the form (wrapped and stacked rows)", fs4_shrinking_parent),
    ]
}

/// FS4 (WP5's finding): a form in a parent that is too short for it. A row's minimum was the bare `form-row` height, so the layout
/// squeezed a stacked or wrapped row to 40 px and cut its content. The window is 110 px high and the form needs about twice that: every
/// row stays at the height it asks for, the rows do not overlap, and the section does not go below what its rows need.
fn fs4_shrinking_parent() -> Check {
    let ui = FormShrinkProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    ensure(ui.get_a_needs() > 55.0 && ui.get_b_needs() > 55.0, || format!("the probe's rows need {} / {} px: they should be taller than a bare row", ui.get_a_needs(), ui.get_b_needs()))?;
    ensure(ui.get_section_needs() > 110.0, || format!("the form needs {} px, expected more than the 110 px window", ui.get_section_needs()))?;
    ensure(ui.get_a_height() >= ui.get_a_needs() - 0.5, || format!("the wrapped row is {} px, it needs {}", ui.get_a_height(), ui.get_a_needs()))?;
    ensure(ui.get_b_height() >= ui.get_b_needs() - 0.5, || format!("the stacked row is {} px, it needs {}", ui.get_b_height(), ui.get_b_needs()))?;
    ensure(ui.get_b_y() >= ui.get_a_y() + ui.get_a_height() - 0.5, || format!("the rows overlap: a at {} + {}, b at {}", ui.get_a_y(), ui.get_a_height(), ui.get_b_y()))?;
    ensure(ui.get_section_height() >= ui.get_section_min() - 0.5 && ui.get_section_min() >= ui.get_section_needs() - 0.5, || {
        format!("section height {} min {} needs {}", ui.get_section_height(), ui.get_section_min(), ui.get_section_needs())
    })
}

fn probe() -> Result<FormProbe, String> {
    let ui = FormProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// FS1: `first` leaves the separator out; the second row has it. The row height is at least `size.form-row` (40), and a row
/// whose description wraps is taller than that.
fn fs1_separator() -> Check {
    let ui = probe()?;
    ensure(!ui.get_first_separator() && ui.get_second_separator(), || {
        format!("separators: first {}, second {}", ui.get_first_separator(), ui.get_second_separator())
    })?;
    ensure((ui.get_row2_height() - 40.0).abs() < 0.5, || format!("a one-line row is {} px, expected 40", ui.get_row2_height()))?;
    ensure(ui.get_row1_height() > 50.0, || format!("a row with a wrapping description is {} px, expected more than 50", ui.get_row1_height()))
}

/// FS2: in a normal row the control's right edge is 12 px (`space.m`) from the row's right edge; in a stacked row the control
/// is at the left padding, below the label.
fn fs2_stacked() -> Check {
    let ui = probe()?;
    let right = ui.get_row1_x() + ui.get_row1_width() - 12.0;
    ensure((ui.get_row1_control_right() - right).abs() < 0.5, || {
        format!("control right edge {}, expected {right}", ui.get_row1_control_right())
    })?;
    ensure((ui.get_row3_control_x() - (ui.get_row3_x() + 12.0)).abs() < 0.5, || {
        format!("stacked control x {}, expected {}", ui.get_row3_control_x(), ui.get_row3_x() + 12.0)
    })?;
    // label line (about 16 px), the gap (8), then the control: the control starts well below the top of the row.
    ensure(ui.get_row3_control_y() - ui.get_row3_y() >= 6.0 + 16.0 + 8.0 - 1.0, || {
        format!("stacked control is {} px below the row top, the label is not above it", ui.get_row3_control_y() - ui.get_row3_y())
    })?;
    ensure(ui.get_row3_height() >= 6.0 + 16.0 + 8.0 + 28.0 + 6.0 - 1.0, || format!("stacked row height {}", ui.get_row3_height()))
}

/// FS3: the section is a `groupbox` named "Startup"; the link row is a `button` named by its label and value; Enter activates
/// it once per press, Space on release, a click too.
fn fs3_a11y() -> Check {
    let ui = probe()?;
    let section = find(&ui, "Startup").ok_or("no element named Startup")?;
    ensure(section.accessible_role() == Some(testing::AccessibleRole::Groupbox), || format!("section role {:?}", section.accessible_role()))?;
    let link = find(&ui, "Edit Themes..., 3").ok_or("no link row named \"Edit Themes..., 3\"")?;
    ensure(link.accessible_role() == Some(testing::AccessibleRole::Button), || format!("link role {:?}", link.accessible_role()))?;
    ui.invoke_focus_link();
    settle();
    ensure(ui.get_link_focus(), || "the link row did not take the focus".into())?;
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Return.into() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Return.into() });
    ensure(ui.get_links() == 1, || format!("Enter: links = {}", ui.get_links()))?;
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    ensure(ui.get_links() == 1, || "Space down activated".into())?;
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
    ensure(ui.get_links() == 2, || format!("Space up: links = {}", ui.get_links()))?;
    link.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_links() == 3, || format!("click: links = {}", ui.get_links()))?;
    link.invoke_accessible_default_action();
    ensure(ui.get_links() == 4, || "the default action did not activate".into())?;
    // one Tab stop: Tab from the link leaves the form (nothing else in the probe takes the focus)
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_link_focus() || ui.get_links() == 4, || "Tab activated the link".into())
}

//! FS1 to FS3: FormSection, FormRow and LinkRow (form.slint).

use super::{Check, Entry, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{FormDescribeProbe, FormProbe, FormShrinkProbe, LinkPressProbe};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};

pub fn checks() -> Vec<Entry> {
    vec![
        ("FS1", "FormRow: a hairline above every row but the first; rows keep the form-row height and grow with their text", fs1_separator),
        ("FS2", "FormRow: control trailing, or under the label when stacked", fs2_stacked),
        ("FS3", "FormSection is a groupbox named by its title; LinkRow is a button, Enter and Space activate it", fs3_a11y),
        ("FS4", "FormSection and FormRow keep their content height when a parent is shorter than the form (wrapped and stacked rows)", fs4_shrinking_parent),
        ("FS5", "the section's footer is its accessible description; a control bound to `row.description` carries the row's description", fs5_descriptions),
        ("LR1", "LinkRow: Space down, Tab away, Space up: no activation, no pressed look", lr1_space_then_tab),
    ]
}

/// FS5: the footer and the row description are decorative text (no node of their own, since KitText has `accessible-role: none`),
/// so a screen reader gets them from the group and from the control: the FormSection is described by its footer, and a Select, a
/// Button and a Switch given `description: row.description` carry the description of their row. A control without one has none.
fn fs5_descriptions() -> Check {
    let ui = FormDescribeProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    let described = |label: &str, role: testing::AccessibleRole, want: &str| -> Check {
        let e = testing::ElementQuery::from_root(&ui)
            .match_accessible_label(label)
            .match_accessible_role(role)
            .find_first()
            .ok_or_else(|| format!("no {role:?} named {label:?}"))?;
        ensure(e.accessible_description().as_deref() == Some(want), || format!("{label:?}: description {:?}, expected {want:?}", e.accessible_description()))
    };
    described("Devices", testing::AccessibleRole::Groupbox, "The footer says where the files go.")?;
    described("Output", testing::AccessibleRole::Combobox, "Where the processed signal is sent.")?;
    described("Open Folder", testing::AccessibleRole::Button, "Opens the theme folder.")?;
    described("Tray", testing::AccessibleRole::Switch, "Keeps running in the tray.")?;
    // no footer, no description: nothing is invented
    let plain = testing::ElementQuery::from_root(&ui).match_accessible_label("Plain").find_first().ok_or("no section named Plain")?;
    ensure(plain.accessible_description().as_deref().unwrap_or("").is_empty(), || format!("a section without a footer describes {:?}", plain.accessible_description()))?;
    let button = find(&ui, "Plain button").ok_or("no Plain button")?;
    ensure(button.accessible_description().as_deref().unwrap_or("").is_empty(), || format!("a button without a description describes {:?}", button.accessible_description()))
}

/// LR1: like the Button, a LinkRow whose Space is held when the focus leaves is not pressed any more, and the release that follows
/// (on whatever has the focus then) does not activate it. (Before the fix the row stayed in its pressed look for good.)
fn lr1_space_then_tab() -> Check {
    let ui = LinkPressProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    ui.invoke_focus_link();
    settle();
    ensure(ui.get_link_focus(), || "setup: the link row did not take the focus".into())?;
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    ensure(ui.get_link_pressed() && ui.get_links() == 0, || format!("Space down: pressed {} links {}", ui.get_link_pressed(), ui.get_links()))?;
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Tab.into() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Tab.into() });
    settle();
    ensure(ui.get_after_focus() && !ui.get_link_focus(), || format!("setup: Tab did not move the focus to the button (link {} button {})", ui.get_link_focus(), ui.get_after_focus()))?;
    ensure(!ui.get_link_pressed(), || "the row still looks pressed after the focus left it".into())?;
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
    settle();
    ensure(ui.get_links() == 0, || format!("a Space released after Tab activated the row ({} activations)", ui.get_links()))?;
    // the row still works afterwards
    ui.invoke_focus_link();
    settle();
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
    ensure(ui.get_links() == 1 && !ui.get_link_pressed(), || format!("a plain Space press: links {} pressed {}", ui.get_links(), ui.get_link_pressed()))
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

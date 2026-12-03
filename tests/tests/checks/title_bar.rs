//! P4 (Phase 2, moved here unchanged): the title bar's caption buttons through the accessibility tree.
//! WP5 owns this file and adds TB1.

use super::{Check, Entry, ensure};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{ProbeWindow, WindowChrome};
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![("P4", "title bar via accessibility", p4_title_bar)]
}

/// The one place that uses the testing backend's search API (an internal Slint crate whose API may move).
fn find_by_label(ui: &ProbeWindow, label: &str) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_label(label).find_first()
}

/// P4: TitleBar: the caption buttons are found by accessible label and invoked through their default action;
/// the `WindowChrome` callbacks fire; "Maximize" becomes "Restore" while maximized; with `maximizable = false`
/// no maximize element exists.
fn p4_title_bar() -> Check {
    use std::cell::Cell;
    use std::rc::Rc;

    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let chrome = ui.global::<WindowChrome>();
    let (min, max, close) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    chrome.on_minimize({
        let n = min.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_toggle_maximize({
        let n = max.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_close({
        let n = close.clone();
        move || n.set(n.get() + 1)
    });

    for (label, counter) in [("Minimize", &min), ("Maximize", &max), ("Close", &close)] {
        let button = find_by_label(&ui, label).ok_or_else(|| format!("no element with accessible label {label:?}"))?;
        ensure(button.accessible_label().as_deref() == Some(label), || format!("{label}: wrong accessible label"))?;
        ensure(counter.get() == 0, || format!("{label}: fired before the invoke"))?;
        button.invoke_accessible_default_action();
        ensure(counter.get() == 1, || format!("{label}: default action did not fire its WindowChrome callback"))?;
    }

    chrome.set_maximized(true);
    ensure(find_by_label(&ui, "Restore").is_some(), || "no Restore button while maximized".into())?;
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize still present while maximized".into())?;
    chrome.set_maximized(false);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "no Maximize button after restore".into())?;

    chrome.set_maximizable(false);
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Restore").is_none(), || "Restore exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Minimize").is_some() && find_by_label(&ui, "Close").is_some(), || {
        "Minimize and Close must stay when maximizable is false".into()
    })?;
    chrome.set_maximizable(true);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "Maximize did not come back".into())
}

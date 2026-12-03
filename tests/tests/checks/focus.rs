//! F1 to F3: the focus-visible rule, focus requests by id, and `FocusReturn`.

use super::{Check, Entry, advance, centre, ensure, find, key, settle};
use i_slint_backend_testing as testing;
use nuk::focus::FocusReturn;
use nuk_tests::ui::{FocusProbe, KitFocus};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton};
use std::cell::RefCell;
use std::rc::Rc;

pub fn checks() -> Vec<Entry> {
    vec![
        ("F1", "focus-visible: Tab shows it, a click does not, a key brings it back", f1_focus_visible),
        ("F2", "KitFocus.request focuses the widget with that focus-id and acks", f2_request),
        ("F3", "FocusReturn: the opener, else the fallbacks after 16 ms", f3_focus_return),
        ("F4", "a widget that cannot take the focus does not ack, so FocusReturn goes on to its fallback", f4_opener_cannot_focus),
    ]
}

/// F4 (audit item 9): a widget asked for the focus that cannot take it (here a disabled opener) must not answer as if it
/// had, or `FocusReturn` never tries its fallback. `Focusable` acks only when it has the focus after `focus()`; Slint
/// 1.19.1 hands the focus to a `visible: false` widget as well (it only drops it when the widget turns invisible later), so
/// that case cannot be told apart from inside the widget.
fn f4_opener_cannot_focus() -> Check {
    let ui = probe()?;
    let focus = FocusReturn::attach(&ui);
    ui.invoke_focus_a();
    settle();
    focus.push("gone");
    focus.pop(&["c"]);
    settle();
    ensure(!ui.get_gone_focus(), || "a disabled button took the focus".into())?;
    ensure(ui.get_acked() != "gone", || "a disabled button acked a request it could not take".into())?;
    advance(16);
    ensure(ui.get_c_focus(), || format!("the fallback was not tried: acked {:?}, c focus {}", ui.get_acked(), ui.get_c_focus()))
}

fn probe() -> Result<FocusProbe, String> {
    let ui = FocusProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// F1: Tab onto a Button gives `focus-visible`; a pointer click on another widget focuses it without; the next key
/// press shows it. A bare Focusable (a FocusScope) follows the same rule on its own click.
fn f1_focus_visible() -> Check {
    let ui = probe()?;
    key(&ui, Key::Tab);
    settle();
    ensure(ui.get_a_focus(), || "Tab did not focus the first button".into())?;
    ensure(ui.get_a_visible(), || "focus by Tab: focus-visible is false".into())?;

    let b = find(&ui, "B").ok_or("no element labelled B")?;
    b.mock_single_click(PointerEventButton::Left);
    settle();
    ensure(ui.get_b_focus(), || "a click did not focus the button".into())?;
    ensure(!ui.get_b_visible(), || "focus by a pointer click: focus-visible is true".into())?;

    super::type_text(&ui, "x");
    settle();
    ensure(ui.get_b_visible(), || "a key press did not show the ring".into())?;

    // a bare Focusable
    let c = find(&ui, "C").ok_or("no element labelled C")?;
    let (x, y) = centre(&c);
    super::click_at(&ui, x, y);
    settle();
    ensure(ui.get_c_focus(), || "a click did not focus the Focusable".into())?;
    ensure(!ui.get_c_visible(), || "Focusable: a click made focus-visible true".into())?;
    key(&ui, Key::Tab);
    settle();
    ensure(!ui.get_c_focus(), || "Tab from the last focusable stayed".into())
}

/// F2: a request by id focuses the matching widget and acks it (`last-acked`, and the `acked` callback); an unknown
/// id changes nothing.
fn f2_request() -> Check {
    let ui = probe()?;
    let acked = Rc::new(RefCell::new(Vec::<String>::new()));
    ui.global::<KitFocus>().on_acked({
        let acked = acked.clone();
        move |id| acked.borrow_mut().push(id.to_string())
    });

    ui.global::<KitFocus>().invoke_request("b".into());
    settle();
    ensure(ui.get_b_focus(), || "request(\"b\") did not focus B".into())?;
    ensure(ui.get_b_visible(), || "a programmatic focus is focus-visible".into())?;
    ensure(ui.get_acked() == "b", || format!("last-acked {:?}", ui.get_acked()))?;
    ensure(*acked.borrow() == ["b"], || format!("acked callback: {:?}", acked.borrow()))?;

    ui.global::<KitFocus>().invoke_request("c".into());
    settle();
    ensure(ui.get_c_focus() && !ui.get_b_focus(), || "request(\"c\")".into())?;

    ui.global::<KitFocus>().invoke_request("nobody".into());
    settle();
    ensure(ui.get_c_focus(), || "an unknown id moved the focus".into())?;
    ensure(*acked.borrow() == ["b", "c"], || format!("an unknown id was acked: {:?}", acked.borrow()))
}

/// F3: `pop` asks the opener; with a missing opener it asks the fallback after one timer turn; an opener that answers
/// needs no fallback; an opener from outside the window goes to the fallback at once.
fn f3_focus_return() -> Check {
    let ui = probe()?;
    let focus = FocusReturn::attach(&ui);

    // a missing opener: the fallback after 16 ms
    focus.push("missing");
    focus.pop(&["c"]);
    settle();
    ensure(!ui.get_c_focus(), || "the fallback was asked before the timer turn".into())?;
    advance(16);
    ensure(ui.get_c_focus(), || "the fallback did not get the focus after 16 ms".into())?;

    // an opener that answers: no fallback
    focus.push("a");
    focus.pop(&["c"]);
    settle();
    ensure(ui.get_a_focus(), || "the opener did not get the focus".into())?;
    advance(16);
    ensure(ui.get_a_focus() && !ui.get_c_focus(), || "the fallback took over from an opener that answered".into())?;

    // opened from outside: straight to the fallback
    focus.push("");
    focus.pop(&["b"]);
    settle();
    ensure(ui.get_b_focus(), || "an empty opener did not go to the fallback".into())?;
    ensure(focus.depth() == 0, || "the stack is not empty".into())?;

    // a direct request
    focus.request("c");
    settle();
    ensure(ui.get_c_focus(), || "FocusReturn::request".into())?;
    let _ = testing::ElementQuery::from_root(&ui);
    Ok(())
}

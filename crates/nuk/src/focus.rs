//! Focus return (phase-3-widgets.md section 4.4).
//!
//! A Slint `PopupWindow` already gives the focus back to its opener when it closes. [`FocusReturn`] covers the
//! rest: the docked drawer, a dialog opened from the tray (no opener), and an opener that disappeared. It asks the
//! widget with that `focus-id` to take the focus through `KitFocus.request`, and if no widget answered
//! (`KitFocus.ack`) within one timer turn, it tries the fallbacks in order.
//!
//! UI thread only. Connect a window type with [`focus_glue!`](crate::focus_glue) (the main `.slint` file exports
//! `KitFocus`).

use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// How long a requested widget has to answer before the next fallback is tried: one timer turn after the change
/// handlers ran.
const ANSWER_WITHIN: Duration = Duration::from_millis(16);

/// What a window must offer for [`FocusReturn`]. Implement it with [`focus_glue!`](crate::focus_glue).
pub trait FocusTarget {
    /// Ask the widget with this `focus-id` to take the focus (`KitFocus.request`). The implementation clears the
    /// last answer first, so [`last_acked`](Self::last_acked) is the answer to this request.
    fn request_focus(&self, id: &str);
    /// The `focus-id` of the widget that took the last request, or an empty string.
    fn last_acked(&self) -> String;
}

/// [`FocusTarget`] without the generic, so the timers can hold it.
trait FocusTargetDyn {
    fn request(&self, id: &str);
    /// `None` when the window is gone.
    fn acked(&self) -> Option<String>;
}

struct WeakTarget<T: ComponentHandle>(slint::Weak<T>);

impl<T: FocusTarget + ComponentHandle + 'static> FocusTargetDyn for WeakTarget<T> {
    fn request(&self, id: &str) {
        if let Some(ui) = self.0.upgrade() {
            ui.request_focus(id);
        }
    }
    fn acked(&self) -> Option<String> {
        self.0.upgrade().map(|ui| ui.last_acked())
    }
}

/// Remembers who had the focus before an overlay opened, and gives it back.
///
/// ```ignore
/// let focus = FocusReturn::attach(&ui);
/// focus.push("settings-button");               // the overlay opens
/// focus.pop(&["search-field", "first-tab"]);   // it closes: the opener, else the fallbacks in order
/// ```
pub struct FocusReturn {
    openers: Rc<RefCell<Vec<String>>>,
    target: Rc<dyn FocusTargetDyn>,
}

impl FocusReturn {
    /// Keep a weak handle of `ui`; it does not keep the window alive.
    pub fn attach<T: FocusTarget + ComponentHandle + 'static>(ui: &T) -> FocusReturn {
        FocusReturn { openers: Rc::new(RefCell::new(Vec::new())), target: Rc::new(WeakTarget(ui.as_weak())) }
    }

    /// Remember the opener of an overlay. An empty string means "opened from outside the window" (the tray).
    pub fn push(&self, opener: &str) {
        self.openers.borrow_mut().push(opener.to_string());
    }

    /// Give the focus back to the last opener. If no widget answered within 16 ms (one timer turn after the change
    /// handlers ran), request the `fallbacks` in order, each with the same wait. Returns at once.
    pub fn pop(&self, fallbacks: &[&str]) {
        let opener = self.openers.borrow_mut().pop().unwrap_or_default();
        let mut chain: Vec<String> = Vec::with_capacity(fallbacks.len() + 1);
        if !opener.is_empty() {
            chain.push(opener);
        }
        chain.extend(fallbacks.iter().map(|f| (*f).to_string()));
        try_chain(self.target.clone(), chain, 0);
    }

    /// Request the focus for `id` now, without the fallbacks.
    pub fn request(&self, id: &str) {
        self.target.request(id);
    }

    /// How many openers are remembered.
    pub fn depth(&self) -> usize {
        self.openers.borrow().len()
    }
}

/// Request `chain[i]`; when it does not answer in time, go on with `chain[i + 1]`.
fn try_chain(target: Rc<dyn FocusTargetDyn>, chain: Vec<String>, i: usize) {
    let Some(id) = chain.get(i).cloned() else { return };
    target.request(&id);
    if i + 1 >= chain.len() {
        return;
    }
    slint::Timer::single_shot(ANSWER_WITHIN, move || {
        if target.acked().is_some_and(|a| a != id) {
            try_chain(target, chain, i + 1);
        }
    });
}

/// Implement [`FocusTarget`] for a window type, through the `KitFocus` global of its main `.slint` file.
///
/// Use it in the module that holds the generated code, where `KitFocus` is in scope (the main `.slint` file does
/// `export { KitFocus } from "@nuk/focus.slint";`):
///
/// ```ignore
/// mod ui {
///     slint::include_modules!();
///     nuk::glue!(AppWindow);
///     nuk::focus_glue!(AppWindow);
/// }
/// ```
///
/// A separate macro, not an arm of `glue!`: arms would multiply with every combination of options.
#[macro_export]
macro_rules! focus_glue {
    ($ui:path) => {
        impl $crate::focus::FocusTarget for $ui {
            fn request_focus(&self, id: &str) {
                let focus = <$ui as $crate::__private::slint::ComponentHandle>::global::<KitFocus>(self);
                focus.set_last_acked(::core::default::Default::default());
                focus.invoke_request(id.into());
            }
            fn last_acked(&self) -> $crate::__private::String {
                <$ui as $crate::__private::slint::ComponentHandle>::global::<KitFocus>(self).get_last_acked().to_string()
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A target that answers requests for the ids in `known`.
    struct Fake {
        known: Vec<&'static str>,
        asked: RefCell<Vec<String>>,
        acked: RefCell<String>,
        gone: Cell<bool>,
    }

    impl FocusTargetDyn for Rc<Fake> {
        fn request(&self, id: &str) {
            self.asked.borrow_mut().push(id.to_string());
            *self.acked.borrow_mut() = if self.known.contains(&id) { id.to_string() } else { String::new() };
        }
        fn acked(&self) -> Option<String> {
            (!self.gone.get()).then(|| self.acked.borrow().clone())
        }
    }

    fn fake(known: &[&'static str]) -> (Rc<Fake>, FocusReturn) {
        let f = Rc::new(Fake { known: known.to_vec(), asked: RefCell::default(), acked: RefCell::default(), gone: Cell::new(false) });
        let r = FocusReturn { openers: Rc::default(), target: Rc::new(f.clone()) };
        (f, r)
    }

    #[test]
    fn push_and_pop_are_a_stack() {
        let (_, r) = fake(&["a", "b"]);
        r.push("a");
        r.push("b");
        assert_eq!(r.depth(), 2);
        r.pop(&[]);
        assert_eq!(r.depth(), 1);
        r.pop(&[]);
        assert_eq!(r.depth(), 0);
        r.pop(&[]); // nothing pushed: no panic
    }

    // A chain of one needs no timer; the timed fallback (F3) runs in nuk-tests, on Slint's testing backend.

    #[test]
    fn the_opener_is_requested() {
        let (f, r) = fake(&["opener"]);
        r.push("opener");
        r.pop(&[]);
        assert_eq!(*f.asked.borrow(), ["opener"]);
    }

    #[test]
    fn an_opener_from_outside_goes_straight_to_the_first_fallback() {
        let (f, r) = fake(&["fallback"]);
        r.push("");
        r.pop(&["fallback"]);
        assert_eq!(*f.asked.borrow(), ["fallback"]);
    }

    #[test]
    fn request_asks_once() {
        let (f, r) = fake(&["x"]);
        r.request("x");
        assert_eq!(*f.asked.borrow(), ["x"]);
        assert_eq!(r.depth(), 0);
    }

    #[test]
    fn a_gone_window_answers_nothing() {
        let (f, r) = fake(&[]);
        f.gone.set(true);
        assert_eq!(r.target.acked(), None);
        r.push("x");
        r.pop(&[]);
        assert_eq!(*f.asked.borrow(), ["x"]);
    }
}

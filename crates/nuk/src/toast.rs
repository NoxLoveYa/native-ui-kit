//! STUB (WP4): the toast queue (phase-3-widgets.md section 5.9). The types and signatures are final; the bodies
//! are empty until WP4 builds them. WP4 replaces this file and keeps the public names.
//!
//! One toast at a time, UI thread only. [`ToastQueue`] owns the text, the timer (4000 ms + 40 ms per character), the
//! hold while the pointer or the focus is on the toast, and the undo; the `KitToast` global of `root.slint` shows it.

use std::rc::Rc;
use std::time::Duration;

/// What the windows show: the value of the `KitToast` global.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToastView {
    /// The toast is visible.
    pub open: bool,
    /// The message.
    pub text: String,
    /// An undo is offered (the Undo button and Ctrl+Z).
    pub can_undo: bool,
    /// Counts every `show*`, so a repeated message still restarts the animation.
    pub seq: u64,
}

/// The toast queue. STUB: every method does nothing yet.
#[derive(Clone, Default)]
pub struct ToastQueue {
    view: Rc<std::cell::RefCell<ToastView>>,
}

impl ToastQueue {
    /// A queue with nothing to show.
    pub fn new() -> ToastQueue {
        ToastQueue::default()
    }

    /// Connect a window; several may be attached (the gallery's compare window).
    pub fn attach<T: ToastTarget + slint::ComponentHandle + 'static>(&self, ui: &T) {
        let _ = ui;
    }

    /// Replace the current toast (the latest wins).
    pub fn show(&self, text: impl Into<String>) {
        let _ = text.into();
    }

    /// Replace the current toast and offer an undo.
    pub fn show_with_undo(&self, text: impl Into<String>, undo: impl FnOnce() + 'static) {
        let _ = (text.into(), undo);
    }

    /// Hide the toast; an offered undo stays valid.
    pub fn dismiss(&self) {}

    /// Run the offered undo once, clear it and hide the toast. `false` when there is none.
    pub fn undo(&self) -> bool {
        false
    }

    /// Forget the offered undo.
    pub fn clear_undo(&self) {}

    /// What the windows show now.
    pub fn view(&self) -> ToastView {
        self.view.borrow().clone()
    }

    /// How long a toast with this text stays: 4000 ms plus 40 ms per character.
    pub fn duration_for(text: &str) -> Duration {
        Duration::from_millis(4000 + 40 * text.chars().count() as u64)
    }
}

/// A window that can show the toast. Implement it with [`toast_glue!`](crate::toast_glue).
pub trait ToastTarget {
    /// Write the view into the window.
    fn set_toast(&self, v: &ToastView);
    /// Route the window's `dismiss`, `undo` and `hold` callbacks to `a`.
    fn on_toast_actions(&self, a: Rc<dyn ToastActions>);
}

/// What the toast widgets ask for.
pub trait ToastActions {
    /// The Dismiss button.
    fn dismiss(&self);
    /// The Undo button or Ctrl+Z.
    fn undo(&self);
    /// The pointer or the focus entered (`true`) or left (`false`) the toast.
    fn hold(&self, on: bool);
}

/// Implement [`ToastTarget`] for a window type, through the `KitToast` global of its main `.slint` file
/// (`export { KitToast } from "@nuk/root.slint";`), in the module of the generated code where `KitToast` is in scope.
#[macro_export]
macro_rules! toast_glue {
    ($ui:path) => {
        impl $crate::toast::ToastTarget for $ui {
            fn set_toast(&self, v: &$crate::toast::ToastView) {
                let t = <$ui as $crate::__private::slint::ComponentHandle>::global::<KitToast>(self);
                t.set_open(v.open);
                t.set_text(v.text.as_str().into());
                t.set_can_undo(v.can_undo);
                t.set_seq(i32::try_from(v.seq).unwrap_or(i32::MAX));
            }
            fn on_toast_actions(&self, a: ::std::rc::Rc<dyn $crate::toast::ToastActions>) {
                let t = <$ui as $crate::__private::slint::ComponentHandle>::global::<KitToast>(self);
                t.on_dismiss({
                    let a = a.clone();
                    move || a.dismiss()
                });
                t.on_undo({
                    let a = a.clone();
                    move || a.undo()
                });
                t.on_hold(move |on| a.hold(on));
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_is_4000_plus_40_per_character() {
        assert_eq!(ToastQueue::duration_for(""), Duration::from_millis(4000));
        assert_eq!(ToastQueue::duration_for("abc"), Duration::from_millis(4120));
        assert_eq!(ToastQueue::duration_for("é€"), Duration::from_millis(4080), "characters, not bytes");
    }
}

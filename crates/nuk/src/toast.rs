//! The toast queue (phase-3-widgets.md section 5.9).
//!
//! One toast at a time, UI thread only. [`ToastQueue`] owns the text, the timer (4000 ms plus 40 ms per character),
//! the hold while the pointer or the focus is on the toast, and the undo; the `KitToast` global of `root.slint` shows
//! it, through [`toast_glue!`](crate::toast_glue).
//!
//! ```ignore
//! let toasts = nuk::toast::ToastQueue::new();
//! toasts.attach(&ui);                                   // every window that shows the toast
//! toasts.show("Preset saved");
//! toasts.show_with_undo("Removed Denoise", move || chain.restore(removed));
//! ```
//!
//! The rules (all three reference apps):
//!
//! - A new `show*` replaces the text, counts `seq`, forgets the hold and restarts the timer (the latest wins).
//! - While the pointer is over the toast or the focus is inside it (`hold(true)`) the timer stops; when both are gone
//!   (`hold(false)`) it starts over in full.
//! - The undo stays valid after the toast hides, until the next `show*` or [`ToastQueue::clear_undo`]: Ctrl+Z asks
//!   for it, not the toast on screen.

use slint::{Timer, TimerMode};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

/// What the windows show: the value of the `KitToast` global.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToastView {
    /// The toast is visible.
    pub open: bool,
    /// The message.
    pub text: String,
    /// An undo is offered (the Undo button and Ctrl+Z). It stays set after the toast hides.
    pub can_undo: bool,
    /// Counts every `show*`, so a repeated message still restarts the animation.
    pub seq: u64,
}

/// Writes the view into one window; `false` when the window is gone.
type Setter = Rc<dyn Fn(&ToastView) -> bool>;

#[derive(Default)]
struct Inner {
    view: ToastView,
    undo: Option<Box<dyn FnOnce()>>,
    /// The pointer or the focus is on the toast: the timer is stopped.
    held: bool,
    timer: Timer,
    targets: Vec<Setter>,
}

/// The toast queue: the current toast, its timer, and the undo. Cheap to clone (the clones share the toast).
#[derive(Clone, Default)]
pub struct ToastQueue {
    inner: Rc<RefCell<Inner>>,
}

impl ToastQueue {
    /// A queue with nothing to show.
    pub fn new() -> ToastQueue {
        ToastQueue::default()
    }

    /// Connect a window; several may be attached (the gallery's compare window). The window shows the current toast
    /// at once, and its Dismiss, Undo and hold callbacks come back to this queue.
    pub fn attach<T: ToastTarget + slint::ComponentHandle + 'static>(&self, ui: &T) {
        let weak = ui.as_weak();
        let for_actions = weak.clone();
        self.attach_with(
            move |v| match weak.upgrade() {
                Some(ui) => {
                    ui.set_toast(v);
                    true
                }
                None => false,
            },
            move |actions| {
                if let Some(ui) = for_actions.upgrade() {
                    ui.on_toast_actions(actions);
                }
            },
        );
    }

    /// [`attach`](Self::attach) without the trait: `set` writes the view into the window (and returns `false` once the
    /// window is gone, which detaches it); `wire` routes the window's `dismiss`, `undo` and `hold` callbacks to the
    /// actions it is given (they hold the queue weakly).
    pub fn attach_with(&self, set: impl Fn(&ToastView) -> bool + 'static, wire: impl FnOnce(Rc<dyn ToastActions>)) {
        let set: Setter = Rc::new(set);
        let view = {
            let mut inner = self.inner.borrow_mut();
            inner.targets.push(set.clone());
            inner.view.clone()
        };
        set(&view);
        wire(Rc::new(Actions { inner: Rc::downgrade(&self.inner) }));
    }

    /// Replace the current toast (the latest wins). Any undo that was offered is forgotten.
    pub fn show(&self, text: impl Into<String>) {
        self.start(text.into(), None);
    }

    /// Replace the current toast and offer an undo (the Undo button and Ctrl+Z). `undo` runs at most once.
    pub fn show_with_undo(&self, text: impl Into<String>, undo: impl FnOnce() + 'static) {
        self.start(text.into(), Some(Box::new(undo)));
    }

    /// Hide the toast; an offered undo stays valid.
    pub fn dismiss(&self) {
        dismiss(&self.inner);
    }

    /// Run the offered undo once, clear it and hide the toast. `false` when there is none.
    ///
    /// The toast is hidden before the undo runs, so an undo that shows a message of its own ("Restored Denoise")
    /// is not hidden again.
    pub fn undo(&self) -> bool {
        undo(&self.inner)
    }

    /// Forget the offered undo (Ctrl+Z stops working, the Undo button goes).
    pub fn clear_undo(&self) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.undo = None;
            inner.view.can_undo = false;
        }
        publish(&self.inner);
    }

    /// What the windows show now.
    pub fn view(&self) -> ToastView {
        self.inner.borrow().view.clone()
    }

    /// How long a toast with this text stays: 4000 ms plus 40 ms per character.
    pub fn duration_for(text: &str) -> Duration {
        Duration::from_millis(4000 + 40 * text.chars().count() as u64)
    }

    fn start(&self, text: String, undo: Option<Box<dyn FnOnce()>>) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.view = ToastView { open: true, can_undo: undo.is_some(), seq: inner.view.seq + 1, text };
            inner.undo = undo;
            inner.held = false;
        }
        restart_timer(&self.inner);
        publish(&self.inner);
    }
}

/// Write the view into every window that is still there.
fn publish(inner: &Rc<RefCell<Inner>>) {
    let (view, targets) = {
        let i = inner.borrow();
        (i.view.clone(), i.targets.clone())
    };
    // Outside the borrow: a window may call back while it is written.
    let alive: Vec<bool> = targets.iter().map(|t| t(&view)).collect();
    if alive.contains(&false) {
        let mut i = inner.borrow_mut();
        let mut keep = alive.iter();
        i.targets.retain(|_| keep.next().copied().unwrap_or(true));
    }
}

/// Start the timer for the current text (stopped when a hold is on).
fn restart_timer(inner: &Rc<RefCell<Inner>>) {
    let i = inner.borrow();
    if !i.view.open || i.held {
        i.timer.stop();
        return;
    }
    let weak = Rc::downgrade(inner);
    i.timer.start(TimerMode::SingleShot, ToastQueue::duration_for(&i.view.text), move || {
        if let Some(inner) = weak.upgrade() {
            dismiss(&inner);
        }
    });
}

fn dismiss(inner: &Rc<RefCell<Inner>>) {
    {
        let mut i = inner.borrow_mut();
        i.timer.stop();
        i.held = false;
        if !i.view.open {
            return;
        }
        i.view.open = false;
    }
    publish(inner);
}

fn undo(inner: &Rc<RefCell<Inner>>) -> bool {
    let run = inner.borrow_mut().undo.take();
    let Some(run) = run else { return false };
    inner.borrow_mut().view.can_undo = false;
    dismiss(inner);
    publish(inner);
    run();
    true
}

fn hold(inner: &Rc<RefCell<Inner>>, on: bool) {
    {
        let mut i = inner.borrow_mut();
        if i.held == on {
            return;
        }
        i.held = on;
    }
    // Held: stop. Let go: start over in full.
    restart_timer(inner);
}

/// The actions a window's `KitToast` callbacks call; weak, so a window does not keep the queue alive.
struct Actions {
    inner: Weak<RefCell<Inner>>,
}

impl ToastActions for Actions {
    fn dismiss(&self) {
        if let Some(i) = self.inner.upgrade() {
            dismiss(&i);
        }
    }
    fn undo(&self) {
        if let Some(i) = self.inner.upgrade() {
            undo(&i);
        }
    }
    fn hold(&self, on: bool) {
        if let Some(i) = self.inner.upgrade() {
            hold(&i, on);
        }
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
    use i_slint_backend_testing as testing;
    use std::cell::Cell;

    type Seen = Rc<RefCell<Vec<ToastView>>>;
    type Wired = Rc<RefCell<Option<Rc<dyn ToastActions>>>>;

    /// A queue with one fake window that records every view written to it.
    fn queue() -> (ToastQueue, Seen, Wired) {
        testing::init_no_event_loop();
        let q = ToastQueue::new();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let actions = Rc::new(RefCell::new(None));
        {
            let seen = seen.clone();
            let actions = actions.clone();
            q.attach_with(
                move |v| {
                    seen.borrow_mut().push(v.clone());
                    true
                },
                move |a| *actions.borrow_mut() = Some(a),
            );
        }
        (q, seen, actions)
    }

    fn ms(n: u64) {
        testing::mock_elapsed_time(Duration::from_millis(n));
    }

    #[test]
    fn duration_is_4000_plus_40_per_character() {
        assert_eq!(ToastQueue::duration_for(""), Duration::from_millis(4000));
        assert_eq!(ToastQueue::duration_for("abc"), Duration::from_millis(4120));
        assert_eq!(ToastQueue::duration_for("é€"), Duration::from_millis(4080), "characters, not bytes");
    }

    #[test]
    fn toast_hides_after_its_duration_to_the_millisecond() {
        let (q, _, _) = queue();
        q.show("hello"); // 5 characters: 4200 ms
        assert!(q.view().open);
        ms(4199);
        assert!(q.view().open, "still open 1 ms early");
        ms(1);
        assert!(!q.view().open, "closed on time");
        assert_eq!(q.view().text, "hello", "the text stays for the fade-out");
    }

    #[test]
    fn a_new_toast_replaces_the_text_counts_seq_and_restarts_the_timer() {
        let (q, _, _) = queue();
        q.show("one"); // 4120
        ms(4000);
        q.show("two"); // 4120 again from now
        let v = q.view();
        assert_eq!((v.text.as_str(), v.seq, v.open), ("two", 2, true));
        ms(4119);
        assert!(q.view().open, "the first timer must not close the second toast");
        ms(1);
        assert!(!q.view().open);
        q.show("two");
        assert_eq!(q.view().seq, 3, "the same text still counts");
    }

    #[test]
    fn hold_stops_the_timer_and_release_starts_over_in_full() {
        let (q, _, actions) = queue();
        let a = actions.borrow().clone().expect("wired");
        q.show("hello"); // 4200
        ms(3000);
        a.hold(true);
        ms(60_000);
        assert!(q.view().open, "held: it stays");
        a.hold(false);
        ms(4199);
        assert!(q.view().open, "after the release the whole time runs again");
        ms(1);
        assert!(!q.view().open);
    }

    #[test]
    fn a_new_toast_forgets_the_hold() {
        let (q, _, actions) = queue();
        let a = actions.borrow().clone().expect("wired");
        q.show("one");
        a.hold(true);
        q.show("two"); // the Slint side asserts the hold again if the pointer is still there
        ms(4120);
        assert!(!q.view().open, "a fresh toast runs its timer");
    }

    #[test]
    fn dismiss_hides_and_keeps_the_undo() {
        let (q, _, _) = queue();
        let ran = Rc::new(Cell::new(0));
        let r = ran.clone();
        q.show_with_undo("Removed", move || r.set(r.get() + 1));
        assert!(q.view().can_undo);
        q.dismiss();
        let v = q.view();
        assert!(!v.open && v.can_undo, "hidden, undo still offered: {v:?}");
        ms(10_000);
        assert!(q.undo(), "Ctrl+Z after the toast went");
        assert_eq!(ran.get(), 1);
        assert!(!q.undo(), "only once");
        assert_eq!(ran.get(), 1);
        assert!(!q.view().can_undo);
    }

    #[test]
    fn the_next_show_clears_the_undo() {
        let (q, _, _) = queue();
        let ran = Rc::new(Cell::new(0));
        let r = ran.clone();
        q.show_with_undo("Removed", move || r.set(1));
        q.show("Saved");
        assert!(!q.view().can_undo);
        assert!(!q.undo());
        assert_eq!(ran.get(), 0);
    }

    #[test]
    fn clear_undo_and_undo_through_the_window_action() {
        let (q, seen, actions) = queue();
        let a = actions.borrow().clone().expect("wired");
        let ran = Rc::new(Cell::new(0));
        let r = ran.clone();
        q.show_with_undo("one", move || r.set(r.get() + 1));
        a.undo();
        assert_eq!(ran.get(), 1);
        let last = seen.borrow().last().cloned().expect("a view was written");
        assert!(!last.open && !last.can_undo, "the window saw the hide: {last:?}");
        let r = ran.clone();
        q.show_with_undo("two", move || r.set(r.get() + 10));
        q.clear_undo();
        assert!(!q.undo());
        assert_eq!(ran.get(), 1);
    }

    #[test]
    fn an_undo_that_shows_a_toast_is_not_hidden_again() {
        let (q, _, _) = queue();
        let q2 = q.clone();
        q.show_with_undo("Removed", move || q2.show("Restored"));
        assert!(q.undo());
        let v = q.view();
        assert!(v.open && v.text == "Restored", "{v:?}");
    }

    #[test]
    fn a_window_gets_the_current_toast_when_it_attaches_and_is_dropped_when_gone() {
        testing::init_no_event_loop();
        let q = ToastQueue::new();
        q.show("early");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let alive = Rc::new(Cell::new(true));
        {
            let (seen, alive) = (seen.clone(), alive.clone());
            q.attach_with(
                move |v| {
                    seen.borrow_mut().push(v.text.clone());
                    alive.get()
                },
                |_| {},
            );
        }
        assert_eq!(seen.borrow().as_slice(), ["early"]);
        alive.set(false);
        q.show("later");
        q.show("latest");
        assert_eq!(seen.borrow().as_slice(), ["early", "later"], "detached after the first failed write");
    }
}

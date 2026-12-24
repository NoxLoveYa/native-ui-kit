//! The one message at the bottom of the window, and what waits for it.

use std::{rc::Rc, time::Duration};

use slint::{SharedString, TimerMode};

use crate::{Kit, Message};

/// How long a message stays; one with a button or an error longer, so there is time to read it and decide.
const TIME: Duration = Duration::from_secs(5);
const LONG: Duration = Duration::from_secs(8);

type Action = Box<dyn FnOnce()>;

struct Toast {
    text: String,
    /// The button and what it does; no label is the stock "Undo" of `Texts`.
    button: Option<(Option<String>, Action)>,
    error: bool,
    /// Its button undoes an edit: [`Kit::drop_undo`] ends it.
    undo: bool,
}

#[derive(Default)]
pub(crate) struct Queue {
    toast: Option<Toast>,
    /// Shown when `toast` ends.
    waiting: Option<Toast>,
    /// On screen whenever no other message is, until closed or ended.
    lasting: Vec<(&'static str, String)>,
}

impl Queue {
    /// Puts `toast` to wait, unless it has no button and the one that waits has. Returns the one that goes: its
    /// closure may call the kit from its `Drop`, so the caller drops it with the queue no longer borrowed.
    fn wait(&mut self, toast: Toast) -> Option<Toast> {
        if toast.button.is_none() && self.waiting.as_ref().is_some_and(|t| t.button.is_some()) {
            Some(toast)
        } else {
            self.waiting.replace(toast)
        }
    }
}

impl Kit {
    /// Says that something is done.
    pub fn toast(&self, text: &str) {
        self.show_toast(text, None, false, false);
    }

    /// The same with a button: `kit.toast_with("Deleted Work", "Undo", move || restore(work))`.
    pub fn toast_with(&self, text: &str, button: &str, action: impl FnOnce() + 'static) {
        self.show_toast(
            text,
            Some((Some(button.to_owned()), Box::new(action))),
            false,
            false,
        );
    }

    /// A message with "Undo" (`Texts.undo`) for an edit, which [`Kit::drop_undo`] ends. It goes before a plain message
    /// that is on screen (what the edit itself said), which then waits behind it.
    pub fn toast_undo(&self, text: &str, undo: impl FnOnce() + 'static) {
        self.show_toast(text, Some((None, Box::new(undo))), false, true);
    }

    /// There is nothing left to undo: what [`Kit::toast_undo`] showed goes.
    pub fn drop_undo(&self) {
        let (waiting, on_screen) = {
            let mut queue = self.0.messages.borrow_mut();
            let waiting = queue.waiting.take_if(|t| t.undo);
            (waiting, queue.toast.as_ref().is_some_and(|t| t.undo))
        };
        if on_screen {
            self.end_toast();
        }
        drop(waiting);
    }

    /// Says calmly what went wrong. It goes after a while, or with [`Kit::dismiss_error`].
    pub fn error(&self, text: &str) {
        self.show_toast(text, None, true, false);
    }

    /// The same with a button: `kit.error_with("Not saved", "Try again", move || save(work))`. It is an error like
    /// that of [`Kit::error`] in all else.
    pub fn error_with(&self, text: &str, button: &str, action: impl FnOnce() + 'static) {
        self.show_toast(
            text,
            Some((Some(button.to_owned()), Box::new(action))),
            true,
            false,
        );
    }

    /// Ends the error on screen ([`Kit::error`] or [`Kit::error_with`]), for example because a later try worked.
    pub fn dismiss_error(&self) {
        let error = self
            .0
            .messages
            .borrow()
            .toast
            .as_ref()
            .is_some_and(|t| t.error);
        if error {
            self.end_toast();
        }
    }

    /// An error that stays until its "Close" button or [`Kit::end_lasting`]. A newer one with the same `id`
    /// replaces it.
    pub fn show_lasting(&self, id: &'static str, text: &str) {
        {
            let mut queue = self.0.messages.borrow_mut();
            queue.lasting.retain(|(other, _)| *other != id);
            queue.lasting.push((id, text.to_owned()));
        }
        self.sync_lasting();
    }

    /// What [`Kit::show_lasting`] said about `id` is over.
    pub fn end_lasting(&self, id: &'static str) {
        self.0
            .messages
            .borrow_mut()
            .lasting
            .retain(|(other, _)| *other != id);
        self.sync_lasting();
    }

    /// Without touching the time of another message that is on screen.
    fn sync_lasting(&self) {
        if self.0.messages.borrow().toast.is_none() {
            self.sync_toast();
        }
    }

    /// The newest message is shown; only an error on screen keeps its time, and one message waits behind it.
    fn show_toast(
        &self,
        text: &str,
        button: Option<(Option<String>, Action)>,
        error: bool,
        undo: bool,
    ) {
        let new = Toast {
            text: text.to_owned(),
            button,
            error,
            undo,
        };
        let (gone, changed) = {
            let mut queue = self.0.messages.borrow_mut();
            match queue.toast.take() {
                Some(old) if old.error && !new.error => {
                    queue.toast = Some(old);
                    (queue.wait(new), false)
                }
                old => {
                    let gone = match old {
                        // The Undo of an edit goes first; what the edit itself said waits behind it.
                        Some(old) if new.undo && !old.error && old.button.is_none() => {
                            queue.wait(old)
                        }
                        // An error must not take an Undo away. An older error gives way, with its button: waiting,
                        // it would take the place of the Undo behind it.
                        Some(old) if new.error && !old.error && old.button.is_some() => {
                            queue.wait(old)
                        }
                        old => old,
                    };
                    queue.toast = Some(new);
                    (gone, true)
                }
            }
        };
        if changed {
            self.sync_toast();
        }
        drop(gone);
    }

    /// Writes the message into the window and starts its time.
    fn sync_toast(&self) {
        let mut stock = Default::default();
        self.with(|glue, _| stock = glue.button_texts());
        let [undo, close]: [SharedString; 2] = stock;
        let time = {
            let queue = self.0.messages.borrow();
            let (message, time) = match (&queue.toast, queue.lasting.first()) {
                (Some(toast), _) => {
                    let button = toast
                        .button
                        .as_ref()
                        .map_or("", |(label, _)| label.as_deref().unwrap_or(&undo));
                    let long = toast.error || toast.button.is_some();
                    let message = Message {
                        text: &toast.text,
                        button,
                        error: toast.error,
                    };
                    (Some(message), Some(if long { LONG } else { TIME }))
                }
                (None, Some((_, text))) => {
                    let message = Message {
                        text,
                        button: &close,
                        error: true,
                    };
                    (Some(message), None)
                }
                (None, None) => (None, None),
            };
            self.with(|glue, _| glue.set_toast(message));
            time
        };
        let Some(time) = time else {
            self.0.toast_timer.stop();
            return;
        };
        // Weak: the timer belongs to what it would otherwise keep alive.
        let weak = Rc::downgrade(&self.0);
        self.0
            .toast_timer
            .start(TimerMode::SingleShot, time, move || {
                if let Some(inner) = weak.upgrade() {
                    Kit(inner).end_toast();
                }
            });
    }

    /// The message goes; the one that waits comes.
    fn end_toast(&self) -> Option<Toast> {
        let ended = {
            let mut queue = self.0.messages.borrow_mut();
            let next = queue.waiting.take();
            std::mem::replace(&mut queue.toast, next)
        };
        self.sync_toast();
        ended
    }

    pub(crate) fn toast_clicked(&self) {
        let button = {
            let mut queue = self.0.messages.borrow_mut();
            match &queue.toast {
                Some(toast) => Some(toast.button.is_some()),
                // "Close" of a message that stays.
                None => {
                    if !queue.lasting.is_empty() {
                        queue.lasting.remove(0);
                    }
                    None
                }
            }
        };
        match button {
            Some(false) => {}
            Some(true) => {
                if let Some((_, action)) = self.end_toast().and_then(|t| t.button) {
                    action();
                }
            }
            None => self.sync_toast(),
        }
    }
}

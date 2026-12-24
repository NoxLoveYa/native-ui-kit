//! An error with a button (`Kit::error_with`).

use std::{cell::Cell, rc::Rc};

use gallery::{MainWindow, Shell};
use nuk::{
    Kit,
    testing::{advance, click, settle, shot},
};
use slint::Global as _;

use crate::{SHOTS, open};

fn attach(place: i32) -> (MainWindow, Kit) {
    let window = open(place, 1100, 700);
    let kit = nuk::attach(&window);
    (window, kit)
}

fn shell(window: &MainWindow) -> Shell<'_> {
    Shell::get(window)
}

/// The open message, its button, and whether it looks and sounds like an error.
#[track_caller]
fn says(window: &MainWindow, text: &str, button: &str, error: bool) {
    let shell = shell(window);
    assert!(shell.get_toast_open(), "a message is open");
    assert_eq!(shell.get_toast_text(), text);
    assert_eq!(shell.get_toast_action(), button);
    assert_eq!(shell.get_toast_error(), error);
}

/// How often an action ran.
#[derive(Clone, Default)]
struct Runs(Rc<Cell<u32>>);

impl Runs {
    fn action(&self) -> impl FnOnce() + 'static {
        let runs = self.0.clone();
        move || runs.set(runs.get() + 1)
    }
    fn get(&self) -> u32 {
        self.0.get()
    }
}

#[test]
fn an_error_with_a_button_looks_like_an_error_and_runs_its_action_once() {
    let (window, kit) = attach(3);
    let runs = Runs::default();
    // Long, so that the message is as wide as it gets and its button stands at a known place.
    let text = "The picture was not exported: the folder is read-only. ".repeat(4);
    kit.error_with(&text, "Try again", runs.action());
    settle();
    says(&window, &text, "Try again", true);
    click((1024.0, 655.0));
    assert_eq!(runs.get(), 1);
    assert!(!shell(&window).get_toast_open());
    click((1024.0, 655.0));
    shell(&window).invoke_toast_clicked();
    assert_eq!(runs.get(), 1);

    // It stays as long as an error does.
    kit.error_with("Not exported.", "Try again", runs.action());
    advance(7999);
    says(&window, "Not exported.", "Try again", true);
    advance(1);
    assert!(!shell(&window).get_toast_open());
    assert_eq!(runs.get(), 1);
}

#[test]
fn an_undo_waits_behind_it_and_comes_back() {
    let (window, kit) = attach(3);
    let (undone, retried, again) = (Runs::default(), Runs::default(), Runs::default());

    // Ended by its button.
    kit.toast_undo("Deleted", undone.action());
    kit.error_with("Not saved.", "Try again", retried.action());
    says(&window, "Not saved.", "Try again", true);
    // What comes meanwhile does not take the Undo away.
    kit.toast("Copied");
    says(&window, "Not saved.", "Try again", true);
    shell(&window).invoke_toast_clicked();
    says(&window, "Deleted", "Undo", false);
    assert_eq!((retried.get(), undone.get()), (1, 0));
    shell(&window).invoke_toast_clicked();
    assert_eq!(undone.get(), 1);

    // Replaced by another error, with a button and without one: the newest is shown, the Undo still waits.
    kit.toast_undo("Deleted", undone.action());
    kit.error_with("Not saved.", "Try again", retried.action());
    kit.error_with("Still not saved.", "Try again", again.action());
    says(&window, "Still not saved.", "Try again", true);
    kit.error("No answer");
    says(&window, "No answer", "", true);
    advance(8000);
    says(&window, "Deleted", "Undo", false);
    advance(8000);
    assert!(!shell(&window).get_toast_open());
    assert_eq!((retried.get(), again.get(), undone.get()), (1, 0, 1));

    // Dismissed, as any error.
    kit.toast_with("Deleted", "Restore", undone.action());
    kit.error_with("Not saved.", "Try again", retried.action());
    kit.dismiss_error();
    says(&window, "Deleted", "Restore", false);
    assert_eq!(retried.get(), 1);
}

#[test]
fn it_takes_the_place_of_an_error_and_its_action_may_fail_again() {
    let (window, kit) = attach(3);
    let runs = Runs::default();
    kit.error("No answer");
    let (failing, after) = (kit.clone(), runs.action());
    kit.error_with("Not saved.", "Try again", move || {
        failing.error_with("Not saved again.", "Try again", after);
    });
    says(&window, "Not saved.", "Try again", true);
    shell(&window).invoke_toast_clicked();
    says(&window, "Not saved again.", "Try again", true);
    shell(&window).invoke_toast_clicked();
    assert_eq!(runs.get(), 1);
    assert!(!shell(&window).get_toast_open(), "nothing was left waiting");
}

#[test]
fn picture_of_an_error_with_a_button() {
    for (theme, name) in [(nuk::Theme::Dark, "dark"), (nuk::Theme::Light, "light")] {
        let (window, kit) = attach(3);
        kit.set_theme(theme);
        kit.error_with("Not saved: the folder is read-only.", "Try again", || {});
        shot(SHOTS, &format!("error-button-{name}"));
        drop(window);
    }
}

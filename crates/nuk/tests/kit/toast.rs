//! The one message and what waits for it.

use nuk::Kit;
use slint::ComponentHandle as _;

use crate::support::{
    Count, advance, message, new_window, shell, text,
    ui::{MainWindow, Texts},
};

fn open() -> (MainWindow, Kit) {
    let window = new_window();
    let kit = nuk::attach(&window);
    (window, kit)
}

fn click(window: &MainWindow) {
    shell(window).invoke_toast_clicked();
}

fn says(window: &MainWindow, text: &str, button: &str) {
    assert_eq!(message(window), (text.to_owned(), button.to_owned()));
}

/// The open message is there for `ms` and then gives way.
fn lasts(window: &MainWindow, ms: u64) {
    let before = message(window);
    advance(ms - 1);
    assert_eq!(message(window), before);
    advance(1);
    assert_ne!(message(window), before);
}

#[test]
fn a_message_stays_five_seconds_and_keeps_its_text_as_it_fades() {
    let (window, kit) = open();
    kit.toast("Saved");
    says(&window, "Saved", "");
    assert!(!shell(&window).get_toast_error());
    lasts(&window, 5000);
    assert!(!shell(&window).get_toast_open());
    assert_eq!(shell(&window).get_toast_text(), "Saved");
}

#[test]
fn one_with_a_button_or_an_error_stays_eight() {
    let (window, kit) = open();
    kit.toast_with("Deleted", "Undo", || {});
    says(&window, "Deleted", "Undo");
    lasts(&window, 8000);
    kit.error("No answer");
    assert!(shell(&window).get_toast_error());
    lasts(&window, 8000);
    says(&window, "", "");
}

#[test]
fn the_newest_message_is_shown_with_its_own_time() {
    let (window, kit) = open();
    kit.toast("One");
    advance(4000);
    kit.toast("Two");
    says(&window, "Two", "");
    lasts(&window, 5000);
    says(&window, "", "");
}

#[test]
fn the_button_runs_its_action_once_and_ends_the_message() {
    let (window, kit) = open();
    let undone = Count::default();
    kit.toast_with("Deleted", "Undo", undone.action());
    click(&window);
    assert_eq!(undone.get(), 1);
    says(&window, "", "");
    click(&window);
    assert_eq!(undone.get(), 1);

    // A message without a button stays.
    kit.toast("Saved");
    click(&window);
    says(&window, "Saved", "");
}

#[test]
fn an_action_may_say_something_new() {
    let (window, kit) = open();
    let again = kit.clone();
    kit.toast_with("Deleted", "Undo", move || again.toast("Restored"));
    click(&window);
    says(&window, "Restored", "");
}

#[test]
fn an_error_keeps_its_place_and_one_message_waits() {
    let (window, kit) = open();
    kit.error("No answer");
    advance(3000);
    kit.toast("First");
    kit.toast("Second");
    says(&window, "No answer", "");
    lasts(&window, 5000);
    says(&window, "Second", "");
    lasts(&window, 5000);
    says(&window, "", "");
}

#[test]
fn an_error_takes_the_place_of_a_plain_message_or_of_an_error() {
    let (window, kit) = open();
    kit.toast("Saved");
    kit.error("First");
    kit.error("Second");
    says(&window, "Second", "");
    lasts(&window, 8000);
    says(&window, "", "");
}

#[test]
fn an_error_does_not_take_an_undo_away() {
    let (window, kit) = open();
    let undone = Count::default();
    kit.toast_with("Deleted", "Undo", undone.action());
    kit.error("No answer");
    says(&window, "No answer", "");
    lasts(&window, 8000);
    says(&window, "Deleted", "Undo");
    click(&window);
    assert_eq!(undone.get(), 1);
}

#[test]
fn the_undo_of_an_edit_goes_before_what_the_edit_said() {
    let (window, kit) = open();
    kit.toast("Layer added");
    kit.toast_undo("Layer removed", || {});
    says(&window, "Layer removed", "Undo");
    lasts(&window, 8000);
    says(&window, "Layer added", "");

    // A message with a button does not wait for it.
    kit.toast_with("Deleted", "Restore", || {});
    kit.toast_undo("Layer removed", || {});
    lasts(&window, 8000);
    says(&window, "", "");

    // An error does not give way either.
    kit.error("No answer");
    kit.toast_undo("Layer removed", || {});
    says(&window, "No answer", "");
    lasts(&window, 8000);
    says(&window, "Layer removed", "Undo");
}

#[test]
fn an_undo_is_dropped_on_screen_or_waiting_and_nothing_else_is() {
    let (window, kit) = open();
    let undone = Count::default();
    kit.toast("Layer added");
    kit.toast_undo("Layer removed", undone.action());
    kit.drop_undo();
    says(&window, "Layer added", "");
    kit.drop_undo();
    says(&window, "Layer added", "");

    kit.error("No answer");
    kit.toast_undo("Layer removed", undone.action());
    kit.drop_undo();
    says(&window, "No answer", "");
    lasts(&window, 8000);
    says(&window, "", "");

    kit.toast_with("Deleted", "Restore", undone.action());
    kit.drop_undo();
    says(&window, "Deleted", "Restore");
    assert_eq!(undone.get(), 0);
}

#[test]
fn dismissing_ends_an_error_and_nothing_else() {
    let (window, kit) = open();
    kit.toast("Saved");
    kit.dismiss_error();
    says(&window, "Saved", "");
    kit.error("No answer");
    kit.toast("Saved again");
    kit.dismiss_error();
    says(&window, "Saved again", "");
}

#[test]
fn a_lasting_error_stays_until_closed_or_ended() {
    let (window, kit) = open();
    kit.show_lasting("write", "Not written");
    says(&window, "Not written", "Close");
    assert!(shell(&window).get_toast_error());
    advance(3_600_000);
    says(&window, "Not written", "Close");

    // The same thing again replaces it; another waits behind.
    kit.show_lasting("write", "Still not written");
    says(&window, "Still not written", "Close");
    kit.show_lasting("read", "Not read");
    says(&window, "Still not written", "Close");
    click(&window);
    says(&window, "Not read", "Close");
    kit.end_lasting("read");
    says(&window, "", "");
}

#[test]
fn a_lasting_error_waits_for_the_message_on_screen_without_touching_its_time() {
    let (window, kit) = open();
    kit.toast("Saved");
    advance(3000);
    kit.show_lasting("write", "Not written");
    says(&window, "Saved", "");
    lasts(&window, 2000);
    says(&window, "Not written", "Close");

    // A passing message covers it, and it comes back.
    kit.toast("Saved");
    lasts(&window, 5000);
    says(&window, "Not written", "Close");

    // Ended while another message is up: it does not come back.
    kit.toast("Saved");
    kit.end_lasting("write");
    lasts(&window, 5000);
    assert_eq!(text(&window), "");
}

/// A closure whose `Drop` uses the kit, as one that owns a guard of the app may.
struct Bye(Kit);

impl Drop for Bye {
    fn drop(&mut self) {
        self.0.toast("gone for good");
    }
}

fn saying_bye(kit: &Kit) -> impl FnOnce() + 'static {
    let bye = Bye(kit.clone());
    move || {
        let _keep = &bye;
    }
}

#[test]
fn what_a_replaced_message_held_may_call_the_kit_as_it_goes() {
    let (window, kit) = open();
    // Replaced on screen.
    kit.toast_undo("Deleted a", saying_bye(&kit));
    kit.toast("next");
    says(&window, "gone for good", "");
    // Replaced while it waits.
    kit.toast_undo("Deleted b", saying_bye(&kit));
    kit.error("Offline");
    kit.toast_undo("Deleted c", || {});
    says(&window, "Offline", "");
    // Ended while it waits.
    kit.toast_undo("Deleted d", saying_bye(&kit));
    kit.drop_undo();
    says(&window, "Offline", "");
    advance(8000);
    says(&window, "gone for good", "");
}

#[test]
fn a_plain_message_does_not_take_a_waiting_button_away() {
    let (window, kit) = open();
    let undone = Count::default();
    kit.toast_undo("Deleted a", undone.action());
    kit.error("Offline");
    kit.toast("Saved");
    says(&window, "Offline", "");
    advance(8000);
    says(&window, "Deleted a", "Undo");
    click(&window);
    assert_eq!(undone.get(), 1);
}

#[test]
fn the_stock_buttons_say_what_the_app_set() {
    let (window, kit) = open();
    let texts = window.global::<Texts>();
    texts.set_undo("Annuler".into());
    texts.set_close("Fermer".into());
    kit.toast_undo("Deleted", || {});
    says(&window, "Deleted", "Annuler");
    advance(8000);
    kit.show_lasting("disk", "The disk is full");
    says(&window, "The disk is full", "Fermer");
}

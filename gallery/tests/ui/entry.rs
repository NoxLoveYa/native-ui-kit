//! What people type, read and press: text of several lines, secrets, keys, and the link in a setting.

use gallery::{Entry, MainWindow, Shell, Tokens};
use i_slint_core::{
    accessibility::{AccessibleStringProperty, accessible_descendents, find_exposed_text_input},
    item_tree::ItemRc,
    window::WindowInner,
};
use nuk::testing::{
    click, clipboard, drag, move_to, press, press_with, render, set_clipboard, set_scale, settle,
    shot, wheel,
};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel, platform::Key};

use crate::{SHOTS, log, open};

/// High enough that nothing scrolls.
fn open_whole() -> MainWindow {
    open(4, 1100, 1090)
}

const NOTE: (f32, f32) = (300.0, 212.0);
const SECRET: (f32, f32) = (800.0, 212.0);
const EYE: (f32, f32) = (1040.0, 212.0);
const KEYS: (f32, f32) = (900.0, 512.0);
const CLEAR: (f32, f32) = (1040.0, 512.0);

fn copy_all() {
    press_with(Key::Control, "a");
    press_with(Key::Control, "c");
}

/// How many pixels of a part of the window are ink, in the dark theme at scale 1.
fn ink(x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> usize {
    let picture = render();
    let rows = picture.as_slice().chunks(picture.width() as usize);
    rows.take(y.end)
        .skip(y.start)
        .flat_map(|row| &row[x.clone()])
        .filter(|p| p.r > 200)
        .count()
}

/// How high the first text box is: its ground, beside its text.
fn box_height() -> usize {
    let picture = render();
    let rows = picture.as_slice().chunks(picture.width() as usize);
    rows.skip(192)
        .take_while(|row| [row[565].r, row[565].g, row[565].b] == [0x2b, 0x29, 0x26])
        .count()
}

/// What a screen reader calls by this name.
fn named(window: &MainWindow, name: &str) -> ItemRc {
    fn find(item: &ItemRc, name: &str) -> Option<ItemRc> {
        let label = item.accessible_string_property(AccessibleStringProperty::Label);
        if label.is_some_and(|l| l == name) {
            return Some(item.clone());
        }
        accessible_descendents(item).find_map(|child| find(&child, name))
    }
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    find(&root, name).expect("something has this name")
}

/// The value a screen reader gets: the one of the element, then the text that the bridge to the screen reader puts in
/// its place.
fn spoken(window: &MainWindow, name: &str) -> Vec<String> {
    let item = named(window, name);
    let value = item.accessible_string_property(AccessibleStringProperty::Value);
    let shown = find_exposed_text_input(&item).map(|(_, input)| input.as_pin_ref().text());
    value.into_iter().chain(shown).map(Into::into).collect()
}
#[test]
fn enter_breaks_the_line_and_tab_leaves() {
    let window = open_whole();
    let entry = window.global::<Entry>();
    entry.set_note("".into());
    click(NOTE);
    for key in ["a", " ", " "] {
        press(key);
    }
    press(Key::Return);
    press(" ");
    press("b");
    assert_eq!(entry.get_note(), "a  \n b");
    press(Key::Tab);
    press("x");
    press(Key::Backtab);
    press("c");
    assert_eq!(entry.get_note(), "a  \n bc", "the cursor is where it was");
    assert_eq!(spoken(&window, "Note"), ["a  \n bc", "a  \n bc"]);
}

#[test]
fn a_text_box_grows_and_then_scrolls() {
    let window = open_whole();
    window.global::<Entry>().set_note("".into());
    click(NOTE);
    // Tab led here: the areas around it move to what has the focus.
    press(Key::Tab);
    press(Key::Backtab);
    let three = box_height();
    press("H");
    press(Key::Return);
    press(Key::Return);
    assert_eq!(box_height(), three);
    press(Key::Return);
    let four = box_height();
    assert!(four > three);
    for _ in 4..12 {
        press(Key::Return);
    }
    let twelve = box_height();
    assert_eq!((twelve - three).div_ceil(four - three), 9);
    assert!(ink(54..70, 202..222) > 0, "all twelve lines show");
    press(Key::Return);
    press(Key::Return);
    press("H");
    assert_eq!(box_height(), twelve);
    let (first, last) = (202..222, 192 + twelve - 30..192 + twelve - 10);
    assert_eq!(
        ink(54..64, first.clone()),
        0,
        "the first line is out of view"
    );
    assert!(ink(54..64, last.clone()) > 0, "the cursor is in view");
    press_with(Key::Control, Key::Home);
    assert!(ink(54..64, first) > 0);
    assert_eq!(ink(54..64, last), 0);
}

#[test]
fn tab_brings_a_field_into_view() {
    let window = open(4, 1100, 700);
    // The page is what is under the head, 148 high.
    let in_view = |name: &str| {
        let item = named(&window, name);
        let place = item.geometry();
        let top = item.map_to_window(place.origin).y;
        top >= 148.0 && top + place.height() <= 700.0
    };
    // From the long text to the next, which is half below the window.
    let wrong = "Wrong note. A bracket is open. Close it with }.";
    click((300.0, 500.0));
    assert!(!in_view(wrong));
    press(Key::Tab);
    assert!(in_view(wrong));
    press("x");
    assert!(in_view(wrong), "it stays there while typing");
    // From the text to read, at the end of the page, to the first secret, at its top.
    wheel((620.0, 500.0), -2000.0);
    click((300.0, 580.0));
    assert!(!in_view("Password"));
    press(Key::Tab);
    assert!(in_view("Password"));
    press("x");
    assert!(in_view("Password"));
    assert!(window.global::<Entry>().get_secret() == "x");
}
#[test]
fn text_to_read_is_selected_and_copied() {
    let window = open_whole();
    let read = window.global::<Entry>().get_read();
    drag((40.0, 955.0), (120.0, 955.0));
    press_with(Key::Control, "c");
    let part = clipboard().unwrap();
    assert!(part.len() > 5 && read.starts_with(&part), "{part}");
    copy_all();
    assert_eq!(clipboard().unwrap(), read.as_str());
    press("x");
    press_with(Key::Control, "x");
    press(Key::Delete);
    assert_eq!(window.global::<Entry>().get_read(), read);
}

#[test]
fn a_hidden_secret_is_not_copied_and_never_read_aloud() {
    let window = open_whole();
    let entry = window.global::<Entry>();
    let secret = entry.get_secret();
    let silent = || {
        let spoken = spoken(&window, "Password");
        assert_eq!(spoken, ["●●●●●●●●", "●●●●●●●●"]);
    };
    let copies = || {
        set_clipboard("before");
        copy_all();
        clipboard().unwrap() != "before"
    };
    click(SECRET);
    silent();
    assert!(!copies());
    press_with(Key::Control, "x");
    assert_eq!(clipboard().unwrap(), "before");
    assert_eq!(entry.get_secret(), secret);

    // The eye shows it, and typing goes on.
    click(EYE);
    silent();
    assert!(copies());
    assert_eq!(clipboard().unwrap(), secret.as_str());
    set_clipboard("red hills");
    press_with(Key::Control, "v");
    assert_eq!(entry.get_secret(), "red hills");

    // It stays while the focus is on the eye, and goes with it.
    press(Key::Tab);
    press(Key::Backtab);
    assert!(copies());
    press(Key::Tab);
    press(Key::Tab);
    click(SECRET);
    assert!(!copies());

    // The keys turn it both ways on the eye.
    press(Key::Tab);
    press(" ");
    press(" ");
    press(Key::Backtab);
    assert!(!copies());

    // The app takes it away: it is gone for good, and the next one is hidden.
    click(EYE);
    entry.set_secret("".into());
    settle();
    press_with(Key::Control, "z");
    assert_eq!(entry.get_secret(), "");
    assert_eq!(spoken(&window, "Password"), ["", ""]);
    press("n");
    assert!(!copies());
    press(Key::Return);
    assert_eq!(log(&window), "secret;");
}

#[test]
fn a_key_field_begins_and_ends() {
    let window = open_whole();
    let entry = window.global::<Entry>();
    let shell = window.global::<Shell>();
    shell.on_save(|| panic!("the keys are those of the field"));
    shell.on_escape(|| panic!("the keys are those of the field"));
    click(KEYS);
    assert_eq!(log(&window), "begin;");
    assert!(entry.get_waiting());
    press_with(Key::Control, "s");
    press_with(Key::Control, Key::Tab);
    for key in [Key::Return, Key::Space, Key::F10] {
        press(key);
    }
    click(KEYS);
    assert!(entry.get_waiting());
    assert_eq!(log(&window), "");
    press(Key::Escape);
    assert!(!entry.get_waiting());
    assert_eq!(log(&window), "end;");

    // The focus stayed. Tab ends it too, as a click elsewhere does.
    press(Key::Return);
    press(Key::Tab);
    assert_eq!(log(&window), "begin;end;");
    // Back over the button that empties it.
    press(Key::Backtab);
    press(Key::Backtab);
    press(Key::Space);
    click(NOTE);
    assert_eq!(log(&window), "begin;end;");

    // The app has the keys: it says so, and is not told.
    click(KEYS);
    let keys = ["Alt", "K"].map(SharedString::from);
    entry.set_keys(ModelRc::new(VecModel::from_iter(keys)));
    settle();
    // It shows them as soon as it gets them.
    named(&window, "Take a picture: Press the keys");
    named(&window, "K");
    entry.set_waiting(false);
    settle();
    assert_eq!(log(&window), "begin;");
    named(&window, "Take a picture: Alt + K");

    // The button that empties it goes, and the focus is on the field.
    click(CLEAR);
    assert_eq!(log(&window), "cleared;");
    named(&window, "Take a picture: Not set");
    press(Key::Return);
    assert_eq!(log(&window), "begin;");
}

#[test]
fn enter_in_a_dialog_is_a_line_only_in_a_text_box() {
    let window = open_whole();
    let entry = window.global::<Entry>();
    entry.set_asks(true);
    settle();
    press("a");
    press(Key::Return);
    press("b");
    assert_eq!(entry.get_dialog_note(), "a\nb");
    assert!(entry.get_asks());
    press(Key::Backtab);
    press(Key::Return);
    assert!(!entry.get_asks());
    assert_eq!(log(&window), "accepted;");
}

#[test]
fn a_setting_has_a_link_even_when_it_is_disabled() {
    let window = open_whole();
    click((836.0, 915.0));
    click((811.0, 975.0));
    assert_eq!(log(&window), "link;again;");
}

#[test]
fn pictures_of_text_and_keys() {
    let window = open_whole();
    let entry = window.global::<Entry>();
    set_scale(2.0);
    for (dark, theme) in [(true, "dark"), (false, "light")] {
        window.global::<Tokens>().set_dark(dark);
        shot(SHOTS, &format!("entry-whole-{theme}"));
        // In use: selected text, a secret that shows, keys under the pointer, a ring on text to read.
        click(NOTE);
        press_with(Key::Control, "a");
        shot(SHOTS, &format!("entry-selected-{theme}"));
        click(EYE);
        move_to(KEYS);
        shot(SHOTS, &format!("entry-shown-{theme}"));
        click((300.0, 1020.0));
        press(Key::Backtab);
        press(Key::Tab);
        shot(SHOTS, &format!("entry-read-{theme}"));
        entry.set_asks(true);
        shot(SHOTS, &format!("entry-dialog-{theme}"));
        press(Key::Escape);
    }
}

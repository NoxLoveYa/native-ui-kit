//! What people type, read and press: text of several lines, secrets, keys, and the link in a setting.

use gallery::{Entry, MainWindow, Shell, Tokens};
use i_slint_core::{
    accessibility::{
        AccessibilityAction, AccessibleStringProperty, accessible_descendents,
        find_exposed_text_input,
    },
    item_tree::ItemRc,
    window::WindowInner,
};
use nuk::testing::{
    click, clipboard, drag, move_to, press, press_with, render, set_clipboard, set_scale, settle,
    shot, wheel,
};
use slint::{
    ComponentHandle as _, ModelRc, SharedString, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};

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
fn named(window: &impl slint::ComponentHandle, name: &str) -> ItemRc {
    find_named(window, name).expect("something has this name")
}

/// The same, or nothing.
pub(crate) fn find_named(window: &impl slint::ComponentHandle, name: &str) -> Option<ItemRc> {
    fn find(item: &ItemRc, name: &str) -> Option<ItemRc> {
        let label = item.accessible_string_property(AccessibleStringProperty::Label);
        if label.is_some_and(|l| l == name) {
            return Some(item.clone());
        }
        accessible_descendents(item).find_map(|child| find(&child, name))
    }
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    find(&root, name)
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

mod own {
    slint::slint! {
        #[edition = "1.19"]

        import {
            AppWindow, Dialog, Field, FocusMode, KeyField, PageScreen, ReadText, SecretField, Shell
        } from "../../../crates/nuk/ui/nuk.slint";

        export { FocusMode, Shell }

        export component Keys inherits AppWindow {
            in-out property <bool> there: true;
            // What the first one is made with.
            in property <bool> preset;
            in-out property <bool> waiting <=> other.waiting;
            in-out property <string> log;
            out property <length> top: base.absolute-position.y;

            PageScreen {
                base := Rectangle {
                    Field { x: 40px; y: 10px; width: 300px; name: "Plain"; }
                    if root.there: KeyField {
                        x: 40px;
                        y: 80px;
                        width: 300px;
                        name: "Gone";
                        waiting: root.preset;
                        begin => { root.log += "begin;"; }
                        end => { root.log += "end;"; }
                    }
                    other := KeyField {
                        x: 40px;
                        y: 160px;
                        width: 300px;
                        name: "Other";
                        begin => { root.log += "begin;"; }
                        end => { root.log += "end;"; }
                    }
                    ReadText { x: 40px; y: 240px; width: 300px; name: "Words"; text: "Some words to read"; }
                }
            }
        }

        export component Asking inherits AppWindow {
            in property <bool> asks;
            in-out property <string> secret;

            PageScreen {
                Dialog {
                    open: root.asks;
                    title: "Key";
                    own-focus: true;

                    SecretField { name: "S"; first: true; text <=> root.secret; }
                }
            }
        }

        export component Secrets inherits Window {
            in-out property <string> secret;
            in property <bool> turned-on: true;
            in-out property <string> log;

            SecretField {
                y: 0px;
                width: 400px;
                height: 40px;
                name: "S";
                text <=> root.secret;
                enabled: root.turned-on;
                edited => { root.log += "edited;"; }
            }
        }
    }
}

/// The window, and how often Ctrl+S reached the app.
fn key_fields() -> (own::Keys, std::rc::Rc<std::cell::Cell<u32>>) {
    let window = nuk::testing::open(own::Keys::new, 900, 600);
    let saves = std::rc::Rc::new(std::cell::Cell::new(0));
    window.global::<own::Shell>().on_save({
        let saves = saves.clone();
        move || saves.set(saves.get() + 1)
    });
    settle();
    (window, saves)
}

fn save() {
    press_with(Key::Control, "s");
}

#[test]
fn a_key_field_that_goes_while_it_waits_leaves_ctrl_s_alive() {
    let (window, saves) = key_fields();
    let top = window.get_top();
    click((140.0, top + 100.0));
    save();
    assert_eq!(saves.get(), 0, "it is one of the keys");
    window.set_there(false);
    settle();
    click((140.0, top + 30.0));
    save();
    assert_eq!(saves.get(), 1);

    // Also where text to read takes the focus next.
    window.set_there(true);
    settle();
    click((140.0, top + 100.0));
    window.set_there(false);
    settle();
    click((60.0, top + 250.0));
    save();
    assert_eq!(saves.get(), 2);

    // Or the empty page.
    window.set_there(true);
    settle();
    click((140.0, top + 100.0));
    window.set_there(false);
    settle();
    click((600.0, top + 100.0));
    save();
    assert_eq!(saves.get(), 3);
}

#[test]
fn a_key_field_made_waiting_has_the_keys_once_it_has_the_focus() {
    let (window, saves) = key_fields();
    let top = window.get_top();
    window.set_there(false);
    settle();
    window.set_preset(true);
    window.set_there(true);
    settle();
    click((140.0, top + 30.0));
    save();
    assert_eq!(saves.get(), 1, "it has no focus yet");
    click((140.0, top + 100.0));
    save();
    assert_eq!(saves.get(), 1);
}

#[test]
fn a_key_field_that_waits_without_the_focus_keeps_no_key() {
    let (window, saves) = key_fields();
    let top = window.get_top();
    click((140.0, top + 30.0));
    window.set_waiting(true);
    settle();
    save();
    assert_eq!(saves.get(), 1);
    click((140.0, top + 180.0));
    save();
    assert_eq!(saves.get(), 1);

    // From one that waits to another that does.
    window.set_waiting(false);
    click((140.0, top + 100.0));
    window.set_waiting(true);
    settle();
    click((140.0, top + 180.0));
    save();
    assert_eq!(saves.get(), 1);

    // And from one that waits to the empty page.
    click((600.0, top + 100.0));
    save();
    assert_eq!(saves.get(), 2);
}

#[test]
fn a_waiting_key_field_left_for_text_to_read_lets_ctrl_s_through() {
    let (window, saves) = key_fields();
    let top = window.get_top();
    click((140.0, top + 180.0));
    click((60.0, top + 250.0));
    assert_eq!(window.get_log(), "begin;end;");
    save();
    assert_eq!(saves.get(), 1);
}

#[test]
fn a_screen_reader_starts_a_key_field_that_keys_can_end() {
    let (window, _) = key_fields();
    click((140.0, window.get_top() + 30.0));
    named(&window, "Gone: Not set").accessible_action(&AccessibilityAction::Default);
    settle();
    press(Key::Escape);
    assert_eq!(window.get_log(), "begin;end;");
    assert!(!window.global::<own::FocusMode>().get_waiting());
}

const HIDDEN: (f32, f32) = (60.0, 20.0);
const SEE: (f32, f32) = (380.0, 20.0);

fn secrets(secret: &str) -> own::Secrets {
    let window = nuk::testing::open(own::Secrets::new, 400, 60);
    window.set_secret(secret.into());
    settle();
    window
}

/// What Ctrl+A and Ctrl+C put into the clipboard, "-" for nothing.
fn copied() -> String {
    set_clipboard("-");
    copy_all();
    clipboard().unwrap()
}

fn with_shift(keys: impl FnOnce(), window: &own::Secrets) {
    let text = SharedString::from(Key::Shift);
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    keys();
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn keys_that_go_by_words_reveal_nothing_of_a_hidden_secret() {
    let window = secrets("red hills far");
    let secret = || window.get_secret();
    click(HIDDEN);
    press(Key::End);
    press_with(Key::Control, Key::LeftArrow);
    press("X");
    assert_eq!(secret(), "red hills farX");
    press_with(Key::Control, Key::Backspace);
    assert_eq!(secret(), "red hills farX");
    with_shift(|| press_with(Key::Control, Key::LeftArrow), &window);
    press("Y");
    assert_eq!(secret(), "red hills farXY");
    with_shift(|| press_with(Key::Control, Key::Backspace), &window);
    assert_eq!(secret(), "red hills farXY");
    press(Key::Home);
    press_with(Key::Control, Key::Delete);
    with_shift(|| press_with(Key::Control, Key::Delete), &window);
    assert_eq!(secret(), "red hills farXY");
    press_with(Key::Control, Key::RightArrow);
    press("Z");
    assert_eq!(secret(), "Zred hills farXY");
    // One step at a time goes on.
    press(Key::RightArrow);
    press("q");
    assert_eq!(secret(), "Zrqed hills farXY");
}

#[test]
fn a_click_on_a_hidden_secret_selects_all_of_it() {
    let window = secrets("red hills far");
    let position = slint::LogicalPosition::new(HIDDEN.0, HIDDEN.1);
    for _ in 0..2 {
        let button = PointerEventButton::Left;
        window
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        window
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
    }
    settle();
    shot(SHOTS, "secret-clicked");
    press("Y");
    assert_eq!(window.get_secret(), "Y");
    set_clipboard("new one");
    click(HIDDEN);
    press_with(Key::Control, "v");
    assert_eq!(window.get_secret(), "new one");
}

#[test]
fn a_shown_secret_hides_when_the_app_sets_another_or_turns_it_off() {
    let window = secrets("first");
    click(SEE);
    assert_eq!(copied(), "first");
    press(Key::End);
    press("x");
    assert_eq!(copied(), "firstx", "typing keeps it shown");
    window.set_secret("second".into());
    settle();
    assert_eq!(copied(), "-");
    click(SEE);
    assert_eq!(copied(), "second");
    window.set_turned_on(false);
    settle();
    window.set_turned_on(true);
    settle();
    click(HIDDEN);
    assert_eq!(copied(), "-");
}

#[test]
fn a_first_secret_field_takes_the_focus_of_its_dialog_with_all_selected() {
    let window = nuk::testing::open(own::Asking::new, 900, 600);
    window.set_secret("old".into());
    settle();
    window.set_asks(true);
    settle();
    press("n");
    assert_eq!(window.get_secret(), "n");
}

#[test]
fn line_breaks_in_a_secret_become_spaces_and_a_disabled_one_takes_nothing() {
    let window = secrets("");
    click(HIDDEN);
    set_clipboard("one\r\ntwo\nthree\rfour");
    press_with(Key::Control, "v");
    assert_eq!(window.get_secret(), "one two three four");

    // Pasted in the middle, the cursor stays behind what was pasted, and there is nothing to undo.
    window.set_secret("abcd".into());
    settle();
    press(Key::Home);
    press(Key::RightArrow);
    press(Key::RightArrow);
    set_clipboard("x\r\ny");
    press_with(Key::Control, "v");
    press("Z");
    assert_eq!(window.get_secret(), "abx yZcd");
    set_clipboard("\r\n");
    press_with(Key::Control, "v");
    press_with(Key::Control, "z");
    assert_eq!(window.get_secret(), "abx yZ cd");

    let set = |value: &str| {
        named(&window, "S").accessible_action(&AccessibilityAction::SetValue(value.into()));
        settle();
    };
    set("a\r\nb\nc\rd");
    assert_eq!(window.get_secret(), "a b c d");
    window.set_turned_on(false);
    window.set_log("".into());
    settle();
    set("e");
    assert_eq!(window.get_secret(), "a b c d");
    assert_eq!(window.get_log(), "");
}

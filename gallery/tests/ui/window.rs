//! What `AppWindow` does for every app: the bar, the keys of every screen, notices, the message, the menu of the cards,
//! dialogs.

use std::{cell::RefCell, rc::Rc};

use gallery::{CardMenu, Frame, Gallery, MainWindow, Notice, Shell};
use nuk::testing::{click, drag, press, press_with, right_click, settle, shot};
use slint::{ComponentHandle as _, ModelRc, platform::Key};

use crate::{SHOTS, log, open};

/// What the window asked its app, in order.
#[derive(Clone, Default)]
struct Told(Rc<RefCell<Vec<String>>>);

impl Told {
    fn add(&self, what: &str) {
        self.0.borrow_mut().push(what.to_owned());
    }
    fn of(window: &MainWindow) -> Self {
        let told = Self::default();
        let say = |what: &'static str| {
            let told = told.clone();
            move || told.add(what)
        };
        let shell = window.global::<Shell>();
        shell.on_escape(say("escape"));
        shell.on_save(say("save"));
        shell.on_toast_clicked(say("toast"));
        shell.on_theme_changed(say("theme"));
        shell.on_veiled({
            let told = told.clone();
            move |on| told.add(if on { "veiled" } else { "unveiled" })
        });
        let frame = window.global::<Frame>();
        frame.on_drag(say("drag"));
        frame.on_minimise(say("minimise"));
        frame.on_toggle_maximise(say("maximise"));
        frame.on_close(say("close"));
        frame.on_menu({
            let told = told.clone();
            move |x, y| told.add(&format!("menu {x} {y}"))
        });
        frame.on_resize({
            let told = told.clone();
            move |edge| told.add(&format!("{edge:?}"))
        });
        told
    }
    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

#[test]
fn esc_and_ctrl_s_work_on_every_screen() {
    let window = open(0, 1100, 700);
    let told = Told::of(&window);
    for place in 0..4 {
        window.global::<Gallery>().set_place(place);
        settle();
        press(Key::Escape);
        press_with(Key::Control, "s");
        assert_eq!(told.take(), ["escape", "save"], "{place}");
    }
    // In a text field too; Esc empties the search first.
    window.global::<Gallery>().set_place(2);
    settle();
    click((800.0, 82.0));
    press("a");
    press_with(Key::Control, "s");
    press(Key::Escape);
    assert_eq!(told.take(), ["save"]);
    press(Key::Escape);
    assert_eq!(told.take(), ["escape"]);
}

#[test]
fn tab_goes_from_the_bar_to_the_screen_to_the_message() {
    let window = open(1, 1100, 700);
    let told = Told::of(&window);
    let shell = window.global::<Shell>();
    shell.set_toast_text("Deleted Harbour".into());
    shell.set_toast_action("Undo".into());
    shell.set_toast_open(true);
    settle();
    // The last two stops of the screen are the rows of chips.
    press(Key::Tab);
    press(Key::Tab);
    press(Key::Return);
    assert_eq!(told.take(), ["toast"]);
    // Its button took the focus with it, so the screen has it again: the same keys lead back.
    press(Key::Tab);
    press(Key::Tab);
    // Four places and the button of the app, then the title of the screen, which opens its menu.
    for _ in 0..6 {
        press(Key::Tab);
    }
    press(Key::Return);
    press(Key::Return);
    assert_eq!(log(&window), "menu0;");
}

#[test]
fn a_notice_moves_the_screen_down() {
    let window = open(1, 1100, 700);
    let notice = |action: &str, other: &str| Notice {
        text: "Version 2 is ready.".into(),
        action: action.into(),
        other: other.into(),
        ..Default::default()
    };
    let notices = [notice("Install", "Later"), notice("", "")];
    window
        .global::<Gallery>()
        .set_notices(ModelRc::from(notices));
    settle();
    shot(SHOTS, "notices");
    click((1010.0, 76.0));
    click((930.0, 76.0));
    assert_eq!(log(&window), "notice0;later0;");
    // Two bands of 48 with 8 under each.
    click((1024.0, 82.0 + 112.0));
    assert_eq!(log(&window), "done;");
}

#[test]
fn the_bar_goes_to_places_and_is_the_frame() {
    let window = open(1, 1100, 700);
    let told = Told::of(&window);
    window.global::<Frame>().set_custom(true);
    settle();
    click((270.0, 26.0));
    assert_eq!(window.global::<Gallery>().get_place(), 2);
    drag((600.0, 26.0), (680.0, 40.0));
    right_click((600.0, 26.0));
    for x in [990.0, 1034.0, 1078.0] {
        click((x, 26.0));
    }
    drag((2.0, 300.0), (2.0, 340.0));
    assert_eq!(
        told.take(),
        [
            "drag",
            "menu 600 26",
            "minimise",
            "maximise",
            "close",
            "West"
        ]
    );
}

#[test]
fn a_card_asks_for_its_menu() {
    let window = open(2, 1100, 700);
    let menu = window.global::<CardMenu>();
    menu.set_rows(window.global::<Gallery>().get_rows());
    // The second card has none.
    menu.on_asked(|_, i| i != 1);
    let picked = Rc::new(RefCell::new(Vec::new()));
    menu.on_picked({
        let picked = picked.clone();
        move |row| picked.borrow_mut().push(row)
    });
    right_click((200.0, 300.0));
    assert!(menu.get_showing());
    assert_eq!(menu.get_index(), 0);
    shot(SHOTS, "card-menu");
    press(Key::DownArrow);
    press(Key::Return);
    assert_eq!(picked.take(), [1]);
    assert!(!menu.get_showing());
    right_click((550.0, 300.0));
    assert!(!menu.get_showing());
    // With the keys; a new screen closes it.
    press(Key::RightArrow);
    press(Key::Menu);
    assert!(menu.get_showing());
    assert_eq!(menu.get_index(), 2);
    window.global::<Gallery>().set_place(3);
    settle();
    assert!(!menu.get_showing());
}

#[test]
fn the_kit_answers_the_samples() {
    let window = open(1, 1100, 700);
    let kit = nuk::attach(&window);
    gallery::connect(&window, &kit);
    let gallery = window.global::<Gallery>();
    let shell = window.global::<Shell>();
    for (what, message) in [
        ("done", "Saved"),
        ("delete", "Deleted Harbour"),
        ("stop", "Export stopped"),
        ("accepted", "Renamed"),
    ] {
        gallery.invoke_say(what.into());
        assert_eq!(shell.get_toast_text(), message);
    }
    let dark = || window.global::<gallery::Tokens>().get_dark();
    let system = dark();
    for (theme, is_dark) in [(1, false), (2, true), (0, system)] {
        gallery.invoke_pick_theme(theme);
        assert_eq!(dark(), is_dark, "{theme}");
    }
}

#[test]
fn a_dialog_veils_the_window_and_gives_the_focus_back() {
    let window = open(3, 1100, 700);
    let told = Told::of(&window);
    let asks = || window.global::<Gallery>().get_asks();
    // The button of the last setting asks.
    click((1029.0, 381.0));
    assert!(asks());
    shot(SHOTS, "dialog");
    press_with(Key::Control, "s");
    press(Key::Escape);
    assert!(!asks());
    assert_eq!(
        told.take(),
        ["veiled", "unveiled"],
        "no key reaches the screen"
    );
    assert_eq!(log(&window), "cancelled;");
    press(Key::Return);
    assert!(asks(), "the button has the focus again");
}

//! The bands under the bar and the screen below them: who gets the click and the focus.

use std::{cell::RefCell, rc::Rc};

use gallery::{FocusMode, Gallery, MainWindow, Notice, Shell};
use nuk::testing::{click, press, press_with, settle};
use slint::{ComponentHandle as _, ModelRc, platform::Key};

use crate::{log, open};

/// A stage screen and a page, and what Enter does on the control that has the focus when they open.
const SCREENS: [(i32, &str); 2] = [(1, "view0;"), (2, "open0;")];

fn say(window: &MainWindow, count: usize) {
    let notice = Notice {
        text: "Version 2 is ready.".into(),
        action: "Install".into(),
        other: "Later".into(),
        ..Default::default()
    };
    window
        .global::<Gallery>()
        .set_notices(ModelRc::from(vec![notice; count].as_slice()));
    settle();
}

#[test]
fn the_first_click_on_a_notice_arrives_while_a_control_has_the_focus() {
    for (place, enter) in SCREENS {
        let window = open(place, 1100, 700);
        press(Key::Return);
        assert_eq!(log(&window), enter, "{place}: a control has the focus");

        say(&window, 1);
        click((1010.0, 76.0));
        assert_eq!(log(&window), "notice0;", "{place}");
        // The band gave the focus back to the screen, which gave it to its control.
        click((930.0, 76.0));
        assert_eq!(log(&window), "later0;", "{place}");

        say(&window, 2);
        for (y, told) in [(132.0, "1"), (76.0, "0")] {
            click((1010.0, y));
            assert_eq!(log(&window), format!("notice{told};"), "{place}");
            click((930.0, y));
            assert_eq!(log(&window), format!("later{told};"), "{place}");
        }
    }
}

#[test]
fn a_click_on_an_empty_part_of_the_screen_still_takes_the_focus() {
    for (place, enter) in SCREENS {
        for count in 0..3 {
            let window = open(place, 1100, 700);
            let told = Rc::new(RefCell::new(Vec::new()));
            let shell = window.global::<Shell>();
            shell.on_escape({
                let told = told.clone();
                move || told.borrow_mut().push("escape")
            });
            shell.on_save({
                let told = told.clone();
                move || told.borrow_mut().push("save")
            });
            say(&window, count);
            let esc_and_save = || {
                press(Key::Escape);
                press_with(Key::Control, "s");
                assert_eq!(told.take(), ["escape", "save"], "{place}, {count}");
            };
            esc_and_save();
            press(Key::Return);
            assert_eq!(log(&window), enter, "{place}, {count}");

            // Between the title and the actions, just under the bands.
            let top = 52.0 + 56.0 * count as f32;
            click((600.0, top + 2.0));
            press(Key::Return);
            assert_eq!(log(&window), "", "{place}, {count}: the control let go");
            esc_and_save();

            // The page has a field in its head.
            if place == 2 {
                let typing = || window.global::<FocusMode>().get_typing();
                click((800.0, top + 30.0));
                assert!(typing(), "{count}");
                click((600.0, top + 2.0));
                assert!(!typing(), "{count}");
                esc_and_save();
            }
        }
    }
}

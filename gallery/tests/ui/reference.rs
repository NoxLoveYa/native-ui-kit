//! The sheet the kit took over (`reference.slint`): what its widgets do, and its pictures.

use std::{cell::RefCell, rc::Rc};

use nuk::testing::{click, move_to, press, set_scale, settle, shot};
use slint::{ComponentHandle as _, Image, Rgb8Pixel, SharedPixelBuffer, platform::Key};

use crate::SHOTS;

slint::slint! {
    #[edition = "1.19"]

    export { Reference } from "reference.slint";
    export { Covers } from "../../../crates/nuk/ui/nuk.slint";
}

fn open() -> Reference {
    nuk::testing::open(Reference::new, 1560, 1100)
}

/// A picture as an app draws it for a group: pixel for pixel.
fn plain(width: f32, height: f32, scale: f32) -> Image {
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(
        (width * scale).round() as u32,
        (height * scale).round() as u32,
    );
    buffer.make_mut_slice().fill(Rgb8Pixel::new(120, 110, 150));
    Image::from_rgb8(buffer)
}

#[test]
fn every_widget_in_both_themes_and_scales() {
    let sheet = open();
    for scale in [1.0, 1.5] {
        set_scale(scale);
        sheet.set_cover(plain(164.0, 84.0, scale));
        sheet.set_large(plain(270.0, 172.0, scale));
        for (dark, theme) in [(true, "dark"), (false, "light")] {
            sheet.set_dark(dark);
            shot(SHOTS, &format!("widgets-{theme}-at-{scale}"));
            // The menu of the first button and a dialog, over the rest.
            click((650.0, 52.0));
            shot(SHOTS, &format!("widgets-{theme}-at-{scale}-menu"));
            press(Key::Escape);
            sheet.set_dialog_open(true);
            shot(SHOTS, &format!("widgets-{theme}-at-{scale}-dialog"));
            press(Key::Escape);
            assert!(!sheet.get_dialog_open(), "Esc cancels");
        }
    }
}

#[test]
fn widgets_answer_the_pointer_and_the_keys() {
    let sheet = open();
    let log = || {
        let log = sheet.get_log().to_string();
        sheet.set_log("".into());
        log
    };
    // A menu: a row by keys, past the rows that are off; Esc picks nothing.
    click((650.0, 52.0));
    press(Key::DownArrow);
    press(Key::Return);
    assert_eq!(log(), "menu1;");
    click((650.0, 52.0));
    for _ in 0..4 {
        press(Key::DownArrow);
    }
    press(Key::Return);
    assert_eq!(log(), "menu2;", "Delete is off, so the last row is Export");
    click((650.0, 52.0));
    press(Key::Escape);
    assert_eq!(log(), "");

    // The search says every change; Esc empties it.
    click((800.0, 52.0));
    press("a");
    press(Key::Escape);
    assert_eq!(log(), "search=a;search=;");

    // Cards are one stop with arrows; Enter is a click.
    click((675.0, 450.0));
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(log(), "card0;card1;");

    // A dialog: Enter in its field is the main button, and the focus comes back.
    click((960.0, 52.0));
    assert!(sheet.get_dialog_open());
    press(Key::Return);
    assert_eq!(log(), "accepted;");
    press(Key::Return);
    assert!(
        sheet.get_dialog_open(),
        "the button that opened it has the focus again"
    );
    press(Key::Escape);
    assert_eq!(log(), "cancelled;");

    // Only the button of a toast takes the pointer.
    move_to((700.0, 966.0));
    click((700.0, 966.0));
    assert_eq!(log(), "");
    click((815.0, 966.0));
    assert_eq!(log(), "undo;");
}

#[test]
fn pictures_of_a_group_tell_their_size_and_the_pointer() {
    let sheet = open();
    let told = Rc::new(RefCell::new(Vec::new()));
    let covers = sheet.global::<Covers>();
    covers.on_sized({
        let told = told.clone();
        move |group, w, h| told.borrow_mut().push(format!("{group} {w}x{h}"))
    });
    covers.on_hovered({
        let told = told.clone();
        move |group, i, on| told.borrow_mut().push(format!("{group} {i} {on}"))
    });
    set_scale(1.5);
    settle();
    let sizes = told.take();
    assert!(sizes.contains(&"small 246x126".to_owned()), "{sizes:?}");
    assert!(sizes.contains(&"large 405x258".to_owned()), "{sizes:?}");
    move_to((675.0, 450.0));
    move_to((5.0, 5.0));
    assert_eq!(told.take(), ["small 0 true", "small 0 false"]);
}

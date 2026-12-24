//! One screen of each kind, as an app builds it, and the widgets that are new in the kit.

use gallery::{Gallery, MainWindow, Tokens};
use nuk::testing::{
    advance, click, move_to, press, render, resize, set_scale, settle, shot, wheel,
};
use slint::{ComponentHandle as _, platform::Key};

use crate::{SHOTS, log, open};

const PLACES: [&str; 6] = ["sheet", "stage", "page", "settings", "text", "lists"];

fn shot_both(window: &MainWindow, name: &str) {
    for (dark, theme) in [(true, "dark"), (false, "light")] {
        window.global::<Tokens>().set_dark(dark);
        shot(SHOTS, &format!("{name}-{theme}"));
    }
}

#[test]
fn pictures_of_every_screen() {
    let window = open(0, 1100, 700);
    window.global::<gallery::Frame>().set_custom(true);
    // The bar of an unknown amount comes round with every picture: catch it on its way.
    advance(600);
    for (place, name) in PLACES.iter().enumerate() {
        window.global::<Gallery>().set_place(place as i32);
        for (width, height) in [(1100, 700), (900, 600)] {
            resize(width, height);
            shot_both(&window, &format!("{name}-{width}x{height}"));
        }
    }
    window.global::<Gallery>().set_place(0);
    // High enough that nothing scrolls.
    resize(1100, 2330);
    shot_both(&window, "sheet-whole");
    set_scale(1.5);
    shot_both(&window, "sheet-whole-at-1.5");
}

#[test]
fn a_stage_screen() {
    let window = open(1, 1100, 700);
    // The start focus is where `entered` put it.
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(log(&window), "view1;");
    // Tab goes from one row to the next, and each is one stop.
    press(Key::Tab);
    press(Key::RightArrow);
    press(" ");
    assert_eq!(log(&window), "set1;");
    click((80.0, 84.0));
    press(Key::Return);
    assert_eq!(log(&window), "menu0;", "the title is a menu");
    click((100.0, 119.0));
    click((1024.0, 82.0));
    assert_eq!(log(&window), "sub;done;");
}

#[test]
fn a_page_of_cards() {
    let window = open(2, 1100, 700);
    let at = || window.global::<Gallery>().get_cards_at();
    press(Key::Return);
    assert_eq!(log(&window), "open0;");
    press(Key::Tab);
    press(Key::Return);
    assert_eq!(
        log(&window),
        "use0;",
        "Tab goes on to the buttons of the card"
    );
    press(Key::Backtab);
    for _ in 0..3 {
        press(Key::DownArrow);
    }
    press(Key::Return);
    assert_eq!(log(&window), "open9;", "an arrow goes one row down");
    assert!(at() < 0.0, "and brings the card into view");
    wheel((500.0, 500.0), 5000.0);
    assert_eq!(at(), 0.0);
}

/// The pixel at a place of the window, at scale 1.
fn pixel(x: usize, y: usize) -> [u8; 3] {
    let picture = render();
    let p = picture.as_slice()[y * picture.width() as usize + x];
    [p.r, p.g, p.b]
}

#[test]
fn a_progress_bar_is_as_long_as_its_value() {
    let window = open(1, 1100, 700);
    let gallery = window.global::<Gallery>();
    // The bar is the first thing in the dock, from the gutter to the button.
    let bar = 557;
    let (ink, empty) = ([0xf6, 0xf3, 0xee], [0x3a, 0x37, 0x33]);
    for (done, at_100, at_500, at_900) in [
        (0.0, empty, empty, empty),
        (0.3, ink, empty, empty),
        (0.6, ink, ink, empty),
        (7.0, ink, ink, ink),
    ] {
        gallery.set_done(done);
        settle();
        let now = [100, 500, 900].map(|x| pixel(x, bar));
        assert_eq!(now, [at_100, at_500, at_900], "{done}");
    }
}

#[test]
fn an_unknown_amount_moves_only_where_motion_is_wanted() {
    let window = open(0, 1100, 2330);
    let moves = || {
        let before = render();
        advance(300);
        before.as_bytes() != render().as_bytes()
    };
    assert!(moves());
    window.global::<Tokens>().set_reduced_motion(true);
    settle();
    assert!(!moves());
}

#[test]
fn the_column_beside_a_stage_scrolls_to_what_has_the_focus() {
    let _window = open(1, 900, 600);
    // Off the column, so that nothing lies under the pointer.
    move_to((5.0, 300.0));
    let column = || {
        let picture = render();
        let width = picture.width() as usize;
        let rows = picture.as_slice().chunks(width).skip(120).take(240);
        rows.flat_map(|row| row[640..870].to_vec())
            .map(|p| [p.r, p.g, p.b])
            .collect::<Vec<_>>()
    };
    let top = column();
    wheel((750.0, 250.0), -2000.0);
    let end = column();
    assert_ne!(top, end, "it is higher than the stage");
    wheel((750.0, 250.0), 2000.0);
    assert_eq!(column(), top);
    // From the dock back to the last control of the column.
    press(Key::Backtab);
    press(Key::Backtab);
    assert_ne!(column(), top, "Tab brings it into view");
}

#[test]
fn a_setting_is_changed_with_the_keys() {
    let window = open(3, 1100, 700);
    // From the pages in the head to the theme.
    press(Key::Tab);
    press(Key::RightArrow);
    press(Key::Return);
    assert!(!window.global::<Tokens>().get_dark());
}

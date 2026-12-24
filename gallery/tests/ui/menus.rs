//! Where a menu hangs (`align-right`), and a `MenuButton` the app gives less room than its text wants.

use nuk::testing::{click, open, render, settle, shot};
use slint::{ComponentHandle as _, Rgb8Pixel};

use crate::SHOTS;

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, Button, Head, MenuButton, PageScreen, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export { Tokens }

    // A button anywhere in the window.
    export component Placed inherits AppWindow {
        in property <length> at-x;
        in property <length> at-y;
        in property <bool> right;
        in-out property <int> picked: -1;

        MenuButton {
            x: root.at-x;
            y: root.at-y;
            width: 80px;
            text: "More";
            align-right: root.right;
            rows: [{ text: "One" }, { text: "Two" }];
            picked(i) => { root.picked = i; }
        }
    }

    export component Cut inherits AppWindow {
        out property <length> long-end: long.absolute-position.x + long.width;
        out property <length> long-y: long.absolute-position.y;
        out property <length> short-end: short.absolute-position.x + short.width;
        out property <length> short-y: short.absolute-position.y;

        VerticalLayout {
            alignment: start;
            padding-top: 100px;
            padding-left: 40px;
            spacing: 20px;

            HorizontalLayout {
                alignment: start;

                long := MenuButton {
                    max-width: 200px;
                    text: "Portable Network Graphics without any loss of quality";
                }
            }

            HorizontalLayout {
                alignment: start;

                short := MenuButton { text: "PNG"; }
            }
        }
    }

    export component Hanging inherits AppWindow {
        out property <length> more-x: more.absolute-position.x;
        out property <length> more-y: more.absolute-position.y;

        PageScreen {
            Head {
                page: true;
                title: "Pictures";
                sub: "Pick one to open it.";

                more := MenuButton {
                    text: "Sort";
                    align-right: true;
                    rows: [{ text: "Newest first", checked: true }, { text: "Oldest first" }, { text: "By name" }];
                }

                Button { text: "Import a file"; }
            }
        }
    }
}

/// Opens the menu of the button at `at`, clicks `on` and says what was picked.
fn pick(window: &Placed, at: (f32, f32), right: bool, on: (f32, f32)) -> i32 {
    window.set_at_x(at.0);
    window.set_at_y(at.1);
    window.set_right(right);
    window.set_picked(-1);
    click((at.0 + 40.0, at.1 + 20.0));
    click(on);
    window.get_picked()
}

#[test]
fn a_menu_hangs_from_the_right_edge_and_stays_in_the_window() {
    let window = open(Placed::new, 1100, 700);
    // 224 wide. Its first row is 25 under its top edge, which is 6 under the button.
    let below = 100.0 + 40.0 + 6.0 + 25.0;
    let cases = [
        // In the middle: from 356 to the right edge of the button at 580, or from its left edge at 500.
        (500.0, true, 366.0, 0),
        (500.0, true, 570.0, 0),
        (500.0, true, 600.0, -1),
        (500.0, false, 366.0, -1),
        (500.0, false, 710.0, 0),
        // No room at the left: from the left edge of the button, as without it.
        (0.0, true, 10.0, 0),
        (0.0, true, 214.0, 0),
        (100.0, true, 90.0, -1),
        (100.0, true, 314.0, 0),
        // The button ends at the edge of the window: the menu 8 before it.
        (1020.0, true, 878.0, 0),
        (1020.0, true, 1082.0, 0),
        (1020.0, true, 1096.0, -1),
    ];
    for (x, right, on, picked) in cases {
        let got = pick(&window, (x, 100.0), right, (on, below));
        assert_eq!(got, picked, "button at {x}, {right}, clicked at {on}");
    }

    // Upwards: two rows of 38 and 6 around them end 6 over the button.
    let above = 640.0 - 6.0 - 88.0 + 25.0;
    for (x, on) in [(500.0, 366.0), (500.0, 570.0), (0.0, 10.0), (1020.0, 878.0)] {
        assert_eq!(
            pick(&window, (x, 640.0), true, (on, above)),
            0,
            "upwards, button at {x}, clicked at {on}"
        );
    }
}

/// The pixels of the chevron of a button that ends at `end`: 18 wide, 16 before the end.
fn chevron(end: f32, y: f32) -> Vec<Rgb8Pixel> {
    let picture = render();
    let width = picture.width() as usize;
    let (left, top) = (end.round() as usize - 34, y.round() as usize);
    (top..top + 40)
        .flat_map(|row| picture.as_slice()[row * width + left..][..18].to_vec())
        .collect()
}

#[test]
fn a_menu_button_with_a_longest_width_cuts_its_text_and_keeps_its_chevron() {
    let window = open(Cut::new, 1100, 700);
    shot(SHOTS, "menu-button-cut");
    assert_eq!(window.get_long_end(), 240.0, "as wide as it may be");
    let whole = chevron(window.get_short_end(), window.get_short_y());
    assert!(whole.iter().any(|p| *p != whole[0]), "there is a chevron");
    assert_eq!(chevron(window.get_long_end(), window.get_long_y()), whole);
    // Nothing runs out of the button.
    let picture = render();
    let row = (window.get_long_y() + 20.0) as usize * picture.width() as usize;
    let page = picture.as_slice()[row + 1000];
    assert!(
        picture.as_slice()[row + 241..row + 1000]
            .iter()
            .all(|p| *p == page)
    );
}

#[test]
fn pictures_of_a_menu_from_the_right_edge() {
    for (dark, name) in [(true, "dark"), (false, "light")] {
        let window = open(Hanging::new, 1100, 700);
        window.global::<Tokens>().set_dark(dark);
        settle();
        click((window.get_more_x() + 20.0, window.get_more_y() + 20.0));
        shot(SHOTS, &format!("menu-right-{name}"));
    }
}

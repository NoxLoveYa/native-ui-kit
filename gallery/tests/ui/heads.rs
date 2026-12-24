//! `Head { sub-gap; }`: room above the line under the title, and where its `sub-action` ends then.

use nuk::testing::{open, render, resize, settle, shot};
use slint::{ComponentHandle as _, Rgb8Pixel};

use crate::SHOTS;

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, Button, Head, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export { Tokens }

    export component Heads inherits AppWindow {
        in property <bool> page;
        in property <length> gap;

        Head {
            y: 52px;
            page: root.page;
            title: "Harbour";
            sub: "Not saved";
            sub-action: "Try again";
            sub-gap: root.gap;
        }
    }
}

/// The window as rows of pixels.
fn rows() -> Vec<Vec<Rgb8Pixel>> {
    let picture = render();
    let width = picture.width() as usize;
    picture
        .as_slice()
        .chunks(width)
        .map(<[_]>::to_vec)
        .collect()
}

/// The first row under the button: the lowest one that has a stretch of its fill, and one more.
fn button_end(window: &Heads) -> usize {
    let tone = window.global::<Tokens>().get_tone().to_argb_u8();
    let fill = Rgb8Pixel::new(tone.red, tone.green, tone.blue);
    let is_fill = |row: &Vec<Rgb8Pixel>| row.iter().filter(|p| **p == fill).count() >= 20;
    rows().iter().rposition(is_fill).expect("a button") + 1
}

#[test]
fn the_gap_moves_the_line_and_its_button_down_and_nothing_else() {
    let window = open(Heads::new, 1100, 700);
    for (size, page, head, ends) in [
        ((1100, 700), false, 80, 3),
        ((1100, 700), true, 96, -13),
        // Low and narrow.
        ((900, 600), false, 64, 10),
        ((900, 600), true, 80, -6),
    ] {
        resize(size.0, size.1);
        window.set_page(page);
        window.set_gap(0.0);
        settle();
        let (without, end) = (rows(), button_end(&window));
        assert_eq!(end as i32 - (52 + head), ends, "{size:?}, page {page}");

        window.set_gap(6.0);
        settle();
        let with = rows();
        assert_eq!(button_end(&window), end + 6, "{size:?}, page {page}");
        // From 4 above the line, where the button begins, all is as before, 6 lower; over it, nothing moved.
        let line = end - 32;
        assert_eq!(with[..line], without[..line], "{size:?}, page {page}");
        assert_eq!(
            with[line + 6..200],
            without[line..194],
            "{size:?}, page {page}"
        );
    }
}

#[test]
fn pictures_of_a_head_with_the_gap() {
    for (dark, name) in [(true, "dark"), (false, "light")] {
        let window = open(Heads::new, 1100, 700);
        window.global::<Tokens>().set_dark(dark);
        window.set_gap(6.0);
        shot(SHOTS, &format!("head-gap-{name}"));
    }
}

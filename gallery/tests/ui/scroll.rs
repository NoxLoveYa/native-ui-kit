//! Where a key leaves a `ScrollArea`: near an edge Tab goes all the way there, unless that cuts the control it shows.
//! Arrows, Home and End stop at what they show.

use nuk::testing::{open, press, render, settle};
use slint::{
    ComponentHandle as _, SharedString,
    platform::{Key, WindowEvent},
};

slint::slint! {
    #[edition = "1.19"]

    import {
        AppWindow, Button, CardGrid, LargeCard, PageBody, PageScreen, ScrollArea, TextBox, Tokens
    } from "../../../crates/nuk/ui/nuk.slint";
    import { ListBase } from "../../../crates/nuk/ui/parts/list.slint";

    export { Tokens }

    // A page of settings.
    export component Long inherits AppWindow {
        in-out property <length> at <=> body.content-y;
        out property <length> end: body.visible-height - body.content-height;

        PageScreen {
            body := PageBody {
                above: 40px;

                // The first control is 47 px down.
                Rectangle { height: 42px; }
                Button { text: "First"; }
                Rectangle { height: 700px; }
                Button { text: "Middle"; }
                Rectangle { height: 700px; }
                Button { text: "Last"; }
            }
        }
    }

    export component Cards inherits AppWindow {
        in-out property <length> at <=> body.content-y;
        out property <length> end: body.visible-height - body.content-height;

        PageScreen {
            body := PageBody {
                Rectangle { height: 7px; }
                grid := CardGrid {
                    count: 18;
                    narrowest: 340px;
                    from: -body.content-y - self.y;
                    room: body.visible-height;
                    reveal(top, span) => { body.reveal(self.y + top, span); }

                    for i in self.count: Rectangle {
                        x: grid.left(i);
                        y: grid.top(i);
                        width: grid.card;
                        height: Tokens.large-height + 54px;

                        if grid.shows(i): LargeCard {
                            index: i;
                            count: grid.count;
                            columns: grid.columns;
                            text: "Card " + i;
                            called <=> grid.called;
                            stop <=> grid.stop;
                        }
                    }
                }
            }
        }
    }

    // Lower than a control and 48 px.
    export component Low inherits AppWindow {
        in-out property <length> at <=> area.content-y;
        out property <length> top: area.absolute-position.y;
        out property <length> first-y: first.absolute-position.y;
        out property <length> last-y: last.absolute-position.y;

        area := ScrollArea {
            y: 100px;
            height: 60px;
            above: 40px;

            VerticalLayout {
                Rectangle { height: 30px; }
                first := Button { text: "First"; }
                Rectangle { height: 200px; }
                last := Button { text: "Last"; }
                Rectangle { height: 30px; }
            }
        }
    }

    // The rows of a `PickList`.
    export component Rows inherits AppWindow {
        in-out property <length> at <=> list.content-y;
        in-out property <int> current: 2;

        list := ListBase {
            y: 100px;
            height: 400px;
            name: "Rows";
            count: 100;
            current: root.current;
            picked(i) => { root.current = i; }

            // Only the room of its rows: the keys and the move are the list's own.
            VerticalLayout {
                x: 0px;
                y: 0px;
                alignment: start;

                for i in 100: Rectangle { height: 40px; }
            }
        }
    }

    export component Writing inherits AppWindow {
        PageScreen {
            PageBody {
                TextBox { name: "Note"; }
            }
        }
    }
}

/// A key that stays down until what Slint moves by itself is there.
fn hold(window: &slint::Window, key: Key) {
    let text = SharedString::from(key);
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    settle();
    window.dispatch_event(WindowEvent::KeyReleased { text });
    settle();
}

/// Where the page of settings is after each key: Tab to the last control, then Shift+Tab to the first.
fn through(reduced_motion: bool, held: bool) -> (Vec<f32>, f32) {
    let window = open(Long::new, 900, 600);
    window.global::<Tokens>().set_reduced_motion(reduced_motion);
    settle();
    let key = |key: Key| {
        if held {
            hold(window.window(), key);
        } else {
            press(key);
        }
        // Whole pixels: the sums are of floats.
        window.get_at().round()
    };
    let at = [Key::Tab, Key::Tab, Key::Tab, Key::Backtab, Key::Backtab]
        .map(key)
        .to_vec();
    (at, window.get_end())
}

#[test]
fn tab_to_the_last_control_and_back_ends_at_the_edges_of_a_page() {
    for reduced_motion in [false, true] {
        let (at, end) = through(reduced_motion, false);
        assert!(end < -1000.0, "{end}");
        // The one in the middle is only brought into view, 8 px off the edge it came over, or `above` under the top.
        assert_eq!(at, [0.0, -287.0, end, -747.0, 0.0], "{reduced_motion}");
    }
}

/// Slint moves to what gets the focus too, and is done first with a key held, or at once when Windows has reduced motion.
#[test]
fn a_held_key_leaves_the_page_where_a_short_one_does() {
    let short = through(false, false);
    assert_eq!(through(false, true), short);
    assert_eq!(through(true, true), short);
}

#[test]
fn end_and_home_in_a_grid_of_cards_stop_at_the_card() {
    for held in [false, true] {
        let window = open(Cards::new, 900, 600);
        settle();
        let key = |key: Key| {
            if held {
                hold(window.window(), key);
            } else {
                press(key);
            }
            window.get_at().round()
        };
        key(Key::Tab);
        // Under the last card: 14 px of its row and 32 px of the page.
        assert_eq!(key(Key::End), window.get_end() + 46.0, "held: {held}");
        // The first card is 12 px down the page. Slint's own glide is there before a held key goes up. After a short
        // press it has not begun, and the card is shown with 8 px over it.
        let home = if held { -12.0 } else { -4.0 };
        assert_eq!(key(Key::Home), home, "held: {held}");
    }
}

#[test]
fn a_low_area_keeps_the_control_whole_rather_than_go_to_its_edge() {
    let window = open(Low::new, 900, 600);
    settle();
    let whole = |y: f32| y >= window.get_top() && y + 40.0 <= window.get_top() + 60.0;
    press(Key::Tab);
    assert!(whole(window.get_first_y()), "{}", window.get_first_y());
    press(Key::Tab);
    assert!(whole(window.get_last_y()), "{}", window.get_last_y());
    press(Key::Backtab);
    assert!(whole(window.get_first_y()), "{}", window.get_first_y());
    assert!(window.get_at() < 0.0, "{}", window.get_at());
}

#[test]
fn the_rows_of_a_list_to_pick_from_stay_exact() {
    let window = open(Rows::new, 900, 600);
    settle();
    press(Key::Tab);
    window.set_at(-80.0);
    settle();
    press(Key::UpArrow);
    assert_eq!(window.get_at(), -40.0);
}

/// The box is as high as what scrolls in it: a key that goes up must leave its lines where they are.
#[test]
fn a_key_that_goes_up_leaves_the_lines_of_a_full_text_box() {
    let window = open(Writing::new, 900, 600);
    // A move would be done at once, so the pictures are of the same moment of the blinking cursor.
    window.global::<Tokens>().set_reduced_motion(true);
    settle();
    press(Key::Tab);
    for i in 0..20 {
        press(i.to_string());
        press(Key::Return);
    }
    let text = SharedString::from("a");
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    let down = render().as_slice().to_vec();
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
    assert!(render().as_slice() == down, "the lines moved");
}

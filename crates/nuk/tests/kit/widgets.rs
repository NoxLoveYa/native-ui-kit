//! What the widgets of the kit do with the keys, a list that changes, the window and the wheel.

use std::{cell::RefCell, rc::Rc};

use nuk::{
    WindowEvent,
    slint::{ComponentHandle as _, winit_030::winit},
    testing::{open, press, render, resize, right_click, settle, wheel},
};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel, platform::Key};
use winit::event::{DeviceId, MouseScrollDelta, TouchPhase};

mod ui {
    slint::slint! {
        #[edition = "1.19"]
        import { AppWindow, PageScreen, PageBody, Segments, Chips, ToggleChips, Choice, CardGrid, LargeCard, Menu,
            MenuRow, Progress, Mark, MarkPill, Covers, CardMenu, Frame, Shell, Tokens, ResizeEdge }
            from "../../ui/nuk.slint";
        export { Covers, CardMenu, Frame, Shell, Tokens, ResizeEdge }

        export component MainWindow inherits AppWindow {
            in property <int> view;
            in property <[Choice]> choices;
            in property <[bool]> on-now;
            in property <[MenuRow]> rows;
            in property <[string]> cards;
            in property <string> group: "g";
            in property <length> bar-y;
            in property <[Mark]> marks;
            in-out property <int> picked: -9;
            in-out property <int> calling: -1;
            out property <bool> menu-up: menu.showing;
            out property <length> scrolled;
            public function open-menu() { menu.show(); }

            if root.view == 1: PageScreen {
                Segments { choices: root.choices; current: 0; picked(i) => { root.picked = i; } }
            }
            if root.view == 2: PageScreen {
                Chips { choices: root.choices; current: 0; picked(i) => { root.picked = i; } }
            }
            if root.view == 3: PageScreen {
                ToggleChips { choices: root.choices; on-now: root.on-now; toggled(i) => { root.picked = i; } }
            }
            if root.view == 4: PageScreen {
                body := PageBody {
                    changed content-y => { root.scrolled = self.content-y; }
                    grid := CardGrid {
                        group: root.group;
                        count: root.cards.length;
                        narrowest: 300px;
                        from: -body.content-y;
                        room: body.visible-height;
                        reveal(top, height) => { body.reveal(top, height); }
                        property <int> calling: root.calling;
                        changed calling => { self.focus-card(self.calling); }
                        for card[i] in root.cards: Rectangle {
                            x: grid.left(i); y: grid.top(i); width: grid.card; height: 226px;
                            if grid.shows(i): LargeCard {
                                group: root.group; index: i; count: root.cards.length; columns: grid.columns;
                                text: card; called <=> grid.called; stop <=> grid.stop;
                            }
                        }
                    }
                }
            }
            if root.view == 5: PageScreen {
                Rectangle {
                    height: 200px;
                    Progress { y: root.bar-y; width: 300px; unknown: true; }
                }
            }
            if root.view == 6: MarkPill { x: 100px; y: 100px; marks: root.marks; }
            if root.view == 7: Chips { x: 100px; y: 100px; choices: root.choices; current: 0; }

            menu := Menu {
                x: 100px; y: 100px; rows: root.rows; anchor-width: 100px; anchor-height: 20px;
                picked(i) => { root.picked = i; }
            }
        }
    }

    nuk::glue!(MainWindow);
}

use ui::{CardMenu, Choice, Covers, MainWindow, Mark, MenuRow, Tokens};

fn window(view: i32) -> MainWindow {
    let window = open(MainWindow::new, 1100, 700);
    window.set_view(view);
    settle();
    window
}

fn model<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}

/// One choice for each, disabled where `true`.
fn choices(disabled: &[bool]) -> ModelRc<Choice> {
    model(disabled.iter().map(|&disabled| Choice {
        text: "choice".into(),
        disabled,
        ..Default::default()
    }))
}

/// Rows from a picture of them: `.` can be chosen, `x` is disabled, `h` is a heading.
fn rows(picture: &str) -> ModelRc<MenuRow> {
    model(picture.chars().map(|row| MenuRow {
        text: "row".into(),
        disabled: row == 'x',
        heading: row == 'h',
        ..Default::default()
    }))
}

/// Presses the keys and says what was picked then.
fn picks(window: &MainWindow, keys: &[Key]) -> i32 {
    window.set_picked(-9);
    for &key in keys {
        press(key);
    }
    window.get_picked()
}

#[test]
fn the_arrows_pass_over_disabled_items() {
    use Key::{LeftArrow, Return, RightArrow, Tab};
    for view in [1, 2, 3] {
        let window = window(view);
        window.set_on_now(model([false; 5]));
        window.set_choices(choices(&[false, true, true, false, true]));
        settle();
        assert_eq!(picks(&window, &[Tab, RightArrow, Return]), 3, "view {view}");
        // Nothing to go on to: the focus stays.
        assert_eq!(picks(&window, &[RightArrow, Return]), 3, "view {view}");
        assert_eq!(picks(&window, &[LeftArrow, Return]), 0, "view {view}");
    }
}

#[test]
fn a_row_stays_in_tab_order_when_its_stop_is_disabled() {
    use Key::{Return, Tab};
    for view in [1, 2, 3] {
        let window = window(view);
        window.set_on_now(model([false; 3]));
        window.set_choices(choices(&[true, false, false]));
        settle();
        assert_eq!(picks(&window, &[Tab, Return]), 1, "view {view}");
        // Every item is a stop, but a toggle chip that had the focus is the one stop of its row from then on.
        let next = if view == 3 { 1 } else { 2 };
        assert_eq!(picks(&window, &[Tab, Return]), next, "view {view}");
    }
}

#[test]
fn toggle_chips_keep_a_tab_stop_after_the_list_shrinks() {
    use Key::{Return, RightArrow, Tab};
    let window = window(3);
    window.set_on_now(model([false; 4]));
    window.set_choices(choices(&[false; 4]));
    settle();
    assert_eq!(
        picks(&window, &[Tab, RightArrow, RightArrow, RightArrow, Return]),
        3
    );
    window.set_choices(choices(&[false; 2]));
    settle();
    assert_eq!(picks(&window, &[Tab, Return]), 0);
}

#[test]
fn a_menu_is_crossed_over_any_number_of_rows_that_cannot_be_chosen() {
    use Key::{DownArrow, End, Home, Return, UpArrow};
    let window = window(0);
    let long = format!(".{}h{}.", "x".repeat(12), "x".repeat(12));
    let last = long.len() as i32 - 1;
    window.set_rows(rows(&long));
    for (keys, chosen) in [
        (&[DownArrow, Return][..], last),
        (&[DownArrow, DownArrow, Return], last),
        (&[UpArrow, Return], 0),
        (&[End, UpArrow, Return], 0),
        (&[End, Home, Return], 0),
    ] {
        window.invoke_open_menu();
        settle();
        assert_eq!(picks(&window, keys), chosen, "{keys:?}");
        assert!(!window.get_menu_up());
    }
    // The first focus passes over them too.
    window.set_rows(rows("xhx."));
    window.invoke_open_menu();
    settle();
    assert_eq!(picks(&window, &[Return]), 3);
}

#[test]
fn a_menu_without_a_row_to_choose_ends() {
    let window = window(0);
    window.set_rows(rows("hxx"));
    window.invoke_open_menu();
    settle();
    assert_eq!(picks(&window, &[Key::DownArrow, Key::Return]), -9);
    press(Key::Escape);
    assert!(!window.get_menu_up());
}

fn cards(window: &MainWindow, names: usize) {
    window.set_cards(model((0..names).map(|i| SharedString::from(i.to_string()))));
}

#[test]
fn a_grid_tells_the_size_of_its_pictures_when_scrolled_away_from_the_first() {
    let window = window(4);
    let sized = Rc::new(RefCell::new(Vec::new()));
    let told = sized.clone();
    window
        .global::<Covers>()
        .on_sized(move |_, wide, _| told.borrow_mut().push(wide));
    cards(&window, 90);
    settle();
    window.set_calling(60);
    settle();
    settle();
    assert!(window.get_scrolled() < 0.0);
    sized.borrow_mut().clear();
    resize(1300, 700);
    settle();
    assert!(!sized.borrow().is_empty());
}

#[test]
fn a_card_that_moves_or_changes_its_group_says_again_where_it_is() {
    let window = window(4);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let told = seen.clone();
    window
        .global::<Covers>()
        .on_seen(move |group, place, on| told.borrow_mut().push((group.to_string(), place, on)));
    let list = Rc::new(VecModel::from(vec![SharedString::from("a"), "b".into()]));
    window.set_cards(list.clone().into());
    settle();
    seen.borrow_mut().clear();
    list.insert(0, "new".into());
    settle();
    for place in 0..3 {
        assert!(
            seen.borrow().contains(&("g".into(), place, true)),
            "{place}"
        );
    }
    window.set_group("h".into());
    settle();
    for place in 0..3 {
        assert!(
            seen.borrow().contains(&("h".into(), place, true)),
            "{place}"
        );
    }
}

#[test]
fn an_unknown_progress_outside_the_window_asks_for_no_frames() {
    let window = window(5);
    let moving = || {
        settle();
        render();
        window.window().has_active_animations()
    };
    assert!(moving());
    window.set_bar_y(2000.0);
    assert!(!moving());
    window.set_bar_y(0.0);
    assert!(moving());
}

#[test]
fn the_wheel_closes_the_card_menu_and_scrolls_the_page() {
    let window = window(4);
    let kit = nuk::attach(&window);
    let menu = window.global::<CardMenu>();
    menu.on_asked(|_, _| true);
    menu.set_rows(rows(".."));
    cards(&window, 90);
    settle();
    right_click((200.0, 200.0));
    assert!(window.global::<CardMenu>().get_showing());
    // The hook of the window sees the turn before Slint does.
    kit.window_event(&WindowEvent::MouseWheel {
        device_id: DeviceId::dummy(),
        delta: MouseScrollDelta::LineDelta(0.0, -5.0),
        phase: TouchPhase::Moved,
    });
    wheel((800.0, 400.0), -300.0);
    assert!(!window.global::<CardMenu>().get_showing());
    assert!(window.get_scrolled() < 0.0);
}

/// A filled red square of `side` pixels.
fn square(side: u32) -> Image {
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(side, side);
    pixels
        .make_mut_slice()
        .fill(Rgba8Pixel::new(255, 0, 0, 255));
    Image::from_rgba8(pixels)
}

/// The box of the pixels that differ between the two pictures.
fn changed(
    before: &SharedPixelBuffer<slint::Rgb8Pixel>,
    after: &SharedPixelBuffer<slint::Rgb8Pixel>,
) -> Vec<(u32, u32)> {
    let width = before.width();
    before
        .as_slice()
        .iter()
        .zip(after.as_slice())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| (i as u32 % width, i as u32 / width))
        .collect()
}

#[test]
fn a_mark_with_a_picture_is_shown_pixel_for_pixel_in_the_tint() {
    let window = window(6);
    let soft = window.global::<Tokens>().get_soft();
    let mark = |picture| {
        window.set_marks(model([Mark {
            text: "word".into(),
            picture,
            ..Default::default()
        }]));
        settle();
        render()
    };
    let without = mark(Image::default());
    let with = mark(square(14));
    // The 14 x 14 square where the icon was, in the colour of the words.
    let at = |x: u32, y: u32| with.as_slice()[(y * with.width() + x) as usize];
    for (x, y) in [(108, 105), (121, 118), (115, 112)] {
        let pixel = at(x, y);
        assert_eq!(
            (pixel.r, pixel.g, pixel.b),
            (soft.red(), soft.green(), soft.blue()),
            "{x} {y}"
        );
    }
    assert!(!changed(&without, &with).is_empty());
}

#[test]
fn a_choice_may_carry_its_mark_as_a_picture() {
    let window = window(7);
    let chip = |picture| {
        window.set_choices(model([Choice {
            text: "word".into(),
            picture,
            ..Default::default()
        }]));
        settle();
        render()
    };
    let without = chip(Image::default());
    let with = chip(square(16));
    assert!(!changed(&without, &with).is_empty());
    // Tinted, so none of its own red is left.
    assert!(
        with.as_slice()
            .iter()
            .all(|p| (p.r, p.g, p.b) != (255, 0, 0))
    );
}

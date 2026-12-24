//! Widgets that meet on one screen: fields on a page that scrolls and has a long list, a list to pick from that opens
//! over it, and a key field in a dialog.

use std::{cell::RefCell, rc::Rc};

use gallery::Entry;
use nuk::testing::{click, press, right_click, settle, wheel};
use slint::{ComponentHandle as _, ModelRc, platform::Key};

use crate::{log, open};

slint::slint! {
    #[edition = "1.19"]

    import {
        AppWindow, Button, CardMenu, Dialog, Field, FocusMode, ListRow, ListView, PageBody, PageScreen, Pick, PickButton,
        Search, Shell, Words
    } from "../../../crates/nuk/ui/nuk.slint";

    export { CardMenu, FocusMode, Shell }

    export component Together inherits AppWindow {
        in property <[Pick]> entries;
        in-out property <int> current;
        in-out property <string> name <=> named.text;
        in-out property <length> page-at <=> body.content-y;
        in-out property <length> list-at <=> list.content-y;
        out property <length> name-y: named.absolute-position.y;
        out property <length> far-y: far.absolute-position.y;
        out property <length> search-y: search.absolute-position.y;
        callback cleared();
        callback opened();
        in property <length> rows-high: 200px;
        in property <bool> asks;
        callback accepted();
        in property <bool> chooses;
        in-out property <int> choice;
        in-out property <length> choices-at;
        // A second list over the first, made when the app says so.
        in property <bool> late;
        in-out property <length> late-at;

        PageScreen {
            body := PageBody {
                VerticalLayout {
                    spacing: 12px;

                    PickButton {
                        name: "Sides";
                        entries: root.entries;
                        cleared => { root.cleared(); }
                    }

                    Rectangle {
                        height: root.rows-high;

                        list := ListView {
                            name: "Rows";
                            count: 100;
                            row-height: 40px;
                            current: root.current;
                            picked(i) => { root.current = i; }

                            for i in 100: ListRow {
                                index: i;
                                look: list.look;
                                name: "Row " + i;

                                Words {
                                    text: "Row " + i;
                                    horizontal-stretch: 1;
                                }

                                Button {
                                    text: "Open";
                                    small: true;
                                    tab-stop: i == root.current;
                                    clicked => { root.opened(); }
                                }
                            }
                        }

                        if root.late: more := ListView {
                            name: "Late rows";
                            count: 100;
                            row-height: 40px;
                            content-y <=> root.late-at;

                            for i in 100: ListRow {
                                index: i;
                                look: more.look;
                                name: "Late row " + i;
                            }
                        }
                    }

                    named := Field { name: "Name"; }
                    Rectangle { height: 700px; }
                    Button { text: "Further"; }
                    far := Field { name: "Far"; }
                    Rectangle { height: 100px; }
                    search := Search { }
                    Rectangle { height: 700px; }
                }
            }
        }

        Dialog {
            open: root.asks;
            title: "Sure?";
            accepted => { root.accepted(); }
        }

        Dialog {
            open: root.chooses;
            title: "Which?";
            wide: true;

            Rectangle {
                height: 200px;

                choices := ListView {
                    name: "Choices";
                    count: 100;
                    row-height: 40px;
                    current: root.choice;
                    content-y <=> root.choices-at;
                    picked(i) => { root.choice = i; }

                    for i in 100: ListRow {
                        index: i;
                        look: choices.look;
                        name: "Choice " + i;

                        Words {
                            text: "Choice " + i;
                            horizontal-stretch: 1;
                        }

                        Button {
                            text: "Open";
                            small: true;
                            tab-stop: i == root.choice;
                        }
                    }
                }
            }
        }
    }

    // A list that reaches the left edge of the window: a place in a popup, counted from its corner, falls into it.
    export component Edge inherits AppWindow {
        in-out property <length> list-at <=> list.content-y;

        list := ListView {
            x: 0px;
            y: 0px;
            width: 100%;
            height: 100%;
            name: "Rows";
            count: 100;
            group: "rows";

            for i in 100: ListRow {
                index: i;
                look: list.look;
                name: "Row " + i;
            }
        }
    }
}

const PICK: (f32, f32) = (60.0, 77.0);
/// The first row of the long list, beside its button and then on it.
const ROW: (f32, f32) = (300.0, 129.0);
const OPEN: (f32, f32) = (820.0, 129.0);

/// A window on the page, and how often Esc reached the screen.
fn page() -> (Together, Rc<RefCell<u32>>) {
    let window = nuk::testing::open(Together::new, 900, 600);
    window.set_entries(entries(20));
    let escaped = Rc::new(RefCell::new(0));
    window.global::<Shell>().on_escape({
        let escaped = escaped.clone();
        move || *escaped.borrow_mut() += 1
    });
    settle();
    (window, escaped)
}

fn entries(count: usize) -> slint::ModelRc<Pick> {
    let entries: Vec<_> = (0..count)
        .map(|i| Pick {
            text: format!("Side {i}").into(),
            checked: i == 0,
        })
        .collect();
    slint::ModelRc::from(entries.as_slice())
}

/// Whole under the bar and above the edge of the window.
fn in_view(top: f32) -> bool {
    top >= 52.0 && top + 40.0 <= 600.5
}

#[test]
fn tab_brings_a_plain_field_and_a_search_into_view() {
    let (window, _) = page();
    click((300.0, window.get_name_y() + 20.0));
    // Down to the button above the far field. The field has to tell its own place then, or the page moves for the
    // button's a second time.
    press(Key::Tab);
    // The page moved once, to the button: the field is still below.
    assert!(!in_view(window.get_far_y()));
    press(Key::Tab);
    assert!(in_view(window.get_far_y()), "{}", window.get_far_y());
    press(Key::Tab);
    assert!(in_view(window.get_search_y()), "{}", window.get_search_y());
    for _ in 0..3 {
        press(Key::Backtab);
    }
    assert!(in_view(window.get_name_y()), "{}", window.get_name_y());
}

#[test]
fn a_long_list_leaves_the_focus_to_a_field_beside_it() {
    let (window, _) = page();
    // The button of the row has the focus, then the field.
    let opened = Rc::new(RefCell::new(0));
    window.on_opened({
        let opened = opened.clone();
        move || *opened.borrow_mut() += 1
    });
    click(OPEN);
    assert_eq!(*opened.borrow(), 1);
    click((300.0, window.get_name_y() + 20.0));
    press("a");
    wheel(ROW, -2000.0);
    assert!(window.get_list_at() < 0.0, "its row is gone");
    assert_eq!(window.get_page_at(), 0.0);
    press("b");
    press(Key::DownArrow);
    assert_eq!(window.get_name(), "ab");
    assert_eq!(window.get_current(), 0, "the keys are not the list's");
    assert!(window.global::<FocusMode>().get_typing());
    press(Key::Backtab);
    assert!(!window.global::<FocusMode>().get_typing());
    press(Key::DownArrow);
    assert_eq!(
        window.get_current(),
        1,
        "Tab leads from the list to the field"
    );
}

#[test]
fn a_list_to_pick_from_lies_over_a_long_list() {
    let (window, escaped) = page();
    let typing = || window.global::<FocusMode>().get_typing();
    click(PICK);
    assert!(typing(), "its search has the focus");
    // Over its entries, which lie over the rows.
    wheel((150.0, 230.0), -200.0);
    assert_eq!((window.get_list_at(), window.get_page_at()), (0.0, 0.0));
    press(Key::Escape);
    assert!(!typing());
    assert_eq!(*escaped.borrow(), 0, "Esc only closed it");
    // The button has the focus again: Enter opens, Tab goes on to the list.
    press(Key::Return);
    assert!(typing());
    press(Key::Escape);
    press(Key::Tab);
    press(Key::DownArrow);
    assert_eq!(window.get_current(), 1);
}

/// The long list may be moved by the app while the other one is open.
#[test]
fn rows_that_move_under_an_open_list_do_not_take_its_focus() {
    let (window, _) = page();
    let cleared = Rc::new(RefCell::new(0));
    window.on_cleared({
        let cleared = cleared.clone();
        move || *cleared.borrow_mut() += 1
    });
    // So few that Clear lies over the rows.
    window.set_entries(entries(3));
    settle();
    click(PICK);
    // The search, the entries, then Clear.
    press(Key::Tab);
    press(Key::Tab);
    window.set_list_at(-400.0);
    settle();
    press(" ");
    assert_eq!(*cleared.borrow(), 1);
}

#[test]
fn rows_that_move_under_a_dialog_do_not_take_its_focus() {
    let (window, _) = page();
    let accepted = Rc::new(RefCell::new(0));
    window.on_accepted({
        let accepted = accepted.clone();
        move || *accepted.borrow_mut() += 1
    });
    // So high that the buttons of the dialog lie over the rows.
    window.set_rows_high(450.0);
    window.set_asks(true);
    settle();
    window.set_list_at(-400.0);
    settle();
    press(Key::Return);
    assert_eq!(*accepted.borrow(), 1);
}

/// Slint can't tell it from a list in that dialog while the dialog is open, but it must once it has closed.
#[test]
fn a_list_made_under_a_dialog_leaves_the_next_one_its_focus() {
    let (window, _) = page();
    let accepted = Rc::new(RefCell::new(0));
    window.on_accepted({
        let accepted = accepted.clone();
        move || *accepted.borrow_mut() += 1
    });
    window.set_rows_high(450.0);
    window.set_asks(true);
    settle();
    window.set_late(true);
    settle();
    window.set_asks(false);
    settle();
    window.set_asks(true);
    settle();
    window.set_late_at(-400.0);
    settle();
    press(Key::Return);
    assert_eq!(*accepted.borrow(), 1);
}

#[test]
fn rows_that_move_under_a_menu_do_not_take_its_focus() {
    let window = nuk::testing::open(Edge::new, 900, 600);
    let menu = window.global::<CardMenu>();
    menu.set_rows(ModelRc::from([MenuRow {
        text: "Delete".into(),
        ..Default::default()
    }]));
    menu.on_asked(|_, _| true);
    let picked = Rc::new(RefCell::new(0));
    menu.on_picked({
        let picked = picked.clone();
        move |_| *picked.borrow_mut() += 1
    });
    right_click((300.0, 129.0));
    assert!(menu.get_showing());
    window.set_list_at(-400.0);
    settle();
    press(Key::Return);
    assert_eq!(*picked.borrow(), 1);
}
#[test]
fn a_list_in_a_dialog_takes_the_focus_back_from_a_row_that_goes() {
    let (window, _) = page();
    window.set_chooses(true);
    settle();
    // The list, then the button of its first row.
    press(Key::Tab);
    press(Key::Tab);
    window.set_choices_at(-400.0);
    settle();
    press(Key::DownArrow);
    assert_eq!(window.get_choice(), 1);
}

#[test]
fn esc_ends_a_waiting_key_field_before_it_closes_the_dialog() {
    let window = open(4, 1100, 1090);
    let entry = window.global::<Entry>();
    let focus = window.global::<gallery::FocusMode>();
    window
        .global::<gallery::Shell>()
        .on_escape(|| panic!("the dialog has the keys"));
    entry.set_asks(true);
    settle();
    // From the text box over the secret and its eye.
    for _ in 0..3 {
        press(Key::Tab);
    }
    press(Key::Return);
    assert!(focus.get_waiting());
    press(Key::Return);
    assert!(entry.get_asks(), "Enter is one of the keys");
    press(Key::Escape);
    assert!(!focus.get_waiting());
    assert!(entry.get_asks());
    press(Key::Escape);
    assert!(!entry.get_asks());
    assert_eq!(log(&window), "cancelled;");
}

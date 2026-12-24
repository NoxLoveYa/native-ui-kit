//! The long list, the choice cards, and the lists to pick several from.

use std::{cell::RefCell, rc::Rc, time::Instant};

use gallery::{CardMenu, Gallery, MainWindow, Shell, Tokens};
use i_slint_core::{
    accessibility::{AccessibleStringProperty, accessible_descendents},
    item_tree::ItemRc,
    window::WindowInner,
};
use nuk::testing::{
    advance, click, drag, move_to, press, press_with, render, resize, right_click, settle, shot,
    wheel,
};
use slint::{ComponentHandle as _, Model as _, ModelRc, SharedString, VecModel, platform::Key};

use crate::{SHOTS, log, open};

slint::slint! {
    #[edition = "1.19"]

    import { ChoiceCard, ChoiceCards, ListRow, ListView, Pick, PickButton, PickList, Words } from "../../../crates/nuk/ui/nuk.slint";

    export component Picking inherits Window {
        in property <[Pick]> entries;
        in property <bool> turned-on: true;
        in-out property <string> log;

        PickButton {
            x: 0px;
            y: 0px;
            name: "P";
            entries: root.entries;
            enabled: root.turned-on;
            toggled(i) => { root.log += i + ";"; }
        }
    }

    export component Picked inherits Window {
        in property <[Pick]> entries;

        PickList {
            name: "P";
            entries: root.entries;
        }
    }

    export component Cards inherits Window {
        in property <[ChoiceCard]> cards;
        in-out property <int> current;
        // The last card chosen.
        in-out property <int> picked: -1;
        public function focus-chosen() { ways.focus-chosen(); }

        ways := ChoiceCards {
            name: "Ways";
            cards: root.cards;
            current: root.current;
            picked(i) => { root.picked = i; }
        }
    }

    export struct Line {
        text: string,
        heading: bool,
        // Every row that exists holds it once more.
        held: [int],
    }

    export component Lines inherits Window {
        in property <[Line]> lines;
        in-out property <int> current: -1;
        in-out property <length> at <=> list.content-y;
        // Rows made so far.
        in-out property <int> made;
        public function reveal(i: int) { list.reveal(i); }

        forward-focus: list;

        list := ListView {
            name: "Lines";
            count: root.lines.length;
            row-height: 40px;
            current: root.current;
            heading(i) => { return root.lines[i].heading; }
            picked(i) => { root.current = i; }

            for line[i] in root.lines: ListRow {
                init => { root.made += 1; }
                index: i;
                look: list.look;
                name: line.text;
                heading: line.heading;

                Words {
                    property <[int]> held: line.held;
                    text: line.text;
                }
            }
        }
    }
}

/// A window of ten rows on a list whose every tenth row is a heading.
struct Long {
    window: Lines,
    lines: Rc<VecModel<Line>>,
    held: Rc<VecModel<i32>>,
}

impl Long {
    fn open(rows: usize) -> Self {
        let window = nuk::testing::open(Lines::new, 400, 400);
        let held = Rc::new(VecModel::default());
        let long = Self {
            window,
            lines: Rc::default(),
            held,
        };
        long.lines
            .set_vec((0..rows).map(|i| long.line(i)).collect::<Vec<_>>());
        long.window.set_lines(long.lines.clone().into());
        settle();
        long
    }
    fn line(&self, i: usize) -> Line {
        Line {
            text: format!("Row {i}").into(),
            heading: i.is_multiple_of(10),
            held: ModelRc::from(self.held.clone()),
        }
    }
    fn at(&self) -> f32 {
        self.window.get_at()
    }
    /// Scrolls to this place.
    fn go(&self, at: f32) {
        wheel((100.0, 100.0), at - self.at());
        assert_eq!(self.at(), at);
    }
    /// How many rows exist now: beside them only the model and this test hold the inner model.
    fn exist(&self) -> usize {
        Rc::strong_count(&self.held) - 1 - self.lines.row_count()
    }
}

// ---- The long list ----

#[test]
fn of_5000_rows_only_those_in_view_exist() {
    let before = Instant::now();
    let few = Long::open(20);
    let time_of_few = before.elapsed();
    let made_of_few = few.window.get_made();
    drop(few);

    let before = Instant::now();
    let long = Long::open(5000);
    let time = before.elapsed();
    let (made, exist) = (long.window.get_made(), long.exist());
    println!("20 rows: {time_of_few:?}, {made_of_few} made; 5,000 rows: {time:?}, {made} made");
    assert_eq!(made, made_of_few, "as many as for a short list");
    assert!((10..=12).contains(&exist), "{exist} exist");

    press(Key::End);
    assert_eq!(long.window.get_current(), 4999);
    assert_eq!(long.at(), -(5000.0 * 40.0 - 400.0));
    assert!((10..=12).contains(&long.exist()), "{} exist", long.exist());
    assert!(
        long.window.get_made() < 50,
        "those on the way were not made"
    );
}

#[test]
fn a_new_row_above_moves_nothing_in_view() {
    let long = Long::open(5000);
    let add = |row: usize| {
        let mut line = long.line(1);
        line.text = "New".into();
        long.lines.insert(row, line);
        settle();
    };
    // At the very top the new one shows.
    add(0);
    assert_eq!(long.at(), 0.0);
    long.lines.remove(0);
    settle();

    // Row 101 is the first one in view, whole or cut.
    for at in [-4040.0, -4070.0] {
        long.go(at);
        let seen = render();
        for row in [0, 57, 100, 101] {
            add(row);
            assert_eq!(long.at(), at - 40.0, "added at {row}");
            assert!(seen.as_bytes() == render().as_bytes(), "added at {row}");
            long.lines.remove(row);
            settle();
            long.go(at);
        }
        add(102);
        assert_eq!(long.at(), at, "one in view moves those below it");
        long.lines.remove(102);
        settle();
    }

    // Scrolled by less than a row; and under a heading that is in view.
    long.go(-10.0);
    add(1);
    assert_eq!(long.at(), -50.0);
    long.go(-10.0);
    add(0);
    assert_eq!(long.at(), -50.0);
}

#[test]
fn reveal_shows_a_row_and_the_heading_above_it() {
    let long = Long::open(5000);
    let reveal = |row| {
        long.window.invoke_reveal(row);
        settle();
        long.at()
    };
    assert_eq!(reveal(5), 0.0, "it is in view");
    assert_eq!(reveal(2505), -(2506.0 * 40.0 - 400.0));
    assert_eq!(reveal(4999), -(5000.0 * 40.0 - 400.0));
    assert_eq!(reveal(2501), -2500.0 * 40.0, "with its heading");
    assert_eq!(reveal(1), 0.0);
}

#[test]
fn no_row_stays_when_the_rows_change() {
    let long = Long::open(5000);
    press(Key::End);
    long.lines.set_vec(vec![long.line(1), long.line(2)]);
    long.window.set_current(0);
    settle();
    assert_eq!((long.exist(), long.at()), (2, 0.0));
    long.lines.clear();
    settle();
    assert_eq!(long.exist(), 0);
    for key in [Key::DownArrow, Key::PageDown, Key::End, Key::Return] {
        press(key);
    }
    assert_eq!(long.window.get_current(), 0, "there is none to go to");
    long.window
        .set_lines(ModelRc::from([long.line(3), long.line(4)]));
    settle();
    assert_eq!(long.exist() - 2, 2, "the new model holds two as well");
}

#[test]
fn any_number_of_headings_is_passed() {
    let long = Long::open(20);
    // Rows 5, 6 and 5,000 can be chosen.
    let rows = |can: &[usize]| {
        let lines = (0..6000).map(|i| Line {
            heading: !can.contains(&i),
            ..long.line(i)
        });
        long.lines.set_vec(lines.collect::<Vec<_>>());
        long.window.set_current(-1);
        settle();
    };
    let current = |key: Key| {
        press(key);
        long.window.get_current()
    };
    rows(&[5, 6, 5000]);
    assert_eq!(current(Key::DownArrow), 5, "the one with the ring");
    assert_eq!(current(Key::DownArrow), 6);
    assert_eq!(current(Key::DownArrow), 5000);
    assert_eq!(current(Key::DownArrow), 5000);
    assert_eq!(current(Key::UpArrow), 6);
    assert_eq!(current(Key::UpArrow), 5);
    assert_eq!(current(Key::UpArrow), 5);
    assert_eq!(current(Key::End), 5000);
    assert_eq!(current(Key::Home), 5);
    assert_eq!(current(Key::PageDown), 5000, "none near: the next one");
    assert_eq!(current(Key::PageUp), 6);
    // Nothing to choose: every search ends.
    rows(&[]);
    for key in [
        Key::DownArrow,
        Key::UpArrow,
        Key::PageDown,
        Key::PageUp,
        Key::End,
        Key::Home,
        Key::Return,
    ] {
        assert_eq!(current(key), -1);
    }
}

/// The place of a row of the long list in the high window, unscrolled.
const fn row(i: u16) -> (f32, f32) {
    (300.0, 423.0 + 52.0 * i as f32 + 26.0)
}

/// Everything of the screen is in view.
fn open_high() -> MainWindow {
    open(5, 1100, 1240)
}

#[test]
fn the_keys_go_through_the_list_and_pass_its_headings() {
    let window = open_high();
    let current = |key: Key| {
        press(key);
        window.global::<Gallery>().get_entry()
    };
    press(Key::Tab);
    // 0, 4 and 12 are headings; eight rows are whole in view.
    assert_eq!(current(Key::UpArrow), 1, "above it is only a heading");
    assert_eq!(current(Key::DownArrow), 2);
    assert_eq!(current(Key::DownArrow), 3);
    assert_eq!(current(Key::DownArrow), 5);
    assert_eq!(current(Key::UpArrow), 3);
    assert_eq!(current(Key::PageDown), 10);
    assert_eq!(current(Key::PageUp), 3);
    assert_eq!(current(Key::PageUp), 1);
    assert_eq!(current(Key::End), 4999);
    assert_eq!(current(Key::PageDown), 4999);
    assert_eq!(current(Key::Home), 1);
    assert_eq!(window.global::<Gallery>().get_entries_at(), 0.0);
    log(&window);
    press(Key::Return);
    press(" ");
    assert_eq!(log(&window), "open1;open1;");
    // The list is one stop, then come the buttons of its current row.
    press(Key::Tab);
    press(Key::Return);
    assert_eq!(log(&window), "delete1;");
    press(Key::DownArrow);
    press(Key::Return);
    assert_eq!(log(&window), "entry2;open2;", "an arrow leaves the button");
    press(Key::Backtab);
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(log(&window), "way1;");
}

#[test]
fn the_pointer_uses_rows_and_their_buttons() {
    let window = open_high();
    click(row(2));
    assert_eq!(log(&window), "entry2;open2;");
    click(row(2));
    assert_eq!(log(&window), "open2;");
    click(row(4));
    drag(row(1), row(3));
    assert_eq!(log(&window), "", "a heading, and a press that left its row");
    click((535.0, row(5).1));
    assert_eq!(log(&window), "delete5;", "the button, not the row");

    // The row whose button has the focus goes: the list has the focus then, and the keys still work.
    wheel(row(3), -2000.0);
    let asked = Rc::new(RefCell::new(0));
    window.global::<Shell>().on_escape({
        let asked = asked.clone();
        move || *asked.borrow_mut() += 1
    });
    press(Key::Escape);
    assert_eq!(*asked.borrow(), 1);
    press(Key::DownArrow);
    assert_eq!(log(&window), "entry3;");
    assert_eq!(
        window.global::<Gallery>().get_entries_at(),
        -3.0 * 52.0,
        "in view again"
    );
}

#[test]
fn a_row_has_the_menu_of_a_card() {
    let window = open_high();
    let menu = window.global::<CardMenu>();
    menu.set_rows(window.global::<Gallery>().get_rows());
    menu.on_asked(|group, _| group == "entries");
    right_click(row(2));
    assert!(menu.get_showing());
    assert_eq!(menu.get_index(), 2);
    assert_eq!(log(&window), "", "it is not chosen by that");
    press(Key::Escape);
    right_click(row(4));
    assert!(!menu.get_showing(), "a heading has none");
    press(Key::DownArrow);
    press(Key::Menu);
    assert!(menu.get_showing());
    assert_eq!(menu.get_index(), 2);
}

#[test]
fn the_list_keeps_its_place_and_its_current_row() {
    let window = open_high();
    let gallery = window.global::<Gallery>();
    let click_button = |x| click((x, 885.0));
    click_button(230.0);
    let middle = -(2501.0 * 52.0 - 424.0);
    assert_eq!(gallery.get_entries_at(), middle);
    click_button(100.0);
    assert_eq!(gallery.get_entry(), 2, "the same picture as before");
    assert_eq!(gallery.get_entries_at(), middle - 52.0);
    // Another place of the app and back.
    gallery.set_place(0);
    settle();
    gallery.set_place(5);
    settle();
    assert_eq!(gallery.get_entries_at(), middle - 52.0);
    click_button(380.0);
    assert_eq!(gallery.get_entries_at(), -104.0);
}

// ---- Choice cards ----

#[test]
fn choice_cards_are_one_radio_group() {
    let window = open_high();
    // The arrows move, Enter and Space choose.
    press(Key::RightArrow);
    assert_eq!(log(&window), "");
    press(Key::Return);
    press(Key::RightArrow);
    press(" ");
    assert_eq!(log(&window), "way1;way2;");
    // The fourth is disabled.
    press(Key::RightArrow);
    press(Key::End);
    press(Key::Return);
    press(Key::Home);
    press(Key::Return);
    assert_eq!(log(&window), "way2;way0;");
    click((900.0, 250.0));
    click((420.0, 250.0));
    assert_eq!(log(&window), "way1;");
    // Tab comes back to the chosen one.
    press(Key::Tab);
    press(Key::Backtab);
    press(Key::Return);
    assert_eq!(log(&window), "way1;");
}

/// The colour at a place of the window, at scale 1.
fn pixel(x: usize, y: usize) -> [u8; 3] {
    let picture = render();
    let p = picture.as_slice()[y * picture.width() as usize + x];
    [p.r, p.g, p.b]
}

#[test]
fn choice_cards_of_a_row_are_equally_high_and_move_with_the_width() {
    let window = open_high();
    let (tone, page) = ([0x2b, 0x29, 0x26], [0x17, 0x16, 0x14]);
    // The second has two lines, the third three.
    for x in [420, 680] {
        assert_eq!((pixel(x, 336), pixel(x, 343)), (tone, page), "{x}");
    }
    // Two in a row: down leads to the third, and the focus stayed with its card.
    press(Key::RightArrow);
    press(Key::LeftArrow);
    resize(900, 1240);
    settle();
    press(Key::DownArrow);
    press(Key::Return);
    assert_eq!(log(&window), "way2;");
}

/// Ten cards, of which these can be chosen, and `current` chosen.
fn cards(can: &[usize], current: i32) -> Cards {
    let window = nuk::testing::open(Cards::new, 900, 900);
    let cards: Vec<_> = (0..10)
        .map(|i| ChoiceCard {
            title: format!("Way {i}").into(),
            disabled: !can.contains(&i),
            ..Default::default()
        })
        .collect();
    window.set_cards(ModelRc::from(cards.as_slice()));
    window.set_current(current);
    settle();
    window
}

/// The card that a key leads to; Enter tells which one has the focus.
fn chosen(window: &Cards, key: Key) -> i32 {
    press(key);
    window.set_picked(-1);
    press(Key::Return);
    window.get_picked()
}

#[test]
fn the_arrows_pass_any_number_of_disabled_cards() {
    // Four in a row: 0 1 2 3, then 4 5 6 7, then 8 9.
    let window = cards(&[0, 5, 9], 0);
    window.invoke_focus_chosen();
    settle();
    assert_eq!(chosen(&window, Key::RightArrow), 5);
    assert_eq!(chosen(&window, Key::RightArrow), 9);
    assert_eq!(chosen(&window, Key::RightArrow), 9, "there is none further");
    assert_eq!(chosen(&window, Key::LeftArrow), 5);
    assert_eq!(chosen(&window, Key::LeftArrow), 0);
    assert_eq!(chosen(&window, Key::End), 9);
    assert_eq!(chosen(&window, Key::Home), 0);
    // Down a column: 1, 5, 9.
    assert_eq!(chosen(&window, Key::RightArrow), 5);
    assert_eq!(chosen(&window, Key::DownArrow), 9);
    assert_eq!(chosen(&window, Key::UpArrow), 5);
    assert_eq!(chosen(&window, Key::UpArrow), 5, "1 is disabled");

    let window = cards(&[4], 4);
    window.invoke_focus_chosen();
    settle();
    for key in [Key::Home, Key::End, Key::LeftArrow, Key::RightArrow] {
        assert_eq!(chosen(&window, key), 4);
    }
}

#[test]
fn with_the_chosen_card_disabled_tab_still_reaches_the_others() {
    // The chosen one, and with none chosen the first, are disabled.
    for current in [1, -1] {
        let window = cards(&[5, 7], current);
        assert_eq!(chosen(&window, Key::Tab), 5);
        assert_eq!(chosen(&window, Key::Tab), 7);
        window.invoke_focus_chosen();
        settle();
        window.set_picked(-1);
        press(Key::Return);
        assert_eq!(window.get_picked(), 5);
    }
    let window = cards(&[], 3);
    window.invoke_focus_chosen();
    settle();
    assert_eq!(chosen(&window, Key::Tab), -1);
    assert_eq!(chosen(&window, Key::DownArrow), -1);
}

// ---- Pick several ----

fn checked(window: &MainWindow) -> Vec<SharedString> {
    let languages = window.global::<Gallery>().get_languages();
    languages
        .iter()
        .filter(|l| l.checked)
        .map(|l| l.text)
        .collect()
}

/// The place of an entry of the list on the page.
const fn entry(i: u16) -> (f32, f32) {
    (760.0, 477.0 + 38.0 * i as f32 + 19.0)
}

#[test]
fn entries_are_checked_and_no_row_moves() {
    let window = open_high();
    // The five chosen ones stand first, then the others in their order.
    click(entry(1));
    assert_eq!(log(&window), "language26;");
    let at_first = checked(&window);
    assert_eq!(at_first, ["English", "Japanese", "Portuguese", "Welsh"]);
    click(entry(5));
    click(entry(6));
    click(entry(6));
    click(entry(1));
    assert_eq!(
        log(&window),
        "language0;language1;language1;language26;",
        "all where they were"
    );
    // An app may bring all entries anew with a change.
    let gallery = window.global::<Gallery>();
    let again = VecModel::from_iter(gallery.get_languages().iter());
    gallery.set_languages(ModelRc::new(again));
    settle();
    click(entry(5));
    click(entry(1));
    click(entry(1));
    assert_eq!(log(&window), "language0;language26;language26;");
    // With the keys, on from there.
    press(Key::DownArrow);
    press(" ");
    press(Key::End);
    press(Key::Return);
    assert_eq!(log(&window), "language44;language99;");
    // Clear is off when nothing is chosen, and the focus stays in the list.
    click((1018.0, 826.0));
    assert_eq!(log(&window), "cleared;");
    assert!(checked(&window).is_empty());
    press(" ");
    assert_eq!(log(&window), "language99;");
    press(" ");
    log(&window);
    click((1018.0, 826.0));
    assert_eq!(log(&window), "");
}

#[test]
fn a_search_shows_what_has_it_in_its_name() {
    let window = open_high();
    click((800.0, 449.0));
    for letter in ["I", "S", "H"] {
        press(letter);
    }
    // English is chosen, so it is first; then Danish, Finnish, Irish, Kurdish...
    press(Key::DownArrow);
    press(Key::DownArrow);
    press(" ");
    assert_eq!(log(&window), "language19;");
    // Above the first is the search; a new search puts the chosen ones first again.
    press(Key::UpArrow);
    press(Key::UpArrow);
    press(Key::Backspace);
    press("h");
    press(Key::DownArrow);
    press(" ");
    assert_eq!(log(&window), "language19;", "Danish is before English now");
    // Nothing: no row, and Esc empties the search before it leaves the screen.
    press(Key::UpArrow);
    press("z");
    shot(SHOTS, "lists-nothing");
    click(entry(0));
    assert_eq!(log(&window), "");
    click((800.0, 449.0));
    press(Key::Escape);
    click(entry(0));
    assert_eq!(log(&window), "language21;");
}

#[test]
fn a_button_opens_the_list_and_says_what_is_chosen() {
    let window = open_high();
    let button = (760.0, 889.0);
    click(button);
    // The search has the focus.
    press("w");
    press("e");
    press("l");
    press(Key::DownArrow);
    press(" ");
    assert_eq!(log(&window), "language97;");
    // Esc: first the search, then the list; the button has the focus again.
    press(Key::Escape);
    press(Key::Escape);
    let closed = render();
    press(Key::Return);
    assert!(closed.as_bytes() != render().as_bytes());
    press("wel");
    press(Key::DownArrow);
    press(" ");
    assert_eq!(log(&window), "language97;", "it began anew");
    // A click beside it closes it, and does nothing else.
    click((20.0, 1200.0));
    press_with(Key::Control, "s");
    press(Key::Return);
    press("zu");
    press(Key::DownArrow);
    press(" ");
    assert_eq!(log(&window), "language99;");
}

#[test]
fn the_list_stands_in_a_dialog() {
    let window = open_high();
    click((953.0, 889.0));
    press("zu");
    press(Key::DownArrow);
    press(Key::Return);
    assert_eq!(log(&window), "language99;", "Enter checks a row");
    assert_eq!(window.global::<gallery::FocusMode>().get_dialogs(), 1);
    press(Key::UpArrow);
    press(Key::Return);
    assert_eq!(window.global::<gallery::FocusMode>().get_dialogs(), 0);
}

#[test]
fn the_list_of_a_button_fits_the_smallest_window() {
    let window = open(5, 900, 600);
    nuk::testing::set_scale(1.5);
    settle();
    window.global::<Gallery>().set_lists_at(-1000.0);
    settle();
    let before = render();
    click((150.0, 544.0));
    shot(SHOTS, "lists-button-900x600-at-1.5");
    // It is over the button: nothing of it is under the edge.
    let (width, below) = (1350, 870);
    let edge = |p: &[slint::Rgb8Pixel]| p[width * below..width * (below + 20)].to_vec();
    assert_eq!(edge(before.as_slice()), edge(render().as_slice()));
    press("zu");
    press(Key::DownArrow);
    press(" ");
    assert_eq!(log(&window), "language99;");
}

fn entries_of(count: usize, checked: &[usize]) -> ModelRc<Pick> {
    ModelRc::new(VecModel::from_iter((0..count).map(|i| Pick {
        text: format!("Entry {i}").into(),
        checked: checked.contains(&i),
    })))
}

/// What a screen reader is told by this name.
fn told(window: &impl slint::ComponentHandle, name: &str) -> Option<String> {
    fn find(item: &ItemRc, name: &str) -> Option<String> {
        let say = |what| item.accessible_string_property(what).unwrap_or_default();
        if say(AccessibleStringProperty::Label) == name {
            return Some(say(AccessibleStringProperty::Enabled).into());
        }
        accessible_descendents(item).find_map(|child| find(&child, name))
    }
    let window = WindowInner::from_pub(window.window());
    find(&ItemRc::new_root(window.component()), name)
}

#[test]
fn a_button_disabled_while_its_list_is_open_closes_it() {
    let window = nuk::testing::open(Picking::new, 400, 500);
    window.set_entries(entries_of(20, &[1]));
    settle();
    let popups = || WindowInner::from_pub(window.window()).active_popups().len();
    click((30.0, 20.0));
    assert_eq!(popups(), 1);
    window.set_turned_on(false);
    settle();
    assert_eq!(popups(), 0);
    press(Key::DownArrow);
    press(" ");
    assert_eq!(window.get_log(), "");
}

#[test]
fn clear_works_when_more_entries_than_are_counted_may_be_chosen() {
    let window = nuk::testing::open(Picked::new, 400, 500);
    window.set_entries(entries_of(20, &[]));
    settle();
    settle();
    assert_eq!(told(&window, "Clear").as_deref(), Some("false"));
    assert!(told(&window, "None chosen").is_some());
    window.set_entries(entries_of(600, &[550]));
    settle();
    settle();
    assert_eq!(told(&window, "Clear").as_deref(), Some("true"));
    assert!(told(&window, "None chosen").is_none());
    shot(SHOTS, "pick-list-over-512");
}

// ---- Pictures ----

#[test]
fn pictures_of_the_lists() {
    let window = open_high();
    window.global::<gallery::Frame>().set_custom(true);
    let menu = window.global::<CardMenu>();
    menu.set_rows(window.global::<Gallery>().get_rows());
    menu.on_asked(|_, _| true);
    for (dark, theme) in [(true, "dark"), (false, "light")] {
        window.global::<Tokens>().set_dark(dark);
        let shot = |name: &str| shot(SHOTS, &format!("lists-{name}-{theme}"));
        // The pointer on a row, nothing with a ring.
        click((620.0, 150.0));
        move_to(row(3));
        shot("whole");
        // The ring on a row that is not the current one, by its menu.
        right_click(row(5));
        shot("menu");
        press(Key::Escape);
        // The rings of the keys: in the list, and on a card that is not chosen.
        press(Key::DownArrow);
        move_to((420.0, 250.0));
        shot("ring");
        press(Key::UpArrow);
        press(Key::Backtab);
        press(Key::RightArrow);
        press(Key::RightArrow);
        move_to((930.0, 250.0));
        advance(1000);
        shot("cards");
        click((760.0, 889.0));
        move_to((760.0, 640.0));
        shot("button");
        press(Key::Escape);
        click((953.0, 889.0));
        shot("dialog");
        press(Key::Escape);
    }
}

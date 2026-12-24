//! The colour field: its row of swatches, and the editor of one of them.

use gallery::{Colours, MainWindow, Tokens};
use i_slint_core::{
    accessibility::{
        AccessibleStringProperty, accessible_descendents, accessible_focus_delegate_position,
    },
    item_tree::ItemRc,
    window::{PopupWindowLocation, WindowInner, WindowKind},
};
use nuk::testing::{
    click, drag, move_to, press, press_with, render, resize, set_clipboard, set_scale, settle, shot,
};
use slint::{
    Color, ComponentHandle, LogicalPosition, Model as _, ModelRc, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{SHOTS, log, open};

slint::slint! {
    #[edition = "1.19"]

    import { ColourField, Dialog, ListRow, ListView, Texts, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export component Small inherits Window {
        in-out property <[color]> colours;
        in property <length> left;
        in property <length> top;
        in property <length> wide: 160px;
        in property <int> most;
        in property <bool> turned-on: true;
        out property <length> high: field.height;
        in-out property <string> log;

        function size() {
            Tokens.window-width = root.width;
            Tokens.window-height = root.height;
        }
        init => {
            root.size();
            Texts.colour-name = "Von {count} Farben die {n}.";
            Texts.colour-add = "Neue Farbe";
        }
        changed width => { root.size(); }
        changed height => { root.size(); }
        forward-focus: field;

        field := ColourField {
            x: root.left;
            y: root.top;
            width: root.wide;
            name: "Farben";
            most: root.most;
            enabled: root.turned-on;
            colours: root.colours;
            edited(i, colour) => { root.colours[i] = colour; root.log += "edited" + i + ";"; }
            added(colour) => { root.colours.push(colour); root.log += "added;"; }
            removed(i) => { root.colours.remove(i); root.log += "removed" + i + ";"; }
            moved(from, to) => { root.log += "moved" + from + "-" + to + ";"; }
        }
    }

    // Over a long list, and in a dialog.
    export component Meeting inherits Window {
        in-out property <[color]> colours: [#ff8800, #0088ff];
        in-out property <length> list-at;
        in-out property <bool> asks;
        in-out property <string> log;

        function size() {
            Tokens.window-width = root.width;
            Tokens.window-height = root.height;
        }
        changed width => { root.size(); }
        changed height => { root.size(); }
        forward-focus: field;

        field := ColourField {
            y: 0px;
            width: 300px;
            colours: root.colours;
            removed(i) => { root.log += "removed" + i + ";"; }
        }

        Rectangle {
            y: 60px;
            height: root.height - 60px;

            list := ListView {
                count: 100;
                content-y <=> root.list-at;

                for i in 100: ListRow {
                    index: i;
                    look: list.look;
                }
            }
        }

        Dialog {
            open: root.asks;
            title: "Label";
            cancelled => { root.asks = false; }

            ColourField {
                colours: root.colours;
                edited(i, colour) => { root.log += "edited" + i + ";"; }
            }
        }
    }
}

const fn rgb(code: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | code)
}

fn code(colour: Color) -> u32 {
    colour.as_argb_encoded() & 0x00ff_ffff
}

fn codes(colours: &ModelRc<Color>) -> Vec<u32> {
    colours.iter().map(code).collect()
}

fn model(colours: &[u32]) -> ModelRc<Color> {
    ModelRc::new(VecModel::from_iter(colours.iter().map(|c| rgb(*c))))
}

/// Where the open editor is: x, y, width, height. A tip is no editor.
fn editor(window: &impl ComponentHandle) -> Option<[f32; 4]> {
    let window = WindowInner::from_pub(window.window());
    let popups = window.active_popups();
    let popup = popups
        .iter()
        .rfind(|p| matches!(p.window_kind, WindowKind::Popup))?;
    let PopupWindowLocation::ChildWindow(at) = popup.location else {
        panic!("a window of its own")
    };
    let size = ItemRc::new_root(popup.component.clone()).geometry();
    Some([at.x, at.y, size.width(), size.height()])
}

/// What a screen reader hears below this item: names and values.
fn heard(item: &ItemRc) -> Vec<String> {
    let mut all = Vec::new();
    for child in accessible_descendents(item) {
        let say = |what| child.accessible_string_property(what).unwrap_or_default();
        let value = say(AccessibleStringProperty::Value);
        let name = say(AccessibleStringProperty::Label);
        all.push(match value.as_str() {
            "" => name.into(),
            value => format!("{name}: {value}"),
        });
        all.extend(heard(&child));
    }
    all
}

fn heard_in_editor(window: &impl ComponentHandle) -> Vec<String> {
    let window = WindowInner::from_pub(window.window());
    let popups = window.active_popups();
    let popup = popups.last().expect("an open editor");
    heard(&ItemRc::new_root(popup.component.clone()))
}

fn small(colours: &[u32], width: u32, height: u32) -> Small {
    let window = nuk::testing::open(Small::new, width, height);
    window.set_colours(model(colours));
    settle();
    window
}

fn told(window: &Small) -> String {
    let log = window.get_log().to_string();
    window.set_log("".into());
    log
}

/// High enough that nothing scrolls, also with an open editor.
fn open_high() -> MainWindow {
    open(5, 1100, 1700)
}

fn three(window: &MainWindow) -> Vec<u32> {
    codes(&window.global::<Colours>().get_three())
}

fn many(window: &MainWindow) -> Vec<u32> {
    codes(&window.global::<Colours>().get_many())
}

/// A swatch of the gradient; the fourth is the plus.
const fn swatch(i: u16) -> (f32, f32) {
    (58.0 + 164.0 * i as f32, 1277.0)
}

/// A swatch of the long row: 19 in a row.
const fn long(i: u16) -> (f32, f32) {
    (
        64.0 + 54.0 * (i % 19) as f32,
        1447.0 + 52.0 * (i / 19) as f32,
    )
}

/// A place in the shades of the first swatch of the gradient, 240 x 148.
const fn shade(x: f32, y: f32) -> (f32, f32) {
    (52.0 + 240.0 * x, 1329.0 + 148.0 * y)
}

/// A place in its hues.
const fn hue(x: f32) -> (f32, f32) {
    (52.0 + 240.0 * x, 1497.0)
}

const CODE: (f32, f32) = (150.0, 1534.0);
const REMOVE: (f32, f32) = (275.0, 1534.0);
const FIRST: [u32; 3] = [0x2f_4b8f, 0xd9_8a9b, 0xf6_d9a8];

// ---- Open and close ----

#[test]
fn a_swatch_opens_its_editor_and_has_the_focus_again() {
    let window = open_high();
    click(swatch(0));
    assert_eq!(editor(&window), Some([40.0, 1317.0, 264.0, 246.0]));
    press(Key::Escape);
    assert_eq!(editor(&window), None);
    for key in [Key::Return, Key::Space] {
        press(key);
        assert!(editor(&window).is_some());
        press(Key::Escape);
        assert!(editor(&window).is_none());
    }
    // A click beside it closes it and does nothing else.
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(editor(&window).unwrap()[0], 204.0, "at its swatch");
    click(swatch(3));
    assert_eq!(editor(&window), None);
    assert_eq!(log(&window), "");
    press(Key::Delete);
    assert_eq!(log(&window), "removed1;");
}

#[test]
fn tab_stays_in_the_editor() {
    let window = open_high();
    click(swatch(0));
    press(Key::Tab);
    press(Key::End);
    assert_eq!(log(&window), "edited0;", "the hues");
    press(Key::Tab);
    press("123456");
    assert_eq!(three(&window)[0], 0x12_3456);
    press(Key::Tab);
    press(Key::Tab);
    press(Key::End);
    assert_eq!(three(&window)[0], 0x00_2b56, "the shades again");
    press(Key::Backtab);
    log(&window);
    press(Key::Return);
    assert_eq!(log(&window), "removed0;");
}

#[test]
fn the_plus_adds_a_colour_and_opens_it() {
    let window = open_high();
    click(swatch(3));
    assert_eq!(log(&window), "added;");
    let colours = three(&window);
    assert_eq!(colours[..3], FIRST);
    // 40 degrees further than the last one, and strong enough to be seen.
    let (new, last) = (rgb(colours[3]).to_hsva(), rgb(FIRST[2]).to_hsva());
    assert!((new.hue - last.hue - 40.0).abs() < 1.0);
    assert!((new.saturation - 0.5).abs() < 0.01 && (new.value - last.value).abs() < 0.01);
    assert!(editor(&window).is_some());
    press(Key::RightArrow);
    assert_eq!(log(&window), "edited3;", "the new one is open");
    press(Key::Escape);
    press(Key::Delete);
    assert_eq!(log(&window), "removed3;");
}

// ---- The shades and the hues ----

#[test]
fn every_change_is_told_while_dragging() {
    let window = open_high();
    click(swatch(0));
    drag(shade(0.2, 0.2), shade(0.9, 0.7));
    assert_eq!(log(&window), "edited0;".repeat(9), "press, eight moves");
    let hsv = rgb(three(&window)[0]).to_hsva();
    assert!((hsv.saturation - 0.9).abs() < 0.01 && (hsv.value - 0.3).abs() < 0.01);
    drag(hue(0.1), hue(0.5));
    assert_eq!(log(&window), "edited0;".repeat(9));
    assert!((rgb(three(&window)[0]).to_hsva().hue - 180.0).abs() < 2.0);
    // Beyond the edge it stays at the edge.
    drag(shade(0.5, 0.5), (900.0, 100.0));
    assert_eq!(three(&window)[0], 0x00_ffff);
    assert_eq!(three(&window)[1..], FIRST[1..]);
}

#[test]
fn the_hue_stays_where_a_colour_has_none() {
    let window = open_high();
    window.global::<Colours>().set_three(model(&[0x00_ff00]));
    settle();
    // One colour is 180 wide, and its editor in the same place.
    click(swatch(0));
    for corner in [shade(0.0, 0.0), shade(0.0, 1.0), shade(1.0, 1.0)] {
        drag(shade(0.5, 0.5), corner);
        let grey = rgb(three(&window)[0]).to_hsva();
        assert!(grey.saturation == 0.0 || grey.value == 0.0);
        assert!(heard_in_editor(&window).contains(&"Hue: 120".into()));
        drag(shade(0.5, 0.5), shade(1.0, 0.0));
        assert_eq!(three(&window)[0], 0x00_ff00);
    }
    // Another hue changes no grey, and shows as soon as there is a saturation.
    click(shade(0.0, 0.0));
    log(&window);
    click(hue(0.0));
    click(hue(2.0 / 3.0));
    assert_eq!(log(&window), "", "white stays white");
    click(shade(0.999, 0.0));
    assert_eq!(three(&window)[0], 0x00_00ff);
    // A typed black keeps all but the brightness.
    click(CODE);
    press("#000000");
    click(shade(0.999, 0.0));
    assert_eq!(three(&window)[0], 0x00_00ff);
}

#[test]
fn steps_there_and_back_do_not_drift() {
    let window = open_high();
    click(swatch(0));
    let start = rgb(three(&window)[0]).to_hsva();
    for key in [Key::DownArrow, Key::LeftArrow] {
        for _ in 0..30 {
            press(key);
        }
    }
    for key in [Key::UpArrow, Key::RightArrow] {
        for _ in 0..30 {
            press(key);
        }
    }
    assert_eq!(three(&window)[0], FIRST[0]);
    press_with(Key::Shift, Key::RightArrow);
    let far = rgb(three(&window)[0]).to_hsva();
    assert!((far.saturation - start.saturation - 0.1).abs() < 0.01);
    press(Key::Tab);
    press(Key::Home);
    press(Key::PageUp);
    press(Key::RightArrow);
    assert!((rgb(three(&window)[0]).to_hsva().hue - 11.0).abs() < 1.0);
}

// ---- The code ----

#[test]
fn a_code_is_read_in_every_form() {
    let window = open_high();
    click(swatch(0));
    for (typed, colour) in [
        ("#012345", 0x01_2345),
        ("6789ab", 0x67_89ab),
        ("#CdEf01", 0xcd_ef01),
        ("#f80", 0xff_8800),
        ("0aF", 0x00_aaff),
        (" #FF 88 00 ", 0xff_8800),
    ] {
        click(CODE);
        press_with(Key::Control, "a");
        press(typed);
        press(Key::Return);
        assert_eq!(three(&window)[0], colour, "{typed}");
        let shown = format!("Colour code: #{colour:06X}");
        assert!(heard_in_editor(&window).contains(&shown), "{typed}");
        // Enter leaves it selected: the next one takes its place.
        press("2468AC");
        assert_eq!(three(&window)[0], 0x24_68ac);
    }
}

#[test]
fn a_short_code_waits_for_the_end() {
    let window = open_high();
    let before = "edited0;";
    let begin = || {
        window.global::<Colours>().set_three(model(&FIRST));
        settle();
        click(swatch(0));
        click(CODE);
        log(&window);
        for letter in ["#", "f", "8", "0"] {
            press(letter);
        }
        assert_eq!(log(&window), "", "it may be half of a longer one");
    };
    begin();
    for letter in ["1", "2", "3"] {
        press(letter);
    }
    assert_eq!(log(&window), before);
    assert_eq!(three(&window)[0], 0xf8_0123);
    press(Key::Escape);
    // Leaving the field takes it, and so does closing the editor.
    for leave in [
        || press(Key::Tab),
        || press(Key::Escape),
        || click((620.0, 1600.0)),
    ] {
        begin();
        leave();
        assert_eq!(log(&window), before);
        assert_eq!(three(&window)[0], 0xff_8800);
        press(Key::Escape);
        assert_eq!(log(&window), "");
    }
}

#[test]
fn a_wrong_code_changes_nothing_and_says_so() {
    let window = open_high();
    click(swatch(0));
    let place = editor(&window);
    let wrong = || {
        heard_in_editor(&window)
            .iter()
            .any(|h| h.contains("Colour code. Use a code like #FF8800"))
    };
    // Those that can't become a code any more are wrong at once, the others with Enter.
    for (typed, at_once) in [
        ("hello", true),
        ("#12345G", true),
        ("##123456", true),
        ("12#456", true),
        ("1234567", true),
        ("", false),
        ("#", false),
        ("#12", false),
        ("#12345", false),
        ("1234", false),
    ] {
        click(CODE);
        press_with(Key::Control, "a");
        // In one go, as from the clipboard.
        set_clipboard(typed);
        press(Key::Delete);
        press_with(Key::Control, "v");
        assert_eq!(wrong(), at_once, "{typed}");
        press(Key::Return);
        assert!(wrong(), "{typed}");
        assert_eq!(editor(&window), place, "nothing moved");
        // Leaving it shows the colour as it is.
        press(Key::Tab);
        assert!(!wrong());
        assert!(heard_in_editor(&window).contains(&"Colour code: #2F4B8F".into()));
    }
    assert_eq!(log(&window), "");
    assert_eq!(three(&window), FIRST);
}

// ---- Order ----

#[test]
fn keys_move_a_colour_and_the_focus_goes_with_it() {
    let window = open_high();
    let [a, b, c] = FIRST;
    click(swatch(0));
    press(Key::Escape);
    press_with(Key::Control, Key::RightArrow);
    assert_eq!(three(&window), [b, a, c]);
    press_with(Key::Control, Key::RightArrow);
    assert_eq!(three(&window), [b, c, a]);
    log(&window);
    press_with(Key::Control, Key::RightArrow);
    assert_eq!(log(&window), "", "it is the last");
    press_with(Key::Control, Key::LeftArrow);
    press_with(Key::Control, Key::LeftArrow);
    press_with(Key::Control, Key::LeftArrow);
    assert_eq!(log(&window), "moved2-1;moved1-0;");
    assert_eq!(three(&window), [a, b, c]);
    press(Key::End);
    press_with(Key::Control, Key::LeftArrow);
    assert_eq!(log(&window), "", "the plus stays the last");
}

#[test]
fn a_colour_is_dragged_across_rows() {
    let window = open_high();
    let before = many(&window);
    drag(long(2), long(20));
    assert_eq!(log(&window), "moved2-20;");
    let mut after = before.clone();
    let colour = after.remove(2);
    after.insert(20, colour);
    assert_eq!(many(&window), after);
    // Back up again; past the last one is the last one.
    drag(long(20), long(2));
    assert_eq!(many(&window), before);
    drag(long(0), long(30));
    assert_eq!(log(&window), "moved20-2;moved0-21;");
    // The focus went along.
    press(Key::Delete);
    assert_eq!(log(&window), "removed21;");
    assert_eq!(many(&window), before[1..]);
    assert_eq!(editor(&window), None, "a drag opens nothing");
}

/// The pointer goes down, or moves with the button held.
fn hold(window: &impl ComponentHandle, (x, y): (f32, f32), down: bool) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let event = if down {
        WindowEvent::PointerPressed { position, button }
    } else {
        WindowEvent::PointerMoved { position }
    };
    window.window().dispatch_event(event);
    settle();
}

fn let_go(window: &impl ComponentHandle, (x, y): (f32, f32)) {
    window
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
    settle();
}

#[test]
fn a_drag_can_be_given_up() {
    let window = open_high();
    // Back to where it came from.
    hold(&window, long(3), true);
    hold(&window, long(8), false);
    hold(&window, long(3), false);
    let_go(&window, long(3));
    // Esc.
    hold(&window, long(3), true);
    hold(&window, long(8), false);
    press(Key::Escape);
    let_go(&window, long(8));
    // The list changes meanwhile.
    hold(&window, long(3), true);
    hold(&window, long(8), false);
    let shorter = many(&window)[..7].to_vec();
    window.global::<Colours>().set_many(model(&shorter));
    settle();
    hold(&window, long(5), false);
    let_go(&window, long(5));
    assert_eq!(log(&window), "");
    assert_eq!(editor(&window), None);
    // The plus is not dragged.
    drag(swatch(3), swatch(0));
    assert_eq!(log(&window), "");
}

// ---- Remove ----

#[test]
fn the_last_colour_stays() {
    let window = open_high();
    click(swatch(0));
    click(REMOVE);
    assert_eq!(editor(&window), None);
    assert_eq!(log(&window), "removed0;");
    // The one that took its place has the focus; after the last one, the one before it.
    press(Key::RightArrow);
    press(Key::Delete);
    assert_eq!(log(&window), "removed1;");
    assert_eq!(three(&window), [FIRST[1]]);
    press(Key::Delete);
    press(Key::Return);
    assert!(editor(&window).is_some());
    click(REMOVE);
    press(Key::Backtab);
    press(Key::Return);
    assert_eq!(log(&window), "");
    assert_eq!(three(&window), [FIRST[1]]);
}

// ---- The keys of the row ----

#[test]
fn the_row_is_one_tab_stop() {
    let window = open_high();
    // The plus is its last place.
    click(swatch(0));
    press(Key::Escape);
    press(Key::Tab);
    press(Key::Return);
    press(Key::PageDown);
    assert_eq!(log(&window), "one;", "Tab goes on to the next field");
    press(Key::Escape);
    press(Key::Tab);
    let removes = |keys: &[Key]| {
        for key in keys {
            press(*key);
        }
        press(Key::Delete);
        log(&window)
    };
    // 22 colours and the plus, 19 in a row.
    assert_eq!(removes(&[Key::DownArrow]), "removed19;");
    assert_eq!(removes(&[Key::UpArrow]), "removed0;");
    assert_eq!(removes(&[Key::End, Key::LeftArrow]), "removed19;");
    assert_eq!(removes(&[Key::Home, Key::RightArrow]), "removed1;");
    // Eighteen are left, and the plus has its place in the first row.
    assert_eq!(removes(&[Key::DownArrow, Key::UpArrow]), "removed1;");
    press(Key::End);
    press(Key::Return);
    assert_eq!(log(&window), "added;");
    press(Key::Escape);
    press(Key::Backtab);
    press(Key::Backtab);
    press(Key::Return);
    press(Key::PageDown);
    assert_eq!(log(&window), "edited0;", "where the focus was");
}

#[test]
fn a_screen_reader_hears_the_names_given() {
    let window = small(&[0xff_8800, 0x00_0000], 400, 300);
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    let row = accessible_descendents(&root).next().unwrap();
    let place = || accessible_focus_delegate_position(&row);
    assert_eq!(
        heard(&root),
        [
            "Farben",
            "Von 2 Farben die 1., #FF8800",
            "Von 2 Farben die 2., #000000",
            "Neue Farbe"
        ]
    );
    assert_eq!(place(), Some(0));
    press(Key::End);
    assert_eq!(place(), Some(2));
    press(Key::LeftArrow);
    press(Key::Return);
    assert_eq!(
        heard_in_editor(&window),
        [
            "Von 2 Farben die 2.",
            "Shade: #000000, saturation 0%, brightness 0%",
            "Hue: 0",
            "Colour code: #000000",
            "Remove this colour"
        ]
    );
}

// ---- Room ----

#[test]
fn the_height_follows_the_rows() {
    let window = small(&[0xff_8800], 400, 400);
    // 160 wide: the plus takes 52 (46 in a low window), and three columns are left when they wrap.
    for (count, high) in [
        (0, 46.0),
        (1, 46.0),
        (2, 46.0),
        (3, 92.0),
        (5, 92.0),
        (6, 144.0),
    ] {
        window.set_colours(model(&vec![0xff_8800; count]));
        settle();
        assert_eq!(window.get_high(), high, "{count}");
    }
    window.set_wide(1000.0);
    settle();
    assert_eq!(window.get_high(), 46.0);
    window.set_colours(model(&vec![0xff_8800; 1000]));
    settle();
    // 18 columns, the plus included.
    assert_eq!(window.get_high(), 55.0 * 52.0 + 40.0);
}

#[test]
fn the_editor_stays_inside_the_window() {
    let window = small(&[0xff_8800, 0x00_88ff], 300, 300);
    let inside = |what: &str| {
        let [x, y, wide, high] = editor(&window).expect("an open editor");
        let size = window.window().size();
        assert!(x >= 8.0 && y >= 8.0, "{what}: {x} {y}");
        assert!(x + wide <= size.width as f32 - 8.0, "{what}: {x} + {wide}");
        assert!(y + high <= size.height as f32 - 8.0, "{what}: {y} + {high}");
        [x, y, wide, high]
    };
    for (width, height) in [(1100, 700), (900, 600), (300, 300), (200, 160)] {
        resize(width, height);
        settle();
        let (width, height) = (width as f32, height as f32);
        for left in [0.0, width / 2.0 - 60.0, width - 160.0] {
            for top in [0.0, height / 2.0 - 26.0, height - 52.0] {
                window.set_left(left);
                window.set_top(top);
                settle();
                for key in [Key::Home, Key::RightArrow] {
                    press(key);
                    press(Key::Return);
                    let what = format!("{width} x {height}, at {left} {top}");
                    let [_, y, _, high] = inside(&what);
                    if height >= 600.0 {
                        assert!(
                            y >= top + 46.0 || y + high <= top,
                            "{what}: over its swatch"
                        );
                    }
                    press(Key::Escape);
                }
            }
        }
    }
    // The window becomes smaller while it is open.
    resize(900, 600);
    window.set_left(700.0);
    window.set_top(500.0);
    settle();
    press(Key::Return);
    resize(300, 280);
    settle();
    render();
    inside("smaller");
}

#[test]
fn rows_that_move_under_the_editor_do_not_take_its_focus() {
    let window = nuk::testing::open(Meeting::new, 600, 600);
    settle();
    press(Key::Return);
    assert!(editor(&window).is_some());
    // On to the button that removes.
    for _ in 0..3 {
        press(Key::Tab);
    }
    window.set_list_at(-400.0);
    settle();
    press(Key::Return);
    assert_eq!(window.get_log(), "removed0;");
}

#[test]
fn esc_closes_the_editor_before_the_dialog_around_it() {
    let window = nuk::testing::open(Meeting::new, 600, 600);
    window.set_asks(true);
    settle();
    let dialog = editor(&window);
    press(Key::Tab);
    press(Key::Return);
    let [x, y, wide, high] = editor(&window).unwrap();
    assert!(wide == 264.0 && x >= 8.0 && y >= 8.0 && x + wide <= 592.0 && y + high <= 592.0);
    press(Key::Home);
    assert_eq!(window.get_log(), "edited0;");
    press(Key::Escape);
    assert!(window.get_asks());
    assert_eq!(editor(&window), dialog);
    // The swatch has the focus again.
    press(Key::RightArrow);
    press(Key::Return);
    press(Key::Home);
    assert_eq!(window.get_log(), "edited0;edited1;");
    press(Key::Escape);
    press(Key::Escape);
    assert!(!window.get_asks());
}

#[test]
fn the_page_follows_the_keys_to_another_row() {
    let window = open(5, 900, 600);
    let page = window.global::<gallery::Gallery>();
    // The first row at the bottom, the second below it.
    page.set_lists_at(-1655.0);
    settle();
    click((841.0, 560.0));
    press(Key::Escape);
    let before = page.get_lists_at();
    press(Key::DownArrow);
    let after = page.get_lists_at();
    assert!(after < before, "{before} {after}");
    press(Key::DownArrow);
    assert_eq!(page.get_lists_at(), after, "there is no third row");
}

// ---- The app changes the list ----

#[test]
fn the_editor_follows_the_list_of_the_app() {
    let window = small(&[0xff_0000, 0x00_ff00, 0x00_00ff], 600, 600);
    let shows = |colour: &str| heard_in_editor(&window).contains(&format!("Colour code: {colour}"));
    let set = |colours: &[u32]| {
        window.set_colours(model(colours));
        settle();
    };
    press(Key::RightArrow);
    press(Key::Return);
    assert!(shows("#00FF00"));
    // Another colour in its place, by the same model or a new one.
    window.get_colours().set_row_data(1, rgb(0x12_3456));
    settle();
    assert!(shows("#123456"));
    set(&[0xff_0000, 0xab_cdef, 0x00_00ff]);
    assert!(shows("#ABCDEF"));
    set(&[0xff_0000, 0xab_cdef, 0x00_00ff, 0x00_00ff]);
    assert!(shows("#ABCDEF"), "a longer list, the colour still there");
    set(&[0xff_0000, 0x00_8000, 0x00_00ff, 0x00_00ff]);
    assert!(shows("#008000"));
    // Another length and another colour there: the open one may be elsewhere now, so it closes.
    set(&[0xff_ffff, 0xff_0000, 0x00_8000, 0x00_00ff, 0x00_00ff]);
    assert_eq!(editor(&window), None);
    set(&[0xff_0000, 0x00_8000, 0x00_00ff, 0x00_00ff]);
    press(Key::Return);
    assert!(shows("#008000"));
    // One after it goes: it stays. Itself goes: it closes, also when another one takes its place.
    set(&[0xff_0000, 0x00_8000, 0x00_00ff]);
    assert!(shows("#008000"));
    set(&[0xff_0000, 0x00_00ff]);
    assert_eq!(editor(&window), None);
    press(Key::Return);
    assert!(shows("#0000FF"));
    press(Key::Tab);
    press(Key::Tab);
    press("#f80");
    set(&[0xff_0000]);
    assert_eq!(editor(&window), None);
    assert_eq!(told(&window), "", "nothing of it is told");
    assert_eq!(codes(&window.get_colours()), [0xff_0000]);
    // The focus is on what is left.
    press(Key::Home);
    press(Key::Return);
    assert!(shows("#FF0000"));
}

#[test]
fn one_colour_alone_has_no_plus_and_no_remove() {
    let window = small(&[0xff_8800], 600, 600);
    window.set_most(1);
    settle();
    press(Key::RightArrow);
    press(Key::Return);
    let heard = heard_in_editor(&window);
    assert_eq!(heard.last().unwrap(), "Colour code: #FF8800", "no button");
    press(Key::End);
    assert_eq!(told(&window), "", "it is full already");
    press(Key::Home);
    assert_eq!(told(&window), "edited0;");
    press(Key::Escape);
    // With room for three the plus goes with the third.
    window.set_most(3);
    settle();
    for _ in 0..4 {
        press(Key::End);
        press(Key::Return);
        press(Key::Escape);
    }
    assert_eq!(told(&window), "added;added;");
}

#[test]
fn a_disabled_field_does_nothing() {
    let window = small(&[0xff_8800, 0x00_88ff], 600, 600);
    press(Key::Return);
    window.set_turned_on(false);
    settle();
    assert_eq!(editor(&window), None);
    press(Key::Return);
    press(Key::Delete);
    click((20.0, 20.0));
    drag((20.0, 20.0), (80.0, 20.0));
    assert_eq!(editor(&window), None);
    assert_eq!(told(&window), "");
}

// ---- Pictures ----

#[test]
fn pictures_of_the_colours() {
    let window = open_high();
    window.global::<gallery::Frame>().set_custom(true);
    for (dark, theme) in [(true, "dark"), (false, "light")] {
        window.global::<Tokens>().set_dark(dark);
        let shot = |name: &str| shot(SHOTS, &format!("colours-{name}-{theme}"));
        window.global::<Colours>().set_three(model(&FIRST));
        click((620.0, 1600.0));
        move_to(swatch(1));
        shot("closed");
        click(swatch(1));
        // Off the swatch and the editor.
        move_to((620.0, 1600.0));
        shot("open");
        click((314.0, 1534.0));
        press("#FF88ZZ");
        shot("wrong");
        press(Key::Escape);
        click(swatch(0));
        press(Key::Escape);
        press(Key::RightArrow);
        shot("focus");
        press(Key::Return);
        press(Key::Tab);
        shot("editor-focus");
        press(Key::Escape);
        hold(&window, long(5), true);
        hold(&window, long(20), false);
        shot("drag");
        press(Key::Escape);
        let_go(&window, long(20));
        move_to((620.0, 1600.0));
        window.global::<Colours>().set_enabled(false);
        shot("disabled");
        window.global::<Colours>().set_enabled(true);
    }
    resize(900, 600);
    settle();
    window.global::<gallery::Gallery>().set_lists_at(-1655.0);
    settle();
    // The last swatch of the first row, near the corner.
    click((841.0, 560.0));
    shot(SHOTS, "colours-900x600-light");
    window.global::<Tokens>().set_dark(true);
    shot(SHOTS, "colours-900x600-dark");
    set_scale(1.5);
    shot(SHOTS, "colours-900x600-at-1.5");
}

#[test]
fn a_colour_that_changes_place_under_a_drag_is_not_moved() {
    let window = small(&[0x11_1111, 0x22_2222, 0x33_3333], 600, 600);
    window.set_wide(400.0);
    settle();
    let at = |x: f32| LogicalPosition::new(x, 20.0);
    let send = |event| window.window().dispatch_event(event);
    let button = PointerEventButton::Left;
    send(WindowEvent::PointerPressed {
        position: at(20.0),
        button,
    });
    send(WindowEvent::PointerMoved {
        position: at(250.0),
    });
    settle();
    // The first two change places: the pointer holds another colour now.
    let colours = window.get_colours();
    colours.set_row_data(0, rgb(0x22_2222));
    colours.set_row_data(1, rgb(0x11_1111));
    settle();
    send(WindowEvent::PointerReleased {
        position: at(250.0),
        button,
    });
    settle();
    assert_eq!(told(&window), "");
    drag((20.0, 20.0), (250.0, 20.0));
    assert_eq!(told(&window), "moved0-2;");
}

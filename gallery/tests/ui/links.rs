//! The link under a field, a secret field and a text box.

use nuk::testing::{click, open, press, render, settle, shot};
use slint::{ComponentHandle as _, platform::Key};

use crate::{SHOTS, entry::find_named};

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, Button, Field, Head, PageBody, PageScreen, SecretField, TextBox, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export { Tokens }

    export component Form inherits AppWindow {
        PageScreen {
            Head {
                page: true;
                title: "Account";
                sub: "How the app reaches the site.";
            }

            PageBody {
                most: 520px;

                VerticalLayout {
                    spacing: 20px;

                    Field { name: "Key"; hint: "Your key"; help: "Create a key on the site"; link: "Open the site"; }
                    Field {
                        name: "Old key";
                        text: "blue-hour-42";
                        error: "The site does not know this key.";
                        link: "Open the site";
                    }
                    Field { name: "Address"; hint: "Address of the server"; link: "Find the address"; }
                    SecretField { name: "Password"; text: "red-hills"; help: "Of your account"; link: "Forgot it?"; }
                    TextBox { name: "Note"; hint: "What to remember"; help: "Only you see it"; link: "Why?"; }
                }
            }
        }
    }

    export component Links inherits Window {
        in property <bool> linked: true;
        in property <string> help: "Create a key on the site";
        in property <string> error;
        in property <bool> turned-on: true;
        in-out property <string> typed;
        in-out property <string> log;
        out property <length> field-height: field.height;

        background: Tokens.page;

        VerticalLayout {
            padding: 20px;
            spacing: 20px;
            alignment: start;

            field := Field {
                name: "Key";
                help: root.help;
                error: root.error;
                link: root.linked ? "Open the site" : "";
                enabled: root.turned-on;
                link-clicked => { root.log += "field;"; }
            }

            SecretField {
                name: "Secret";
                text <=> root.typed;
                help: root.help;
                error: root.error;
                link: root.linked ? "Open the vault" : "";
                link-clicked => { root.log += "secret;"; }
            }

            TextBox {
                name: "Note";
                help: root.help;
                error: root.error;
                link: root.linked ? "Open the guide" : "";
                link-clicked => { root.log += "note;"; }
            }

            Button {
                text: "Next";
                clicked => { root.log += "next;"; }
            }
        }
    }
}

const LINKS: [(&str, &str); 3] = [
    ("Open the site", "field;"),
    ("Open the vault", "secret;"),
    ("Open the guide", "note;"),
];

fn links() -> Links {
    open(Links::new, 500, 520)
}

fn log(window: &Links) -> String {
    let log = window.get_log().to_string();
    window.set_log("".into());
    log
}

/// Left, top, width and height of what has this name, in the window.
fn place(window: &Links, name: &str) -> (f32, f32, f32, f32) {
    let item = find_named(window, name).expect(name);
    let own = item.geometry();
    let at = item.map_to_window(own.origin);
    (at.x, at.y, own.size.width, own.size.height)
}

fn click_on(window: &Links, name: &str) {
    let (x, y, width, height) = place(window, name);
    click((x + width / 2.0, y + height / 2.0));
}

#[test]
fn pictures_of_a_form_with_links() {
    let window = open(Form::new, 1100, 700);
    for name in ["field-form", "field-form-focus"] {
        for (dark, theme) in [(true, "dark"), (false, "light")] {
            window.global::<Tokens>().set_dark(dark);
            shot(SHOTS, &format!("{name}-{theme}"));
        }
        // The first field, then its link.
        press(Key::Tab);
        press(Key::Tab);
    }
}

#[test]
fn a_click_on_the_link_of_a_field_tells() {
    let window = links();
    for (link, told) in LINKS {
        click_on(&window, link);
        assert_eq!(log(&window), told);
    }
    shot(SHOTS, "field-links");
}

#[test]
fn tab_reaches_the_link_after_its_field_and_enter_follows_it() {
    let window = links();
    // The field, then its link.
    press(Key::Tab);
    press(Key::Tab);
    press(Key::Return);
    press(" ");
    assert_eq!(log(&window), "field;field;");
    // The secret field, its eye, then its link.
    for _ in 0..3 {
        press(Key::Tab);
    }
    press(Key::Return);
    assert_eq!(log(&window), "secret;");
    // Back over the eye into the field.
    press(Key::Backtab);
    press(Key::Backtab);
    press("a");
    assert_eq!(window.get_typed(), "a");
    for _ in 0..4 {
        press(Key::Tab);
    }
    press(Key::Return);
    assert_eq!(log(&window), "note;", "Tab leaves the text box");
    press(Key::Tab);
    press(Key::Return);
    assert_eq!(log(&window), "next;");
}

#[test]
fn the_focus_ring_of_a_link_is_whole() {
    let window = links();
    window.set_help("".into());
    settle();
    press(Key::Tab);
    press(Key::Tab);
    let (x, y, width, height) = place(&window, "Open the site");
    let picture = render();
    let ink = |x: f32, y: f32| {
        let p = picture.as_slice()[y as usize * picture.width() as usize + x as usize];
        [p.r, p.g, p.b] == [0xf6, 0xf3, 0xee]
    };
    // A ring of 2, 2 off the link, on all four sides. The link may stand at half a pixel: look in the middle of it.
    let (middle, centre) = (x + width / 2.0, y + height / 2.0);
    assert!(ink(x - 3.0, centre), "left");
    assert!(ink(x + width + 3.0, centre), "right");
    assert!(ink(middle, y - 3.0), "top");
    assert!(ink(middle, y + height + 3.0), "bottom");
}

#[test]
fn an_error_takes_the_place_of_the_help_and_the_link_stays() {
    let window = links();
    assert!(find_named(&window, "Create a key on the site").is_some());
    window.set_error("The site does not know this key.".into());
    settle();
    assert!(find_named(&window, "Create a key on the site").is_none());
    let (left, top, width, height) = place(&window, "The site does not know this key.");
    let link = place(&window, "Open the site");
    assert!(link.0 >= left + width, "after the error");
    assert!(
        (link.1 + link.3 / 2.0 - top - height / 2.0).abs() <= 1.0,
        "on its line"
    );
    for (link, told) in LINKS {
        click_on(&window, link);
        assert_eq!(log(&window), told);
    }
    shot(SHOTS, "field-links-wrong");
}

#[test]
fn a_link_stands_alone_without_help_and_works_in_a_field_turned_off() {
    let window = links();
    let with_help = place(&window, "Open the site");
    window.set_help("".into());
    settle();
    let alone = place(&window, "Open the site");
    assert_eq!(alone.0, 20.0, "where the field begins");
    assert_eq!(alone.1, with_help.1);
    window.set_turned_on(false);
    settle();
    click_on(&window, "Open the site");
    assert_eq!(log(&window), "field;");
}

#[test]
fn a_long_line_makes_room_for_the_link() {
    const LONG: &str =
        "A line so long that it can't stand beside the link in a field of this width.";
    let window = links();
    let fits = |line: &str| {
        let (left, _, width, height) = place(&window, line);
        let link = place(&window, "Open the site");
        assert!(link.0 >= left + width, "after the line");
        assert!(link.0 + link.2 <= 480.0, "inside the field");
        height
    };
    window.set_help(LONG.into());
    settle();
    let cut = fits(LONG);
    // An error must not lose words: it breaks.
    window.set_error(LONG.into());
    settle();
    shot(SHOTS, "field-links-long");
    let broken = fits(LONG);
    assert!(broken > 1.5 * cut, "{broken} {cut}");
}

#[test]
fn without_a_link_there_is_no_stop_and_no_line() {
    let window = links();
    window.set_linked(false);
    window.set_help("".into());
    settle();
    assert_eq!(window.get_field_height(), 40.0);
    // The field, the secret field.
    press(Key::Tab);
    press(Key::Tab);
    press("a");
    assert_eq!(window.get_typed(), "a");
    // Its eye, the text box, the button.
    for _ in 0..3 {
        press(Key::Tab);
    }
    press(Key::Return);
    assert_eq!(log(&window), "next;");
}

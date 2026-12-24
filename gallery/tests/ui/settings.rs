//! `SettingRow`: the link of a row without a line, and help over several lines (`wrap`).

use nuk::testing::{click, open, render, settle, shot};
use slint::{ComponentHandle as _, Rgb8Pixel};

use crate::SHOTS;

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, PageBody, PageScreen, SettingGroup, SettingRow, Switch, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export { Tokens }

    export component Rows inherits AppWindow {
        in property <string> name: "About";
        in property <string> text;
        in property <string> link;
        in property <string> reason;
        in property <bool> wrap;
        in property <length> right: 40px;
        out property <length> row-y: row.absolute-position.y;
        out property <length> row-height: row.height;
        in-out property <int> clicks;

        VerticalLayout {
            alignment: start;
            padding-top: 100px;
            padding-left: 40px;
            padding-right: root.right;

            row := SettingRow {
                title: root.name;
                text: root.text;
                link: root.link;
                reason: root.reason;
                enabled: root.reason == "";
                wrap: root.wrap;
                link-clicked => { root.clicks += 1; }

                Switch { name: root.name; }
            }
        }
    }

    // As on a page of settings, to look at.
    export component Page inherits AppWindow {
        PageScreen {
            PageBody {
                most: 620px;

                SettingGroup {
                    title: "Files";

                    SettingRow {
                        title: "Keep the originals";
                        text: "Every picture you change is copied first, into a folder beside it. The copies stay until you delete them yourself.";
                        link: "Where they are";
                        wrap: true;

                        Switch { name: "Keep the originals"; checked: true; }
                    }

                    SettingRow {
                        title: "Send to the printer";
                        text: "Prints at once.";
                        enabled: false;
                        reason: "No printer is set up in Windows. Add one in the settings of the computer, then start this app again.";
                        wrap: true;

                        Switch { name: "Send to the printer"; enabled: false; }
                    }

                    SettingRow {
                        title: "Look for updates";
                        text: "You approve every one.";
                        wrap: true;

                        Switch { name: "Look for updates"; checked: true; }
                    }
                }
            }
        }
    }
}

const LONG: &str = "Every picture you change is copied first, into a folder beside it. The copies stay until \
    you delete them yourself, so look there now and then, and throw away what you do not need any more. A second \
    copy of a picture never takes the place of the first one.";

/// Under the name, where the line of help of a row of one line stands.
fn click_link(window: &Rows) -> i32 {
    window.set_clicks(0);
    click((50.0, window.get_row_y() + window.get_row_height() - 21.0));
    window.get_clicks()
}

#[test]
fn the_link_of_a_row_without_a_line_shows_and_works() {
    let window = open(Rows::new, 1100, 700);
    assert_eq!(window.get_row_height(), 36.0);
    window.set_link("What is new".into());
    settle();
    assert_eq!(window.get_row_height(), 60.0, "as high as with a line");
    assert_eq!(click_link(&window), 1);
    // At the left edge, not behind an empty line: its first letter begins where the name of the row does.
    let picture = render();
    let width = picture.width() as usize;
    let first = (window.get_row_y() as usize + 30..window.get_row_y() as usize + 58)
        .filter_map(|y| {
            let row = &picture.as_slice()[y * width..][..200];
            row.iter().position(|p| *p != row[0])
        })
        .min()
        .expect("the words of the link");
    assert!((40..43).contains(&first), "{first}");
    // Wrapping has nothing to wrap here.
    window.set_wrap(true);
    settle();
    assert_eq!(window.get_row_height(), 60.0);
    assert_eq!(click_link(&window), 1);
}

/// The window as it looks, without the pointer on anything.
fn picture() -> Vec<Rgb8Pixel> {
    settle();
    render().as_slice().to_vec()
}

#[test]
fn a_wrapping_row_of_one_line_looks_as_without() {
    let window = open(Rows::new, 1100, 700);
    for (text, reason) in [
        ("You approve every one.", ""),
        ("Line", "Why it is disabled."),
        ("", ""),
    ] {
        window.set_text(text.into());
        window.set_reason(reason.into());
        window.set_wrap(false);
        let (height, without) = (window.get_row_height(), picture());
        window.set_wrap(true);
        let with = picture();
        assert_eq!(window.get_row_height(), height, "{text}");
        assert_eq!(with, without, "{text}");
    }
}

#[test]
fn a_long_line_or_reason_wraps_and_the_row_grows() {
    let window = open(Rows::new, 1100, 700);
    window.set_text(LONG.repeat(2).into());
    settle();
    assert_eq!(window.get_row_height(), 60.0, "cut, as before");

    window.set_wrap(true);
    settle();
    let wide = window.get_row_height();
    assert!(wide > 60.0, "{wide}");
    window.set_right(500.0);
    settle();
    let narrow = window.get_row_height();
    assert!(narrow > wide, "{narrow} {wide}");

    // The link comes under the last line and works, also in a disabled row, whose reason wraps as well.
    window.set_link("Where they are".into());
    settle();
    assert!(window.get_row_height() > narrow);
    assert_eq!(click_link(&window), 1);
    window.set_text("Short.".into());
    window.set_reason(LONG.repeat(2).into());
    settle();
    assert!(window.get_row_height() > narrow);
    assert_eq!(click_link(&window), 1);

    window.set_reason("".into());
    settle();
    assert_eq!(
        window.get_row_height(),
        78.0,
        "one line and the link under it"
    );
}

#[test]
fn pictures_of_wrapping_rows() {
    for (dark, name) in [(true, "dark"), (false, "light")] {
        let window = open(Page::new, 1100, 700);
        window.global::<Tokens>().set_dark(dark);
        shot(SHOTS, &format!("setting-wrap-{name}"));
    }
}

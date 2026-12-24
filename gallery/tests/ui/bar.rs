//! The bar lies over the screens however an app uses it: its `z` must count at the use.

use nuk::testing::{click, open};
use slint::ComponentHandle;

use crate::entry::find_named;

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, Bar, Button, PageScreen } from "../../../crates/nuk/ui/nuk.slint";

    // A bar of the app's own, used without children.
    component OwnBar inherits Bar {
        name: "App";
        places: ["One", "Two"];
    }

    // A screen with something to click that reaches under the bar.
    component Under inherits PageScreen {
        callback clicked();

        Rectangle {
            TouchArea {
                y: -52px;
                clicked => { root.clicked(); }
            }
        }
    }

    export component Plain inherits AppWindow {
        in-out property <string> log;

        Bar {
            name: "App";
            places: ["One", "Two"];
            picked(i) => { root.log += "picked" + i + ";"; }
        }

        Under { clicked => { root.log += "under;"; } }
    }

    export component Filled inherits AppWindow {
        in-out property <string> log;

        Bar {
            name: "App";
            places: ["One", "Two"];
            picked(i) => { root.log += "picked" + i + ";"; }

            Button { text: "Own"; }
        }

        Under { clicked => { root.log += "under;"; } }
    }

    export component Inherited inherits AppWindow {
        in-out property <string> log;

        OwnBar {
            picked(i) => { root.log += "picked" + i + ";"; }
        }

        Under { clicked => { root.log += "under;"; } }
    }
}

/// Clicks the first place of the bar.
fn click_one(window: &impl ComponentHandle) {
    let item = find_named(window, "One").expect("the place");
    let own = item.geometry();
    let at = item.map_to_window(own.origin);
    click((at.x + own.size.width / 2.0, at.y + own.size.height / 2.0));
}

#[test]
fn a_bar_without_children_lies_over_the_screen() {
    let window = open(Plain::new, 1100, 700);
    click_one(&window);
    assert_eq!(window.get_log(), "picked0;");
}

#[test]
fn a_bar_with_children_lies_over_the_screen() {
    let window = open(Filled::new, 1100, 700);
    click_one(&window);
    assert_eq!(window.get_log(), "picked0;");
}

#[test]
fn a_bar_of_the_app_lies_over_the_screen() {
    let window = open(Inherited::new, 1100, 700);
    click_one(&window);
    assert_eq!(window.get_log(), "picked0;");
}

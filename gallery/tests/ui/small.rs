//! `SmallWindow`: the frame of an app, but nothing in it makes the window larger.

use std::{cell::RefCell, rc::Rc};

use nuk::testing::{click, drag, open};
use slint::{
    ComponentHandle, LogicalPosition, Window,
    platform::{PointerEventButton, WindowEvent},
};

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, Bar, Dock, Frame, SmallWindow, StageScreen, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export { Frame, Tokens }

    component Task inherits StageScreen {
        Dock { sheet: true; }
    }

    export component Small inherits SmallWindow {
        Bar { name: "App"; }
        Task { }
    }

    export component Normal inherits AppWindow {
        Bar { name: "App"; }
        Task { }
    }
}

/// What the frame asks for after a double click on the bar, a drag at the left edge, and a click on each place of the
/// three window buttons from the right.
fn asked(window: &Window, frame: Frame, width: f32) -> Vec<&'static str> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let say = |what: &'static str| {
        let told = told.clone();
        move || told.borrow_mut().push(what)
    };
    frame.set_custom(true);
    frame.on_toggle_maximise(say("maximise"));
    frame.on_minimise(say("minimise"));
    frame.on_close(say("close"));
    let resize = say("resize");
    frame.on_resize(move |_| resize());
    nuk::testing::settle();
    // Two clicks of `testing` are too far apart for a double click.
    let (position, button) = (
        LogicalPosition::new(width / 2.0, 26.0),
        PointerEventButton::Left,
    );
    for _ in 0..2 {
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
    nuk::testing::settle();
    drag((2.0, 200.0), (2.0, 240.0));
    for from_right in [22.0, 66.0, 110.0] {
        click((width - from_right, 26.0));
    }
    told.take()
}

#[test]
fn a_small_window_is_only_minimised_and_closed() {
    let small = open(Small::new, 560, 420);
    assert_eq!(
        asked(small.window(), small.global(), 560.0),
        ["close", "minimise"]
    );
    assert!(small.global::<Tokens>().get_small());
}

#[test]
fn the_window_of_an_app_keeps_all_of_its_frame() {
    let normal = open(Normal::new, 900, 600);
    assert_eq!(
        asked(normal.window(), normal.global(), 900.0),
        ["maximise", "resize", "close", "maximise", "minimise"]
    );
    assert!(!normal.global::<Tokens>().get_small());
}

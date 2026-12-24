//! A screen has its new height in the step in which the window changes its own.

use i_slint_core::{item_tree::ItemTreeRc, layout::Orientation, window::WindowInner};
use nuk::testing::{open, press, resize, settle};
use slint::{ComponentHandle as _, ModelRc, platform::Key};

slint::slint! {
    #[edition = "1.19"]

    import { AppWindow, Button, Notice, PageBody, PageScreen, StageScreen, Tokens } from "../../../crates/nuk/ui/nuk.slint";

    export { Notice, Tokens }

    component Rows inherits PageBody {
        for i in 30: Button { text: "Row " + i; }
    }

    component Page inherits PageScreen {
        in-out property <length> at;

        Rows { content-y <=> root.at; }
    }

    component Stage inherits StageScreen {
        in-out property <length> at;

        Rows {
            y: root.stage-top;
            height: root.stage-height;
            content-y <=> root.at;
        }
    }

    export component Sizes inherits AppWindow {
        in property <bool> stage;
        // The app binds the height of the screen itself.
        in property <bool> own;
        in property <[Notice]> bands;
        in-out property <length> at;

        notices: root.bands;

        if !root.stage && !root.own: Page { at <=> root.at; }
        if !root.stage && root.own: Page {
            height: root.height - self.y;
            at <=> root.at;
        }
        if root.stage && !root.own: Stage { at <=> root.at; }
        if root.stage && root.own: Stage {
            height: root.height - self.y;
            at <=> root.at;
        }
    }
}

fn bands(window: &Sizes, count: usize) {
    let notice = Notice {
        text: "Version 2 is ready.".into(),
        action: "Install".into(),
        ..Default::default()
    };
    window.set_bands(ModelRc::from(vec![notice; count].as_slice()));
}

/// Where a long page is scrolled to, with a control near its end focused, after each change of the room it has.
fn places(stage: bool, own: bool) -> Vec<f32> {
    let window = open(Sizes::new, 1100, 700);
    window.set_stage(stage);
    window.set_own(own);
    settle();
    for _ in 0..28 {
        press(Key::Tab);
    }
    let mut at = vec![window.get_at()];
    for (width, height) in [(900, 600), (1100, 700)] {
        resize(width, height);
        settle();
        at.push(window.get_at());
    }
    for count in [2, 0] {
        bands(&window, count);
        settle();
        at.push(window.get_at());
    }
    bands(&window, 2);
    settle();
    for (width, height) in [(900, 600), (1100, 700)] {
        resize(width, height);
        settle();
        at.push(window.get_at());
    }
    at
}

#[test]
fn a_resized_screen_ends_where_one_with_its_height_bound_in_the_app_does() {
    for stage in [false, true] {
        let bound = places(stage, true);
        assert!(bound[0] < 0.0 && bound[1] < bound[0], "{stage}: {bound:?}");
        assert_eq!(places(stage, false), bound, "stage: {stage}");
    }
}

/// What winit is told: the least, the most and the preferred size. A `height` bound on the window would fix it.
#[test]
fn the_window_can_still_be_resized() {
    let window = open(Sizes::new, 1100, 700);
    bands(&window, 2);
    settle();
    let root = WindowInner::from_pub(window.window()).component();
    let root = ItemTreeRc::borrow_pin(&root);
    for (orientation, least, preferred) in [
        (Orientation::Horizontal, 900.0, 1100.0),
        (Orientation::Vertical, 600.0, 700.0),
    ] {
        let info = root.as_ref().layout_info(orientation);
        assert_eq!((info.min, info.preferred), (least, preferred));
        assert!(info.max > 100_000.0, "{}", info.max);
    }
}

/// The screen has its new height in the step of the resize, so the focused control is in view at once. The sizes in
/// `Tokens` come one step later, as that control was brought into view against them.
#[test]
fn a_resize_brings_the_focused_control_into_the_new_height_before_the_sizes_change() {
    let window = open(Sizes::new, 1100, 700);
    let tokens = window.global::<Tokens>();
    for _ in 0..28 {
        press(Key::Tab);
    }
    let before = window.get_at();
    // No `settle`: a `changed` handler would not have run yet.
    resize(900, 600);
    assert!(window.get_at() < before, "{before} {}", window.get_at());
    assert!(!tokens.get_narrow() && !tokens.get_low());
    settle();
    let room = (tokens.get_window_width(), tokens.get_window_height());
    assert_eq!(room, (900.0, 600.0));
    assert!(tokens.get_narrow() && tokens.get_low());
    for (count, height) in [(2, 112.0), (0, 0.0)] {
        bands(&window, count);
        settle();
        assert_eq!(tokens.get_notices_height(), height);
    }
}

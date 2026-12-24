//! `nuk::look`, and the reader that writes it from the `.slint` files.

#[path = "../build/look.rs"]
mod reader;

use std::time::Duration;

use nuk::look::{self, icons};

const TOKENS: &str = r#"
// A comment.
import "fonts/A.ttf";
export global Tokens {
    in-out property <bool> dark: true;
    out property <color> ink: root.dark ? #010203 : #04050607; // after a token
    out property <color> edge: #080910;
    out property <string> font: "A Font";
    out property <length> text-h1: root.low ? 36px : 44px;
    out property <length> text-h2: 24px;
    out property <length> track-h2: root.text-h2 * -0.5;
    out property <int> weight-text: 400;
    out property <duration> dur-fast: root.reduced-motion ? 0ms : 120ms;
}
export global Curve {
    out property <easing> ease-out: cubic-bezier(0.25, 1, 0.5, 1);
}
"#;

const ICONS: &str = r#"
export component Icon inherits Path {
    in property <length> size: 18px;
    in property <float> weight: 1.5;
    viewbox-width: 24;
}
export global Icons {
    // Two lines.
    out property <string> two-lines: "M0 0h1";
}
"#;

#[test]
fn every_kind_of_value_is_read() {
    let source = reader::generate(TOKENS, ICONS).unwrap();
    for expected in [
        "#[non_exhaustive]\npub struct Colours {",
        "pub ink: Colour,",
        "ink: [1, 2, 3, 255],",
        "ink: [4, 5, 6, 7],",
        "edge: [8, 9, 16, 255],",
        r#"pub const FONT_FAMILY: &str = "A Font";"#,
        "pub const TEXT_H2: f32 = 24.0;",
        "pub const TRACK_H2: f32 = -12.0;",
        "pub const WEIGHT_TEXT: u16 = 400;",
        "pub const DUR_FAST: std::time::Duration = std::time::Duration::from_millis(120);",
        "pub const EASE_OUT: [f32; 4] = [0.25, 1.0, 0.5, 1.0];",
        "pub const VIEW_BOX: f32 = 24.0;",
        "pub const WEIGHT: f32 = 1.5;",
        "pub const SIZE: f32 = 18.0;",
        r#"pub const TWO_LINES: &str = "M0 0h1";"#,
    ] {
        assert!(source.contains(expected), "no `{expected}` in\n{source}");
    }
    assert!(!source.contains("TEXT_H1"), "left out on purpose");
}

#[test]
fn what_cannot_be_read_is_an_error() {
    let token = "out property <int> weight-text: 400;";
    for line in [
        "out property <length> new: root.narrow ? 1px : 2px;",
        "out property <length> new: root.head * 2;",
        "out property <color> new: red;",
        "out property <color> new: #12345;",
        "out property <float> new: 1.0;",
        "out property <length> new: 1px; out property <length> more: 2px;",
        "in-out property <length> new: 1px;",
        "callback new();",
    ] {
        let tokens = TOKENS.replace(token, line);
        let error = reader::generate(&tokens, ICONS).unwrap_err();
        assert!(error.contains(line), "`{line}` gave: {error}");
    }
    for (icons, expected) in [
        (ICONS.replace(r#""M0 0h1""#, "root.other"), "root.other"),
        (
            ICONS.replace("export global Icons", "export global Others"),
            "Others",
        ),
        (ICONS.replace("viewbox-width: 24;", ""), "viewbox-width"),
    ] {
        let error = reader::generate(TOKENS, &icons).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn the_kit_has_its_look() {
    assert_ne!(look::DARK.page, look::LIGHT.page);
    assert_eq!(look::FONT[..4], [0, 1, 0, 0], "a TrueType file");
    assert!(icons::CHECK.starts_with('M'));
    assert!(look::DUR_FAST > Duration::ZERO);
}

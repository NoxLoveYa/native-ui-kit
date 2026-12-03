//! Colour helpers for `ColorField` (`ui/color-field.slint`): hex text, the OBS integer, and [`color_glue!`].
//!
//! Slint cannot slice a string, so hex *entry* is parsed here and handed to the widget through the `KitColorText` global
//! (wired by [`color_glue!`]); hex *display* is pure Slint. Always compiled, no dependency: the functions are dropped by
//! the linker when an app does not call them.

/// The value of one ASCII hex digit.
fn digit(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        _ => b - b'A' + 10,
    }
}

/// Hex text → colour: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, the `#` optional, surrounding white space ignored,
/// case-insensitive. The alpha forms (`#rgba`, `#rrggbbaa`) only when `allow_alpha`; anything else (`#12`, `red`,
/// `#gggggg`, an inner space) is `None`.
///
/// ```
/// use nuk::color::parse_hex;
/// let c = parse_hex(" #FF8800 ", false).unwrap();
/// assert_eq!((c.red(), c.green(), c.blue(), c.alpha()), (255, 136, 0, 255));
/// assert!(parse_hex("#ff880080", false).is_none());
/// ```
pub fn parse_hex(text: &str, allow_alpha: bool) -> Option<slint::Color> {
    let t = text.trim();
    let t = t.strip_prefix('#').unwrap_or(t).as_bytes();
    if !t.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let (r, g, b, a) = match t.len() {
        3 => (digit(t[0]) * 17, digit(t[1]) * 17, digit(t[2]) * 17, 255),
        4 if allow_alpha => (digit(t[0]) * 17, digit(t[1]) * 17, digit(t[2]) * 17, digit(t[3]) * 17),
        6 => (digit(t[0]) << 4 | digit(t[1]), digit(t[2]) << 4 | digit(t[3]), digit(t[4]) << 4 | digit(t[5]), 255),
        8 if allow_alpha => (
            digit(t[0]) << 4 | digit(t[1]),
            digit(t[2]) << 4 | digit(t[3]),
            digit(t[4]) << 4 | digit(t[5]),
            digit(t[6]) << 4 | digit(t[7]),
        ),
        _ => return None,
    };
    Some(slint::Color::from_argb_u8(a, r, g, b))
}

/// Lowercase `#rrggbb`; `#rrggbbaa` only when `with_alpha` and the alpha is not 255.
///
/// ```
/// use nuk::color::to_hex;
/// let c = slint::Color::from_argb_u8(0x80, 0x2e, 0xe6, 0xd6);
/// assert_eq!(to_hex(c, true), "#2ee6d680");
/// assert_eq!(to_hex(c, false), "#2ee6d6");
/// ```
pub fn to_hex(c: slint::Color, with_alpha: bool) -> String {
    if with_alpha && c.alpha() != 255 {
        format!("#{:02x}{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue(), c.alpha())
    } else {
        format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
    }
}

/// Better-Cam / OBS `0xAABBGGRR` → colour.
pub fn from_obs_abgr(v: u32) -> slint::Color {
    slint::Color::from_argb_u8((v >> 24) as u8, v as u8, (v >> 8) as u8, (v >> 16) as u8)
}

/// Colour → Better-Cam / OBS `0xAABBGGRR`.
pub fn to_obs_abgr(c: slint::Color) -> u32 {
    u32::from(c.alpha()) << 24 | u32::from(c.blue()) << 16 | u32::from(c.green()) << 8 | u32::from(c.red())
}

/// Implemented by [`color_glue!`] for a window type; the app calls it once per window.
pub trait ColorTarget {
    /// Wire `KitColorText.parse` of this window to [`parse_hex`].
    fn wire_color(&self);
}

/// Connect `KitColorText` (exported by the app's main `.slint` file from `@nuk/color-field.slint`, together with
/// `KitColorParse`) of a window type to [`parse_hex`]. Call it in the module that holds the generated code:
///
/// ```ignore
/// mod ui { slint::include_modules!(); nuk::color_glue!(AppWindow); }
/// use nuk::color::ColorTarget;
/// ui.wire_color();
/// ```
///
/// Without `wire_color()` every typed hex is refused; the swatch, the picker and the presets still work.
#[macro_export]
macro_rules! color_glue {
    ($ui:path) => {
        impl $crate::color::ColorTarget for $ui {
            fn wire_color(&self) {
                <$ui as $crate::__private::slint::ComponentHandle>::global::<KitColorText>(self).on_parse(|text, alpha| {
                    match $crate::color::parse_hex(text.as_str(), alpha) {
                        ::core::option::Option::Some(value) => KitColorParse { ok: true, value },
                        ::core::option::Option::None => {
                            KitColorParse { ok: false, value: $crate::__private::slint::Color::default() }
                        }
                    }
                });
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(c: slint::Color) -> (u8, u8, u8, u8) {
        (c.red(), c.green(), c.blue(), c.alpha())
    }

    /// K1: the four forms, the optional `#`, case, white space, the alpha forms only on request, and what is refused.
    #[test]
    fn k1_parse_hex_forms_and_refusals() {
        for (text, want) in [
            ("#ff8800", (255, 136, 0, 255)),
            ("ff8800", (255, 136, 0, 255)),
            ("#FF8800", (255, 136, 0, 255)),
            ("  #Ff8800\t", (255, 136, 0, 255)),
            ("#f80", (255, 136, 0, 255)),
            ("f80", (255, 136, 0, 255)),
            ("#000", (0, 0, 0, 255)),
            ("#fff", (255, 255, 255, 255)),
        ] {
            assert_eq!(parse_hex(text, false).map(rgba), Some(want), "{text:?} without alpha");
            assert_eq!(parse_hex(text, true).map(rgba), Some(want), "{text:?} with alpha");
        }
        for (text, want) in [
            ("#ff880080", (255, 136, 0, 128)),
            ("ff880080", (255, 136, 0, 128)),
            ("#FF8800FF", (255, 136, 0, 255)),
            ("#f808", (255, 136, 0, 136)),
            ("f808", (255, 136, 0, 136)),
            ("#00000000", (0, 0, 0, 0)),
        ] {
            assert_eq!(parse_hex(text, true).map(rgba), Some(want), "{text:?} with alpha");
            assert_eq!(parse_hex(text, false), None, "{text:?} is an alpha form: refused without allow_alpha");
        }
        for text in ["", "#", "#1", "#12", "#12345", "#1234567", "#123456789", "red", "#gggggg", "#ff 88 00", "##ff8800", "#ff8800;", "0xff8800", "#ff88é0", "#ｆｆ8800"] {
            assert_eq!(parse_hex(text, true), None, "{text:?} must be refused");
            assert_eq!(parse_hex(text, false), None, "{text:?} must be refused");
        }
    }

    /// K1: `to_hex` is lowercase, with the alpha only when asked and not opaque; it round-trips through `parse_hex`.
    #[test]
    fn k1_to_hex_round_trips() {
        let c = slint::Color::from_argb_u8(0x80, 0x2e, 0xe6, 0xd6);
        assert_eq!(to_hex(c, true), "#2ee6d680");
        assert_eq!(to_hex(c, false), "#2ee6d6");
        let opaque = slint::Color::from_rgb_u8(0xab, 0xcd, 0xef);
        assert_eq!(to_hex(opaque, true), "#abcdef", "an opaque colour has no alpha digits");
        assert_eq!(to_hex(slint::Color::from_argb_u8(0, 0, 0, 0), true), "#00000000");
        for (r, g, b, a) in [(0, 0, 0, 255), (255, 255, 255, 255), (1, 2, 3, 4), (254, 128, 7, 0), (46, 230, 214, 31)] {
            let c = slint::Color::from_argb_u8(a, r, g, b);
            assert_eq!(parse_hex(&to_hex(c, true), true).map(rgba), Some((r, g, b, a)), "{r},{g},{b},{a}");
            assert_eq!(parse_hex(&to_hex(c, false), false).map(rgba), Some((r, g, b, 255)), "{r},{g},{b} without alpha");
        }
    }

    /// K1: the OBS integer is `0xAABBGGRR` and round-trips; it is not the hex order.
    #[test]
    fn k1_obs_abgr_round_trips() {
        let c = from_obs_abgr(0x80_33_22_11);
        assert_eq!(rgba(c), (0x11, 0x22, 0x33, 0x80), "red is the low byte, alpha the high one");
        assert_eq!(to_obs_abgr(slint::Color::from_argb_u8(0x80, 0x11, 0x22, 0x33)), 0x80_33_22_11);
        assert_eq!(to_obs_abgr(slint::Color::from_rgb_u8(255, 0, 0)), 0xff_00_00_ff, "opaque red");
        for v in [0u32, 0xffff_ffff, 0xff00_0000, 0x0000_00ff, 0x1234_5678, 0xdead_beef] {
            assert_eq!(to_obs_abgr(from_obs_abgr(v)), v, "{v:#010x}");
        }
        assert_eq!(to_hex(from_obs_abgr(0xff_00_80_ff), true), "#ff8000", "OBS 0xFF0080FF is opaque #ff8000");
    }
}

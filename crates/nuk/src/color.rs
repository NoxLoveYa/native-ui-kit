//! Colour helpers for `ColorField` (`ui/color-field.slint`): hex text, the OBS integer, and [`color_glue!`].
//!
//! STUB (Phase 4 WP1): the signatures and the macro are final, the bodies are placeholders. WP2 replaces them
//! (tests K1). Always compiled, no dependency.
#![allow(missing_docs)]

/// Hex text → colour: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, the `#` optional, trimmed, case-insensitive.
/// The alpha forms only when `allow_alpha`.
pub fn parse_hex(text: &str, allow_alpha: bool) -> Option<slint::Color> {
    let _ = (text, allow_alpha);
    None
}

/// Lowercase `#rrggbb`; `#rrggbbaa` only when `with_alpha` and the alpha is not 255.
pub fn to_hex(c: slint::Color, with_alpha: bool) -> String {
    let _ = (c, with_alpha);
    String::new()
}

/// Better-Cam / OBS `0xAABBGGRR` → colour.
pub fn from_obs_abgr(v: u32) -> slint::Color {
    let _ = v;
    slint::Color::default()
}

/// Colour → Better-Cam / OBS `0xAABBGGRR`.
pub fn to_obs_abgr(c: slint::Color) -> u32 {
    let _ = c;
    0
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

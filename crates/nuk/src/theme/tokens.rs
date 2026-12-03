//! Token types: the file form ([`KitTokens`]) and the render form ([`SlintKit`]).
//!
//! The file form has every key, including the Rust-only ones (`window-backdrop`, `glass.quality`,
//! `glass.legibility`, `glass.lens`). The render form mirrors `ui/tokens.slint` and has only what widgets read.
//! Colours in the render form are `slint::Color`.

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};
use std::fmt;

/// 8-bit sRGB colour with alpha. Deserializes from `"#rgb"`, `"#rgba"`, `"#rrggbb"` or `"#rrggbbaa"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha (255 = opaque).
    pub a: u8,
}

impl Rgba {
    /// Convert to a Slint colour.
    pub fn to_slint(self) -> slint::Color {
        slint::Color::from_argb_u8(self.a, self.r, self.g, self.b)
    }

    /// Parse `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` (case-insensitive).
    pub fn parse(s: &str) -> Option<Rgba> {
        let hex = s.strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let nib = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok();
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        match hex.len() {
            3 | 4 => Some(Rgba {
                r: nib(0)? * 17,
                g: nib(1)? * 17,
                b: nib(2)? * 17,
                a: if hex.len() == 4 { nib(3)? * 17 } else { 255 },
            }),
            6 | 8 => Some(Rgba {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: if hex.len() == 8 { byte(6)? } else { 255 },
            }),
            _ => None,
        }
    }

    /// Canonical lowercase `#rrggbbaa`.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Rgba;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a colour string such as \"#rrggbb\" or \"#rrggbbaa\"")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Rgba, E> {
                Rgba::parse(v).ok_or_else(|| E::custom(format!("invalid colour `{v}`")))
            }
        }
        d.deserialize_str(V)
    }
}

// ---------------------------------------------------------------------------------------------
// Groups shared by both forms (no colours inside, so the same type serves file and render form).
// ---------------------------------------------------------------------------------------------

/// Corner radii.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Radius {
    /// Controls.
    pub control: f32,
    /// Surfaces (cards, glass).
    pub surface: f32,
    /// Inner elements.
    pub inner: f32,
    /// Capsule buttons.
    pub pill: bool,
}

/// Spacing scale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Space {
    pub xxs: f32,
    pub xs: f32,
    pub s: f32,
    pub m: f32,
    pub l: f32,
    pub xl: f32,
    pub xxl: f32,
}

/// Control sizes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Size {
    pub control: f32,
    pub control_small: f32,
    pub row: f32,
    pub titlebar: f32,
    pub caption_button: f32,
    pub icon: f32,
    pub icon_small: f32,
}

/// Typography.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Font {
    pub family: String,
    pub caption: f32,
    pub small: f32,
    pub body: f32,
    pub title: f32,
    pub display: f32,
    pub weight_regular: i32,
    pub weight_medium: i32,
    pub weight_semibold: i32,
    pub label_tracking: f32,
}

/// Animation durations in milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Motion {
    pub fast: i64,
    pub normal: i64,
    pub slow: i64,
}

/// Keyboard focus ring.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct FocusRing {
    pub width: f32,
    pub offset: f32,
}

// ---------------------------------------------------------------------------------------------
// File form.
// ---------------------------------------------------------------------------------------------

/// Window backdrop material (read by `nuk-shell`'s chrome). Rust-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowBackdrop {
    /// Mica.
    Mica,
    /// Mica Alt (tabbed).
    MicaAlt,
    /// Acrylic.
    Acrylic,
    /// No system backdrop.
    None,
}

/// Glass quality ladder step. Rust-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlassQuality {
    /// Everything on.
    Full,
    /// Cheaper layers.
    Reduced,
    /// Flat fills.
    Off,
}

/// What the legibility floor does when text contrast is too low. Rust-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LegibilityMode {
    /// Raise tint opacity until the floor holds.
    Enforce,
    /// Only report.
    Warn,
}

/// Legibility inputs (resolver input, Phase 3/4). Rust-only.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Legibility {
    /// Worst-case backdrop colour behind glass.
    pub backdrop: Rgba,
    /// Behaviour below the floor.
    pub mode: LegibilityMode,
}

/// Gradient rim of a glass surface.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Rim {
    pub width: f32,
    pub inner: Rgba,
    pub mid: Rgba,
    pub end: Rgba,
    pub outer: Rgba,
}

/// Specular highlight ring.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Specular {
    pub intensity: f32,
    pub angle: f32,
    pub spread: f32,
    pub back: f32,
    pub color: Rgba,
}

/// Lens parameters for a later refraction backend. Rust-only.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Lens {
    pub refraction: f32,
    pub depth: f32,
    pub fringe: f32,
}

/// Drop shadow or glow.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Shadow {
    pub color: Rgba,
    pub blur: f32,
    pub offset_y: f32,
    pub spread: f32,
}

/// One glass material level, complete after normalization.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Level {
    pub blur: f32,
    pub tint: Rgba,
    pub sheen: f32,
    pub rim: Rim,
    pub specular: Specular,
    pub shadow: Shadow,
    pub glow: Shadow,
}

/// The five glass levels.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Levels {
    pub regular: Level,
    pub thick: Level,
    pub lite: Level,
    pub clear: Level,
    pub solid: Level,
}

/// Glass tokens (file form).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct GlassTokens {
    /// Quality step. Rust-only.
    pub quality: GlassQuality,
    /// Legibility inputs. Rust-only.
    pub legibility: Legibility,
    /// Grain strength.
    pub noise: f32,
    /// Default rim (levels merge their overrides over it).
    pub rim: Rim,
    /// Default specular.
    pub specular: Specular,
    /// Lens parameters. Rust-only.
    pub lens: Lens,
    /// Default shadow.
    pub shadow: Shadow,
    /// Default glow.
    pub glow: Shadow,
    /// Scrim behind modal surfaces.
    pub scrim: Rgba,
    /// The five levels.
    pub levels: Levels,
}

/// File form: every key, after merge and normalize. Deserialize only.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct KitTokens {
    pub bg: Rgba,
    pub surface: Rgba,
    pub line: Rgba,
    pub line_strong: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub faint: Rgba,
    pub text_on_glass: Rgba,
    pub dim_on_glass: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub on_accent: Rgba,
    pub danger: Rgba,
    pub warn: Rgba,
    pub focus: Rgba,
    pub fill_hover: Rgba,
    pub fill_pressed: Rgba,
    pub scrollbar_thumb: Rgba,
    pub scrollbar_thumb_hover: Rgba,
    pub track: Rgba,
    pub field: Rgba,
    pub on_danger: Rgba,
    pub thumb: Rgba,
    pub radius: Radius,
    pub space: Space,
    pub size: Size,
    pub font: Font,
    pub motion: Motion,
    pub focus_ring: FocusRing,
    /// Window backdrop. Rust-only.
    pub window_backdrop: WindowBackdrop,
    pub glass: GlassTokens,
}

// ---------------------------------------------------------------------------------------------
// Render form: the mirror of tokens.slint. Serialize only.
// ---------------------------------------------------------------------------------------------

macro_rules! render_struct {
    ($(#[$m:meta])* $name:ident { $($f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Serialize)]
        #[serde(rename_all = "kebab-case")]
        #[allow(missing_docs)]
        pub struct $name { $(pub $f: $t),* }
    };
}

render_struct!(
    /// Render form of [`Shadow`].
    SlintShadow { color: slint::Color, blur: f32, offset_y: f32, spread: f32 }
);
render_struct!(
    /// Render form of [`Rim`].
    SlintRim { width: f32, inner: slint::Color, mid: slint::Color, end: slint::Color, outer: slint::Color }
);
render_struct!(
    /// Render form of [`Specular`].
    SlintSpecular { intensity: f32, angle: f32, spread: f32, back: f32, color: slint::Color }
);
render_struct!(
    /// Render form of [`Level`].
    SlintGlassLevel {
        blur: f32, tint: slint::Color, sheen: f32,
        rim: SlintRim, specular: SlintSpecular, shadow: SlintShadow, glow: SlintShadow,
    }
);
render_struct!(
    /// Render form of the glass tokens.
    SlintGlass {
        noise: f32, scrim: slint::Color,
        regular: SlintGlassLevel, thick: SlintGlassLevel, lite: SlintGlassLevel,
        clear: SlintGlassLevel, solid: SlintGlassLevel,
    }
);
render_struct!(
    /// Render form, the mirror of `tokens.slint`'s `KitTokens`.
    SlintKit {
        bg: slint::Color, surface: slint::Color, line: slint::Color, line_strong: slint::Color,
        text: slint::Color, dim: slint::Color, faint: slint::Color,
        text_on_glass: slint::Color, dim_on_glass: slint::Color,
        accent: slint::Color, accent_soft: slint::Color, on_accent: slint::Color,
        danger: slint::Color, warn: slint::Color, focus: slint::Color,
        fill_hover: slint::Color, fill_pressed: slint::Color,
        scrollbar_thumb: slint::Color, scrollbar_thumb_hover: slint::Color,
        track: slint::Color, field: slint::Color, on_danger: slint::Color, thumb: slint::Color,
        radius: Radius, space: Space, size: Size, font: Font, motion: Motion,
        focus_ring: FocusRing, glass: SlintGlass,
    }
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_parse() {
        assert_eq!(Rgba::parse("#fff"), Some(Rgba { r: 255, g: 255, b: 255, a: 255 }));
        assert_eq!(Rgba::parse("#1234"), Some(Rgba { r: 0x11, g: 0x22, b: 0x33, a: 0x44 }));
        assert_eq!(Rgba::parse("#0B0E12"), Some(Rgba { r: 0x0b, g: 0x0e, b: 0x12, a: 255 }));
        assert_eq!(Rgba::parse("#0b0e1266"), Some(Rgba { r: 0x0b, g: 0x0e, b: 0x12, a: 0x66 }));
        assert_eq!(Rgba::parse("#12"), None);
        assert_eq!(Rgba::parse("red"), None);
        assert_eq!(Rgba::parse("#gggggg"), None);
        assert_eq!(Rgba::parse("#12345"), None);
        assert_eq!(Rgba::parse(""), None);
        assert_eq!(Rgba::parse("#+12345"), None);
        assert_eq!(Rgba::parse("#ééé"), None);
        assert_eq!(Rgba { r: 1, g: 2, b: 3, a: 4 }.to_hex(), "#01020304");
    }
}

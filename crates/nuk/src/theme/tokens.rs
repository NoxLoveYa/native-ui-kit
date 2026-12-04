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
    /// Controls: the rounded rectangle of a regular (28 px) control; other heights scale from it.
    pub control: f32,
    /// Inner elements (rows) and the floor of concentric radii.
    pub inner: f32,
    /// Grouped sections: form sections, cards, banners.
    pub group: f32,
    /// Floating surfaces: popovers, menus, select lists, the toast panel.
    pub surface: f32,
    /// Sheets and alerts.
    pub sheet: f32,
    /// A control at least this tall is a capsule (replaces v1's `pill`: 0 = every control, 999 = none).
    pub capsule_from: f32,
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

/// Control sizes: HIG macOS control sizes (mini 20, small 24, regular 28, large 34, extra large 44).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Size {
    pub control_mini: f32,
    pub control_small: f32,
    pub control: f32,
    pub control_large: f32,
    pub control_xl: f32,
    pub row: f32,
    pub form_row: f32,
    pub titlebar: f32,
    pub caption_button: f32,
    pub sidebar: f32,
    pub icon: f32,
    pub icon_small: f32,
    pub icon_large: f32,
}

/// Typography: the sizes are the HIG macOS text styles (`title1` is Title 1, `subheadline` is Subheadline ...), the
/// weights are CSS weights, `leading` / `leading-loose` are Slint `line-height-factor`s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Font {
    pub family: String,
    pub footnote: f32,
    pub subheadline: f32,
    pub callout: f32,
    pub body: f32,
    pub title3: f32,
    pub title2: f32,
    pub title1: f32,
    pub large_title: f32,
    pub weight_regular: i32,
    pub weight_medium: i32,
    pub weight_semibold: i32,
    pub weight_bold: i32,
    pub leading: f32,
    pub leading_loose: f32,
}

/// Render form of [`Font`]: the same keys, plus the text-size factor that content text multiplies its size by.
/// Not a theme-file key: it comes from the system's text size ([`SystemOverrides::text_scale_percent`](super::SystemOverrides)).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub struct SlintFont {
    pub family: String,
    pub footnote: f32,
    pub subheadline: f32,
    pub callout: f32,
    pub body: f32,
    pub title3: f32,
    pub title2: f32,
    pub title1: f32,
    pub large_title: f32,
    pub weight_regular: i32,
    pub weight_medium: i32,
    pub weight_semibold: i32,
    pub weight_bold: i32,
    pub leading: f32,
    pub leading_loose: f32,
    /// 1.0 at the system's default text size, up to 2.0 (HIG's 200 %).
    pub scale: f32,
}

/// Animation durations in milliseconds, and whether spatial moves overshoot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Motion {
    pub fast: i64,
    pub normal: i64,
    pub slow: i64,
    pub spring: bool,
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
    /// Height of the scroll-edge fade under a bar; 0 draws a hard 1 px separator instead.
    pub scroll_edge: f32,
    /// The five levels.
    pub levels: Levels,
}

/// File form: every key, after merge and normalize. Deserialize only.
///
/// Colour names are the HIG colour roles (phase-hig-redesign.md §6.2): `label` is the primary text, `label-secondary`
/// the secondary text and so on. Theme files of schema version 1 used other names for most of them; the loader maps
/// them (see `parse::V1_RENAMES`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct KitTokens {
    // Backgrounds and fills.
    pub window_background: Rgba,
    pub grouped_background: Rgba,
    pub fill: Rgba,
    pub fill_hover: Rgba,
    pub fill_pressed: Rgba,
    pub selected_content_background: Rgba,
    pub text_background: Rgba,
    pub track: Rgba,
    pub thumb: Rgba,
    pub knob: Rgba,
    // Lines.
    pub separator: Rgba,
    pub border: Rgba,
    // Labels.
    pub label: Rgba,
    pub label_secondary: Rgba,
    pub label_tertiary: Rgba,
    pub label_on_glass: Rgba,
    pub label_secondary_on_glass: Rgba,
    // Accent and state.
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub on_accent: Rgba,
    pub system_red: Rgba,
    pub on_system_red: Rgba,
    pub system_orange: Rgba,
    pub system_green: Rgba,
    pub focus_indicator: Rgba,
    pub scrollbar_thumb: Rgba,
    pub scrollbar_thumb_hover: Rgba,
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
    /// Render form of the glass tokens. `scroll_edge` is the effective fade height (0 = a hard line: the theme says so,
    /// or the window material is Acrylic, which has no stable colour to fade to), `page` the opaque colour the fade
    /// starts from (resolver output, not a theme key).
    SlintGlass {
        noise: f32, scrim: slint::Color, scroll_edge: f32, page: slint::Color,
        regular: SlintGlassLevel, thick: SlintGlassLevel, lite: SlintGlassLevel,
        clear: SlintGlassLevel, solid: SlintGlassLevel,
    }
);
render_struct!(
    /// Render form, the mirror of `tokens.slint`'s `KitTokens`.
    SlintKit {
        window_background: slint::Color, grouped_background: slint::Color, fill: slint::Color,
        fill_hover: slint::Color, fill_pressed: slint::Color, selected_content_background: slint::Color,
        text_background: slint::Color, track: slint::Color, thumb: slint::Color, knob: slint::Color,
        separator: slint::Color, border: slint::Color,
        label: slint::Color, label_secondary: slint::Color, label_tertiary: slint::Color,
        label_on_glass: slint::Color, label_secondary_on_glass: slint::Color,
        accent: slint::Color, accent_soft: slint::Color, on_accent: slint::Color,
        system_red: slint::Color, on_system_red: slint::Color, system_orange: slint::Color, system_green: slint::Color,
        focus_indicator: slint::Color,
        scrollbar_thumb: slint::Color, scrollbar_thumb_hover: slint::Color,
        radius: Radius, space: Space, size: Size, font: SlintFont, motion: Motion,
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

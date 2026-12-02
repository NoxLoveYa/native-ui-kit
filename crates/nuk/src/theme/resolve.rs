//! `KitTokens` (file form) + system overrides → `SlintKit` (render form).
//!
//! Phase 2: copies values and flattens the glass levels. The legibility floor, the quality ladder and the
//! system overrides (liquid-glass §4) come in Phase 3/4.

use super::tokens::{
    GlassTokens, KitTokens, Level, Rgba, Rim, Shadow, Specular, SlintGlass, SlintGlassLevel, SlintKit, SlintRim, SlintShadow, SlintSpecular,
    WindowBackdrop,
};
use super::Mode;

/// The OS accessibility and appearance state that may change the look. In Phase 2 it has no effect.
///
/// Defaults describe a normal desktop: transparency on, high contrast off, animations on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemOverrides {
    /// The OS transparency effects setting.
    pub transparency: bool,
    /// The OS high contrast mode.
    pub high_contrast: bool,
    /// The OS animation setting.
    pub animations: bool,
}

impl Default for SystemOverrides {
    fn default() -> Self {
        SystemOverrides { transparency: true, high_contrast: false, animations: true }
    }
}

/// The result of [`resolve`].
#[derive(Clone, Debug)]
pub struct Resolved {
    /// What `tokens.slint`'s `KitTokens` is built from.
    pub slint: SlintKit,
    /// The window backdrop (Rust-only token, read by `nuk-shell`).
    pub backdrop: WindowBackdrop,
    /// The theme's mode.
    pub mode: Mode,
}

fn c(x: Rgba) -> slint::Color {
    x.to_slint()
}

fn shadow(s: Shadow) -> SlintShadow {
    let Shadow { color, blur, offset_y, spread } = s;
    SlintShadow { color: c(color), blur, offset_y, spread }
}

fn level(l: Level) -> SlintGlassLevel {
    let Level { blur, tint, sheen, rim, specular, shadow: sh, glow } = l;
    let Rim { width, inner, mid, end, outer } = rim;
    let Specular { intensity, angle, spread, back, color } = specular;
    SlintGlassLevel {
        blur,
        tint: c(tint),
        sheen,
        rim: SlintRim { width, inner: c(inner), mid: c(mid), end: c(end), outer: c(outer) },
        specular: SlintSpecular { intensity, angle, spread, back, color: c(color) },
        shadow: shadow(sh),
        glow: shadow(glow),
    }
}

/// Build the render form. Exhaustive destructuring of the file form (no `..`): a new file-form key that the
/// render form does not handle fails to compile here.
pub fn resolve(kit: &KitTokens, mode: Mode, _overrides: &SystemOverrides) -> Resolved {
    let KitTokens {
        bg, surface, line, line_strong, text, dim, faint, text_on_glass, dim_on_glass, accent, accent_soft, on_accent,
        danger, warn, focus, fill_hover, fill_pressed, scrollbar_thumb, scrollbar_thumb_hover, radius, space, size, font,
        motion, focus_ring, window_backdrop, glass,
    } = kit.clone();
    let GlassTokens {
        quality: _, legibility: _, noise, rim: _, specular: _, lens: _, shadow: _, glow: _, scrim, levels,
    } = glass;

    let slint = SlintKit {
        bg: c(bg), surface: c(surface), line: c(line), line_strong: c(line_strong),
        text: c(text), dim: c(dim), faint: c(faint),
        text_on_glass: c(text_on_glass), dim_on_glass: c(dim_on_glass),
        accent: c(accent), accent_soft: c(accent_soft), on_accent: c(on_accent),
        danger: c(danger), warn: c(warn), focus: c(focus),
        fill_hover: c(fill_hover), fill_pressed: c(fill_pressed),
        scrollbar_thumb: c(scrollbar_thumb), scrollbar_thumb_hover: c(scrollbar_thumb_hover),
        radius, space, size, font, motion, focus_ring,
        glass: SlintGlass {
            noise,
            scrim: c(scrim),
            regular: level(levels.regular),
            thick: level(levels.thick),
            lite: level(levels.lite),
            clear: level(levels.clear),
            solid: level(levels.solid),
        },
    };
    Resolved { slint, backdrop: window_backdrop, mode }
}

//! `KitTokens` (file form) + system overrides + quality ceiling → `SlintKit` (render form).
//!
//! Phase 3: copies values, flattens the glass levels, and applies the quality ladder (liquid-glass §4.3):
//! the effective glass quality is the lowest of the theme's `glass.quality`, the app's ceiling
//! ([`ThemeStore::set_glass_quality`](super::ThemeStore::set_glass_quality)) and the system override
//! (transparency off means `off`).
//!
//! Phase 4: the legibility floor (liquid-glass §4.1, phase-4-themes-editor.md §4.6) comes first. For the
//! `regular`, `thick` and `clear` levels, the lowest tint alpha from which every higher alpha (up to opaque) gives
//! `text-on-glass` and `dim-on-glass` 4.5:1 and `focus` 3:1 over `glass.legibility.backdrop` (one scan for the three,
//! from opaque down, stopping at the first failure: the ratios are not monotone in the alpha, so the lowest passing
//! alpha of each colour is not a floor); `enforce` raises the tint to it, `warn` only reports it in
//! [`Resolved::legibility`]. High contrast stays unused. (WP1c: `clear` is floored too, by owner decision; WP1
//! had left it exempt as the lens material.)
//!
//! The page has a floor too, by window material (`window-backdrop`, after the quality ladder: glass `off` has no
//! backdrop): `none` composes `bg` at alpha 1 (an opaque page), and `acrylic` and `mica-alt` raise the `bg` alpha
//! until the page pairs pass over their worst-case backdrop
//! ([`contrast::page_floor`](super::contrast::page_floor)). The report is [`Resolved::page`].

use super::contrast::{PageLegibility, glass_floor, page_colour, page_floor};
use super::tokens::{
    Font, GlassQuality, GlassTokens, KitTokens, Legibility, LegibilityMode, Level, Motion, Rgba, Rim, Shadow, SlintFont,
    SlintGlass, SlintGlassLevel, SlintKit, SlintRim, SlintShadow, SlintSpecular, Specular, WindowBackdrop,
};
use super::Mode;

/// The alpha a `reduced` tint is raised to at least: 0.92 of 255.
const REDUCED_MIN_ALPHA: u8 = 235;

/// The ratio the floor asks of `text-on-glass` and `dim-on-glass` (WCAG AA, normal text).
const FLOOR_TEXT: f32 = 4.5;
/// The ratio the floor asks of `focus` (WCAG 1.4.11).
const FLOOR_UI: f32 = 3.0;

/// The OS accessibility and appearance state that may change the look.
///
/// Defaults describe a normal desktop: transparency on, high contrast off, animations on, text size 100 %.
/// `transparency == false` forces glass `off`, `animations == false` zeroes the motion tokens,
/// `text_scale_percent` is the render form's `font.scale` (content text multiplies its size by it). `high_contrast`
/// is stored and has no effect yet.
///
/// Not constructible with a struct literal outside this crate, so a later field is additive: start from
/// [`SystemOverrides::default`] and set the fields that differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SystemOverrides {
    /// The OS transparency effects setting.
    pub transparency: bool,
    /// The OS high contrast mode.
    pub high_contrast: bool,
    /// The OS animation setting.
    pub animations: bool,
    /// The OS text size in percent (Settings › Accessibility › Text size): 100 to 225, 100 by default. The resolver caps
    /// the factor it applies at 200 % (HIG asks apps to support at least that much, and stops there).
    pub text_scale_percent: u16,
}

impl Default for SystemOverrides {
    fn default() -> Self {
        SystemOverrides { transparency: true, high_contrast: false, animations: true, text_scale_percent: 100 }
    }
}

/// The largest text-size factor the resolver applies (HIG: "at least 200 percent").
const MAX_TEXT_SCALE: f32 = 2.0;

/// `font.scale` for a system text size in percent: 1.0 to [`MAX_TEXT_SCALE`].
fn text_scale(percent: u16) -> f32 {
    (f32::from(percent) / 100.0).clamp(1.0, MAX_TEXT_SCALE)
}

/// The result of [`resolve`].
#[derive(Clone, Debug)]
pub struct Resolved {
    /// What `tokens.slint`'s `KitTokens` is built from.
    pub slint: SlintKit,
    /// The window backdrop (Rust-only token, read by `nuk-shell`). `None` while the glass quality is `off`.
    pub backdrop: WindowBackdrop,
    /// The theme's mode.
    pub mode: Mode,
    /// The glass quality that was applied: the lowest of the theme, the ceiling and the system override.
    pub quality: GlassQuality,
    /// What the legibility floor found, for `regular`, `thick` then `clear`. Computed from the theme's own tints, whatever the
    /// quality step is.
    pub legibility: Vec<LevelLegibility>,
    /// What the page floor found for the effective window material (`backdrop`): `bg` in [`Resolved::slint`] is drawn with
    /// [`PageLegibility::alpha`].
    pub page: PageLegibility,
}

/// The legibility floor of one blurred glass level (see the module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelLegibility {
    /// `regular`, `thick` or `clear`.
    pub level: &'static str,
    /// The theme's own tint alpha (before the floor).
    pub tint_alpha: u8,
    /// The lowest alpha from which every higher alpha meets the floor (255 when `reachable` is `false`).
    pub floor_alpha: u8,
    /// The tint was raised to `floor_alpha`: `mode: enforce` and `tint_alpha < floor_alpha`.
    pub raised: bool,
    /// Some alpha, at most opaque, meets the floor.
    pub reachable: bool,
}

/// The floor of one level: one scan for the three colours together ([`glass_floor`]), from opaque down to the first alpha
/// at which one of them fails. `reachable` is `false` when even an opaque tint fails one (the floor is then 255).
fn floor(level: &'static str, tint: Rgba, leg: &Legibility, fg: [(Rgba, f32); 3]) -> LevelLegibility {
    let found = glass_floor(tint, leg.backdrop, &fg);
    let (floor_alpha, reachable) = (found.unwrap_or(255), found.is_some());
    let raised = leg.mode == LegibilityMode::Enforce && tint.a < floor_alpha;
    LevelLegibility { level, tint_alpha: tint.a, floor_alpha, raised, reachable }
}

fn c(x: Rgba) -> slint::Color {
    x.to_slint()
}

/// 0 = best (`full`), 2 = worst (`off`).
fn rank(q: GlassQuality) -> u8 {
    match q {
        GlassQuality::Full => 0,
        GlassQuality::Reduced => 1,
        GlassQuality::Off => 2,
    }
}

/// The lower of two qualities (`off` < `reduced` < `full`).
fn lowest(a: GlassQuality, b: GlassQuality) -> GlassQuality {
    if rank(a) >= rank(b) { a } else { b }
}

/// min(theme quality, app ceiling, system override).
pub fn effective_quality(theme: GlassQuality, ceiling: GlassQuality, overrides: &SystemOverrides) -> GlassQuality {
    let system = if overrides.transparency { GlassQuality::Full } else { GlassQuality::Off };
    lowest(lowest(theme, ceiling), system)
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

/// `reduced`: no blur, an almost opaque tint.
fn reduced(l: Level) -> Level {
    Level { blur: 0.0, tint: Rgba { a: l.tint.a.max(REDUCED_MIN_ALPHA), ..l.tint }, ..l }
}

/// `off`: every level is the solid one, without specular, with a 1 px rim.
fn flat(solid: &Level) -> Level {
    Level {
        blur: 0.0,
        sheen: 0.0,
        specular: Specular { intensity: 0.0, ..solid.specular.clone() },
        rim: Rim { width: 1.0, ..solid.rim.clone() },
        ..solid.clone()
    }
}

/// Build the render form with the default ceiling (`full`). See [`resolve_with`].
pub fn resolve(kit: &KitTokens, mode: Mode, overrides: &SystemOverrides) -> Resolved {
    resolve_with(kit, mode, overrides, GlassQuality::Full)
}

/// Build the render form. Exhaustive destructuring of the file form (no `..`): a new file-form key that the
/// render form does not handle fails to compile here.
///
/// `ceiling` is the app's or the user's glass quality limit (see [`effective_quality`]).
pub fn resolve_with(kit: &KitTokens, mode: Mode, overrides: &SystemOverrides, ceiling: GlassQuality) -> Resolved {
    let KitTokens {
        window_background, grouped_background, fill, fill_hover, fill_pressed, selected_content_background, text_background,
        track, thumb, knob, separator, border, label, label_secondary, label_tertiary, label_on_glass,
        label_secondary_on_glass, accent, accent_soft, on_accent, system_red, on_system_red, system_orange, system_green,
        focus_indicator, scrollbar_thumb, scrollbar_thumb_hover, radius, space, size, font, motion, focus_ring,
        window_backdrop, glass,
    } = kit.clone();
    let GlassTokens {
        quality, legibility, noise, rim: _, specular: _, lens: _, shadow: _, glow: _, scrim, scroll_edge, mut levels,
    } = glass;

    // The legibility floor, before the quality ladder.
    let fg = [(label_on_glass, FLOOR_TEXT), (label_secondary_on_glass, FLOOR_TEXT), (focus_indicator, FLOOR_UI)];
    let found = [
        floor("regular", levels.regular.tint, &legibility, fg),
        floor("thick", levels.thick.tint, &legibility, fg),
        floor("clear", levels.clear.tint, &legibility, fg),
    ];
    for (lv, f) in [&mut levels.regular, &mut levels.thick, &mut levels.clear].into_iter().zip(&found) {
        if f.raised {
            lv.tint.a = f.floor_alpha;
        }
    }
    let legibility = found.to_vec();

    let quality = effective_quality(quality, ceiling, overrides);
    let (levels, noise, backdrop) = match quality {
        GlassQuality::Full => (levels, noise, window_backdrop),
        GlassQuality::Reduced => {
            let mut l = levels;
            for lv in [&mut l.regular, &mut l.thick, &mut l.lite, &mut l.clear, &mut l.solid] {
                *lv = reduced(lv.clone());
            }
            (l, 0.0, window_backdrop)
        }
        GlassQuality::Off => {
            let mut l = levels;
            let solid = flat(&l.solid);
            l.regular = solid.clone();
            l.thick = solid.clone();
            l.lite = solid.clone();
            l.clear = solid.clone();
            l.solid = solid;
            (l, 0.0, WindowBackdrop::None)
        }
    };
    let motion = if overrides.animations { motion } else { Motion { fast: 0, normal: 0, slow: 0, spring: false } };

    // The page floor, for the material that is really behind the window (`backdrop`: `none` when the glass is `off`).
    let page = page_floor(kit, mode, backdrop);
    let window_background = Rgba { a: page.alpha(), ..window_background };

    // The scroll-edge fade runs from the page colour to transparent: the page as it is drawn over the material's typical
    // colour. Acrylic shows the desktop, which has no stable colour to fade from: the edge is the hard line there.
    let scroll_edge = if backdrop == WindowBackdrop::Acrylic { 0.0 } else { scroll_edge };
    let page_colour = page_colour(window_background, mode, backdrop);

    let Font {
        family, footnote, subheadline, callout, body, title3, title2, title1, large_title, weight_regular, weight_medium,
        weight_semibold, weight_bold, leading, leading_loose,
    } = font;
    let font = SlintFont {
        family, footnote, subheadline, callout, body, title3, title2, title1, large_title, weight_regular, weight_medium,
        weight_semibold, weight_bold, leading, leading_loose,
        scale: text_scale(overrides.text_scale_percent),
    };

    let slint = SlintKit {
        window_background: c(window_background), grouped_background: c(grouped_background), fill: c(fill),
        fill_hover: c(fill_hover), fill_pressed: c(fill_pressed),
        selected_content_background: c(selected_content_background), text_background: c(text_background),
        track: c(track), thumb: c(thumb), knob: c(knob), separator: c(separator), border: c(border),
        label: c(label), label_secondary: c(label_secondary), label_tertiary: c(label_tertiary),
        label_on_glass: c(label_on_glass), label_secondary_on_glass: c(label_secondary_on_glass),
        accent: c(accent), accent_soft: c(accent_soft), on_accent: c(on_accent),
        system_red: c(system_red), on_system_red: c(on_system_red), system_orange: c(system_orange),
        system_green: c(system_green), focus_indicator: c(focus_indicator),
        scrollbar_thumb: c(scrollbar_thumb), scrollbar_thumb_hover: c(scrollbar_thumb_hover),
        radius, space, size, font, motion, focus_ring,
        glass: SlintGlass {
            noise,
            scrim: c(scrim),
            scroll_edge,
            page: c(page_colour),
            regular: level(levels.regular),
            thick: level(levels.thick),
            lite: level(levels.lite),
            clear: level(levels.clear),
            solid: level(levels.solid),
        },
    };
    Resolved { slint, backdrop, mode, quality, legibility, page }
}

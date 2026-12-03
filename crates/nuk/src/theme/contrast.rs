//! WCAG 2.x contrast arithmetic and the table of required pairs (phase-4-themes-editor.md §4.1, §8.1).
//!
//! The resolver uses [`glass_floor`] for the legibility floor of the glass levels and [`page_floor`] for the page's
//! window material; the theme editor's Check tab and the test `builtins_meet_contrast_floors` use [`check`]. All read the
//! same data, [`PAIRS`].
//!
//! A translucent token is first composited source-over on what is under it, per channel in 8-bit sRGB, rounded
//! ([`over`]). The page is `bg` over the window material (`window-backdrop`), which the app does not control:
//!
//! | Material | What is under `bg` | Reference colours |
//! |---|---|---|
//! | `mica` | the Mica base fill; it varies with the wallpaper | [`MICA_DARK`] / [`MICA_LIGHT`]: typical, darkest, lightest |
//! | `mica-alt` | Mica Alt's base fill (darker), floored like Acrylic (WP1c) | [`MICA_ALT_DARK`] / [`MICA_ALT_LIGHT`]: typical (verified fallback fill), darkest, lightest |
//! | `acrylic` | the blurred desktop, which can be much brighter | one worst case: [`ACRYLIC_WORST_DARK`] / [`ACRYLIC_WORST_LIGHT`] |
//! | `none` | nothing: the page is opaque (`bg` is composed at alpha 1) | – |
//!
//! A page pair is computed over every reference colour of the material and reports the typical (first) and the worst
//! ratio. A glass pair is computed over `glass.legibility.backdrop` only (its own worst case).

use super::tokens::{GlassQuality, KitTokens, LegibilityMode, Rgba, WindowBackdrop};
use super::Mode;
use std::sync::LazyLock;

/// The reference Mica colours behind a dark window: typical (the WinUI base fill, what an inactive window
/// shows), darkest, lightest. The last two are a margin for tinted wallpapers [U]. The typical ones are confirmed: an
/// inactive quiet gallery window paints exactly `bg` over them.
pub const MICA_DARK: [Rgba; 3] = [rgb(0x20), rgb(0x1c), rgb(0x2c)];
/// The reference Mica colours behind a light window: typical, darkest, lightest.
pub const MICA_LIGHT: [Rgba; 3] = [rgb(0xf3), rgb(0xe5), rgb(0xfb)];
/// Mica Alt behind a dark window: typical, darkest, lightest.
///
/// - Typical `#0a0a0a`: **verified**, WinUI's `SolidBackgroundFillColorBaseAlt` (dark), the solid fallback that Microsoft
///   documents Mica Alt takes when the window is inactive, transparency is off, or battery saver is on
///   (`Common_themeresources_any.xaml` of microsoft/microsoft-ui-xaml; learn.microsoft.com "Mica material").
/// - The active Mica Alt is the wallpaper tinted more strongly than Mica. Microsoft publishes no tint or luminosity
///   values for it (`MicaController` is closed source), so the bounds are chosen [U]: lightest `#2c2c2c`, the lightest
///   reference of Mica (Mica Alt is the darker variant, so Mica's bound is conservative: it is well above the base plus
///   Mica's own +12 margin); darkest `#060606`, the base less Mica's own −4 margin (the dark end is the easy case for
///   light text).
pub const MICA_ALT_DARK: [Rgba; 3] = [rgb(0x0a), rgb(0x06), rgb(0x2c)];
/// Mica Alt behind a light window: typical, darkest, lightest.
///
/// - Typical `#dadada`: **verified**, `SolidBackgroundFillColorBaseAlt` (light), as above.
/// - Darkest `#cccccc` [U]: the base less 14, the margin Mica's own set has below its typical (`#f3` → `#e5`); dark text
///   is hardest on the darkest backdrop, so this is the bound that sets the floor. Lightest `#fbfbfb` [U]: Mica's.
pub const MICA_ALT_LIGHT: [Rgba; 3] = [rgb(0xda), rgb(0xcc), rgb(0xfb)];
/// The worst backdrop under an Acrylic dark window: white. Acrylic shows the blurred desktop, and a blur never makes it
/// brighter than its brightest pixel. A tighter bound from DWM's own luminosity layer would be [U]: it cannot be checked
/// without a machine, so the bound is the safe one (as `glass.legibility.backdrop` is for glass).
pub const ACRYLIC_WORST_DARK: Rgba = rgb(0xff);
/// The worst backdrop under an Acrylic light window: black.
pub const ACRYLIC_WORST_LIGHT: Rgba = rgb(0x00);

const fn rgb(v: u8) -> Rgba {
    Rgba { r: v, g: v, b: v, a: 255 }
}

/// sRGB channel → linear light, for the 256 channel values.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    let mut t = [0.0; 256];
    for (i, v) in t.iter_mut().enumerate() {
        let s = i as f64 / 255.0;
        *v = if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) };
    }
    t
});

fn luminance(c: Rgba) -> f64 {
    let t = &*LINEAR;
    0.2126 * t[usize::from(c.r)] + 0.7152 * t[usize::from(c.g)] + 0.0722 * t[usize::from(c.b)]
}

/// WCAG relative luminance of the colour's rgb (alpha ignored), 0 (black) to 1 (white).
pub fn relative_luminance(c: Rgba) -> f32 {
    luminance(c) as f32
}

/// WCAG contrast ratio of two opaque colours, 1 to 21 (alpha ignored).
pub fn ratio(a: Rgba, b: Rgba) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    ((la.max(lb) + 0.05) / (la.min(lb) + 0.05)) as f32
}

/// Source-over of `top` on `under`, per channel in 8-bit sRGB, rounded. The result is opaque: `under` is the
/// opaque colour that something sits on (its alpha is ignored).
pub fn over(top: Rgba, under: Rgba) -> Rgba {
    let a = u32::from(top.a);
    // (x·a + u·(255 − a)) / 255, rounded: the numerator·2 is even, so there are no ties.
    let mix = |t: u8, u: u8| ((u32::from(t) * a + u32::from(u) * (255 - a) + 127) / 255) as u8;
    Rgba { r: mix(top.r, under.r), g: mix(top.g, under.g), b: mix(top.b, under.b), a: 255 }
}

/// The first alpha (0 to 255, counting up) at which `tint` over `backdrop` gives `fg` at least `target`:1, or `None` when
/// even an opaque tint does not. `fg` is composited over the result first, so a translucent `fg` counts.
///
/// This is one point of one pair, **not** a floor: the ratio does not have to grow with the alpha (a mid-grey `fg` over a
/// black backdrop passes at a low alpha, fails above it, and passes again near opaque), so alphas above it may fail. The
/// resolver's legibility floor is [`glass_floor`].
pub fn min_alpha(tint: Rgba, backdrop: Rgba, fg: Rgba, target: f32) -> Option<u8> {
    (0..=255u8).find(|&a| {
        let bg = over(Rgba { a, ..tint }, backdrop);
        ratio(over(fg, bg), bg) >= target
    })
}

/// The legibility floor of a glass tint: the lowest alpha from which **every** alpha up to opaque gives every `(fg, target)`
/// at least its ratio over `backdrop`, or `None` when even an opaque tint fails one. It scans from 255 down and stops at
/// the first alpha that fails (the way [`page_floor`] does), so a tint raised to the floor can never land on a failing alpha,
/// whatever the shape of the ratio curves. `fg` is composited over the result first, as in [`min_alpha`].
pub fn glass_floor(tint: Rgba, backdrop: Rgba, fg: &[(Rgba, f32)]) -> Option<u8> {
    let mut found = None;
    for a in (0..=255u8).rev() {
        let bg = over(Rgba { a, ..tint }, backdrop);
        if !fg.iter().all(|&(c, target)| ratio(over(c, bg), bg) >= target) {
            break;
        }
        found = Some(a);
    }
    found
}

/// How strictly a pair is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairKind {
    /// Text: 4.5:1 (13 px body text is not large text).
    Text,
    /// A user interface component or state indicator: 3:1 (WCAG 1.4.11).
    Ui,
    /// Shown, never fails.
    Advisory,
}

/// The result of one pair of [`check`].
#[derive(Clone, Debug, PartialEq)]
pub struct PairResult {
    /// `T1`, `G3`, `U4`, `A1` … (the ids of phase-4-themes-editor.md §4.1).
    pub id: &'static str,
    /// What the pair is, and where it occurs.
    pub label: &'static str,
    /// The tokens involved, as full row paths (`kit.faint`): the foreground token first.
    pub tokens: &'static [&'static str],
    /// The kind of the pair.
    pub kind: PairKind,
    /// The ratio it needs (4.5, 3.0; 0 for an advisory pair).
    pub target: f32,
    /// The foreground over the typical backdrop, opaque (for a swatch).
    pub fg: Rgba,
    /// The background over the typical backdrop, opaque (for a swatch).
    pub bg: Rgba,
    /// The ratio over the typical backdrop.
    pub typical: f32,
    /// The lowest ratio over every reference backdrop.
    pub worst: f32,
    /// `worst >= target`; always `true` for an advisory pair.
    pub pass: bool,
}

/// One colour layer of a pair. Layers are stacked, first to last, over the ground (the window material or the legibility
/// backdrop); an opaque layer simply replaces what is under it.
#[derive(Clone, Copy)]
enum L {
    Bg,
    Lite,
    Regular,
    Thick,
    Field,
    Track,
    Thumb,
    Text,
    Dim,
    Faint,
    TextOnGlass,
    DimOnGlass,
    Accent,
    /// `GlassSurface`'s tone fill: the colour at alpha 0.9.
    Accent9,
    AccentSoft,
    OnAccent,
    Danger,
    Danger9,
    OnDanger,
    Warn,
    Focus,
    FillHover,
    FillPressed,
    Line,
    LineStrong,
    ScrollThumb,
    ScrollThumbHover,
    /// `glass.levels.lite.rim.outer`: the hairline.
    LiteRim,
}

/// Alpha 0.9 of 255, rounded.
const TONE_ALPHA: u8 = 230;

/// A token layer; `bg` is the page tint as it will be drawn (the theme's, or raised by the page floor).
fn layer(k: &KitTokens, bg: Rgba, l: L) -> Rgba {
    let tone = |c: Rgba| Rgba { a: TONE_ALPHA, ..c };
    match l {
        L::Bg => bg,
        L::Lite => k.glass.levels.lite.tint,
        L::Regular => k.glass.levels.regular.tint,
        L::Thick => k.glass.levels.thick.tint,
        L::Field => k.field,
        L::Track => k.track,
        L::Thumb => k.thumb,
        L::Text => k.text,
        L::Dim => k.dim,
        L::Faint => k.faint,
        L::TextOnGlass => k.text_on_glass,
        L::DimOnGlass => k.dim_on_glass,
        L::Accent => k.accent,
        L::Accent9 => tone(k.accent),
        L::AccentSoft => k.accent_soft,
        L::OnAccent => k.on_accent,
        L::Danger => k.danger,
        L::Danger9 => tone(k.danger),
        L::OnDanger => k.on_danger,
        L::Warn => k.warn,
        L::Focus => k.focus,
        L::FillHover => k.fill_hover,
        L::FillPressed => k.fill_pressed,
        L::Line => k.line,
        L::LineStrong => k.line_strong,
        L::ScrollThumb => k.scrollbar_thumb,
        L::ScrollThumbHover => k.scrollbar_thumb_hover,
        L::LiteRim => k.glass.levels.lite.rim.outer,
    }
}

fn stack(k: &KitTokens, bg: Rgba, layers: &[L], ground: Rgba) -> Rgba {
    layers.iter().fold(ground, |under, &l| over(layer(k, bg, l), under))
}

/// What is under a pair's layers.
#[derive(Clone, Copy)]
enum Ground {
    /// The window material (its reference colours).
    Page,
    /// `glass.legibility.backdrop` (one colour, the worst case).
    Backdrop,
}

struct PairSpec {
    id: &'static str,
    label: &'static str,
    tokens: &'static [&'static str],
    kind: PairKind,
    ground: Ground,
    fg: &'static [L],
    bg: &'static [L],
}

const TEXT: f32 = 4.5;
const UI: f32 = 3.0;

macro_rules! pair {
    ($id:literal, $kind:ident, $ground:ident, $label:literal, $tokens:expr, $fg:expr, $bg:expr) => {
        PairSpec { id: $id, label: $label, tokens: $tokens, kind: PairKind::$kind, ground: Ground::$ground, fg: $fg, bg: $bg }
    };
}

/// The pairs of phase-4-themes-editor.md §4.1, in its order. Data: the editor, the test and the docs list the same.
const PAIRS: &[PairSpec] = &[
    pair!("T1", Text, Page, "text on the page: labels", &["kit.text", "kit.bg"], &[L::Text], &[L::Bg]),
    pair!("T2", Text, Page, "dim on the page: secondary text", &["kit.dim", "kit.bg"], &[L::Dim], &[L::Bg]),
    pair!("T3", Text, Page, "faint on the page: hints and placeholders", &["kit.faint", "kit.bg"], &[L::Faint], &[L::Bg]),
    pair!("T4", Text, Page, "text on a lite surface: cards, buttons, docked drawer", &["kit.text", "kit.bg", "kit.glass.levels.lite.tint"], &[L::Text], &[L::Bg, L::Lite]),
    pair!("T5", Text, Page, "dim on a lite surface", &["kit.dim", "kit.bg", "kit.glass.levels.lite.tint"], &[L::Dim], &[L::Bg, L::Lite]),
    pair!("T6", Text, Page, "faint on a lite surface", &["kit.faint", "kit.bg", "kit.glass.levels.lite.tint"], &[L::Faint], &[L::Bg, L::Lite]),
    pair!("T7", Text, Page, "text in a text field", &["kit.text", "kit.bg", "kit.field"], &[L::Text], &[L::Bg, L::Field]),
    pair!("T8", Text, Page, "faint placeholder in a text field", &["kit.faint", "kit.bg", "kit.field"], &[L::Faint], &[L::Bg, L::Field]),
    pair!("T9", Text, Page, "dim on the track: unchecked Segmented labels", &["kit.dim", "kit.bg", "kit.track"], &[L::Dim], &[L::Bg, L::Track]),
    pair!("T10", Text, Page, "accent on the thumb: checked Segmented label", &["kit.accent", "kit.bg", "kit.track", "kit.thumb"], &[L::Accent], &[L::Bg, L::Track, L::Thumb]),
    pair!("T11", Text, Page, "accent on the page: Undo, links, checked labels", &["kit.accent", "kit.bg"], &[L::Accent], &[L::Bg]),
    pair!("T12", Text, Page, "accent on accent-soft: checked button, selected row", &["kit.accent", "kit.bg", "kit.accent-soft"], &[L::Accent], &[L::Bg, L::AccentSoft]),
    pair!("T13", Text, Page, "danger on the page: error messages", &["kit.danger", "kit.bg"], &[L::Danger], &[L::Bg]),
    pair!("T14", Text, Page, "warn on a lite surface: Card warn summary", &["kit.warn", "kit.bg", "kit.glass.levels.lite.tint"], &[L::Warn], &[L::Bg, L::Lite]),
    pair!("T15", Text, Page, "on-accent on the accent fill: primary button", &["kit.on-accent", "kit.accent", "kit.bg"], &[L::OnAccent], &[L::Bg, L::Accent9]),
    pair!("T16", Text, Page, "on-danger on the danger fill: danger button", &["kit.on-danger", "kit.danger", "kit.bg"], &[L::OnDanger], &[L::Bg, L::Danger9]),
    pair!("T17", Text, Page, "text on a hovered row", &["kit.text", "kit.bg", "kit.fill-hover"], &[L::Text], &[L::Bg, L::FillHover]),
    pair!("T18", Text, Page, "dim on a hovered row", &["kit.dim", "kit.bg", "kit.fill-hover"], &[L::Dim], &[L::Bg, L::FillHover]),
    pair!("T19", Text, Page, "faint on a hovered row", &["kit.faint", "kit.bg", "kit.fill-hover"], &[L::Faint], &[L::Bg, L::FillHover]),
    pair!("T20", Text, Page, "text on a pressed row", &["kit.text", "kit.bg", "kit.fill-pressed"], &[L::Text], &[L::Bg, L::FillPressed]),
    pair!("G1", Text, Backdrop, "text-on-glass on regular glass: popover, menu, select list, toast", &["kit.text-on-glass", "kit.glass.levels.regular.tint", "kit.glass.legibility.backdrop"], &[L::TextOnGlass], &[L::Regular]),
    pair!("G2", Text, Backdrop, "dim-on-glass on regular glass", &["kit.dim-on-glass", "kit.glass.levels.regular.tint", "kit.glass.legibility.backdrop"], &[L::DimOnGlass], &[L::Regular]),
    pair!("G3", Text, Backdrop, "text-on-glass on thick glass: dialog, overlay drawer", &["kit.text-on-glass", "kit.glass.levels.thick.tint", "kit.glass.legibility.backdrop"], &[L::TextOnGlass], &[L::Thick]),
    pair!("G4", Text, Backdrop, "dim-on-glass on thick glass", &["kit.dim-on-glass", "kit.glass.levels.thick.tint", "kit.glass.legibility.backdrop"], &[L::DimOnGlass], &[L::Thick]),
    pair!("G5", Ui, Backdrop, "accent on regular glass: check marks, icons", &["kit.accent", "kit.glass.levels.regular.tint", "kit.glass.legibility.backdrop"], &[L::Accent], &[L::Regular]),
    pair!("U1", Ui, Page, "focus ring on the page", &["kit.focus", "kit.bg"], &[L::Focus], &[L::Bg]),
    pair!("U2", Ui, Page, "focus ring on a lite surface", &["kit.focus", "kit.bg", "kit.glass.levels.lite.tint"], &[L::Focus], &[L::Bg, L::Lite]),
    pair!("U3", Ui, Backdrop, "focus ring on regular glass: inset rings in popups", &["kit.focus", "kit.glass.levels.regular.tint", "kit.glass.legibility.backdrop"], &[L::Focus], &[L::Regular]),
    pair!("U4", Ui, Page, "line-strong on the page: text field and select border", &["kit.line-strong", "kit.bg"], &[L::Bg, L::LineStrong], &[L::Bg]),
    pair!("U5", Ui, Page, "line-strong on a field: slider thumb ring", &["kit.line-strong", "kit.bg", "kit.field"], &[L::Bg, L::Field, L::LineStrong], &[L::Bg, L::Field]),
    pair!("U6", Ui, Page, "dim knob on the track: switch, off", &["kit.dim", "kit.bg", "kit.track"], &[L::Dim], &[L::Bg, L::Track]),
    pair!("U7", Ui, Page, "accent knob on accent-soft: switch, on", &["kit.accent", "kit.bg", "kit.accent-soft"], &[L::Accent], &[L::Bg, L::AccentSoft]),
    pair!("U8", Ui, Page, "accent fill on the track: slider and meter", &["kit.accent", "kit.bg", "kit.track"], &[L::Accent], &[L::Bg, L::Track]),
    pair!("U9", Ui, Page, "slider thumb on the track", &["kit.text-on-glass", "kit.bg", "kit.track"], &[L::TextOnGlass], &[L::Bg, L::Track]),
    pair!("U10", Ui, Page, "Segmented thumb outline on the track", &["kit.dim", "kit.bg", "kit.track"], &[L::Dim], &[L::Bg, L::Track]),
    pair!("U11", Ui, Page, "Segmented thumb outline on the thumb", &["kit.dim", "kit.bg", "kit.track", "kit.thumb"], &[L::Dim], &[L::Bg, L::Track, L::Thumb]),
    pair!("U12", Ui, Page, "scrollbar thumb on the page", &["kit.scrollbar-thumb", "kit.bg"], &[L::Bg, L::ScrollThumb], &[L::Bg]),
    pair!("U13", Ui, Page, "scrollbar thumb, hovered, on the page", &["kit.scrollbar-thumb-hover", "kit.bg"], &[L::Bg, L::ScrollThumbHover], &[L::Bg]),
    pair!("A1", Advisory, Page, "line on the page: dividers", &["kit.line", "kit.bg"], &[L::Bg, L::Line], &[L::Bg]),
    pair!("A2", Advisory, Page, "track on the page", &["kit.track", "kit.bg"], &[L::Bg, L::Track], &[L::Bg]),
    pair!("A3", Advisory, Page, "thumb on the track", &["kit.thumb", "kit.bg", "kit.track"], &[L::Bg, L::Track, L::Thumb], &[L::Bg, L::Track]),
    pair!("A4", Advisory, Page, "lite hairline on the page: Light cards and tracks", &["kit.glass.levels.lite.rim.outer", "kit.bg"], &[L::Bg, L::LiteRim], &[L::Bg]),
];

/// The colours under the page for `material`: the typical one first. `none` has nothing under an opaque page, so any
/// colour does.
fn page_grounds(material: WindowBackdrop, mode: Mode) -> &'static [Rgba] {
    match (material, mode) {
        (WindowBackdrop::Mica, Mode::Dark) => &MICA_DARK,
        (WindowBackdrop::Mica, Mode::Light) => &MICA_LIGHT,
        (WindowBackdrop::MicaAlt, Mode::Dark) => &MICA_ALT_DARK,
        (WindowBackdrop::MicaAlt, Mode::Light) => &MICA_ALT_LIGHT,
        (WindowBackdrop::Acrylic, Mode::Dark) => &[ACRYLIC_WORST_DARK],
        (WindowBackdrop::Acrylic, Mode::Light) => &[ACRYLIC_WORST_LIGHT],
        (WindowBackdrop::None, _) => &NO_GROUND,
    }
}

/// Under an opaque page there is nothing to see.
const NO_GROUND: [Rgba; 1] = [rgb(0)];

/// One pair over its grounds: the typical composites (for swatches), the typical ratio and the worst one.
struct Eval {
    fg: Rgba,
    bg: Rgba,
    typical: f32,
    worst: f32,
}

fn eval(kit: &KitTokens, page_bg: Rgba, p: &PairSpec, page: &[Rgba]) -> Eval {
    let backdrop = [kit.glass.legibility.backdrop];
    let grounds: &[Rgba] = match p.ground {
        Ground::Page => page,
        Ground::Backdrop => &backdrop,
    };
    let one = |g: Rgba| {
        let (fg, bg) = (stack(kit, page_bg, p.fg, g), stack(kit, page_bg, p.bg, g));
        (fg, bg, ratio(fg, bg))
    };
    let (fg, bg, typical) = one(grounds[0]);
    let worst = grounds[1..].iter().map(|&g| one(g).2).fold(typical, f32::min);
    Eval { fg, bg, typical, worst }
}

fn target(kind: PairKind) -> f32 {
    match kind {
        PairKind::Text => TEXT,
        PairKind::Ui => UI,
        PairKind::Advisory => 0.0,
    }
}

/// Whether every required pair that sits on the page passes with `page_bg` over `page`.
fn page_passes(kit: &KitTokens, page_bg: Rgba, page: &[Rgba]) -> bool {
    PAIRS
        .iter()
        .filter(|p| matches!(p.ground, Ground::Page) && p.kind != PairKind::Advisory)
        .all(|p| eval(kit, page_bg, p, page).worst >= target(p.kind))
}

/// What the page floor found for a window material (see [`page_floor`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLegibility {
    /// The material it was computed for: the effective one (`none` when the glass quality is `off`).
    pub material: WindowBackdrop,
    /// The theme's own `bg` alpha (before the floor).
    pub bg_alpha: u8,
    /// The lowest `bg` alpha the material needs: 255 for `none` (opaque); for `acrylic` and `mica-alt`, the first alpha at
    /// which every required page pair passes over the material's reference colours at it and at every higher alpha (255
    /// when `reachable` is `false`); 0 for `mica` (no floor: its backdrop is bounded by the reference colours).
    pub floor_alpha: u8,
    /// `bg` is composed at `floor_alpha`: `none` always; `acrylic` and `mica-alt` when `glass.legibility.mode` is
    /// `enforce`; and the theme's alpha is below the floor.
    pub raised: bool,
    /// Some alpha, at most opaque, meets the floor.
    pub reachable: bool,
}

impl PageLegibility {
    /// The alpha `bg` is drawn with: the floor when it was `raised`, else the theme's own.
    pub fn alpha(&self) -> u8 {
        if self.raised { self.floor_alpha } else { self.bg_alpha }
    }
}

/// The page floor of a window material, for a theme's tokens.
///
/// - `none`: the window has no backdrop, so `bg` must be opaque (a see-through page would show a black or undefined
///   window). Always raised to alpha 255, whatever `glass.legibility.mode` says.
/// - `acrylic`: the lowest `bg` alpha at which every required page pair (the `T` pairs and the page `U` pairs of
///   [`check`]) passes over [`ACRYLIC_WORST_DARK`] (dark themes) or [`ACRYLIC_WORST_LIGHT`] (light themes). Like the glass
///   floor, `glass.legibility.mode: enforce` raises `bg` to it and `warn` only reports it.
/// - `mica-alt` (WP1c): the same search over the lightest-for-dark / darkest-for-light reference colours of
///   [`MICA_ALT_DARK`] / [`MICA_ALT_LIGHT`], with the same `enforce` / `warn` behaviour.
/// - `mica`: no floor; [`check`] judges it over [`MICA_DARK`] / [`MICA_LIGHT`].
pub fn page_floor(kit: &KitTokens, mode: Mode, material: WindowBackdrop) -> PageLegibility {
    let own = kit.bg.a;
    let (floor_alpha, reachable, enforced) = match material {
        WindowBackdrop::None => (255, true, true),
        WindowBackdrop::Mica => (0, true, false),
        WindowBackdrop::Acrylic | WindowBackdrop::MicaAlt => {
            let page = page_grounds(material, mode);
            // The lowest alpha from which every higher alpha passes too: from the top down until a pair fails, so a pair
            // that is not monotone in the alpha cannot leave a failing gap above the floor.
            let mut found = None;
            for a in (0..=255u8).rev() {
                if !page_passes(kit, Rgba { a, ..kit.bg }, page) {
                    break;
                }
                found = Some(a);
            }
            (found.unwrap_or(255), found.is_some(), kit.glass.legibility.mode == LegibilityMode::Enforce)
        }
    };
    PageLegibility { material, bg_alpha: own, floor_alpha, raised: enforced && own < floor_alpha, reachable }
}

/// Every pair of phase-4-themes-editor.md §4.1 for `kit`, in the table's order, for the theme's own window material
/// (`window-backdrop`): page pairs use `bg` as the page floor leaves it ([`page_floor`]) over the material's reference
/// colours (see the module docs); glass pairs use `glass.legibility.backdrop`. The glass tints are the theme's own (before
/// the resolver's glass floor).
///
/// It judges the theme at its own `glass.quality`: `off` has no backdrop (the resolver draws an opaque page), so it is
/// judged like `none`. The app's ceiling and the system overrides are not known here; the editor passes the material the
/// windows really have in `window_backdrop` (`ThemeStore::effective_backdrop`).
pub fn check(kit: &KitTokens, mode: Mode) -> Vec<PairResult> {
    let material = if kit.glass.quality == GlassQuality::Off { WindowBackdrop::None } else { kit.window_backdrop };
    let page = page_grounds(material, mode);
    let bg = Rgba { a: page_floor(kit, mode, material).alpha(), ..kit.bg };
    PAIRS
        .iter()
        .map(|p| {
            let e = eval(kit, bg, p, page);
            let target = target(p.kind);
            PairResult {
                id: p.id,
                label: p.label,
                tokens: p.tokens,
                kind: p.kind,
                target,
                fg: e.fg,
                bg: e.bg,
                typical: e.typical,
                worst: e.worst,
                pass: p.kind == PairKind::Advisory || e.worst >= target,
            }
        })
        .collect()
}

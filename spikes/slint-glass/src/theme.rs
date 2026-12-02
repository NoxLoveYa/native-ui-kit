//! Glass tokens (design doc section 3 schema) and the resolver (4.1 legibility floor, 4.3 quality ladder).
//! Pure Rust: no Slint, no wgpu, so the unit tests need no window.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rgba(pub [u8; 4]);

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgba::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("bad colour {s:?}, want #rrggbb or #rrggbbaa")))
    }
}

impl Rgba {
    pub fn parse(s: &str) -> Option<Rgba> {
        let h = s.strip_prefix('#')?;
        let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        match h.len() {
            6 => Some(Rgba([v(0)?, v(2)?, v(4)?, 255])),
            8 => Some(Rgba([v(0)?, v(2)?, v(4)?, v(6)?])),
            _ => None,
        }
    }
    pub fn alpha(&self) -> f32 {
        self.0[3] as f32 / 255.0
    }
    pub fn with_alpha(&self, a: f32) -> Rgba {
        Rgba([self.0[0], self.0[1], self.0[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8])
    }
    pub fn rgb_f(&self) -> [f32; 3] {
        [self.0[0] as f32 / 255.0, self.0[1] as f32 / 255.0, self.0[2] as f32 / 255.0]
    }
    /// Straight (non-premultiplied) RGBA as 0..1 floats.
    pub fn f4(&self) -> [f32; 4] {
        [self.0[0] as f32 / 255.0, self.0[1] as f32 / 255.0, self.0[2] as f32 / 255.0, self.alpha()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Quality {
    Off,
    Reduced,
    Full,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Level {
    pub blur: f32,
    pub tint: Rgba,
    pub sheen: f32,
    #[serde(default = "one")]
    pub spec: f32,
}
fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Levels {
    pub regular: Level,
    pub thick: Level,
    pub lite: Level,
    pub clear: Level,
    pub solid: Level,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Rim {
    pub width: f32,
    pub inner: Rgba,
    pub mid: Rgba,
    pub end: Rgba,
    pub outer: Rgba,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Specular {
    pub intensity: f32,
    pub angle: f32,
    pub spread: f32,
    pub back: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct LensTokens {
    pub refraction: f32,
    pub depth: f32,
    pub fringe: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Shadow {
    pub color: Rgba,
    pub blur: f32,
    pub offset_y: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Legibility {
    pub backdrop: Rgba,
    pub mode: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Glass {
    pub quality: Quality,
    pub legibility: Legibility,
    pub noise: f32,
    pub rim: Rim,
    pub specular: Specular,
    pub lens: LensTokens,
    pub shadow: Shadow,
    pub scrim: Rgba,
    pub levels: Levels,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Radius {
    pub control: f32,
    pub surface: f32,
    pub pill: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Kit {
    pub accent: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub text_on_glass: Rgba,
    pub dim_on_glass: Rgba,
    pub radius: Radius,
    pub window_backdrop: String,
    pub glass: Glass,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Theme {
    pub name: String,
    pub mode: String,
    pub kit: Kit,
}

impl Theme {
    pub fn from_json(s: &str) -> Result<Theme, String> {
        serde_json::from_str(s).map_err(|e| format!("theme json: {e}"))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Contrast (WCAG 2.x)

fn lin(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Composite of a tint over a backdrop at alpha `a`, per channel in sRGB-encoded space (the design doc's 4.1 method).
pub fn composite(tint: [f32; 3], backdrop: [f32; 3], a: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a * tint[i] + (1.0 - a) * backdrop[i])
}

/// Smallest tint alpha (to 1/1000) at which every colour in `texts` reaches `target`:1 over the composite. 1.0 when none does.
pub fn min_alpha(tint: Rgba, backdrop: Rgba, texts: &[Rgba], target: f32) -> f32 {
    let ok = |a: f32| texts.iter().all(|t| contrast(t.rgb_f(), composite(tint.rgb_f(), backdrop.rgb_f(), a)) >= target);
    if !ok(1.0) {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    // contrast is not monotonic in alpha in general (a mid-grey composite can be the worst point), so scan first
    let mut first_ok = 1.0;
    let mut a = 1.0f32;
    while a >= 0.0 {
        if ok(a) {
            first_ok = a;
        } else {
            lo = a;
            hi = first_ok;
            break;
        }
        a -= 0.01;
    }
    if lo == 0.0 && hi == 1.0 {
        return 0.0;
    }
    for _ in 0..12 {
        let mid = (lo + hi) / 2.0;
        if ok(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

// ---------------------------------------------------------------------------------------------------------------
// Resolver

/// Where the effective quality comes from (4.3): the theme ceiling, the app, the user, the system, auto-detect.
#[derive(Clone, Debug)]
pub struct Context {
    pub app_quality: Quality,
    pub transparency_enabled: bool,
    pub high_contrast: bool,
    pub software_renderer: bool,
    pub cpu_adapter: bool,
    /// system colours for the high-contrast theme: window, text, highlight
    pub hc: [Rgba; 3],
}

impl Default for Context {
    fn default() -> Self {
        Context {
            app_quality: Quality::Full,
            transparency_enabled: true,
            high_contrast: false,
            software_renderer: false,
            cpu_adapter: false,
            hc: [Rgba([0, 0, 0, 255]), Rgba([255, 255, 255, 255]), Rgba([0x1a, 0xeb, 0xff, 255])],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffLevel {
    pub blur: f32,
    pub tint: Rgba,
    pub sheen: f32,
    pub spec: f32,
}

/// What the widgets read.
#[derive(Clone, Debug)]
pub struct Effective {
    /// 0 full, 1 reduced, 2 off, 3 high contrast (the Slint `G.quality`)
    pub quality_code: i32,
    pub quality: Quality,
    pub regular: EffLevel,
    pub thick: EffLevel,
    pub lite: EffLevel,
    pub clear: EffLevel,
    pub solid: EffLevel,
    pub rim_width: f32,
    pub rim_inner: Rgba,
    pub rim_mid: Rgba,
    pub rim_end: Rgba,
    pub rim_outer: Rgba,
    pub spec_intensity: f32,
    pub spec_angle: f32,
    pub spec_spread: f32,
    pub spec_back: f32,
    pub spec_color: Rgba,
    pub noise: f32,
    pub shadow: Shadow,
    pub scrim: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub accent: Rgba,
    pub text_on_glass: Rgba,
    pub dim_on_glass: Rgba,
    pub radius_surface: f32,
    pub radius_control: f32,
    pub pill: bool,
    pub lens_enabled: bool,
    pub lens: LensTokens,
    pub flat_border: bool,
    pub hc_border: Rgba,
    /// "regular clamped from 0.78 to 0.80" style notes for the editor / the log
    pub notes: Vec<String>,
}

fn eff(l: &Level) -> EffLevel {
    EffLevel { blur: l.blur, tint: l.tint, sheen: l.sheen, spec: l.spec }
}

/// The tint alpha floor of a level for this theme (None when the level has no blur or the mode is `warn`).
pub fn legibility_floor(theme: &Theme, level: &Level) -> Option<f32> {
    let k = &theme.kit;
    let g = &k.glass;
    if level.blur <= 0.0 || g.legibility.mode != "enforce" {
        return None;
    }
    Some(min_alpha(level.tint.with_alpha(1.0), g.legibility.backdrop, &[k.text_on_glass, k.dim_on_glass], 4.5))
}

pub fn effective_quality(theme: &Theme, ctx: &Context) -> Quality {
    let mut q = theme.kit.glass.quality.min(ctx.app_quality);
    if !ctx.transparency_enabled {
        q = q.min(Quality::Off);
    }
    if ctx.software_renderer || ctx.cpu_adapter {
        q = q.min(Quality::Reduced);
    }
    q
}

pub fn resolve(theme: &Theme, ctx: &Context) -> Effective {
    let k = &theme.kit;
    let g = &k.glass;
    let q = effective_quality(theme, ctx);
    let mut notes = Vec::new();
    let mut levels = [eff(&g.levels.regular), eff(&g.levels.thick), eff(&g.levels.lite), eff(&g.levels.clear), eff(&g.levels.solid)];
    let originals = [&g.levels.regular, &g.levels.thick, &g.levels.lite, &g.levels.clear, &g.levels.solid];
    let names = ["regular", "thick", "lite", "clear", "solid"];
    let mut rim = g.rim.clone();
    let mut spec = g.specular.clone();
    let mut noise = g.noise;
    let mut flat_border = false;
    let mut quality_code = 0;
    let mut text_on_glass = k.text_on_glass;
    let mut dim_on_glass = k.dim_on_glass;
    let mut hc_border = Rgba([255, 255, 255, 255]);
    let mut accent = k.accent;
    let mut text = k.text;
    let mut dim = k.dim;
    let mut scrim = g.scrim;
    let mut shadow = g.shadow.clone();

    if ctx.high_contrast {
        quality_code = 3;
        flat_border = true;
        let [win, txt, hl] = ctx.hc;
        for l in levels.iter_mut() {
            *l = EffLevel { blur: 0.0, tint: win, sheen: 0.0, spec: 0.0 };
        }
        spec.intensity = 0.0;
        noise = 0.0;
        text_on_glass = txt;
        dim_on_glass = txt;
        text = txt;
        dim = txt;
        accent = hl;
        hc_border = txt;
        scrim = win.with_alpha(0.6);
        shadow.color = Rgba([0, 0, 0, 0]);
        notes.push("high contrast: system colours, flat 2 px border".into());
    } else {
        match q {
            Quality::Full => {
                // the floor covers the levels that carry text: regular and thick. `clear` hosts icons only (design doc 4.1:
                // over clear, text needs a pill), so the floor does not apply to it.
                for (i, l) in levels.iter_mut().enumerate().take(2) {
                    if let Some(floor) = legibility_floor(theme, originals[i]) {
                        if l.tint.alpha() < floor {
                            notes.push(format!("{}: tint alpha {:.3} clamped up to the legibility floor {:.3}", names[i], l.tint.alpha(), floor));
                            l.tint = l.tint.with_alpha(floor);
                        }
                    }
                }
            }
            Quality::Reduced => {
                quality_code = 1;
                for (i, l) in levels.iter_mut().enumerate() {
                    let was_blurred = originals[i].blur > 0.0;
                    l.blur = 0.0;
                    if was_blurred {
                        l.tint = l.tint.with_alpha(l.tint.alpha().max(0.92));
                    }
                }
                // `clear` resolves to `regular` when the lens pass is off (design doc 4.3)
                levels[3] = levels[0].clone();
                noise = 0.0;
                notes.push("reduced: no blur, alpha raised to >= 0.92, no noise, no lens".into());
            }
            Quality::Off => {
                quality_code = 2;
                let solid = levels[4].clone();
                for l in levels.iter_mut() {
                    *l = EffLevel { blur: 0.0, tint: solid.tint, sheen: 0.0, spec: 0.0 };
                }
                rim.width = 1.0;
                spec.intensity = 0.0;
                noise = 0.0;
                notes.push("off: every material is solid, 1 px rim, no specular".into());
            }
        }
    }
    Effective {
        quality_code,
        quality: q,
        regular: levels[0].clone(),
        thick: levels[1].clone(),
        lite: levels[2].clone(),
        clear: levels[3].clone(),
        solid: levels[4].clone(),
        rim_width: rim.width,
        rim_inner: rim.inner,
        rim_mid: rim.mid,
        rim_end: rim.end,
        rim_outer: rim.outer,
        spec_intensity: spec.intensity,
        spec_angle: spec.angle,
        spec_spread: spec.spread.clamp(10.0, 85.0),
        spec_back: spec.back,
        spec_color: spec.color,
        noise,
        shadow,
        scrim,
        text,
        dim,
        accent,
        text_on_glass,
        dim_on_glass,
        radius_surface: k.radius.surface,
        radius_control: k.radius.control,
        pill: k.radius.pill,
        lens_enabled: !ctx.high_contrast && q == Quality::Full,
        lens: g.lens.clone(),
        flat_border,
        hc_border,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dark() -> Theme {
        Theme::from_json(include_str!("../themes/liquid-dark.json")).unwrap()
    }
    fn light() -> Theme {
        Theme::from_json(include_str!("../themes/liquid-light.json")).unwrap()
    }

    #[test]
    fn parses_colours() {
        assert_eq!(Rgba::parse("#121821c7"), Some(Rgba([0x12, 0x18, 0x21, 0xc7])));
        assert_eq!(Rgba::parse("#2ee6d6"), Some(Rgba([0x2e, 0xe6, 0xd6, 255])));
        assert_eq!(Rgba::parse("2ee6d6"), None);
        assert_eq!(Rgba::parse("#12"), None);
    }

    #[test]
    fn both_themes_parse() {
        assert_eq!(dark().kit.glass.levels.regular.blur, 8.0);
        assert_eq!(light().kit.radius.surface, 14.0);
        assert!(Theme::from_json("{}").is_err());
    }

    #[test]
    fn contrast_basics() {
        assert!((contrast([0.0; 3], [1.0; 3]) - 21.0).abs() < 1e-3);
        assert!((contrast([0.5; 3], [0.5; 3]) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn floor_dark_matches_design_doc() {
        let t = dark();
        let f = legibility_floor(&t, &t.kit.glass.levels.regular).unwrap();
        assert!((f - 0.765).abs() < 0.03, "dark floor {f}");
        // the shipped default alpha (0xc7 = 0.78) is above the floor
        assert!(t.kit.glass.levels.regular.tint.alpha() >= f);
    }

    #[test]
    fn floor_light_matches_design_doc() {
        let t = light();
        let f = legibility_floor(&t, &t.kit.glass.levels.regular).unwrap();
        assert!((f - 0.79).abs() < 0.03, "light floor {f}");
        assert!(t.kit.glass.levels.regular.tint.alpha() >= f);
    }

    #[test]
    fn clear_is_not_clamped_but_regular_and_thick_are() {
        let e = resolve(&dark(), &Context::default());
        assert!(e.clear.tint.alpha() < 0.2, "clear keeps its authored alpha: {}", e.clear.tint.alpha());
        assert!(e.thick.tint.alpha() >= 0.76);
        let r = resolve(&dark(), &Context { app_quality: Quality::Reduced, ..Context::default() });
        assert_eq!(r.clear, r.regular, "clear resolves to regular in reduced");
    }

    #[test]
    fn lite_has_no_floor() {
        let t = dark();
        assert_eq!(legibility_floor(&t, &t.kit.glass.levels.lite), None);
    }

    #[test]
    fn enforce_clamps_a_too_transparent_level() {
        let mut t = dark();
        t.kit.glass.levels.regular.tint = t.kit.glass.levels.regular.tint.with_alpha(0.3);
        let e = resolve(&t, &Context::default());
        assert!(e.regular.tint.alpha() > 0.7, "{}", e.regular.tint.alpha());
        assert!(!e.notes.is_empty());
        t.kit.glass.legibility.mode = "warn".into();
        let e = resolve(&t, &Context::default());
        assert!((e.regular.tint.alpha() - 0.3).abs() < 0.01);
    }

    #[test]
    fn quality_ladder() {
        let t = dark();
        let full = resolve(&t, &Context::default());
        assert_eq!(full.quality, Quality::Full);
        assert!(full.regular.blur > 0.0 && full.lens_enabled);

        let reduced = resolve(&t, &Context { app_quality: Quality::Reduced, ..Context::default() });
        assert_eq!(reduced.quality_code, 1);
        assert_eq!(reduced.regular.blur, 0.0);
        assert!(reduced.regular.tint.alpha() >= 0.92 - 0.005);
        assert!(!reduced.lens_enabled);
        // lite keeps its translucent tint in reduced
        assert!(reduced.lite.tint.alpha() < 0.2);

        let off = resolve(&t, &Context { transparency_enabled: false, ..Context::default() });
        assert_eq!(off.quality_code, 2);
        assert_eq!(off.regular.tint, off.solid.tint);
        assert_eq!(off.regular.tint.alpha(), 1.0);
        assert_eq!(off.spec_intensity, 0.0);
        assert!(!off.lens_enabled);
    }

    #[test]
    fn quality_is_never_raised() {
        let mut t = dark();
        t.kit.glass.quality = Quality::Reduced;
        let e = resolve(&t, &Context { app_quality: Quality::Full, ..Context::default() });
        assert_eq!(e.quality, Quality::Reduced);
        let sw = resolve(&dark(), &Context { software_renderer: true, ..Context::default() });
        assert_eq!(sw.quality, Quality::Reduced);
    }

    #[test]
    fn high_contrast_uses_system_colours() {
        let ctx = Context { high_contrast: true, ..Context::default() };
        let e = resolve(&dark(), &ctx);
        assert_eq!(e.quality_code, 3);
        assert!(e.flat_border);
        assert_eq!(e.regular.tint, ctx.hc[0]);
        assert_eq!(e.text_on_glass, ctx.hc[1]);
        assert_eq!(e.regular.blur, 0.0);
    }
}

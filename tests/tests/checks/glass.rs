//! G1 to G3: the tokens of the glass (S-D values, the three new colours) and the quality ladder, read back through a
//! window's `Theme.t`.

use super::{Check, Entry, color, ensure};
use nuk::theme::{GlassQuality, Persist, SystemOverrides, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
use nuk_tests::ui::{GlassProbe, ProbeWindow, Theme};
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![
        ("G1", "new tokens and S-D values in the Theme.t default", g1_defaults),
        ("G2", "S-D values arrive in both themes, with the level overrides", g2_sd_values),
        ("G3", "glass off/reduced through the store, read back from Theme.t", g3_quality_ladder),
        ("G4", "a flat surface builds no shadow, and a ghost Button builds no glass surface", g4_cost),
    ]
}

/// The number of items in the root item tree of the component `name` of `ui/probe.slint`, read from the code the Slint
/// compiler generated (`const ITEM_TREE: [ItemTreeNode; N]`). It is what an instance builds up front, hidden items
/// included; an `if` is one node here and its content is built only while it holds. (The testing backend's element
/// search skips hidden items, so it cannot count them.)
fn root_items(generated: &str, name: &str) -> Result<usize, String> {
    let marker = format!("struct Inner{name} ");
    let at = generated.find(&marker).ok_or_else(|| format!("no `{marker}` in the generated code"))?;
    let rest = &generated[at..];
    let tree = rest.find("const ITEM_TREE").ok_or("no ITEM_TREE after it")?;
    let digits: String = rest[tree..].chars().skip_while(|c| *c != ';').skip(1).skip_while(|c| c.is_whitespace()).take_while(char::is_ascii_digit).collect();
    digits.parse().map_err(|_| format!("the size of the item tree of {name} is not a number ({digits:?})"))
}

/// G4: the cost of what is not drawn. A surface with `elevated: false` must not build the shadow (four clipped strips and
/// the corner notches, a dozen items); a ghost Button has no glass surface, so it must not build one.
fn g4_cost() -> Check {
    let generated = std::fs::read_to_string(env!("SLINT_INCLUDE_GENERATED")).map_err(|e| e.to_string())?;
    let mut n = std::collections::BTreeMap::new();
    for name in ["GlassCostElevated", "GlassCostFlat", "GlassCostGhost", "GlassCostStandard"] {
        let items = root_items(&generated, name)?;
        println!("# G4 {name}: {items} items in the root tree");
        n.insert(name, items);
    }
    // Before the change both surfaces and both buttons held the same 41 and 56 items (the shadow and the ghost's surface
    // were `visible: false`, not absent). Budgets: the root tree of a surface is its layers without the shadow (the
    // shadow is an `if` that builds its 17 items only while it is needed), and a ghost Button has no surface items.
    ensure(n["GlassCostFlat"] <= 30, || format!("a surface builds {} items up front (budget 30): the shadow is not an `if`", n["GlassCostFlat"]))?;
    ensure(n["GlassCostGhost"] <= 30, || format!("a ghost button builds {} items up front (budget 30): its glass surface is not an `if`", n["GlassCostGhost"]))
}
fn store() -> Result<ThemeStore, String> {
    ThemeStore::new(
        ThemeStoreConfig::new("dev.nuk.tests")
            .user_dir(UserDir::None)
            .persist(Persist::None)
            .app_defaults("dark", nuk_tests::APP_DARK)
            .app_defaults("light", nuk_tests::APP_LIGHT),
    )
    .map_err(|e| e.to_string())
}

fn light() -> ThemeId {
    ThemeId::builtin("liquid-light")
}

/// G1: the literal in `tokens.slint` carries the new tokens and the S-D values of Liquid Dark (P1 compares the whole
/// struct with the resolved theme; this names the values), and the glass probe, with every material and flag,
/// instantiates.
fn g1_defaults() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let t = ui.global::<Theme>().get_t();
    ensure((t.track, t.text_background, t.on_system_red, t.thumb) == (color(0xffffff1f), color(0x00000038), color(0x1a0306ff), color(0xffffff14)), || {
        format!("new tokens: {:?} {:?} {:?} {:?}", t.track, t.text_background, t.on_system_red, t.thumb)
    })?;
    // Phase 4 (phase-4-themes-editor.md 4.3): the brighter dim and faint, the 3:1 line-strong, no lite hairline in dark.
    ensure((t.label_secondary, t.label_tertiary, t.border) == (color(0x98a2b0ff), color(0x86909fff), color(0xffffff5c)), || {
        format!("dark dim, faint, line-strong: {:?} {:?} {:?}", t.label_secondary, t.label_tertiary, t.border)
    })?;
    ensure(t.glass.lite.rim.outer == color(0x00000000), || format!("dark lite rim.outer {:?}", t.glass.lite.rim.outer))?;
    ensure(t.glass.regular.rim.mid == color(0xffffff1f), || format!("dark rim.mid: {:?}", t.glass.regular.rim.mid))?;
    ensure(t.glass.thick.specular.intensity == 0.25 && t.glass.solid.specular.intensity == 0.0, || "level specular".into())?;
    GlassProbe::new().map(|_| ()).map_err(|e| e.to_string())
}

/// G2: Liquid Dark and Liquid Light carry the S-D tuning: rim.mid, the dark light-theme rim, the light specular
/// intensity and the per-level multipliers baked in as level overrides.
fn g2_sd_values() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    let g = |ui: &ProbeWindow| ui.global::<Theme>().get_t().glass;

    let dark = g(&ui);
    ensure(dark.regular.rim.mid == color(0xffffff1f), || format!("dark rim.mid {:?}", dark.regular.rim.mid))?;
    ensure(dark.regular.rim.inner == color(0xffffff40) && dark.regular.rim.end == color(0xffffff00), || "dark rim inner/end".into())?;
    let intensities = |g: &nuk_tests::ui::KitGlass| {
        [g.regular.specular.intensity, g.thick.specular.intensity, g.lite.specular.intensity, g.clear.specular.intensity, g.solid.specular.intensity]
    };
    ensure(intensities(&dark) == [0.35, 0.25, 0.14, 0.49, 0.0], || format!("dark intensities {:?}", intensities(&dark)))?;

    store.select(&light()).map_err(|e| e.to_string())?;
    let l = g(&ui);
    ensure(l.regular.rim.inner == color(0x1b2b4a38), || format!("light rim.inner {:?}", l.regular.rim.inner))?;
    ensure(l.regular.rim.mid == color(0x1b2b4a1f), || format!("light rim.mid {:?}", l.regular.rim.mid))?;
    ensure(l.regular.rim.end == color(0x1b2b4a00), || format!("light rim.end {:?}", l.regular.rim.end))?;
    ensure(intensities(&l) == [0.8, 0.56, 0.24, 0.8, 0.0], || format!("light intensities {:?}", intensities(&l)))?;
    let t = ui.global::<Theme>().get_t();
    ensure(
        (t.track, t.text_background, t.on_system_red, t.thumb) == (color(0x0000001f), color(0xffffffb3), color(0xffffffff), color(0xffffffe6)),
        || "light new tokens".into(),
    )?;
    // Phase 4: the deep teal accent with white on it, the darker danger, the lite hairline.
    ensure((t.accent, t.on_accent, t.system_red, t.focus_indicator) == (color(0x077066ff), color(0xffffffff), color(0xc0293aff), color(0x077066ff)), || {
        format!("light accent, on-accent, danger, focus: {:?} {:?} {:?} {:?}", t.accent, t.on_accent, t.system_red, t.focus_indicator)
    })?;
    ensure(t.glass.lite.rim.outer == color(0x0000001f), || format!("light lite rim.outer {:?}", t.glass.lite.rim.outer))
}

/// G3: a glass quality ceiling of `off` (and transparency off) makes every level the solid one with no noise, `reduced`
/// has no blur and an almost opaque tint, and `full` comes back.
fn g3_quality_ladder() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    let levels = |ui: &ProbeWindow| {
        let g = ui.global::<Theme>().get_t().glass;
        (g.noise, [g.regular, g.thick, g.lite, g.clear, g.solid])
    };

    store.set_glass_quality(GlassQuality::Off);
    let (noise, ls) = levels(&ui);
    ensure(noise == 0.0, || format!("off: noise {noise}"))?;
    for (i, l) in ls.iter().enumerate() {
        ensure(l.tint == ls[4].tint, || format!("off: level {i} tint {:?} is not the solid {:?}", l.tint, ls[4].tint))?;
        ensure(l.blur == 0.0 && l.sheen == 0.0 && l.specular.intensity == 0.0 && l.rim.width == 1.0, || format!("off: level {i} is not flat"))?;
    }
    ensure(ls[4].tint == color(0x161b22ff), || "off: the solid tint is the theme's".into())?;

    store.set_glass_quality(GlassQuality::Reduced);
    let (noise, ls) = levels(&ui);
    ensure(noise == 0.0, || "reduced: noise".into())?;
    for (i, l) in ls.iter().enumerate() {
        ensure(l.blur == 0.0 && l.tint.alpha() >= 235, || format!("reduced: level {i} blur {} alpha {}", l.blur, l.tint.alpha()))?;
    }

    store.set_glass_quality(GlassQuality::Full);
    let (noise, ls) = levels(&ui);
    ensure(noise == 0.02 && ls[0].blur == 8.0, || "full does not come back".into())?;

    // the system override reaches the window the same way
    // (`SystemOverrides` is `#[non_exhaustive]`: start from the default and set the field.)
    let mut no_transparency = SystemOverrides::default();
    no_transparency.transparency = false;
    store.set_system_overrides(no_transparency);
    ensure(levels(&ui).1[0].tint == color(0x161b22ff), || "transparency off: not solid".into())?;
    store.set_system_overrides(SystemOverrides::default());
    ensure(levels(&ui).1[0].blur == 8.0, || "transparency back on".into())
}

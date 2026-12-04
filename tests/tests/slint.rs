//! Integration checks of the kit with a real Slint component, on Slint's testing backend (no window, no GPU).
//!
//! `harness = false`: one thread, one Slint platform. Each check prints `PASS <id> <name>` or
//! `FAIL <id> <name>: <reason>`; the process exits with 1 when any check fails.
//!
//! P0 compile smoke, P1 default literal == liquid-dark, P2 apply through `glue!`, P3 app tokens,
//! P4 title bar (WP3, now in checks/title_bar.rs), P5 two windows, one fixed.
//!
//! Phase 3: the widget checks live in checks/<family>.rs (phase-3-widgets.md section 9.1); a family that is not built
//! yet prints SKIP.

#![allow(unreachable_pub)] // the check modules are pub mod for the wave-2 packages; this is a test binary

use i_slint_backend_testing as testing;
use nuk::theme::{Persist, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
use nuk_tests::ui::{AppTheme, KitTokens, ProbeWindow, Theme};
use slint::ComponentHandle;
use std::panic::{AssertUnwindSafe, catch_unwind};

mod checks;
use checks::{Check, Entry, color, ensure};

fn config() -> ThemeStoreConfig {
    ThemeStoreConfig::new("dev.nuk.tests")
        .user_dir(UserDir::None)
        .persist(Persist::None)
        .app_defaults("dark", nuk_tests::APP_DARK)
        .app_defaults("light", nuk_tests::APP_LIGHT)
}

fn store() -> Result<ThemeStore, String> {
    ThemeStore::new(config()).map_err(|e| e.to_string())
}

fn dark() -> ThemeId {
    ThemeId::builtin("liquid-dark")
}
fn light() -> ThemeId {
    ThemeId::builtin("liquid-light")
}

/// P0: `ui/probe.slint` imports every kit `.slint` file and compiled (the build script ran the Slint compiler).
/// Here: the component can be created and its globals are reachable.
fn p0_compile_smoke() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let t = ui.global::<Theme>().get_t();
    ensure(t.glass.thick.blur > 0.0, || "Theme.t.glass.thick.blur should be > 0".into())?;
    ensure(!ui.global::<AppTheme>().get_t().label.is_empty(), || "AppTheme.t.label is empty".into())
}

/// P1: before any apply, `Theme.t` (the literal in tokens.slint) equals the resolved liquid-dark.
fn p1_default_matches_liquid_dark() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    let json = serde_json::to_value(&store.resolved().slint).map_err(|e| e.to_string())?;
    let expected: KitTokens = nuk::__private::from_value(&json).map_err(|e| e.to_string())?;
    let actual = ui.global::<Theme>().get_t();
    ensure(actual == expected, || {
        format!("tokens.slint default differs from liquid-dark.json\n  slint: {actual:#?}\n  rust:  {expected:#?}")
    })
}

/// P2: apply liquid-dark, then liquid-light, through `glue!`: no error, and a probe property bound to
/// `Theme.t.accent` changes.
fn p2_apply_through_glue() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    ensure(ui.get_accent() == color(0x2ee6d6ff), || format!("dark accent: {:?}", ui.get_accent()))?;
    ensure(ui.get_thick_tint() == color(0x121821d9), || format!("dark thick tint: {:?}", ui.get_thick_tint()))?;

    store.select(&light()).map_err(|e| e.to_string())?;
    ensure(ui.get_accent() == color(0x077066ff), || format!("light accent: {:?}", ui.get_accent()))?;
    ensure(ui.get_thick_tint() == color(0xf6f8fbe0), || format!("light thick tint: {:?}", ui.get_thick_tint()))?;
    let t = ui.global::<Theme>().get_t();
    ensure(t.glass.thick.rim.width == 1.5 && t.radius.capsule_from == 34.0 && t.font.weight_medium == 500, || "nested values did not arrive".into())?;
    ensure(t.font.weight_bold == 700 && t.motion.spring && t.font.scale == 1.0, || "the schema version 2 values did not arrive".into())?;
    ensure(t.motion.fast == 120, || format!("motion.fast = {}", t.motion.fast))?;

    store.select(&dark()).map_err(|e| e.to_string())?;
    ensure(ui.get_accent() == color(0x2ee6d6ff), || "back to dark failed".into())
}

/// P3: app tokens: defaults applied; a user app key overrides; a wrong-typed app key gives a diagnostic with
/// its path; the theme still applies.
fn p3_app_tokens() -> Check {
    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    ensure(ui.get_meter_green() == color(0x36d145ff), || format!("dark default: {:?}", ui.get_meter_green()))?;

    let id = store.add_theme_json(
        "probe-app",
        r##"{ "name": "Probe App", "mode": "dark",
              "kit": { "accent": "#3aa0ff" },
              "app": { "meter-green": "#010203", "meter-red": "not-a-colour", "gap": 12 } }"##,
    );
    store.select(&id).map_err(|e| e.to_string())?;
    ensure(ui.get_accent() == color(0x3aa0ffff), || "the theme did not apply".into())?;
    ensure(ui.get_meter_green() == color(0x010203ff), || format!("user app key: {:?}", ui.get_meter_green()))?;
    let app = ui.global::<AppTheme>().get_t();
    ensure(app.meter_red == color(0xff5c6cff), || format!("a bad key falls back to the base: {:?}", app.meter_red))?;
    ensure(app.gap == 12.0 && app.label == "dark", || "other app keys wrong".into())?;
    let diags = store.diagnostics(&id);
    ensure(diags.iter().any(|d| d.path == "app.meter-red"), || format!("no diagnostic for app.meter-red: {diags:?}"))?;

    store.select(&light()).map_err(|e| e.to_string())?;
    ensure(ui.get_meter_green() == color(0x1f9d2fff), || "light app default".into())
}

/// P5: one store, two windows; one follows the selection, one is fixed.
fn p5_two_windows() -> Check {
    let a = ProbeWindow::new().map_err(|e| e.to_string())?;
    let b = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    store.attach(&a).map_err(|e| e.to_string())?;
    store.attach_fixed(&b, &light()).map_err(|e| e.to_string())?;
    ensure(a.get_accent() == color(0x2ee6d6ff), || "a starts dark".into())?;
    ensure(b.get_accent() == color(0x077066ff), || "b is fixed to light".into())?;

    let id = store.add_theme_json("p5", r##"{ "name": "P5", "mode": "dark", "kit": { "accent": "#123456" } }"##);
    store.select(&id).map_err(|e| e.to_string())?;
    ensure(a.get_accent() == color(0x123456ff), || "a follows".into())?;
    ensure(b.get_accent() == color(0x077066ff), || "b stays on light".into())?;
    ensure(b.get_meter_green() == color(0x1f9d2fff), || "b keeps the light app tokens".into())?;

    drop(b);
    store.select(&light()).map_err(|e| e.to_string())?;
    ensure(a.get_accent() == color(0x077066ff), || "a follows after b is gone".into())?;
    match store.attach_fixed(&a, &ThemeId::user("missing")) {
        Err(_) => Ok(()),
        Ok(()) => Err("attach_fixed to an unknown id must fail".into()),
    }
}

fn main() {
    testing::init_no_event_loop();
    let mut all: Vec<Entry> = vec![
        ("P0", "compile smoke: probe imports every kit file", p0_compile_smoke),
        ("P1", "Theme.t default == resolved liquid-dark", p1_default_matches_liquid_dark),
        ("P2", "apply dark then light through glue!", p2_apply_through_glue),
        ("P3", "app tokens: defaults, override, bad key", p3_app_tokens),
        ("P5", "two windows, one fixed", p5_two_windows),
    ];
    // P4 (the title bar) is in checks::title_bar. Order: the foundation, then the families by wave.
    for family in [
        checks::title_bar::checks(),
        checks::glass::checks(),
        checks::focus::checks(),
        checks::icon::checks(),
        checks::motion::checks(),
        checks::type_style::checks(),
        checks::form::checks(),
        checks::scroll::checks(),
        checks::stubs::checks(),
        checks::spikes::checks(),
        checks::button::checks(),
        checks::popover::checks(),
        checks::switch::checks(),
        checks::slider::checks(),
        checks::meter::checks(),
        checks::text_field::checks(),
        checks::segmented::checks(),
        checks::select::checks(),
        checks::menu::checks(),
        checks::dialog::checks(),
        checks::drawer::checks(),
        checks::toast::checks(),
        checks::tooltip::checks(),
        checks::card::checks(),
        checks::banner::checks(),
        checks::tabs::checks(),
        checks::reorder::checks(),
        checks::color_field::checks(),
        checks::theme_editor::checks(),
        checks::glue_editor::checks(),
    ] {
        all.extend(family);
    }
    let checks = all;
    let mut failed = 0;
    for (id, name, check) in checks {
        match catch_unwind(AssertUnwindSafe(check)) {
            Ok(Ok(())) => println!("PASS {id} {name}"),
            Ok(Err(m)) if m.starts_with("SKIP:") => println!("SKIP {id} ({})", &m["SKIP:".len()..]),
            Ok(Err(m)) => {
                failed += 1;
                println!("FAIL {id} {name}: {m}");
            }
            Err(p) => {
                failed += 1;
                let m = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                println!("FAIL {id} {name}: panic: {m}");
            }
        }
    }
    if failed > 0 {
        std::process::exit(1);
    }
}

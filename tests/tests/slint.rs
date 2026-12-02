//! Integration checks of the kit with a real Slint component, on Slint's testing backend (no window, no GPU).
//!
//! `harness = false`: one thread, one Slint platform. Each check prints `PASS <id> <name>` or
//! `FAIL <id> <name>: <reason>`; the process exits with 1 when any check fails.
//!
//! P0 compile smoke, P1 default literal == liquid-dark, P2 apply through `glue!`, P3 app tokens,
//! P4 title bar (WP3), P5 two windows, one fixed.

use i_slint_backend_testing as testing;
use nuk::theme::{Persist, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
use nuk_tests::ui::{AppTheme, KitTokens, ProbeWindow, Theme, WindowChrome};
use slint::{Color, ComponentHandle};
use std::panic::{AssertUnwindSafe, catch_unwind};

type Check = Result<(), String>;
type Entry = (&'static str, &'static str, fn() -> Check);

fn color(rgba: u32) -> Color {
    Color::from_argb_u8((rgba & 0xff) as u8, (rgba >> 24) as u8, (rgba >> 16) as u8, (rgba >> 8) as u8)
}

fn ensure(cond: bool, msg: impl FnOnce() -> String) -> Check {
    if cond { Ok(()) } else { Err(msg()) }
}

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
    ensure(ui.get_accent() == color(0x0fa89bff), || format!("light accent: {:?}", ui.get_accent()))?;
    ensure(ui.get_thick_tint() == color(0xf6f8fbe0), || format!("light thick tint: {:?}", ui.get_thick_tint()))?;
    let t = ui.global::<Theme>().get_t();
    ensure(t.glass.thick.rim.width == 1.5 && t.radius.pill && t.font.weight_medium == 500, || "nested values did not arrive".into())?;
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

/// The one place that uses the testing backend's search API (an internal Slint crate whose API may move).
fn find_by_label(ui: &ProbeWindow, label: &str) -> Option<testing::ElementHandle> {
    testing::ElementQuery::from_root(ui).match_accessible_label(label).find_first()
}

/// P4: TitleBar: the caption buttons are found by accessible label and invoked through their default action;
/// the `WindowChrome` callbacks fire; "Maximize" becomes "Restore" while maximized; with `maximizable = false`
/// no maximize element exists.
fn p4_title_bar() -> Check {
    use std::cell::Cell;
    use std::rc::Rc;

    let ui = ProbeWindow::new().map_err(|e| e.to_string())?;
    let chrome = ui.global::<WindowChrome>();
    let (min, max, close) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    chrome.on_minimize({
        let n = min.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_toggle_maximize({
        let n = max.clone();
        move || n.set(n.get() + 1)
    });
    chrome.on_close({
        let n = close.clone();
        move || n.set(n.get() + 1)
    });

    for (label, counter) in [("Minimize", &min), ("Maximize", &max), ("Close", &close)] {
        let button = find_by_label(&ui, label).ok_or_else(|| format!("no element with accessible label {label:?}"))?;
        ensure(button.accessible_label().as_deref() == Some(label), || format!("{label}: wrong accessible label"))?;
        ensure(counter.get() == 0, || format!("{label}: fired before the invoke"))?;
        button.invoke_accessible_default_action();
        ensure(counter.get() == 1, || format!("{label}: default action did not fire its WindowChrome callback"))?;
    }

    chrome.set_maximized(true);
    ensure(find_by_label(&ui, "Restore").is_some(), || "no Restore button while maximized".into())?;
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize still present while maximized".into())?;
    chrome.set_maximized(false);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "no Maximize button after restore".into())?;

    chrome.set_maximizable(false);
    ensure(find_by_label(&ui, "Maximize").is_none(), || "Maximize exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Restore").is_none(), || "Restore exists although maximizable is false".into())?;
    ensure(find_by_label(&ui, "Minimize").is_some() && find_by_label(&ui, "Close").is_some(), || {
        "Minimize and Close must stay when maximizable is false".into()
    })?;
    chrome.set_maximizable(true);
    ensure(find_by_label(&ui, "Maximize").is_some(), || "Maximize did not come back".into())
}

/// P5: one store, two windows; one follows the selection, one is fixed.
fn p5_two_windows() -> Check {
    let a = ProbeWindow::new().map_err(|e| e.to_string())?;
    let b = ProbeWindow::new().map_err(|e| e.to_string())?;
    let store = store()?;
    store.attach(&a).map_err(|e| e.to_string())?;
    store.attach_fixed(&b, &light()).map_err(|e| e.to_string())?;
    ensure(a.get_accent() == color(0x2ee6d6ff), || "a starts dark".into())?;
    ensure(b.get_accent() == color(0x0fa89bff), || "b is fixed to light".into())?;

    let id = store.add_theme_json("p5", r##"{ "name": "P5", "mode": "dark", "kit": { "accent": "#123456" } }"##);
    store.select(&id).map_err(|e| e.to_string())?;
    ensure(a.get_accent() == color(0x123456ff), || "a follows".into())?;
    ensure(b.get_accent() == color(0x0fa89bff), || "b stays on light".into())?;
    ensure(b.get_meter_green() == color(0x1f9d2fff), || "b keeps the light app tokens".into())?;

    drop(b);
    store.select(&light()).map_err(|e| e.to_string())?;
    ensure(a.get_accent() == color(0x0fa89bff), || "a follows after b is gone".into())?;
    match store.attach_fixed(&a, &ThemeId::user("missing")) {
        Err(_) => Ok(()),
        Ok(()) => Err("attach_fixed to an unknown id must fail".into()),
    }
}

fn main() {
    testing::init_no_event_loop();
    let checks: [Entry; 6] = [
        ("P0", "compile smoke: probe imports every kit file", p0_compile_smoke),
        ("P1", "Theme.t default == resolved liquid-dark", p1_default_matches_liquid_dark),
        ("P2", "apply dark then light through glue!", p2_apply_through_glue),
        ("P3", "app tokens: defaults, override, bad key", p3_app_tokens),
        ("P4", "title bar via accessibility", p4_title_bar),
        ("P5", "two windows, one fixed", p5_two_windows),
    ];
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

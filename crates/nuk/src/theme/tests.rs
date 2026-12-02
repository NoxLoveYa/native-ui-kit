//! Unit tests of the theme pipeline and the store core (no disk, no Slint window).

use super::parse::{self, Kind, expanded_leaves};
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const DARK: &str = include_str!("../../themes/liquid-dark.json");
const LIGHT: &str = include_str!("../../themes/liquid-light.json");
const SCHEMA: &str = include_str!("../../themes/schema.json");

fn config() -> ThemeStoreConfig {
    ThemeStoreConfig::new("dev.nuk.tests").user_dir(UserDir::None).persist(Persist::None)
}

fn store() -> ThemeStore {
    ThemeStore::new(config()).unwrap()
}

fn status(s: &ThemeStore, id: &ThemeId) -> ThemeStatus {
    s.themes().into_iter().find(|t| &t.id == id).map(|t| t.status).unwrap()
}

fn theme(name: &str, extends: Option<&str>, kit: &str) -> String {
    let ext = extends.map(|e| format!(r#""extends": "{e}","#)).unwrap_or_default();
    format!(r#"{{ "name": "{name}", "mode": "dark", {ext} "kit": {kit} }}"#)
}

fn rgba(s: &str) -> Rgba {
    Rgba::parse(s).unwrap()
}

#[test]
fn builtins_complete_and_clean() {
    for text in [DARK, LIGHT] {
        let header = parse::parse_header(text).unwrap();
        assert!(header.issues.is_empty(), "{:?}", header.issues);
        let composed = parse::compose(&header, None, false);
        assert!(composed.issues.is_empty(), "{:?}", composed.issues);
        assert!(composed.kit.is_some());
    }
    let s = store();
    let themes = s.themes();
    assert_eq!(themes.len(), 2);
    assert!(themes.iter().all(|t| t.status == ThemeStatus::Ok && t.origin == Origin::Builtin));
    assert_eq!(themes[0].id.as_str(), "builtin:liquid-dark");
    assert_eq!(themes[1].id.as_str(), "builtin:liquid-light");
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");
    assert_eq!(s.kit().accent, rgba("#2ee6d6"));
}

#[test]
fn theme_id_parse() {
    assert_eq!("liquid-dark".parse::<ThemeId>().unwrap().as_str(), "builtin:liquid-dark");
    assert_eq!("builtin:liquid-light".parse::<ThemeId>().unwrap().as_str(), "builtin:liquid-light");
    assert_eq!("user:Ocean".parse::<ThemeId>().unwrap().as_str(), "user:ocean");
    assert!("other:x".parse::<ThemeId>().is_err());
    assert!("user:".parse::<ThemeId>().is_err());
    assert!("".parse::<ThemeId>().is_err());
}

#[test]
fn merge_partial_user_theme() {
    let s = store();
    let id = s.add_theme_json(
        "ocean",
        &theme("Ocean", None, r##"{ "accent": "#3AA0FF", "radius": { "control": 12 }, "glass": { "levels": { "regular": { "tint": "#0d1a2acc" } } } }"##),
    );
    assert_eq!(status(&s, &id), ThemeStatus::Ok);
    s.select(&id).unwrap();
    let k = s.kit();
    let dark = ThemeStore::new(config()).unwrap().kit();
    assert_eq!(k.accent, rgba("#3aa0ff"));
    assert_eq!(k.radius.control, 12.0);
    assert_eq!(k.radius.surface, dark.radius.surface, "objects merge key by key");
    assert_eq!(k.glass.levels.regular.tint, rgba("#0d1a2acc"));
    assert_eq!(k.glass.levels.thick, dark.glass.levels.thick);
    assert_eq!(k.surface, dark.surface, "missing keys come from the base");
    assert_eq!(s.themes().len(), 3);
}

#[test]
fn light_mode_defaults_to_light_base() {
    let s = store();
    let id = s.add_theme_json("l", r#"{ "name": "L", "mode": "light" }"#);
    s.select(&id).unwrap();
    assert_eq!(s.kit().text, rgba("#14171c"));
}

#[test]
fn unknown_keys_warn_and_drop() {
    let s = store();
    let id = s.add_theme_json("typo", &theme("Typo", None, r##"{ "acent": "#ffffff", "accent": "#112233" }"##));
    assert_eq!(status(&s, &id), ThemeStatus::Warnings(1));
    let d = s.diagnostics(&id);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].severity, Severity::Warning);
    assert_eq!(d[0].path, "kit.acent");
    assert!(d[0].message.contains("unknown key 'kit.acent'"), "{}", d[0].message);
    s.select(&id).unwrap();
    assert_eq!(s.kit().accent, rgba("#112233"), "the theme loads; the good key applies");

    let top = s.add_theme_json("top", r#"{ "name": "T", "mode": "dark", "bogus": 1, "$schema": "./schema.json" }"#);
    let d = s.diagnostics(&top);
    assert_eq!(d.len(), 1, "$schema is not unknown: {d:?}");
    assert_eq!(d[0].path, "bogus");
}

#[test]
fn ranges_clamp_and_bad_values_fall_back() {
    let s = store();
    let id = s.add_theme_json(
        "bad",
        &theme(
            "Bad",
            None,
            r#"{ "radius": { "control": 99 }, "accent": "red", "motion": { "fast": -5 }, "font": { "weight-medium": 450.5 },
                 "glass": { "levels": { "thick": { "blur": 99, "rim": { "width": 0 } } } } }"#,
        ),
    );
    let diags = s.diagnostics(&id);
    let paths: Vec<&str> = diags.iter().map(|d| d.path.as_str()).collect();
    assert_eq!(diags.len(), 6, "{diags:?}");
    for p in ["kit.radius.control", "kit.accent", "kit.motion.fast", "kit.font.weight-medium", "kit.glass.levels.thick.blur", "kit.glass.levels.thick.rim.width"] {
        assert!(paths.contains(&p), "missing {p} in {paths:?}");
    }
    assert!(diags.iter().all(|d| d.severity == Severity::Warning));
    s.select(&id).unwrap();
    let k = s.kit();
    let base = store().kit();
    assert_eq!(k.radius.control, 32.0, "clamped");
    assert_eq!(k.accent, base.accent, "bad colour falls back to the base value");
    assert_eq!(k.motion.fast, 0, "clamped");
    assert_eq!(k.font.weight_medium, base.font.weight_medium, "non-integer falls back");
    assert_eq!(k.glass.levels.thick.blur, 24.0);
    assert_eq!(k.glass.levels.thick.rim.width, 1.0, "level override clamped to its range");
}

#[test]
fn extends_chain_cycle_unknown() {
    let s = store();
    let a = s.add_theme_json("a", &theme("A", None, r##"{ "accent": "#010101", "dim": "#020202" }"##));
    let b = s.add_theme_json("b", &theme("B", Some("user:a"), r##"{ "dim": "#030303" }"##));
    let c = s.add_theme_json("c", &theme("C", Some("user:b"), r##"{ "faint": "#040404" }"##));
    for id in [&a, &b, &c] {
        assert_eq!(status(&s, id), ThemeStatus::Ok);
    }
    s.select(&c).unwrap();
    let k = s.kit();
    assert_eq!((k.accent, k.dim, k.faint), (rgba("#010101"), rgba("#030303"), rgba("#040404")));

    let x = s.add_theme_json("x", &theme("X", Some("user:y"), "{}"));
    let y = s.add_theme_json("y", &theme("Y", Some("user:x"), "{}"));
    assert!(matches!(status(&s, &x), ThemeStatus::Broken(_)));
    assert!(matches!(status(&s, &y), ThemeStatus::Broken(_)));
    assert!(s.diagnostics(&y).iter().chain(&s.diagnostics(&x)).any(|d| d.message.contains("cycle")));
    let me = s.add_theme_json("me", &theme("Me", Some("user:me"), "{}"));
    assert!(matches!(status(&s, &me), ThemeStatus::Broken(_)));

    let u = s.add_theme_json("u", &theme("U", Some("user:nope"), "{}"));
    assert!(matches!(status(&s, &u), ThemeStatus::Broken(_)));
    assert!(s.diagnostics(&u)[0].message.contains("unknown base theme"));
    assert_eq!(s.select(&u), Err(SelectError::Broken(u.clone())));

    // depth: t1 extends a built-in (1 hop); t4 has 4 hops (allowed); t5 has 5 (error)
    let mut prev: Option<String> = None;
    let mut ids = Vec::new();
    for n in 1..=5 {
        let ext = prev.as_deref();
        ids.push(s.add_theme_json(&format!("t{n}"), &theme(&format!("T{n}"), ext, "{}")));
        prev = Some(format!("user:t{n}"));
    }
    assert_eq!(status(&s, &ids[3]), ThemeStatus::Ok);
    assert!(matches!(status(&s, &ids[4]), ThemeStatus::Broken(_)));
}

#[test]
fn schema_version_newer_is_error() {
    let s = store();
    let id = s.add_theme_json("v2", r#"{ "schema-version": 2, "name": "V2", "mode": "dark" }"#);
    assert_eq!(status(&s, &id), ThemeStatus::Broken(1));
    assert_eq!(s.diagnostics(&id)[0].path, "schema-version");
    let ok = s.add_theme_json("v1", r#"{ "schema-version": 1, "name": "V1", "mode": "dark" }"#);
    assert_eq!(status(&s, &ok), ThemeStatus::Ok);
}

#[test]
fn header_errors() {
    let s = store();
    for (stem, text) in [
        ("syntax", "{ not json"),
        ("array", "[]"),
        ("noname", r#"{ "mode": "dark" }"#),
        ("nomode", r#"{ "name": "N" }"#),
        ("badmode", r#"{ "name": "N", "mode": "blue" }"#),
        ("longname", &format!(r#"{{ "name": "{}", "mode": "dark" }}"#, "x".repeat(65))),
    ] {
        let id = s.add_theme_json(stem, text);
        assert!(matches!(status(&s, &id), ThemeStatus::Broken(_)), "{stem}");
        assert!(s.select(&id).is_err());
    }
    let d = s.diagnostics(&ThemeId::user("syntax"));
    assert!(d[0].message.contains("line 1 column"), "{}", d[0].message);
}

#[test]
fn normalize_level_overrides() {
    let s = store();
    let id = s.add_theme_json(
        "rim",
        &theme("Rim", None, r##"{ "glass": { "levels": { "thick": { "rim": { "inner": "#ff0000ff" } } } } }"##),
    );
    s.select(&id).unwrap();
    let k = s.kit();
    let base = store().kit();
    assert_eq!(k.glass.levels.thick.rim.inner, rgba("#ff0000"));
    assert_eq!(k.glass.levels.thick.rim.mid, base.glass.rim.mid, "the rest comes from glass.rim");
    assert_eq!(k.glass.levels.thick.rim.width, base.glass.rim.width);
    assert_eq!(k.glass.levels.regular.rim, base.glass.rim, "other levels are plain copies");
    assert_eq!(k.glass.levels.regular.shadow, base.glass.shadow);

    // changing glass.rim after the fact flows into levels without overrides, not into overridden fields
    let id2 = s.add_theme_json(
        "rim2",
        &theme("Rim2", Some("user:rim"), r##"{ "glass": { "rim": { "mid": "#00ff00" } } }"##),
    );
    s.select(&id2).unwrap();
    let k = s.kit();
    assert_eq!(k.glass.levels.regular.rim.mid, rgba("#00ff00"));
    assert_eq!(k.glass.levels.thick.rim.mid, rgba("#00ff00"));
    assert_eq!(k.glass.levels.thick.rim.inner, rgba("#ff0000"), "the parent's level override survives");
}

fn schema_signature(node: &Value) -> String {
    if node.get("pattern").is_some() {
        return "colour".into();
    }
    if let Some(e) = node.get("enum").and_then(Value::as_array) {
        return format!("enum {}", e.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("|"));
    }
    let num = |k: &str| node.get(k).and_then(Value::as_f64).unwrap();
    match node["type"].as_str().unwrap() {
        "number" => format!("number {}..{}", num("minimum"), num("maximum")),
        "integer" => format!("integer {}..{}", num("minimum"), num("maximum")),
        "boolean" => "boolean".into(),
        "string" => format!("string {}..{}", num("minLength"), num("maxLength")),
        t => panic!("unexpected leaf type {t}"),
    }
}

fn kind_signature(k: Kind) -> String {
    match k {
        Kind::Colour => "colour".into(),
        Kind::Length(lo, hi) | Kind::Float(lo, hi) => format!("number {lo}..{hi}"),
        Kind::Int(lo, hi) => format!("integer {lo}..{hi}"),
        Kind::Duration(max) => format!("integer 0..{max}"),
        Kind::Bool => "boolean".into(),
        Kind::Str(max) => format!("string 1..{max}"),
        Kind::Enum(o) => format!("enum {}", o.join("|")),
    }
}

fn schema_leaves(node: &Value, root: &Value, path: &str, out: &mut BTreeMap<String, String>) {
    let node = match node.get("$ref").and_then(Value::as_str) {
        Some(r) => r.strip_prefix("#/").unwrap().split('/').fold(root, |n, k| &n[k]),
        None => node,
    };
    if node.get("type").and_then(Value::as_str) == Some("object") {
        assert_eq!(node["additionalProperties"], Value::Bool(false), "{path} must be closed");
        assert!(node.get("required").is_none(), "{path} must not require keys");
        for (k, v) in node["properties"].as_object().unwrap() {
            let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
            schema_leaves(v, root, &p, out);
        }
    } else {
        out.insert(path.to_string(), schema_signature(node));
    }
}

fn json_leaves(v: &Value, path: &str, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, v)| json_leaves(v, &if path.is_empty() { k.clone() } else { format!("{path}.{k}") }, out)),
        _ => {
            out.insert(path.to_string());
        }
    }
}

#[test]
fn schema_matches_leaves() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    assert_eq!(schema["$id"], "https://nuk.local/theme.schema.json");
    assert_eq!(schema["required"], serde_json::json!(["name", "mode"]));
    let mut from_schema = BTreeMap::new();
    schema_leaves(&schema["properties"]["kit"], &schema, "", &mut from_schema);

    let from_table: BTreeMap<String, String> = expanded_leaves().into_iter().map(|(p, k)| (p, kind_signature(k))).collect();
    assert_eq!(from_schema.keys().collect::<Vec<_>>(), from_table.keys().collect::<Vec<_>>(), "leaf paths differ");
    for (p, sig) in &from_table {
        assert_eq!(&from_schema[p], sig, "range or type of {p} differs");
    }

    // both shipped themes: every leaf is in the table; they carry exactly the table minus per-level overrides
    let table_without_overrides: BTreeSet<String> = from_table
        .keys()
        .filter(|p| !(p.starts_with("glass.levels.") && p.split('.').count() > 4))
        .cloned()
        .collect();
    for text in [DARK, LIGHT] {
        let doc: Value = serde_json::from_str(text).unwrap();
        let mut leaves = BTreeSet::new();
        json_leaves(&doc["kit"], "", &mut leaves);
        assert_eq!(leaves, table_without_overrides);
    }
}

#[test]
fn slint_value_shape() {
    let s = store();
    let v = serde_json::to_value(&s.resolved().slint).unwrap();
    let obj = v.as_object().unwrap();
    assert!(!obj.contains_key("window-backdrop"));
    let accent = obj["accent"].as_object().unwrap();
    assert_eq!(accent.keys().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(["red", "green", "blue", "alpha"]));
    assert_eq!(accent["red"], 0x2e);
    assert_eq!(accent["alpha"], 255);

    let glass = obj["glass"].as_object().unwrap();
    assert_eq!(
        glass.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        BTreeSet::from(["noise", "scrim", "regular", "thick", "lite", "clear", "solid"]),
        "Rust-only glass keys and the level container are absent; levels are flattened"
    );
    let level = glass["regular"].as_object().unwrap();
    assert_eq!(
        level.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        BTreeSet::from(["blur", "tint", "sheen", "rim", "specular", "shadow", "glow"])
    );

    // 159 leaves; a colour object is one leaf
    fn count(v: &Value) -> usize {
        match v {
            Value::Object(m) if m.contains_key("red") && m.contains_key("alpha") => 1,
            Value::Object(m) => m.values().map(count).sum(),
            _ => 1,
        }
    }
    assert_eq!(count(&v), 159);
    let outside: usize = obj.iter().filter(|(k, _)| *k != "glass").map(|(_, v)| count(v)).sum();
    assert_eq!(outside, 52);
}

#[test]
fn app_colour_strings_convert() {
    let mut v = serde_json::json!({ "a": "#3aa0ff", "b": { "c": "#fff8" }, "d": "hello", "e": "#12", "f": 3, "g": ["#000"] });
    parse::convert_app_colours(&mut v);
    assert_eq!(v["a"], serde_json::json!({ "red": 0x3a, "green": 0xa0, "blue": 0xff, "alpha": 255 }));
    assert_eq!(v["b"]["c"], serde_json::json!({ "red": 255, "green": 255, "blue": 255, "alpha": 0x88 }));
    assert_eq!(v["d"], "hello");
    assert_eq!(v["e"], "#12");
    assert_eq!(v["f"], 3);
    assert_eq!(v["g"][0]["alpha"], 255);
}

const APP_DARK: &str = r##"{ "meter-green": "#36d145", "label": "x", "nested": { "n": 1 } }"##;
const APP_LIGHT: &str = r##"{ "meter-green": "#1f9d2f", "label": "x", "nested": { "n": 1 } }"##;

#[test]
fn app_section_defaults_and_overrides() {
    let s = ThemeStore::new(config().app_defaults("dark", APP_DARK).app_defaults("light", APP_LIGHT)).unwrap();
    assert_eq!(s.app_value()["meter-green"]["green"], 0xd1);
    let id = s.add_theme_json(
        "app",
        r##"{ "name": "A", "mode": "light", "app": { "meter-green": "#010203", "nested": { "n": 2 }, "bogus": 1, "label": 5 } }"##,
    );
    let diags = s.diagnostics(&id);
    let paths: Vec<&str> = diags.iter().map(|d| d.path.as_str()).collect();
    assert_eq!(paths.len(), 2, "{diags:?}");
    assert!(paths.contains(&"app.bogus") && paths.contains(&"app.label"));
    s.select(&id).unwrap();
    let a = s.app_value();
    assert_eq!(a["meter-green"]["red"], 1);
    assert_eq!(a["nested"]["n"], 2);
    assert_eq!(a["label"], "x", "a value of the wrong type falls back to the base");
    assert!(a.get("bogus").is_none());

    // light base defaults
    let light = ThemeId::builtin("liquid-light");
    s.select(&light).unwrap();
    assert_eq!(s.app_value()["meter-green"]["green"], 0x9d);

    assert!(matches!(ThemeStore::new(config().app_defaults("neon", "{}")), Err(StoreError::AppDefaults { .. })));
    assert!(matches!(ThemeStore::new(config().app_defaults("dark", "[]")), Err(StoreError::AppDefaults { .. })));
    assert!(matches!(ThemeStore::new(config().app_defaults("dark", "{")), Err(StoreError::AppDefaults { .. })));
}

#[test]
fn app_tokens_typed() {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    struct Mine {
        label: String,
        n: u8,
    }
    let s = ThemeStore::new(config().app_defaults("dark", r#"{ "label": "hi", "n": 3 }"#)).unwrap();
    assert_eq!(s.app_tokens::<Mine>().unwrap(), Mine { label: "hi".into(), n: 3 });
}

#[test]
fn check_keys_finds_each_bad_top_level_key() {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct A {
        a: u8,
        b: String,
        c: u8,
    }
    let check = |v: Value| crate::__private::check_keys::<A>(&v).into_iter().map(|(p, _)| p).collect::<Vec<_>>();
    assert!(check(serde_json::json!({ "a": 1, "b": "x", "c": 2 })).is_empty());
    assert_eq!(check(serde_json::json!({ "a": "no", "b": "x", "c": 2 })), ["a"]);
    assert_eq!(check(serde_json::json!({ "a": "no", "b": 5, "c": 2 })), ["a", "b"]);
    assert_eq!(check(serde_json::json!({ "a": 1, "b": "x", "c": -1 })), ["c"]);
    assert!(check(serde_json::json!({ "a": 1, "b": "x" })).is_empty(), "a missing key is not a bad key");
}

#[test]
fn select_applies_and_reports() {
    let s = store();
    let events = Rc::new(RefCell::new(Vec::new()));
    let e = events.clone();
    s.on_changed(move |ev| e.borrow_mut().push(ev.clone()));

    let light = ThemeId::builtin("liquid-light");
    s.select(&light).unwrap();
    assert_eq!(s.selected(), light);
    assert_eq!(s.resolved().mode, Mode::Light);
    assert_eq!(s.resolved().backdrop, WindowBackdrop::Mica);
    assert!(matches!(events.borrow().as_slice(), [ThemeEvent::Applied { id, .. }] if id == &light));

    assert_eq!(s.select(&ThemeId::user("nope")), Err(SelectError::Unknown(ThemeId::user("nope"))));
    assert_eq!(s.selected(), light, "nothing changes on error");
    assert_eq!(events.borrow().len(), 1);
}

#[test]
fn new_file_policy() {
    let s = store();
    let id = s.add_theme_json("one", &theme("One", None, "{}"));
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark", "ListOnly lists only");
    assert!(s.themes().iter().any(|t| t.id == id));

    let s = ThemeStore::new(config().new_file_policy(NewFilePolicy::Select)).unwrap();
    let id = s.add_theme_json("one", &theme("One", None, "{}"));
    assert_eq!(s.selected(), id);
    let bad = s.add_theme_json("two", "{");
    assert!(matches!(status(&s, &bad), ThemeStatus::Broken(_)));
    assert_eq!(s.selected(), id, "a broken new file is not selected");
}

#[test]
fn selected_theme_breaks_keeps_last_good_and_removal_falls_back() {
    let s = store();
    let events = Rc::new(RefCell::new(Vec::new()));
    let e = events.clone();
    s.on_changed(move |ev| e.borrow_mut().push(ev.clone()));

    let id = s.add_theme_json("live", &theme("Live", None, r##"{ "accent": "#112233" }"##));
    s.select(&id).unwrap();
    events.borrow_mut().clear();

    // edit that keeps loading: re-applied
    s.add_theme_json("live", &theme("Live", None, r##"{ "accent": "#445566" }"##));
    assert_eq!(s.kit().accent, rgba("#445566"));
    assert!(events.borrow().iter().any(|e| matches!(e, ThemeEvent::Applied { .. })));
    events.borrow_mut().clear();

    // edit that breaks: the old tokens stay, no fallback, status Broken
    s.add_theme_json("live", "{ \"name\": \"Live\", \"mode\": \"dark\", \"kit\": ");
    assert_eq!(s.selected(), id);
    assert_eq!(s.kit().accent, rgba("#445566"));
    assert!(matches!(status(&s, &id), ThemeStatus::Broken(_)));
    assert!(!events.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { .. } | ThemeEvent::Applied { .. })));

    // recovers
    s.add_theme_json("live", &theme("Live", None, r##"{ "accent": "#778899" }"##));
    assert_eq!(s.kit().accent, rgba("#778899"));
    assert_eq!(status(&s, &id), ThemeStatus::Ok);
    events.borrow_mut().clear();

    // removed: fallback to the default
    s.apply_user_files(UserFilesChange::Delta { upserts: vec![], removed: vec!["LIVE".into()] });
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");
    assert!(events.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { wanted, used } if wanted == &id && used.as_str() == "builtin:liquid-dark")));
    assert!(s.themes().iter().all(|t| t.id != id));
}

#[test]
fn replace_swaps_the_whole_user_set() {
    let s = store();
    s.add_theme_json("old", &theme("Old", None, "{}"));
    let file = |stem: &str, name: &str| UserFile { stem: stem.into(), path: Some(format!("C:\\themes\\{stem}.json").into()), content: Ok(theme(name, None, "{}")) };
    s.apply_user_files(UserFilesChange::Replace(vec![file("Zed", "Zed"), file("alpha", "Alpha")]));
    let names: Vec<String> = s.themes().into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["Liquid Dark", "Liquid Light", "Alpha", "Zed"], "built-ins first, then by name");
    let alpha = s.themes().into_iter().find(|t| t.name == "Alpha").unwrap();
    assert_eq!(alpha.id.as_str(), "user:alpha");
    assert_eq!(alpha.origin, Origin::User("C:\\themes\\alpha.json".into()));
    let unreadable = UserFile { stem: "big".into(), path: None, content: Err("file is larger than 256 KiB".into()) };
    s.apply_user_files(UserFilesChange::Delta { upserts: vec![unreadable], removed: vec![] });
    let big = ThemeId::user("big");
    assert!(matches!(status(&s, &big), ThemeStatus::Broken(1)));
}

#[test]
fn invalid_app_id_is_rejected() {
    for bad in ["", "a b", "a/b", "ünï", &"x".repeat(65)] {
        assert!(matches!(ThemeStore::new(ThemeStoreConfig::new(bad)), Err(StoreError::InvalidAppId(_))), "{bad}");
    }
    assert!(ThemeStore::new(config()).is_ok());
}

#[test]
fn system_overrides_reapply() {
    let s = store();
    let n = Rc::new(RefCell::new(0));
    let c = n.clone();
    s.on_changed(move |e| {
        if matches!(e, ThemeEvent::Applied { .. }) {
            *c.borrow_mut() += 1;
        }
    });
    s.set_system_overrides(SystemOverrides { transparency: false, ..SystemOverrides::default() });
    assert_eq!(*n.borrow(), 1);
}

/// Prints the `Theme.t` default literal of `tokens.slint` from `liquid-dark.json`.
/// Run: `cargo test -p nuk -- --ignored print_tokens_slint_default --nocapture`.
#[test]
#[ignore = "helper: prints the default literal for ui/tokens.slint"]
fn print_tokens_slint_default() {
    fn literal(path: &str, v: &Value, indent: usize, out: &mut String) {
        let pad = " ".repeat(indent);
        match v {
            Value::Object(m) if m.contains_key("red") && m.contains_key("alpha") => {
                let c = |k: &str| m[k].as_u64().unwrap();
                out.push_str(&format!("#{:02x}{:02x}{:02x}{:02x}", c("red"), c("green"), c("blue"), c("alpha")));
            }
            Value::Object(m) => {
                out.push_str("{\n");
                for (k, v) in m {
                    out.push_str(&format!("{pad}    {k}: "));
                    literal(&if path.is_empty() { k.clone() } else { format!("{path}.{k}") }, v, indent + 4, out);
                    out.push_str(",\n");
                }
                out.push_str(&format!("{pad}}}"));
            }
            Value::Bool(b) => out.push_str(&b.to_string()),
            Value::String(s) => out.push_str(&format!("\"{s}\"")),
            Value::Number(n) => {
                let leaf = path.rsplit('.').next().unwrap_or("");
                let is_float = matches!(leaf, "noise" | "sheen" | "intensity" | "angle" | "spread" | "back")
                    && (path.contains("specular") || path.ends_with("noise") || path.ends_with("sheen"));
                let is_int = path.starts_with("font.weight");
                let is_motion = path.starts_with("motion.");
                let f = n.as_f64().unwrap() as f32;
                let text = if is_int || is_motion || is_float { format!("{f}") } else { format!("{f}px") };
                out.push_str(&if is_motion { format!("{text}ms") } else { text });
            }
            _ => panic!("unexpected value at {path}"),
        }
    }
    let s = store();
    let v = serde_json::to_value(&s.resolved().slint).unwrap();
    let mut out = String::new();
    literal("", &v, 4, &mut out);
    println!("---- Theme.t default ----\n    in property <KitTokens> t: {out};\n---- end ----");
}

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

    // both shipped themes: every leaf is in the table; they carry exactly the table minus per-level overrides,
    // plus the S-D per-level specular intensities (baked in as level overrides, no schema change)
    let mut expected: BTreeSet<String> = from_table
        .keys()
        .filter(|p| !(p.starts_with("glass.levels.") && p.split('.').count() > 4))
        .cloned()
        .collect();
    for level in ["thick", "lite", "clear", "solid"] {
        let path = format!("glass.levels.{level}.specular.intensity");
        assert!(from_table.contains_key(&path), "{path} is a leaf");
        expected.insert(path);
    }
    for text in [DARK, LIGHT] {
        let doc: Value = serde_json::from_str(text).unwrap();
        let mut leaves = BTreeSet::new();
        json_leaves(&doc["kit"], "", &mut leaves);
        assert_eq!(leaves, expected);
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

    // 163 leaves; a colour object is one leaf
    fn count(v: &Value) -> usize {
        match v {
            Value::Object(m) if m.contains_key("red") && m.contains_key("alpha") => 1,
            Value::Object(m) => m.values().map(count).sum(),
            _ => 1,
        }
    }
    assert_eq!(count(&v), 163);
    let outside: usize = obj.iter().filter(|(k, _)| *k != "glass").map(|(_, v)| count(v)).sum();
    assert_eq!(outside, 56);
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
    let file = |stem: &str, name: &str| UserFile::new(stem, Some(format!("C:\\themes\\{stem}.json").into()), Ok(theme(name, None, "{}")));
    s.apply_user_files(UserFilesChange::Replace(vec![file("Zed", "Zed"), file("alpha", "Alpha")]));
    let names: Vec<String> = s.themes().into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["Liquid Dark", "Liquid Light", "Alpha", "Zed"], "built-ins first, then by name");
    let alpha = s.themes().into_iter().find(|t| t.name == "Alpha").unwrap();
    assert_eq!(alpha.id.as_str(), "user:alpha");
    assert_eq!(alpha.origin, Origin::User("C:\\themes\\alpha.json".into()));
    let unreadable = UserFile::new("big", None, Err("file is larger than 256 KiB".into()));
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

// ---------------------------------------------------------------------------------------------
// Audit fixes: app fallback (M2), fixed windows (M3), diagnostics cap and cache (M5), and the rest.
// ---------------------------------------------------------------------------------------------

use super::mock::{APP_DARK as MOCK_APP, Mock};

fn mock_store() -> ThemeStore {
    ThemeStore::new(config().app_defaults("dark", MOCK_APP).app_defaults("light", MOCK_APP)).unwrap()
}

fn theme_with_app(name: &str, extends: Option<&str>, app: &str) -> String {
    let ext = extends.map(|e| format!(r#""extends": "{e}","#)).unwrap_or_default();
    format!(r#"{{ "name": "{name}", "mode": "dark", {ext} "app": {app} }}"#)
}

/// M2: a bad `app` value that a theme inherits through `extends` falls back to the app's registered defaults,
/// not to the base theme's section (which carries the same bad value).
#[test]
fn bad_inherited_app_value_falls_back_to_the_registered_default() {
    let s = mock_store();
    let window = Mock::new(true);
    s.attach_inner(None, window.clone()).unwrap();

    let a = s.add_theme_json("a", &theme_with_app("A", None, r#"{ "meter-red": "not-a-colour" }"#));
    let b = s.add_theme_json("b", &theme_with_app("B", Some("user:a"), r#"{ "label": "from b" }"#));
    assert_eq!(status(&s, &b), ThemeStatus::Ok, "the bad value is valid JSON of the right type: only the Slint struct rejects it");

    s.select(&b).expect("the bad key is repaired, select succeeds");
    assert_eq!(s.selected(), b);
    let app = window.last_app();
    assert_eq!(app["meter-red"], serde_json::json!({ "red": 0xff, "green": 0x5c, "blue": 0x6c, "alpha": 255 }), "the default");
    assert_eq!(app["label"], "from b", "the keys that are fine keep the theme's value");
    let d = s.diagnostics(&b);
    assert!(d.iter().any(|d| d.path == "app.meter-red" && d.message.contains("app default")), "{d:?}");

    // the same through the base itself
    s.select(&a).unwrap();
    assert_eq!(window.last_app()["meter-red"]["red"], 0xff);
}

/// M2: `select` is all or nothing. The window refuses the new theme: the selection, the events and the window
/// stay as they were.
#[test]
fn failed_select_changes_nothing() {
    let s = store();
    let window = Mock::new(false);
    s.attach_inner(None, window.clone()).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    s.on_changed(move |e| l.borrow_mut().push(e.clone()));

    let light = ThemeId::builtin("liquid-light");
    s.select(&light).unwrap();
    let before = (s.selected(), s.resolved().mode, window.red(), log.borrow().len());

    let bad = s.add_theme_json("bad", &theme("Bad", None, r##"{ "accent": "#123456" }"##));
    log.borrow_mut().clear();
    window.fail_on_red.set(Some(0x12));
    let err = s.select(&bad).unwrap_err();
    assert!(matches!(err, SelectError::Apply(_)), "{err:?}");

    assert_eq!(s.selected(), before.0, "the selection is restored");
    assert_eq!(s.resolved().mode, before.1);
    assert_eq!(window.red(), before.2, "the window shows the previous theme again");
    assert!(
        !log.borrow().iter().any(|e| matches!(e, ThemeEvent::Applied { .. })),
        "no Applied for a theme that did not apply: {:?}",
        log.borrow()
    );
    // and it still works afterwards
    window.fail_on_red.set(None);
    s.select(&bad).unwrap();
    assert_eq!(s.selected(), bad);
}

/// M2: `attach` shows the default theme when the selected one cannot be applied to the window.
#[test]
fn attach_falls_back_to_the_default_theme() {
    let s = store();
    let bad = s.add_theme_json("bad", &theme("Bad", None, r##"{ "accent": "#123456" }"##));
    s.select(&bad).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    s.on_changed(move |e| l.borrow_mut().push(e.clone()));

    let window = Mock::new(false);
    window.fail_on_red.set(Some(0x12));
    s.attach_inner(None, window.clone()).expect("not an error: the default theme is shown");

    let dark = ThemeId::builtin("liquid-dark");
    assert_eq!(s.selected(), dark);
    assert_eq!(window.red(), Some(0x2e), "liquid-dark's accent");
    assert!(log.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { wanted, used } if wanted == &bad && used == &dark)));

    // a window that follows the selection while the selected theme is broken (last good tokens) is attached too
    let live = s.add_theme_json("live", &theme("Live", None, r##"{ "accent": "#445566" }"##));
    s.select(&live).unwrap();
    s.add_theme_json("live", "{ broken");
    assert!(matches!(status(&s, &live), ThemeStatus::Broken(_)));
    let second = Mock::new(false);
    s.attach_inner(None, second.clone()).unwrap();
    assert_eq!(second.red(), Some(0x44), "the last good tokens");
}

/// M3: one fixed window whose theme is gone does not stop the other windows.
#[test]
fn a_deleted_fixed_theme_does_not_block_later_applies() {
    let s = store();
    let main = Mock::new(false);
    let compare = Mock::new(false);
    s.attach_inner(None, main.clone()).unwrap();
    let f = s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#778899" }"##));
    s.attach_inner(Some(f.clone()), compare.clone()).unwrap();
    assert_eq!(compare.red(), Some(0x77));

    s.apply_user_files(UserFilesChange::Delta { upserts: vec![], removed: vec!["f".into()] });
    assert!(s.themes().iter().all(|t| t.id != f));

    let light = ThemeId::builtin("liquid-light");
    s.select(&light).expect("a dead fixed window is not the selection's problem");
    assert_eq!(s.selected(), light);
    assert_eq!(main.red(), Some(0x0f), "the main window applied liquid-light");
    assert_eq!(compare.red(), Some(0x2e), "the orphaned window now shows the default theme");

    // and it keeps working
    s.select(&ThemeId::builtin("liquid-dark")).unwrap();
    assert_eq!(main.red(), Some(0x2e));
}

/// N3: a file edit of the theme a fixed window shows re-applies that window, although the selection did not change.
#[test]
fn editing_the_file_of_a_fixed_theme_updates_the_fixed_window() {
    let s = store();
    let main = Mock::new(false);
    let compare = Mock::new(false);
    s.attach_inner(None, main.clone()).unwrap();
    let f = s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#778899" }"##));
    s.attach_inner(Some(f.clone()), compare.clone()).unwrap();
    assert_eq!(compare.red(), Some(0x77));
    let main_before = main.red();

    s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#445566" }"##));
    assert_eq!(compare.red(), Some(0x44), "the fixed window follows the edit");
    assert_eq!(main.red(), main_before, "the selected theme is the same one");
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");

    // an edit of another theme touches nobody
    let applied = compare.applied.borrow().len();
    s.add_theme_json("other", &theme("Other", None, r##"{ "accent": "#010203" }"##));
    assert_eq!(compare.applied.borrow().len(), applied, "an unrelated file does not re-apply the fixed window");

    // the same text again changes nothing either
    s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#445566" }"##));
    assert_eq!(compare.applied.borrow().len(), applied);
}

/// N3: a fixed window shows the default while its file is gone, and the theme again when the file is back (the wanted id
/// is kept apart from the shown one).
#[test]
fn a_fixed_theme_comes_back_with_its_file() {
    let s = store();
    let main = Mock::new(false);
    let compare = Mock::new(false);
    s.attach_inner(None, main.clone()).unwrap();
    let f = s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#778899" }"##));
    s.attach_inner(Some(f.clone()), compare.clone()).unwrap();
    assert_eq!(compare.red(), Some(0x77));

    s.apply_user_files(UserFilesChange::Delta { upserts: vec![], removed: vec!["f".into()] });
    assert_eq!(compare.red(), Some(0x2e), "the file is gone: the window shows the default theme at once");
    {
        let i = s.inner.borrow();
        let t = i.targets.iter().find(|t| t.fixed.is_some()).unwrap();
        assert_eq!(t.fixed.as_ref(), Some(&f), "it still wants its theme");
        assert_eq!(t.shown.as_ref(), Some(&ThemeId::builtin("liquid-dark")));
    }

    // another change while it is gone leaves it on the default
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert_eq!(main.red(), Some(0x0f));
    assert_eq!(compare.red(), Some(0x2e));

    // the file is back (different tokens): the window shows it again, the main window is not touched
    s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#334455" }"##));
    assert_eq!(compare.red(), Some(0x33), "the theme is back in the fixed window");
    assert_eq!(s.inner.borrow().targets.iter().find(|t| t.fixed.is_some()).unwrap().shown.as_ref(), Some(&f));
    assert_eq!(main.red(), Some(0x0f), "the main window still follows the selection");
}

/// L2: the window that checks the app section is a live one.
#[test]
fn a_dead_first_window_does_not_disable_the_app_check() {
    let s = mock_store();
    let gone = Mock::new(true);
    let live = Mock::new(true);
    s.attach_inner(None, gone.clone()).unwrap();
    s.attach_inner(None, live.clone()).unwrap();
    gone.alive.set(false);

    let id = s.add_theme_json("bad", &theme_with_app("Bad", None, r#"{ "meter-red": "not-a-colour" }"#));
    s.select(&id).expect("the live window checks the app section; the dead one is skipped");
    assert_eq!(live.last_app()["meter-red"]["red"], 0xff);
    assert_eq!(s.inner.borrow().targets.len(), 1, "the dead window was dropped");
}

/// M5: a theme with a thousand unknown keys keeps about 50 diagnostics and one "N more".
#[test]
fn diagnostics_are_capped() {
    let s = store();
    let keys: String = (0..1500).map(|n| format!(r#""bogus{n}": 1"#)).collect::<Vec<_>>().join(",");
    let id = s.add_theme_json("noisy", &format!(r#"{{ "name": "Noisy", "mode": "dark", "kit": {{ {keys} }} }}"#));
    let d = s.diagnostics(&id);
    assert_eq!(d.len(), parse::MAX_WARNINGS + 1, "{} diagnostics", d.len());
    assert!(d[..parse::MAX_WARNINGS].iter().all(|d| d.message.starts_with("unknown key 'kit.bogus")));
    let last = d.last().unwrap();
    assert_eq!((last.severity, last.path.as_str()), (Severity::Warning, ""));
    assert_eq!(last.message, "1450 more warnings not shown");
    assert_eq!(status(&s, &id), ThemeStatus::Warnings(parse::MAX_WARNINGS + 1));
    s.select(&id).expect("a noisy theme still loads");

    // the same at the top level and inside `app`, and mixed with an error (errors are never dropped)
    let top: String = (0..200).map(|n| format!(r#""t{n}": 1"#)).collect::<Vec<_>>().join(",");
    let id = s.add_theme_json("top", &format!(r#"{{ "name": "Top", "mode": "dark", {top} }}"#));
    assert_eq!(s.diagnostics(&id).len(), parse::MAX_WARNINGS + 1);
    let broken = s.add_theme_json("broken", &format!(r#"{{ "mode": "dark", {top} }}"#));
    let d = s.diagnostics(&broken);
    assert_eq!(d.iter().filter(|d| d.severity == Severity::Error).count(), 1, "the missing name");
    assert_eq!(d.len(), parse::MAX_WARNINGS + 2);

    let strict = mock_store();
    let app: String = (0..200).map(|n| format!(r#""a{n}": 1"#)).collect::<Vec<_>>().join(",");
    let id = strict.add_theme_json("app", &theme_with_app("App", None, &format!("{{ {app} }}")));
    assert_eq!(strict.diagnostics(&id).len(), parse::MAX_WARNINGS + 1);

    // under the cap nothing is added
    let few = s.add_theme_json("few", &theme("Few", None, r#"{ "x1": 1, "x2": 2 }"#));
    assert_eq!(s.diagnostics(&few).len(), 2);
}

/// The leaf tree must answer like the old per-key scan of `LEAVES`: levels by name only, groups, unknowns.
#[test]
fn unknown_keys_inside_known_groups() {
    let s = store();
    let id = s.add_theme_json(
        "deep",
        &theme(
            "Deep",
            None,
            r##"{ "glass": { "levels": { "bogus": { "blur": 1 }, "regular": { "nope": 1, "blur": 2 } }, "rim": { "inner": "#ffffff", "outer2": 1 } },
                  "radius": 5, "accent": { "x": 1 } }"##,
        ),
    );
    let paths: Vec<String> = s.diagnostics(&id).into_iter().map(|d| d.path).collect();
    for p in ["kit.glass.levels.bogus", "kit.glass.levels.regular.nope", "kit.glass.rim.outer2", "kit.radius", "kit.accent"] {
        assert!(paths.iter().any(|x| x == p), "missing {p} in {paths:?}");
    }
    assert_eq!(paths.len(), 5, "{paths:?}");
    s.select(&id).unwrap();
    assert_eq!(s.kit().glass.levels.regular.blur, 2.0);
}

fn big_theme(name: &str, bytes: usize) -> String {
    let mut keys = String::new();
    let mut n = 0;
    while keys.len() < bytes {
        keys.push_str(&format!(r#""k{n}":1,"#));
        n += 1;
    }
    format!(r##"{{ "name": "{name}", "mode": "dark", "kit": {{ {keys} "accent": "#3aa0ff" }} }}"##)
}

fn generation(s: &ThemeStore, stem: &str) -> u64 {
    s.inner.borrow().build_cache[stem].built.generation
}

/// M5: only the changed themes, and the ones that extend them, are built again.
#[test]
fn rebuild_touches_only_what_changed() {
    let s = store();
    let a = |accent: &str| theme("A", None, &format!(r##"{{ "accent": "{accent}" }}"##));
    s.add_theme_json("a", &a("#010101"));
    s.add_theme_json("b", &theme("B", Some("user:a"), r##"{ "dim": "#020202" }"##));
    s.add_theme_json("c", &theme("C", Some("user:b"), "{}"));
    s.add_theme_json("lone", &theme("Lone", None, "{}"));
    let before: Vec<u64> = ["a", "b", "c", "lone"].iter().map(|k| generation(&s, k)).collect();

    // same text again: nothing is built again
    s.add_theme_json("lone", &theme("Lone", None, "{}"));
    let after: Vec<u64> = ["a", "b", "c", "lone"].iter().map(|k| generation(&s, k)).collect();
    assert_eq!(before, after);

    // `a` changes: `b` and `c` (which extend it) are built again, `lone` is not
    s.add_theme_json("a", &a("#030303"));
    let after: Vec<u64> = ["a", "b", "c", "lone"].iter().map(|k| generation(&s, k)).collect();
    assert!(after[0] > before[0] && after[1] > before[1] && after[2] > before[2], "{before:?} -> {after:?}");
    assert_eq!(after[3], before[3], "an unrelated theme is reused");
    s.select(&ThemeId::user("c")).unwrap();
    assert_eq!(s.kit().accent, rgba("#030303"), "and the rebuilt chain carries the change");

    // a removed theme leaves no cache entry behind
    s.apply_user_files(UserFilesChange::Delta { upserts: vec![], removed: vec!["lone".into()] });
    assert!(!s.inner.borrow().build_cache.contains_key("lone"));
}

const FILES: usize = 64;

/// M5: 64 files of 250 KB; one changes. The rebuild is a small fraction of building them all, and (in a release
/// build) under 50 ms. The worker parsed the file already, as it does in production.
#[test]
fn a_rebuild_with_64_large_files_stays_fast() {
    let size = if cfg!(debug_assertions) { 120_000 } else { 250_000 };
    let file = |n: usize, name: &str| UserFile::new(format!("f{n:02}"), Some(format!("C:\\themes\\f{n:02}.json").into()), Ok(big_theme(name, size)));

    let s = store();
    let all: Vec<UserFile> = (0..FILES).map(|n| file(n, &format!("T{n}"))).collect();
    let started = Instant::now();
    s.apply_user_files(UserFilesChange::Replace(all));
    let full = started.elapsed();
    assert_eq!(s.themes().len(), 2 + FILES);
    assert!(s.themes().iter().skip(2).all(|t| t.status == ThemeStatus::Warnings(parse::MAX_WARNINGS + 1)));

    let changed = file(7, "Changed").prepare();
    let started = Instant::now();
    s.apply_user_files(UserFilesChange::Delta { upserts: vec![changed], removed: vec![] });
    let one = started.elapsed();
    eprintln!("64 files of {size} bytes: full build {full:?}, one changed {one:?}");
    assert!(s.themes().iter().any(|t| t.name == "Changed"));
    assert!(one * 8 < full, "one changed file took {one:?}, all 64 took {full:?}");
    if !cfg!(debug_assertions) {
        assert!(one < Duration::from_millis(50), "{one:?}");
    }

    // a rescan of unchanged files (the same text) parses nothing again
    let again: Vec<UserFile> = (0..FILES).map(|n| file(n, &if n == 7 { "Changed".to_string() } else { format!("T{n}") })).collect();
    let started = Instant::now();
    s.apply_user_files(UserFilesChange::Replace(again));
    let rescan = started.elapsed();
    eprintln!("rescan of the same 64 files: {rescan:?}");
    assert!(rescan * 4 < full, "a rescan of unchanged files took {rescan:?} (first build {full:?})");
}

/// L13: if the selection ever has no tokens, `kit()` returns the first built-in's instead of panicking.
#[test]
fn kit_without_tokens_returns_the_first_builtin() {
    let s = store();
    s.inner.borrow_mut().selected = ThemeId::user("nothing-here");
    assert_eq!(s.kit(), store().kit());
}

/// L14: ids, `default_theme`.
#[test]
fn builtin_ids_are_lowercase_and_default_theme_is_checked() {
    assert_eq!(ThemeId::builtin("Liquid-Light").as_str(), "builtin:liquid-light");
    assert_eq!(ThemeId::builtin("Liquid-Light"), ThemeId::builtin("liquid-light"));

    let light = ThemeStore::new(config().default_theme("liquid-light")).unwrap();
    assert_eq!(light.selected().as_str(), "builtin:liquid-light");
    let upper = ThemeStore::new(config().default_theme("builtin:LIQUID-LIGHT")).unwrap();
    assert_eq!(upper.selected().as_str(), "builtin:liquid-light");
    // a user theme as the default is fine even if it is not there: the fallback is liquid-dark
    assert_eq!(ThemeStore::new(config().default_theme("user:later")).unwrap().selected().as_str(), "builtin:liquid-dark");

    for bad in ["", "other:x", "user:", "builtin:", "builtin:nope", "a:b:c"] {
        let e = ThemeStore::new(config().default_theme(bad)).unwrap_err();
        assert!(matches!(&e, StoreError::DefaultTheme { id, .. } if id == bad), "{bad}: {e:?}");
        assert!(e.to_string().contains("default_theme"), "{e}");
    }
}

/// Source guard for L11: the generated code must not name `::slint` itself.
#[test]
fn glue_reaches_slint_through_nuk() {
    let lib = include_str!("../lib.rs");
    let start = lib.find("macro_rules! glue").expect("the macro is in lib.rs");
    let body = &lib[start..];
    assert!(!body.replace("__private::slint::", "").contains("::slint::"), "glue! names `::slint` directly");
    assert!(body.contains("$crate::__private::slint::ComponentHandle"));
}

// ---------------------------------------------------------------------------------------------
// Phase 3 (WP1): the S-D tuning, the three new colours, the quality ladder and the system overrides.
// ---------------------------------------------------------------------------------------------

fn alpha(c: slint::Color) -> u8 {
    c.alpha()
}

fn levels(r: &Resolved) -> [&SlintGlassLevel; 5] {
    let g = &r.slint.glass;
    [&g.regular, &g.thick, &g.lite, &g.clear, &g.solid]
}

#[test]
fn sd_tuning_is_in_both_themes() {
    let dark = store().kit();
    assert_eq!(dark.glass.rim.mid, rgba("#ffffff1f"));
    assert_eq!(dark.glass.rim.inner, rgba("#ffffff40"), "unchanged");
    assert_eq!(dark.glass.specular.intensity, 0.35);
    let spec = |k: &KitTokens| {
        let l = &k.glass.levels;
        [l.regular.specular.intensity, l.thick.specular.intensity, l.lite.specular.intensity, l.clear.specular.intensity, l.solid.specular.intensity]
    };
    assert_eq!(spec(&dark), [0.35, 0.25, 0.14, 0.49, 0.0]);

    let s = store();
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    let light = s.kit();
    assert_eq!(light.glass.rim.inner, rgba("#1b2b4a38"), "a dark rim: white cannot lead on light glass");
    assert_eq!(light.glass.rim.mid, rgba("#1b2b4a1f"));
    assert_eq!(light.glass.rim.end, rgba("#1b2b4a00"));
    assert_eq!(light.glass.specular.intensity, 0.8);
    assert_eq!(spec(&light), [0.8, 0.56, 0.24, 0.8, 0.0]);
    assert_eq!(light.glass.levels.thick.rim.inner, rgba("#1b2b4a38"), "levels inherit the rim");
}

#[test]
fn new_colour_tokens_are_in_both_themes() {
    let dark = store().kit();
    assert_eq!((dark.track, dark.field, dark.on_danger), (rgba("#ffffff1f"), rgba("#0000004d"), rgba("#1a0306")));
    assert_eq!(dark.thumb, rgba("#ffffff29"));
    let s = store();
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    let light = s.kit();
    assert_eq!((light.track, light.field, light.on_danger), (rgba("#0000001f"), rgba("#ffffffb3"), rgba("#ffffff")));
    assert_eq!(light.thumb, rgba("#ffffffe6"));
}

/// Source-over of `top` on the opaque `under`.
fn over(top: Rgba, under: Rgba) -> Rgba {
    let a = f64::from(top.a) / 255.0;
    let mix = |t: u8, u: u8| (f64::from(t) * a + f64::from(u) * (1.0 - a)).round() as u8;
    Rgba { r: mix(top.r, under.r), g: mix(top.g, under.g), b: mix(top.b, under.b), a: 255 }
}

/// R1 (review of Phase 3): the segmented thumb's outline (`dim`) must read at 3:1 (WCAG 1.4.11) against the track it
/// sits on (the `track` fill over the page), in both themes, and the thumb's own fill must be told from the track. (The
/// fills alone cannot make 3:1: a white thumb on a light track is about 1.2:1; the outline is the thumb's edge.) The
/// page here is a flat stand-in for the Mica backdrop under `bg`; the real backdrop is the user's.
#[test]
fn segmented_thumb_outline_reads_on_the_track() {
    for (id, page) in [("liquid-dark", Rgba { r: 0x1b, g: 0x1f, b: 0x25, a: 255 }), ("liquid-light", Rgba { r: 0xf4, g: 0xf6, b: 0xf9, a: 255 })] {
        let s = store();
        s.select(&ThemeId::builtin(id)).unwrap();
        let k = s.kit();
        let track = over(k.track, page);
        let thumb = over(k.thumb, track);
        let ring_on_track = contrast(k.dim, track);
        assert!(ring_on_track >= 3.0, "{id}: outline on track {ring_on_track:.2}:1");
        assert!(contrast(thumb, track) >= 1.15, "{id}: thumb fill against track {:.2}:1", contrast(thumb, track));
        assert!(contrast(track, page) >= 1.15, "{id}: track against page {:.2}:1", contrast(track, page));
    }
}

/// WCAG relative luminance contrast of two opaque colours.
fn contrast(a: Rgba, b: Rgba) -> f64 {
    fn lum(c: Rgba) -> f64 {
        let f = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }
    let (hi, lo) = (lum(a).max(lum(b)), lum(a).min(lum(b)));
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn on_danger_reads_on_the_danger_fill() {
    let dark = store().kit();
    let c = contrast(dark.on_danger, dark.danger);
    assert!(c >= 6.0, "dark on-danger on danger: {c:.2}:1");
    let s = store();
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    let light = s.kit();
    let c = contrast(light.on_danger, light.danger);
    assert!(c >= 4.5, "light on-danger on danger: {c:.2}:1");
    assert!(contrast(light.on_accent, light.danger) < 4.5, "on-accent would not do on the light danger fill");
}

#[test]
fn quality_is_the_lowest_of_theme_ceiling_and_system() {
    use GlassQuality::{Full, Off, Reduced};
    let sys = SystemOverrides::default();
    let no_transparency = SystemOverrides { transparency: false, ..sys };
    assert_eq!(effective_quality(Full, Full, &sys), Full);
    assert_eq!(effective_quality(Reduced, Full, &sys), Reduced, "the theme lowers");
    assert_eq!(effective_quality(Full, Reduced, &sys), Reduced, "the ceiling lowers");
    assert_eq!(effective_quality(Reduced, Off, &sys), Off);
    assert_eq!(effective_quality(Full, Full, &no_transparency), Off, "transparency off is `off`");
    assert_eq!(effective_quality(Off, Full, &sys), Off, "nothing raises it");
    assert_eq!(effective_quality(Reduced, Reduced, &no_transparency), Off);
}

#[test]
fn full_quality_changes_nothing() {
    let s = store();
    let r = s.resolved();
    assert_eq!(r.quality, GlassQuality::Full);
    assert_eq!(r.backdrop, WindowBackdrop::Mica);
    assert_eq!(r.slint.glass.noise, 0.02);
    assert_eq!(r.slint.glass.regular.blur, 8.0);
    assert_eq!(alpha(r.slint.glass.regular.tint), 0xc7);
    assert_eq!(r.slint.motion.fast, 120);
}

#[test]
fn reduced_has_no_blur_no_noise_and_an_almost_opaque_tint() {
    let s = store();
    s.set_glass_quality(GlassQuality::Reduced);
    let r = s.resolved();
    assert_eq!(r.quality, GlassQuality::Reduced);
    assert_eq!(r.slint.glass.noise, 0.0);
    for l in levels(&r) {
        assert_eq!(l.blur, 0.0);
        assert!(alpha(l.tint) >= 235, "tint alpha {}", alpha(l.tint));
    }
    assert_eq!(alpha(r.slint.glass.solid.tint), 255, "an opaque tint stays opaque");
    assert_eq!(r.slint.glass.regular.tint.red(), 0x12, "only the alpha changes");
    assert_eq!(r.backdrop, WindowBackdrop::Mica, "reduced keeps the window backdrop");
    assert_eq!(r.slint.glass.regular.rim.width, 1.5);
    s.set_glass_quality(GlassQuality::Full);
    assert_eq!(s.resolved().slint.glass.regular.blur, 8.0, "the ceiling comes off again");
}

#[test]
fn off_makes_every_level_solid() {
    let s = store();
    s.set_system_overrides(SystemOverrides { transparency: false, ..SystemOverrides::default() });
    let r = s.resolved();
    assert_eq!(r.quality, GlassQuality::Off);
    assert_eq!(r.backdrop, WindowBackdrop::None);
    assert_eq!(r.slint.glass.noise, 0.0);
    let solid_tint = r.slint.glass.solid.tint;
    assert_eq!(solid_tint, rgba("#161b22").to_slint());
    for l in levels(&r) {
        assert_eq!(l.tint, solid_tint, "every level takes levels.solid");
        assert_eq!((l.blur, l.sheen, l.specular.intensity, l.rim.width), (0.0, 0.0, 0.0, 1.0));
    }
    s.set_system_overrides(SystemOverrides::default());
    let r = s.resolved();
    assert_eq!((r.quality, r.backdrop), (GlassQuality::Full, WindowBackdrop::Mica));
    assert_eq!(r.slint.glass.regular.blur, 8.0);
}

#[test]
fn the_ceiling_off_equals_transparency_off() {
    let a = store();
    a.set_glass_quality(GlassQuality::Off);
    let b = store();
    b.set_system_overrides(SystemOverrides { transparency: false, ..SystemOverrides::default() });
    assert_eq!(a.resolved().slint, b.resolved().slint);
    assert_eq!(a.resolved().backdrop, WindowBackdrop::None);
}

#[test]
fn a_theme_may_lower_the_quality_by_itself() {
    let s = store();
    let id = s.add_theme_json("lowq", &theme("LowQ", None, r#"{ "glass": { "quality": "reduced" } }"#));
    s.select(&id).unwrap();
    assert_eq!(s.resolved().quality, GlassQuality::Reduced);
    s.set_glass_quality(GlassQuality::Off);
    assert_eq!(s.resolved().quality, GlassQuality::Off, "the ceiling lowers it further");
    s.set_glass_quality(GlassQuality::Full);
    assert_eq!(s.resolved().quality, GlassQuality::Reduced, "the theme's own choice stays");
}

#[test]
fn animations_off_zeroes_the_motion_tokens() {
    let s = store();
    s.set_system_overrides(SystemOverrides { animations: false, ..SystemOverrides::default() });
    let m = s.resolved().slint.motion;
    assert_eq!((m.fast, m.normal, m.slow), (0, 0, 0));
    assert_eq!(s.resolved().slint.glass.regular.blur, 8.0, "glass is untouched");
    s.set_system_overrides(SystemOverrides::default());
    assert_eq!(s.resolved().slint.motion.fast, 120);
}

#[test]
fn high_contrast_is_stored_without_effect() {
    let s = store();
    let before = s.resolved().slint;
    s.set_system_overrides(SystemOverrides { high_contrast: true, ..SystemOverrides::default() });
    assert_eq!(s.resolved().slint, before);
}

#[test]
fn the_quality_ceiling_reaches_every_window_and_is_announced() {
    let s = store();
    let n = Rc::new(RefCell::new(0));
    let c = n.clone();
    s.on_changed(move |e| {
        if matches!(e, ThemeEvent::Applied { .. }) {
            *c.borrow_mut() += 1;
        }
    });
    s.set_glass_quality(GlassQuality::Reduced);
    assert_eq!(*n.borrow(), 1, "set_glass_quality re-applies at once");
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

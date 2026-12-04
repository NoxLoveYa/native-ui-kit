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
    assert_eq!(k.grouped_background, dark.grouped_background, "missing keys come from the base");
    assert_eq!(s.themes().len(), 3);
}

#[test]
fn light_mode_defaults_to_light_base() {
    let s = store();
    let id = s.add_theme_json("l", r#"{ "name": "L", "mode": "light" }"#);
    s.select(&id).unwrap();
    assert_eq!(s.kit().label, rgba("#14171c"));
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
    assert_eq!((k.accent, k.label_secondary, k.label_tertiary), (rgba("#010101"), rgba("#030303"), rgba("#040404")));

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
    let id = s.add_theme_json("v3", r#"{ "schema-version": 3, "name": "V3", "mode": "dark" }"#);
    assert_eq!(status(&s, &id), ThemeStatus::Broken(1));
    assert_eq!(s.diagnostics(&id)[0].path, "schema-version");
    for v in [1, 2] {
        let ok = s.add_theme_json(&format!("v{v}"), &format!(r#"{{ "schema-version": {v}, "name": "V{v}", "mode": "dark" }}"#));
        assert_eq!(status(&s, &ok), ThemeStatus::Ok, "schema-version {v}");
    }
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
            // The schema version 1 names are listed so that a version 1 file validates; they are not leaves of the table.
            if v["deprecated"] == Value::Bool(true) {
                continue;
            }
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
    // Phase 4: both themes set the lite level's outer rim (dark: none, light: the hairline).
    expected.insert("glass.levels.lite.rim.outer".to_string());
    for text in [DARK, LIGHT] {
        let doc: Value = serde_json::from_str(text).unwrap();
        let mut leaves = BTreeSet::new();
        json_leaves(&doc["kit"], "", &mut leaves);
        assert_eq!(leaves, expected);
    }
}

/// The deprecated properties of the schema's `kit` (path, signature), with `$ref`s followed.
fn schema_deprecated(node: &Value, root: &Value, path: &str, out: &mut BTreeMap<String, String>) {
    let node = match node.get("$ref").and_then(Value::as_str) {
        Some(r) => r.strip_prefix("#/").unwrap().split('/').fold(root, |n, k| &n[k]),
        None => node,
    };
    if node.get("type").and_then(Value::as_str) != Some("object") {
        return;
    }
    for (k, v) in node["properties"].as_object().unwrap() {
        let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
        if v["deprecated"] == Value::Bool(true) {
            let target = match v.get("$ref").and_then(Value::as_str) {
                Some(r) => r.strip_prefix("#/").unwrap().split('/').fold(root, |n, k| &n[k]),
                None => v,
            };
            out.insert(p, schema_signature(target));
        } else {
            schema_deprecated(v, root, &p, out);
        }
    }
}

/// The schema lists every schema version 1 name as a `deprecated` property, so an editor does not flag a version 1 file: the renamed
/// ones with the type and range of the leaf they became, the two removed ones (`radius.pill`, `font.label-tracking`) with their own.
/// None of them is a leaf of the table (`schema_matches_leaves` skips them), and every description names the replacement.
#[test]
fn the_schema_lists_the_v1_names_as_deprecated() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let mut leaves = BTreeMap::new();
    schema_leaves(&schema["properties"]["kit"], &schema, "", &mut leaves);
    let mut found = BTreeMap::new();
    schema_deprecated(&schema["properties"]["kit"], &schema, "", &mut found);

    let mut want: BTreeMap<String, String> = parse::V1_RENAMES.iter().map(|(old, new)| (old.to_string(), leaves[*new].clone())).collect();
    want.insert("radius.pill".into(), "boolean".into());
    want.insert("font.label-tracking".into(), "number 0..4".into());
    assert_eq!(found, want, "the deprecated names of the schema are the version 1 names of the mapping, each with its target's type and range");
    for old in found.keys() {
        assert!(!leaves.contains_key(old), "`{old}` is a version 2 leaf too");
    }

    // the descriptions name the replacement
    let kit = &schema["$defs"]["kit"]["properties"];
    for (old, new) in parse::V1_RENAMES {
        let node = old.split('.').fold(kit, |n, k| if std::ptr::eq(n, kit) { &n[k] } else { &n["properties"][k] });
        let text = node["description"].as_str().unwrap_or_default();
        let leaf = new.rsplit('.').next().unwrap();
        assert!(text.contains(&format!("'{leaf}'")), "`{old}`: the description should say to use '{leaf}': {text:?}");
    }
}

#[test]
fn slint_value_shape() {
    let s = store();
    let v = serde_json::to_value(&s.resolved().slint).unwrap();
    let obj = v.as_object().unwrap();
    assert!(!obj.contains_key("window-backdrop"));
    // The render form carries the text-size factor (not a theme key) and the scroll-edge page colour.
    assert_eq!(obj["font"]["scale"], 1.0);
    assert!(obj["glass"]["page"].is_object() && obj["glass"]["scroll-edge"] == 24.0);
    let accent = obj["accent"].as_object().unwrap();
    assert_eq!(accent.keys().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(["red", "green", "blue", "alpha"]));
    assert_eq!(accent["red"], 0x2e);
    assert_eq!(accent["alpha"], 255);

    let glass = obj["glass"].as_object().unwrap();
    assert_eq!(
        glass.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        BTreeSet::from(["noise", "scrim", "scroll-edge", "page", "regular", "thick", "lite", "clear", "solid"]),
        "Rust-only glass keys and the level container are absent; levels are flattened"
    );
    let level = glass["regular"].as_object().unwrap();
    assert_eq!(
        level.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        BTreeSet::from(["blur", "tint", "sheen", "rim", "specular", "shadow", "glow"])
    );

    // 184 leaves (the file leaves, plus the resolver's `font.scale` and `glass.page`); a colour object is one leaf
    fn count(v: &Value) -> usize {
        match v {
            Value::Object(m) if m.contains_key("red") && m.contains_key("alpha") => 1,
            Value::Object(m) => m.values().map(count).sum(),
            _ => 1,
        }
    }
    assert_eq!(count(&v), 184);
    let outside: usize = obj.iter().filter(|(k, _)| *k != "glass").map(|(_, v)| count(v)).sum();
    assert_eq!(outside, 75);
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
    assert_eq!(main.red(), Some(0x07), "the main window applied liquid-light");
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
    assert_eq!(main.red(), Some(0x07));
    assert_eq!(compare.red(), Some(0x2e));

    // the file is back (different tokens): the window shows it again, the main window is not touched
    s.add_theme_json("f", &theme("F", None, r##"{ "accent": "#334455" }"##));
    assert_eq!(compare.red(), Some(0x33), "the theme is back in the fixed window");
    assert_eq!(s.inner.borrow().targets.iter().find(|t| t.fixed.is_some()).unwrap().shown.as_ref(), Some(&f));
    assert_eq!(main.red(), Some(0x07), "the main window still follows the selection");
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

/// The kit tokens of a built-in theme.
fn builtin_kit(id: &str) -> KitTokens {
    let s = store();
    s.select(&ThemeId::builtin(id)).unwrap();
    s.kit()
}

#[test]
fn new_colour_tokens_are_in_both_themes() {
    let dark = store().kit();
    assert_eq!((dark.track, dark.text_background, dark.on_system_red), (rgba("#ffffff1f"), rgba("#00000038"), rgba("#1a0306")));
    assert_eq!(dark.thumb, rgba("#ffffff14"));
    let light = builtin_kit("liquid-light");
    assert_eq!((light.track, light.text_background, light.on_system_red), (rgba("#0000001f"), rgba("#ffffffb3"), rgba("#ffffff")));
    assert_eq!(light.thumb, rgba("#ffffffe6"));
}

/// R1 (review of Phase 3), reconciled with Phase 4 (§4.5): the segmented thumb's outline (`dim`) must read at 3:1
/// (WCAG 1.4.11) against the track it sits on (the `track` fill over the page) and against the thumb fill, in both themes
/// and over each of the three reference Mica backdrops, and the thumb's own fill must be told from the track. (The fills
/// alone cannot make 3:1: a white thumb on a light track is about 1.2:1; the outline is the thumb's edge.) The page is `bg`
/// over a reference Mica; the real backdrop is the user's.
#[test]
fn segmented_thumb_outline_reads_on_the_track() {
    for (id, micas) in [("liquid-dark", contrast::MICA_DARK), ("liquid-light", contrast::MICA_LIGHT)] {
        let k = builtin_kit(id);
        for mica in micas {
            let page = contrast::over(k.window_background, mica);
            let track = contrast::over(k.track, page);
            let thumb = contrast::over(k.thumb, track);
            let at = |what: &str, r: f32, min: f32| assert!(r >= min, "{id} over {}: {what} {r:.2}:1 (needs {min})", mica.to_hex());
            at("outline on track", contrast::ratio(k.label_secondary, track), 3.0);
            at("outline on thumb", contrast::ratio(k.label_secondary, thumb), 3.0);
            at("thumb fill against track", contrast::ratio(thumb, track), 1.15);
            at("track against page", contrast::ratio(track, page), 1.15);
        }
    }
}

#[test]
fn on_danger_reads_on_the_danger_fill() {
    let dark = store().kit();
    let c = contrast::ratio(dark.on_system_red, dark.system_red);
    assert!(c >= 6.0, "dark on-danger on danger: {c:.2}:1");
    let light = builtin_kit("liquid-light");
    let c = contrast::ratio(light.on_system_red, light.system_red);
    assert!(c >= 4.5, "light on-danger on danger: {c:.2}:1");
}

// ---------------------------------------------------------------------------------------------
// Phase 4 (WP1): contrast arithmetic, the legibility floor, the final values, tokens.slint.
// ---------------------------------------------------------------------------------------------

fn opaque(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

/// C1: the arithmetic.
#[test]
fn contrast_arithmetic() {
    let (white, black) = (opaque(255, 255, 255), opaque(0, 0, 0));
    assert!((contrast::ratio(white, black) - 21.0).abs() < 1e-4);
    assert_eq!(contrast::ratio(white, white), 1.0);
    assert!((contrast::ratio(opaque(0x77, 0x77, 0x77), white) - 4.48).abs() < 0.005, "#777777 on white is 4.48");
    assert_eq!(contrast::ratio(white, opaque(0x77, 0x77, 0x77)), contrast::ratio(opaque(0x77, 0x77, 0x77), white), "symmetric");
    assert!((contrast::relative_luminance(white) - 1.0).abs() < 1e-6);
    assert_eq!(contrast::relative_luminance(black), 0.0);
    // `over`: rounded, opaque result, alpha 0 and 255 are the ends.
    let half = |a: u8| contrast::over(Rgba { a, ..white }, black);
    assert_eq!(half(128).r, 128, "128/255 of 255 is 128.0");
    assert_eq!(half(127).r, 127);
    assert_eq!(half(0), black);
    assert_eq!(half(255), white);
    assert_eq!(contrast::over(rgba("#ff000080"), opaque(0, 0, 255)), opaque(128, 0, 127), "128/255 of the top, 127/255 of the under");
    assert_eq!(contrast::over(rgba("#00000001"), opaque(10, 20, 30)), opaque(10, 20, 30), "1/255 of 30 rounds away");
    assert_eq!(contrast::over(rgba("#0000007f"), opaque(255, 255, 255)).r, 128, "128.0 - 127.5 rounds up");
    // `min_alpha`: the shipped regular tints (liquid-glass §4.1): dark 195 (0.765), light 202 (0.792).
    for (id, backdrop, tint_floor) in [("liquid-dark", white, 195), ("liquid-light", black, 202)] {
        let k = builtin_kit(id);
        let t = k.glass.levels.regular.tint;
        assert_eq!(k.glass.legibility.backdrop, backdrop);
        assert_eq!(contrast::min_alpha(t, backdrop, k.label_secondary_on_glass, 4.5), Some(tint_floor), "{id}: dim-on-glass 4.5");
        let text = contrast::min_alpha(t, backdrop, k.label_on_glass, 4.5).unwrap();
        assert!(text <= tint_floor, "{id}: text-on-glass needs {text}");
        let focus = contrast::min_alpha(t, backdrop, k.focus_indicator, 3.0).unwrap();
        assert!(focus <= tint_floor, "{id}: focus needs {focus}");
    }
    // A foreground that cannot reach the target on any tint: `None`.
    assert_eq!(contrast::min_alpha(black, white, opaque(0x80, 0x80, 0x80), 21.0), None);
    // A foreground already readable on the bare backdrop needs no tint.
    assert_eq!(contrast::min_alpha(black, white, black, 4.5), Some(0));
}

/// Every `(fg, target)` holds over `tint` at `a` on `backdrop`.
fn passes_at(tint: Rgba, backdrop: Rgba, a: u8, fg: &[(Rgba, f32)]) -> bool {
    let bg = contrast::over(Rgba { a, ..tint }, backdrop);
    fg.iter().all(|&(c, target)| contrast::ratio(contrast::over(c, bg), bg) >= target)
}

/// The ratio of a colour over a tint is not monotone in the tint's alpha, so the first alpha that passes (`min_alpha`) is not
/// a floor; `glass_floor` is the lowest alpha from which every higher one passes.
#[test]
fn glass_floor_is_the_lowest_alpha_from_which_everything_passes() {
    let (white, black) = (opaque(255, 255, 255), opaque(0, 0, 0));
    // A mid grey over a white tint on black: it passes while the backdrop is dark, fails where the tint reaches its own
    // brightness, and passes again near opaque (the tint is whiter than the grey is dark).
    let mut non_monotone = 0;
    for g in 0..=255u8 {
        let fg = [(opaque(g, g, g), 3.0)];
        let first = contrast::min_alpha(white, black, fg[0].0, 3.0);
        let floor = contrast::glass_floor(white, black, &fg);
        let Some(floor) = floor else {
            assert!(!passes_at(white, black, 255, &fg), "grey {g:#04x}: no floor, yet an opaque tint passes");
            continue;
        };
        let first = first.expect("an alpha at or above the floor passes");
        assert!(floor >= first, "grey {g:#04x}: the floor {floor} is below the first passing alpha {first}");
        assert!((floor..=255).all(|a| passes_at(white, black, a, &fg)), "grey {g:#04x}: an alpha above the floor {floor} fails");
        assert!(floor == 0 || !passes_at(white, black, floor - 1, &fg), "grey {g:#04x}: the floor {floor} is not the lowest");
        non_monotone += usize::from(floor > first);
    }
    assert!(non_monotone > 0, "no grey shows the non-monotone case: the test lost its point");
    // Several colours together: the floor is one scan for all of them.
    let fg = [(white, 4.5), (opaque(0x70, 0x70, 0x70), 3.0)];
    if let Some(f) = contrast::glass_floor(black, white, &fg) {
        assert!((f..=255).all(|a| passes_at(black, white, a, &fg)));
    }
    // None when even opaque fails.
    assert_eq!(contrast::glass_floor(black, white, &[(opaque(0x80, 0x80, 0x80), 21.0)]), None);
}

/// The resolver's legibility floor holds at its alpha and at every alpha above it, for every focus grey of both built-in
/// themes (a Light theme over its black backdrop is the case where `focus` alone is not monotone: `#6e6e6e` to `#757575`),
/// and it is the lowest such alpha.
#[test]
fn the_legibility_floor_is_a_floor_for_every_focus_grey() {
    let mut reached = 0;
    for (id, mode) in [("liquid-light", Mode::Light), ("liquid-dark", Mode::Dark)] {
        let base = builtin_kit(id);
        let backdrop = base.glass.legibility.backdrop;
        for g in 0..=255u8 {
            let mut k = base.clone();
            k.focus_indicator = opaque(g, g, g);
            let fg = [(k.label_on_glass, 4.5), (k.label_secondary_on_glass, 4.5), (k.focus_indicator, 3.0)];
            let r = resolve_with(&k, mode, &SystemOverrides::default(), GlassQuality::Full);
            let tints = [k.glass.levels.regular.tint, k.glass.levels.thick.tint, k.glass.levels.clear.tint];
            for (lv, tint) in r.legibility.iter().zip(tints) {
                if !lv.reachable {
                    assert_eq!(lv.floor_alpha, 255);
                    assert!(!passes_at(tint, backdrop, 255, &fg), "{id} grey {g:#04x} {}: reported unreachable but opaque passes", lv.level);
                    continue;
                }
                reached += 1;
                let from = lv.floor_alpha;
                assert!(
                    (from..=255).all(|a| passes_at(tint, backdrop, a, &fg)),
                    "{id} grey {g:#04x} {}: the floor {from} leaves a failing alpha above it",
                    lv.level
                );
                assert!(from == 0 || !passes_at(tint, backdrop, from - 1, &fg), "{id} grey {g:#04x} {}: {from} is not the lowest floor", lv.level);
                // A tint raised to the floor never lands on a failing alpha.
                if lv.raised {
                    assert!(passes_at(tint, backdrop, lv.floor_alpha, &fg), "{id} grey {g:#04x} {}: raised onto a failing alpha", lv.level);
                }
            }
        }
    }
    assert!(reached > 400, "the sweep reached the floor only {reached} times");
}

/// The page is opaque under glass `off` (no backdrop), and the Check tab judges it that way.
#[test]
fn check_judges_the_page_of_a_theme_whose_glass_is_off_as_opaque() {
    for (id, mode) in [("liquid-dark", Mode::Dark), ("liquid-light", Mode::Light)] {
        let acrylic = with_material(id, WindowBackdrop::Acrylic);
        let none = with_material(id, WindowBackdrop::None);
        let mut off = acrylic.clone();
        off.glass.quality = GlassQuality::Off;
        assert_eq!(contrast::check(&off, mode), contrast::check(&none, mode), "{id}: glass off is judged like no material");
        assert_ne!(contrast::check(&off, mode), contrast::check(&acrylic, mode), "{id}: and not like Acrylic");
        // What the resolver draws: the same material.
        let r = resolve_with(&off, mode, &SystemOverrides::default(), GlassQuality::Full);
        assert_eq!(r.page.material, WindowBackdrop::None);
    }
}

/// A user theme (extends the default) whose regular tint is α 0x80, with the legibility mode `mode`.
fn hazy(s: &ThemeStore, mode: &str) -> ThemeId {
    let kit = format!(r##"{{ "glass": {{ "legibility": {{ "mode": "{mode}" }}, "levels": {{ "regular": {{ "tint": "#12182180" }} }} }} }}"##);
    let id = s.add_theme_json("hazy", &theme("Hazy", None, &kit));
    s.select(&id).unwrap();
    id
}

/// C2: the floor.
#[test]
fn the_legibility_floor_raises_or_reports() {
    // enforce: the regular tint rises to the floor, and the report says so.
    let s = store();
    hazy(&s, "enforce");
    let r = s.resolved();
    let reg = &r.legibility[0];
    assert_eq!((reg.level, reg.tint_alpha, reg.raised, reg.reachable), ("regular", 0x80, true, true));
    assert_eq!(reg.floor_alpha, 195, "the same floor as the built-in: same tint colour, same backdrop and colours");
    assert_eq!(alpha(r.slint.glass.regular.tint), 195);
    assert_eq!(r.slint.glass.regular.tint.red(), 0x12, "only the alpha moves");
    assert_eq!(alpha(r.slint.glass.thick.tint), 0xd9, "thick was above its floor");
    assert!(!r.legibility[1].raised);
    // The floor comes before the ladder: `reduced` raises further, and the report is the theme's own.
    s.set_glass_quality(GlassQuality::Reduced);
    let r = s.resolved();
    assert_eq!(alpha(r.slint.glass.regular.tint), 235);
    assert_eq!(r.legibility[0].tint_alpha, 0x80);

    // warn: reported, not changed.
    let s = store();
    hazy(&s, "warn");
    let r = s.resolved();
    assert_eq!((r.legibility[0].raised, r.legibility[0].floor_alpha, r.legibility[0].tint_alpha), (false, 195, 0x80));
    assert_eq!(alpha(r.slint.glass.regular.tint), 0x80);

    // `clear` has the floor too (WP1c): a hazy `clear` tint is raised, and the report lists it third.
    let s = store();
    let kit = r##"{ "glass": { "levels": { "clear": { "tint": "#0a0d1220" } } } }"##;
    let id = s.add_theme_json("hazy-clear", &theme("Hazy clear", None, kit));
    s.select(&id).unwrap();
    let r = s.resolved();
    let clear = &r.legibility[2];
    assert_eq!((clear.level, clear.tint_alpha, clear.raised, clear.reachable, clear.floor_alpha), ("clear", 0x20, true, true, 186));
    assert_eq!(alpha(r.slint.glass.clear.tint), 186);
    assert_eq!(r.slint.glass.clear.tint.red(), 0x0a, "only the alpha moves");
    assert!(!r.legibility[0].raised && !r.legibility[1].raised);
    s.set_glass_quality(GlassQuality::Reduced);
    assert_eq!(alpha(s.resolved().slint.glass.clear.tint), 235, "the floor comes before the ladder here too");
    // warn reports it and leaves the tint
    let s = store();
    let kit = r##"{ "glass": { "legibility": { "mode": "warn" }, "levels": { "clear": { "tint": "#0a0d1220" } } } }"##;
    let id = s.add_theme_json("hazy-clear-warn", &theme("Hazy clear warn", None, kit));
    s.select(&id).unwrap();
    let r = s.resolved();
    assert_eq!((r.legibility[2].raised, r.legibility[2].floor_alpha, r.legibility[2].tint_alpha), (false, 186, 0x20));
    assert_eq!(alpha(r.slint.glass.clear.tint), 0x20);

    // The built-ins are not changed, `clear` included: they meet the floor as shipped (WP1c raised their `clear` tints).
    for (id, regular, thick, clear) in [("liquid-dark", 0xc7, 0xd9, 0xba), ("liquid-light", 0xcc, 0xe0, 0xc4)] {
        let s = store();
        s.select(&ThemeId::builtin(id)).unwrap();
        let r = s.resolved();
        assert_eq!(
            (alpha(r.slint.glass.regular.tint), alpha(r.slint.glass.thick.tint), alpha(r.slint.glass.clear.tint)),
            (regular, thick, clear),
            "{id}"
        );
        assert_eq!(s.kit().glass.levels.clear.tint.a, clear, "{id}: the file holds the floored value");
        assert_eq!(r.legibility.iter().map(|l| l.level).collect::<Vec<_>>(), ["regular", "thick", "clear"]);
        assert!(r.legibility.iter().all(|l| !l.raised && l.reachable && l.floor_alpha <= l.tint_alpha), "{id}: {:?}", r.legibility);
    }
    // The floors of the built-ins (liquid-glass §4.1): regular dark 195, regular light 202; clear has another tint colour
    // (dark `#0a0d12`, light white), hence its own 186 / 196, which the shipped tints (186 / 196) equal.
    for (id, floor, clear) in [("liquid-dark", 195, 186), ("liquid-light", 202, 196)] {
        let s = store();
        s.select(&ThemeId::builtin(id)).unwrap();
        let r = s.resolved();
        assert_eq!(r.legibility[0].floor_alpha, floor, "{id}");
        assert_eq!(r.legibility[2].floor_alpha, clear, "{id}: clear");
    }
}

/// The ratios of phase-4-themes-editor.md §4.4: id, then dark typical / worst, light typical / worst.
const CONTRAST_TABLE: &[(&str, [f32; 4])] = &[
    ("T1", [15.84, 14.94, 16.46, 15.32]), ("T2", [7.07, 6.67, 7.21, 6.72]), ("T3", [5.66, 5.34, 5.40, 5.03]), ("T4", [14.46, 13.47, 16.92, 16.20]),
    ("T5", [6.46, 6.01, 7.42, 7.10]), ("T6", [5.17, 4.81, 5.56, 5.32]), ("T7", [16.48, 15.84, 17.51, 17.18]), ("T8", [5.89, 5.66, 5.75, 5.64]),
    ("T9", [5.03, 4.62, 5.46, 5.10]), ("T10", [6.50, 5.94, 5.77, 5.72]), ("T11", [11.66, 11.00, 5.47, 5.09]), ("T12", [9.14, 8.44, 4.91, 4.57]),
    ("T13", [6.09, 5.74, 5.32, 4.95]), ("T14", [9.70, 9.04, 5.66, 5.42]), ("T15", [10.04, 9.95, 4.95, 4.88]), ("T16", [5.58, 5.58, 5.07, 5.03]),
    ("T17", [13.64, 12.79, 15.05, 14.11]), ("T18", [6.09, 5.71, 6.60, 6.18]), ("T19", [4.87, 4.57, 4.94, 4.63]), ("T20", [12.46, 11.47, 13.85, 12.83]),
    ("T21", [9.57, 8.86, 17.96, 17.96]), ("T22", [10.64, 9.87, 13.49, 12.86]), ("T23", [8.84, 8.20, 5.29, 5.21]), ("T24", [13.97, 12.96, 17.66, 17.37]),
    ("T25", [6.24, 5.79, 7.74, 7.61]), ("T26", [4.99, 4.63, 5.80, 5.70]), ("G1", [7.76, 7.76, 10.52, 10.52]), ("G2", [4.79, 4.79, 4.61, 4.61]),
    ("G3", [10.10, 10.10, 12.82, 12.82]), ("G4", [6.24, 6.24, 5.62, 5.62]), ("G5", [5.61, 5.61, 3.49, 3.49]), ("U1", [11.66, 11.00, 5.47, 5.09]),
    ("U2", [10.65, 9.92, 5.62, 5.38]), ("U3", [5.61, 5.61, 3.49, 3.49]), ("U4", [3.34, 3.34, 3.20, 3.16]), ("U5", [3.32, 3.32, 3.24, 3.22]),
    ("U6", [3.34, 3.34, 3.20, 3.16]), ("U7", [11.66, 11.00, 5.47, 5.09]), ("U8", [8.29, 7.62, 4.14, 3.86]), ("U9", [3.34, 3.34, 3.20, 3.16]),
    ("U10", [5.03, 4.62, 5.46, 5.10]), ("U11", [3.94, 3.60, 7.61, 7.54]), ("U12", [3.34, 3.34, 3.20, 3.16]), ("U13", [6.11, 5.98, 5.59, 5.47]),
    ("U14", [7.84, 7.27, 4.48, 4.27]), ("U15", [10.29, 9.54, 5.87, 5.77]), ("U16", [3.29, 3.24, 3.22, 3.21]), ("U17", [10.29, 9.54, 5.87, 5.77]),
    ("U18", [12.12, 12.12, 5.97, 5.97]), ("A1", [1.21, 1.20, 1.26, 1.25]), ("A2", [1.41, 1.41, 1.32, 1.31]), ("A3", [1.27, 1.27, 1.39, 1.34]),
    ("A4", [1.00, 1.00, 1.32, 1.31]), ("A5", [1.46, 1.45, 1.02, 1.01]), ("A6", [1.36, 1.35, 1.25, 1.25]), ("A7", [12.10, 11.12, 1.44, 1.37]),
    ("A8", [3.07, 2.98, 3.03, 2.99]),
];

/// Prints every pair of both built-ins, in the shape of [`CONTRAST_TABLE`] (dark typical, dark worst, light typical,
/// light worst). Run: `cargo test -p nuk -- --ignored --nocapture dump_contrast_table`.
#[test]
#[ignore = "helper: prints the pair table"]
fn dump_contrast_table() {
    let dark = contrast::check(&builtin_kit("liquid-dark"), Mode::Dark);
    let light = contrast::check(&builtin_kit("liquid-light"), Mode::Light);
    for (d, l) in dark.iter().zip(&light) {
        println!(
            "(\"{}\", [{:.2}, {:.2}, {:.2}, {:.2}]),{}",
            d.id,
            d.typical,
            d.worst,
            l.typical,
            l.worst,
            if d.pass && l.pass { "" } else { "   // FAILS" }
        );
    }
}

/// C3: every required pair of both built-ins passes, and the numbers are the ones of §4.4 (this locks the proposal).
#[test]
fn builtins_meet_contrast_floors() {
    let mut problems = Vec::new();
    for (i, (id, mode)) in [("liquid-dark", Mode::Dark), ("liquid-light", Mode::Light)].into_iter().enumerate() {
        let pairs = contrast::check(&builtin_kit(id), mode);
        assert_eq!(pairs.len(), CONTRAST_TABLE.len(), "{id}: the pair list and the table list the same pairs");
        for (p, (tid, want)) in pairs.iter().zip(CONTRAST_TABLE) {
            assert_eq!(p.id, *tid, "{id}: order");
            if !p.pass {
                problems.push(format!("{id} {}: {} fails: typical {:.2}, worst {:.2}, needs {}", p.id, p.label, p.typical, p.worst, p.target));
            }
            for (what, got, want) in [("typical", p.typical, want[i * 2]), ("worst", p.worst, want[i * 2 + 1])] {
                if (got - want).abs() > 0.0101 {
                    problems.push(format!("{id} {} {what}: {got:.3}, the table says {want:.2}", p.id));
                }
            }
            assert_eq!(p.target, match p.kind { contrast::PairKind::Text => 4.5, contrast::PairKind::Ui => 3.0, contrast::PairKind::Advisory => 0.0 });
            assert!(!p.tokens.is_empty() && p.tokens.iter().all(|t| t.starts_with("kit.")), "{id} {}: {:?}", p.id, p.tokens);
        }
        assert_eq!(pairs.iter().filter(|p| p.kind != contrast::PairKind::Advisory).count(), 49);
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Prints the measured pairs of both built-ins (for the notes and the owner).
/// Run: `cargo test -p nuk -- --ignored print_contrast_table --nocapture`.
#[test]
#[ignore = "helper: prints the contrast table"]
fn print_contrast_table() {
    for (id, mode) in [("liquid-dark", Mode::Dark), ("liquid-light", Mode::Light)] {
        println!("---- {id} ----");
        for p in contrast::check(&builtin_kit(id), mode) {
            println!("{:<4} {:>6.2} / {:>6.2}  target {:<3}  {}  {}", p.id, p.typical, p.worst, p.target, if p.pass { "pass" } else { "FAIL" }, p.label);
        }
    }
}

/// The built-in `id` with another window material.
fn with_material(id: &str, m: WindowBackdrop) -> KitTokens {
    let mut k = builtin_kit(id);
    k.window_backdrop = m;
    k
}

const MATERIALS: [(WindowBackdrop, &str); 4] = [
    (WindowBackdrop::None, "none"),
    (WindowBackdrop::Acrylic, "acrylic"),
    (WindowBackdrop::Mica, "mica"),
    (WindowBackdrop::MicaAlt, "mica-alt"),
];

/// Prints the page floor and the tightest required page pair per theme and material.
/// Run: `cargo test -p nuk -- --ignored print_page_floors --nocapture`.
#[test]
#[ignore = "helper: prints the page floors"]
fn print_page_floors() {
    for (id, mode) in [("liquid-dark", Mode::Dark), ("liquid-light", Mode::Light)] {
        for (m, name) in MATERIALS {
            let k = with_material(id, m);
            let f = contrast::page_floor(&k, mode, m);
            let pairs = contrast::check(&k, mode);
            let tight = pairs.iter().filter(|p| p.kind != contrast::PairKind::Advisory).min_by(|a, b| (a.worst - a.target).total_cmp(&(b.worst - b.target))).unwrap();
            let fails: Vec<&str> = pairs.iter().filter(|p| !p.pass).map(|p| p.id).collect();
            println!(
                "{id:<13} {name:<9} bg alpha own {:#04x} floor {:>3} ({:.3}) raised {:<5} -> bg {}{:02x}; tightest {} {:.2}/{:.2} (needs {}); fails {fails:?}",
                f.bg_alpha, f.floor_alpha, f64::from(f.floor_alpha) / 255.0, f.raised, &k.window_background.to_hex()[..7], f.alpha(), tight.id, tight.typical, tight.worst, tight.target
            );
        }
    }
}

/// Prints the glass floor of every floored level of both built-ins (with the built-in tints as they are in the files).
/// Run: `cargo test -p nuk -- --ignored print_glass_floors --nocapture`.
#[test]
#[ignore = "helper: prints the glass floors"]
fn print_glass_floors() {
    for id in ["liquid-dark", "liquid-light"] {
        let s = store();
        s.select(&ThemeId::builtin(id)).unwrap();
        for l in &s.resolved().legibility {
            println!("{id:<13} {:<8} tint {:#04x} floor {} ({:.3}) raised {} reachable {}", l.level, l.tint_alpha, l.floor_alpha, f64::from(l.floor_alpha) / 255.0, l.raised, l.reachable);
        }
    }
}

/// Times the legibility floor (one `glass_floor` scan per level) and a whole `resolve` (floor included) of the dark theme.
/// Run: `cargo test -p nuk --release -- --ignored print_floor_timing --nocapture`.
#[test]
#[ignore = "helper: times the legibility floor"]
fn print_floor_timing() {
    use std::time::Instant;
    let k = builtin_kit("liquid-dark");
    let (tint, backdrop) = (k.glass.levels.regular.tint, k.glass.legibility.backdrop);
    let n = 2000;
    let t = Instant::now();
    let mut sink = 0u32;
    let fg = [(k.label_on_glass, 4.5), (k.label_secondary_on_glass, 4.5), (k.focus_indicator, 3.0)];
    for _ in 0..n {
        sink += u32::from(std::hint::black_box(contrast::glass_floor(tint, backdrop, &fg)).unwrap_or(0));
    }
    let one_level = t.elapsed().as_secs_f64() * 1e3 / f64::from(n);
    let t = Instant::now();
    for _ in 0..n {
        sink += resolve(std::hint::black_box(&k), Mode::Dark, &SystemOverrides::default()).legibility.len() as u32;
    }
    let whole = t.elapsed().as_secs_f64() * 1e3 / f64::from(n);
    println!("floor of one level (one scan): {one_level:.4} ms; both levels ≈ {:.4} ms; resolve() total: {whole:.4} ms ({sink})", one_level * 2.0);
    // the Acrylic page floor (up to ~20 steps of every page pair from alpha 255 down), per resolve of an Acrylic theme
    for id in ["liquid-dark", "liquid-light"] {
        let k = with_material(id, WindowBackdrop::Acrylic);
        let mode = if id == "liquid-dark" { Mode::Dark } else { Mode::Light };
        let t = Instant::now();
        for _ in 0..n {
            sink += u32::from(resolve(std::hint::black_box(&k), mode, &SystemOverrides::default()).page.floor_alpha);
        }
        println!("resolve() of {id} with acrylic (page floor included): {:.4} ms ({sink})", t.elapsed().as_secs_f64() * 1e3 / f64::from(n));
    }
}

/// C3, extended (owner request 2026-12-03, and WP1c): the page pairs hold for each of the four window materials: `none` (an
/// opaque page), `acrylic` (the page floor over the worst-case backdrop), `mica` (the reference colours) and `mica-alt` (the
/// page floor over its reference colours).
#[test]
fn builtins_meet_contrast_floors_for_every_material() {
    let mut problems = Vec::new();
    for (id, mode) in [("liquid-dark", Mode::Dark), ("liquid-light", Mode::Light)] {
        for (m, name) in MATERIALS {
            let pairs = contrast::check(&with_material(id, m), mode);
            assert_eq!(pairs.len(), CONTRAST_TABLE.len());
            for p in pairs.iter().filter(|p| !p.pass) {
                problems.push(format!("{id} on {name}: {} fails: {:.2} (needs {})", p.id, p.worst, p.target));
            }
            if m == WindowBackdrop::Mica {
                // the default material is the one of the §4.4 table
                assert!((pairs[2].worst - CONTRAST_TABLE[2].1[if mode == Mode::Dark { 1 } else { 3 }]).abs() < 0.0101, "T3 on mica");
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The page floor of Acrylic: the lowest `bg` alpha at which every required page pair passes over the worst-case backdrop
/// (white behind a dark window, black behind a light one), and one alpha less does not.
#[test]
fn the_acrylic_page_floor_is_the_lowest_passing_alpha() {
    for (id, mode, floor) in [("liquid-dark", Mode::Dark, 237), ("liquid-light", Mode::Light, 243)] {
        let mut k = with_material(id, WindowBackdrop::Acrylic);
        let f = contrast::page_floor(&k, mode, WindowBackdrop::Acrylic);
        assert_eq!((f.floor_alpha, f.reachable, f.raised, f.material), (floor, true, true, WindowBackdrop::Acrylic), "{id}");
        assert_eq!(f.alpha(), floor);
        assert!(contrast::check(&k, mode).iter().all(|p| p.pass), "{id}: at the floor everything passes");
        // judged at a fixed alpha (warn mode does not raise): the floor passes, one less fails
        k.glass.legibility.mode = LegibilityMode::Warn;
        k.window_background.a = floor;
        assert!(contrast::check(&k, mode).iter().all(|p| p.pass), "{id}: alpha {floor}");
        k.window_background.a = floor - 1;
        let failing: Vec<&str> = contrast::check(&k, mode).iter().filter(|p| !p.pass).map(|p| p.id).collect();
        assert!(!failing.is_empty(), "{id}: alpha {} should fail", floor - 1);
        // the worst-case backdrop is what is under the page: white and black
        let worst = if mode == Mode::Dark { contrast::ACRYLIC_WORST_DARK } else { contrast::ACRYLIC_WORST_LIGHT };
        assert_eq!(worst, if mode == Mode::Dark { opaque(255, 255, 255) } else { opaque(0, 0, 0) });
    }
}

/// The page floor of Mica Alt (WP1c): the lowest `bg` alpha from which every required page pair passes over the Mica Alt
/// reference colours, enforced like Acrylic's. Dark's floor (121) is under the theme's own alpha (0x80), so the built-in
/// is not raised; Light's (183) is above its 0x66, so it is.
#[test]
fn the_mica_alt_page_floor_is_the_lowest_passing_alpha() {
    for (id, mode, floor, raised) in [("liquid-dark", Mode::Dark, 121u8, false), ("liquid-light", Mode::Light, 183, true)] {
        let mut k = with_material(id, WindowBackdrop::MicaAlt);
        let own = k.window_background.a;
        let f = contrast::page_floor(&k, mode, WindowBackdrop::MicaAlt);
        assert_eq!((f.floor_alpha, f.reachable, f.raised, f.material, f.bg_alpha), (floor, true, raised, WindowBackdrop::MicaAlt, own), "{id}");
        assert_eq!(f.alpha(), if raised { floor } else { own });
        assert!(contrast::check(&k, mode).iter().all(|p| p.pass), "{id}: at the floor everything passes");
        // judged at a fixed alpha (warn does not raise): the floor passes, one less fails
        k.glass.legibility.mode = LegibilityMode::Warn;
        k.window_background.a = floor;
        assert!(contrast::check(&k, mode).iter().all(|p| p.pass), "{id}: alpha {floor}");
        k.window_background.a = floor - 1;
        let failing: Vec<&str> = contrast::check(&k, mode).iter().filter(|p| !p.pass).map(|p| p.id).collect();
        assert!(!failing.is_empty(), "{id}: alpha {} should fail", floor - 1);
    }
    // the reference colours: the verified fallback fill first (WinUI `SolidBackgroundFillColorBaseAlt`), the bounds after it
    assert_eq!(contrast::MICA_ALT_DARK[0], opaque(0x0a, 0x0a, 0x0a));
    assert_eq!(contrast::MICA_ALT_LIGHT[0], opaque(0xda, 0xda, 0xda));
    // enforce raises through the resolver, warn only reports
    let s = store();
    let id = s.add_theme_json("alt-light", &material_theme("Alt light", "light", r#"{ "window-backdrop": "mica-alt" }"#));
    s.select(&id).unwrap();
    let r = s.resolved();
    assert_eq!(r.backdrop, WindowBackdrop::MicaAlt);
    assert_eq!(r.slint.window_background, rgba("#f6f8fbb7").to_slint(), "enforce raises bg to the floor");
    assert_eq!((r.page.bg_alpha, r.page.floor_alpha, r.page.raised, r.page.reachable), (0x66, 183, true, true));
    let id = s.add_theme_json(
        "alt-light-warn",
        &material_theme("Alt light warn", "light", r#"{ "window-backdrop": "mica-alt", "glass": { "legibility": { "mode": "warn" } } }"#),
    );
    s.select(&id).unwrap();
    let r = s.resolved();
    assert_eq!((alpha(r.slint.window_background), r.page.floor_alpha, r.page.raised), (0x66, 183, false));
    assert!(contrast::check(&s.kit(), Mode::Light).iter().any(|p| !p.pass), "the readout shows the failing pairs under warn");
    // a dark theme above its floor is left alone; glass `off` makes the page opaque, not Mica Alt
    let id = s.add_theme_json("alt-dark", &material_theme("Alt dark", "dark", r#"{ "window-backdrop": "mica-alt" }"#));
    s.select(&id).unwrap();
    assert_eq!((alpha(s.resolved().slint.window_background), s.resolved().page.raised), (0x80, false));
    s.set_glass_quality(GlassQuality::Off);
    let r = s.resolved();
    assert_eq!((r.backdrop, r.page.material, alpha(r.slint.window_background)), (WindowBackdrop::None, WindowBackdrop::None, 255));
}

/// A user theme of `mode` (extending that mode's built-in) with the `kit` text.
fn material_theme(name: &str, mode: &str, kit: &str) -> String {
    format!(r#"{{ "name": "{name}", "mode": "{mode}", "kit": {kit} }}"#)
}

/// (a) `window-backdrop: none`: the page is opaque. The resolver composes `bg` at alpha 1, whatever the legibility mode.
#[test]
fn backdrop_none_makes_the_page_opaque() {
    let s = store();
    let flat = s.add_theme_json("flat", &material_theme("Flat", "dark", r#"{ "window-backdrop": "none" }"#));
    s.select(&flat).unwrap();
    let r = s.resolved();
    assert_eq!(r.backdrop, WindowBackdrop::None);
    assert_eq!(r.slint.window_background, rgba("#090b0eff").to_slint(), "the same rgb, alpha 1");
    assert_eq!((r.page.material, r.page.bg_alpha, r.page.floor_alpha, r.page.raised), (WindowBackdrop::None, 0x80, 255, true));
    assert_eq!(r.page.alpha(), 255);
    assert_eq!(s.kit().window_background, rgba("#090b0e80"), "the theme's own value is not touched: only what is drawn");
    // not tied to the legibility mode
    let warn = s.add_theme_json("flat-warn", &material_theme("Flat warn", "dark", r#"{ "window-backdrop": "none", "glass": { "legibility": { "mode": "warn" } } }"#));
    s.select(&warn).unwrap();
    assert_eq!(alpha(s.resolved().slint.window_background), 255);
    // light, too
    let light = s.add_theme_json("flat-light", &material_theme("Flat light", "light", r#"{ "window-backdrop": "none" }"#));
    s.select(&light).unwrap();
    assert_eq!(s.resolved().slint.window_background, rgba("#f6f8fbff").to_slint());
    // an already opaque page is not "raised"
    let opaque_bg = s.add_theme_json("flat-opaque", &material_theme("Flat opaque", "dark", r##"{ "window-backdrop": "none", "bg": "#101010" }"##));
    s.select(&opaque_bg).unwrap();
    assert!(!s.resolved().page.raised);

    // the other materials keep the theme's own alpha when it is above their floor (none for Mica; Acrylic and Mica Alt have
    // their own tests; Mica Alt's dark floor is 121, under the theme's 0x80)
    for (m, floor) in [("mica", 0), ("mica-alt", 121)] {
        let id = s.add_theme_json(m, &material_theme(m, "dark", &format!(r#"{{ "window-backdrop": "{m}" }}"#)));
        s.select(&id).unwrap();
        let r = s.resolved();
        assert_eq!((alpha(r.slint.window_background), r.page.raised, r.page.floor_alpha), (0x80, false, floor), "{m}");
    }

    // no backdrop is also what the glass `off` means (transparency off, or a ceiling of off): the page is opaque then too
    let s = store();
    assert_eq!(alpha(s.resolved().slint.window_background), 0x80);
    s.set_system_overrides(SystemOverrides { transparency: false, ..SystemOverrides::default() });
    let r = s.resolved();
    assert_eq!((r.backdrop, alpha(r.slint.window_background), r.page.material), (WindowBackdrop::None, 255, WindowBackdrop::None));
    s.set_system_overrides(SystemOverrides::default());
    s.set_glass_quality(GlassQuality::Reduced);
    assert_eq!(alpha(s.resolved().slint.window_background), 0x80, "reduced keeps the window backdrop, so the page stays see-through");
}

/// (b) `window-backdrop: acrylic`: the resolver raises the `bg` alpha to the page floor (enforce), or only reports it (warn);
/// a floor that cannot be reached makes the page opaque.
#[test]
fn backdrop_acrylic_raises_bg_to_the_page_floor() {
    let s = store();
    for (mode, floor, own, rgb) in [("dark", 237u8, 0x80u8, "#090b0e"), ("light", 243, 0x66, "#f6f8fb")] {
        let id = s.add_theme_json(&format!("acrylic-{mode}"), &material_theme("Acrylic", mode, r#"{ "window-backdrop": "acrylic" }"#));
        s.select(&id).unwrap();
        let r = s.resolved();
        assert_eq!(r.backdrop, WindowBackdrop::Acrylic);
        assert_eq!(r.slint.window_background, rgba(&format!("{rgb}{floor:02x}")).to_slint(), "{mode}: enforce raises bg to the floor");
        assert_eq!((r.page.bg_alpha, r.page.floor_alpha, r.page.raised, r.page.reachable), (own, floor, true, true), "{mode}");

        let warn = s.add_theme_json(
            &format!("acrylic-warn-{mode}"),
            &material_theme("Acrylic warn", mode, r#"{ "window-backdrop": "acrylic", "glass": { "legibility": { "mode": "warn" } } }"#),
        );
        s.select(&warn).unwrap();
        let r = s.resolved();
        assert_eq!(alpha(r.slint.window_background), own, "{mode}: warn keeps the theme's alpha");
        assert_eq!((r.page.floor_alpha, r.page.raised), (floor, false), "{mode}: and reports the floor");
        let mode_enum = if mode == "dark" { Mode::Dark } else { Mode::Light };
        let failing = contrast::check(&s.kit(), mode_enum).iter().filter(|p| !p.pass).count();
        assert!(failing > 0, "{mode}: the readout shows the failing pairs under warn");

        // a theme above the floor is left alone
        let high = s.add_theme_json(
            &format!("acrylic-high-{mode}"),
            &material_theme("Acrylic high", mode, &format!(r##"{{ "window-backdrop": "acrylic", "bg": "{rgb}fa" }}"##)),
        );
        s.select(&high).unwrap();
        let r = s.resolved();
        assert_eq!((alpha(r.slint.window_background), r.page.raised), (0xfa, false), "{mode}");
    }
    // a page the floor cannot save (`faint` is the page colour): the page becomes opaque, and the report says so
    let bad = s.add_theme_json("acrylic-bad", &material_theme("Acrylic bad", "dark", r##"{ "window-backdrop": "acrylic", "faint": "#090b0e" }"##));
    s.select(&bad).unwrap();
    let r = s.resolved();
    assert_eq!((alpha(r.slint.window_background), r.page.floor_alpha, r.page.reachable, r.page.raised), (255, 255, false, true));
    // under the quality `off`, Acrylic is no backdrop at all
    s.set_glass_quality(GlassQuality::Off);
    let r = s.resolved();
    assert_eq!((r.backdrop, r.page.material, alpha(r.slint.window_background)), (WindowBackdrop::None, WindowBackdrop::None, 255));
}

/// The four window materials have stable ids in the file form and in the schema (`none | acrylic | mica | mica-alt`).
#[test]
fn window_backdrop_ids_are_stable() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let listed: BTreeSet<&str> =
        schema["$defs"]["kit"]["properties"]["window-backdrop"]["enum"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(listed, BTreeSet::from(["none", "acrylic", "mica", "mica-alt"]));
    let s = store();
    for (m, id) in MATERIALS {
        let t = s.add_theme_json(id, &material_theme(id, "dark", &format!(r#"{{ "window-backdrop": "{id}" }}"#)));
        assert!(s.diagnostics(&t).is_empty(), "{id}: {:?}", s.diagnostics(&t));
        s.select(&t).unwrap();
        assert_eq!(s.kit().window_backdrop, m, "{id}");
        assert_eq!(s.resolved().backdrop, m, "{id}");
    }
}

/// The tokens the pairs name are real paths of the leaf table.
#[test]
fn contrast_pairs_name_real_tokens() {
    let leaves: BTreeSet<String> = expanded_leaves().into_iter().map(|(p, _)| p).collect();
    for p in contrast::check(&builtin_kit("liquid-dark"), Mode::Dark) {
        for t in p.tokens {
            assert!(leaves.contains(t.strip_prefix("kit.").unwrap()), "{}: `{t}` is not a leaf", p.id);
        }
    }
}

/// C5: the final values of §4.3 as the HIG redesign retuned them (§6.2: `grouped-background`, and the new `fill`,
/// `selected-content-background`, `system-green` and `knob`), one assert per changed token, in both files.
#[test]
fn final_values_of_phase_4() {
    let dark = builtin_kit("liquid-dark");
    let want = [
        (dark.window_background, "#090b0e80"), (dark.grouped_background, "#ffffff0d"), (dark.separator, "#ffffff12"), (dark.border, "#ffffff5c"),
        (dark.label_secondary, "#98a2b0"), (dark.label_tertiary, "#86909f"), (dark.fill_pressed, "#ffffff17"),
        (dark.scrollbar_thumb, "#ffffff5c"), (dark.scrollbar_thumb_hover, "#ffffff8c"), (dark.text_background, "#00000038"),
        (dark.thumb, "#ffffff14"),
        // new in schema version 2
        (dark.fill, "#ffffff1f"), (dark.selected_content_background, "#ffffff1a"), (dark.system_green, "#4cd97b"), (dark.knob, "#f5f7fa"),
        // unchanged
        (dark.label, "#eceff3"), (dark.accent, "#2ee6d6"), (dark.accent_soft, "#2ee6d61f"), (dark.on_accent, "#041311"),
        (dark.system_red, "#ff5c6c"), (dark.system_orange, "#ffb84d"), (dark.focus_indicator, "#2ee6d6"), (dark.fill_hover, "#ffffff0f"),
        (dark.track, "#ffffff1f"), (dark.on_system_red, "#1a0306"), (dark.label_on_glass, "#eef1f5"), (dark.label_secondary_on_glass, "#b8c0cc"),
    ];
    for (got, hex) in want {
        assert_eq!(got, rgba(hex), "dark {hex}");
    }
    assert_eq!(dark.glass.levels.lite.rim.outer, rgba("#00000000"), "dark lite: no hairline");
    assert_eq!(dark.glass.levels.regular.rim.outer, rgba("#00000059"), "the other levels keep theirs");

    let light = builtin_kit("liquid-light");
    let want = [
        (light.window_background, "#f6f8fb66"), (light.grouped_background, "#ffffffcc"), (light.separator, "#0000001a"), (light.border, "#00000070"),
        (light.label_secondary, "#4a5260"), (light.label_tertiary, "#5c6572"), (light.accent, "#077066"), (light.accent_soft, "#07706614"),
        (light.on_accent, "#ffffff"), (light.system_red, "#c0293a"), (light.system_orange, "#945300"), (light.focus_indicator, "#077066"),
        (light.fill_hover, "#0000000a"), (light.fill_pressed, "#00000014"),
        (light.scrollbar_thumb, "#00000070"), (light.scrollbar_thumb_hover, "#00000099"),
        (light.track, "#0000001f"), (light.text_background, "#ffffffb3"), (light.on_system_red, "#ffffff"), (light.thumb, "#ffffffe6"),
        (light.label, "#14171c"), (light.label_on_glass, "#14171c"), (light.label_secondary_on_glass, "#4a5260"),
        (light.fill, "#ffffffe6"), (light.selected_content_background, "#0000001a"), (light.system_green, "#1b7a3e"), (light.knob, "#ffffff"),
    ];
    for (got, hex) in want {
        assert_eq!(got, rgba(hex), "light {hex}");
    }
    assert_eq!(light.glass.levels.lite.rim.outer, rgba("#0000001f"), "light lite: the hairline");
    for k in [&dark, &light] {
        assert_eq!((k.glass.legibility.mode, k.window_backdrop, k.glass.quality), (LegibilityMode::Enforce, WindowBackdrop::Mica, GlassQuality::Full));
    }
    assert_eq!((dark.glass.legibility.backdrop, light.glass.legibility.backdrop), (rgba("#ffffff"), rgba("#000000")));
    // The numbers of §6.5 to §6.7.
    for k in [&dark, &light] {
        let (r, s, z, f, m) = (&k.radius, &k.space, &k.size, &k.font, &k.motion);
        assert_eq!((r.control, r.inner, r.group, r.surface, r.sheet, r.capsule_from), (7.0, 6.0, 10.0, 12.0, 16.0, 34.0));
        assert_eq!(s.xxl, 24.0);
        assert_eq!(
            (z.control_mini, z.control_small, z.control, z.control_large, z.control_xl, z.row, z.form_row, z.titlebar, z.sidebar),
            (20.0, 24.0, 28.0, 34.0, 44.0, 28.0, 40.0, 48.0, 220.0)
        );
        assert_eq!((z.icon, z.icon_small, z.icon_large, z.caption_button), (16.0, 12.0, 20.0, 46.0));
        assert_eq!(
            (f.footnote, f.subheadline, f.callout, f.body, f.title3, f.title2, f.title1, f.large_title),
            (10.0, 11.0, 12.0, 13.0, 15.0, 17.0, 22.0, 26.0)
        );
        assert_eq!((f.weight_regular, f.weight_medium, f.weight_semibold, f.weight_bold), (400, 500, 600, 700));
        assert_eq!((f.leading, f.leading_loose), (0.93, 1.0));
        assert_eq!((m.fast, m.normal, m.slow, m.spring), (120, 200, 300, true));
        assert_eq!(k.glass.scroll_edge, 24.0);
    }
}

const FONT_REGULAR: &[u8] = include_bytes!("../../ui/fonts/JetBrainsMonoNerdFont-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../../ui/fonts/JetBrainsMonoNerdFont-SemiBold.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../ui/fonts/JetBrainsMonoNerdFont-Bold.ttf");

/// A table of a TrueType font file, by tag.
fn font_table<'a>(font: &'a [u8], tag: &[u8; 4]) -> &'a [u8] {
    let be16 = |o: usize| usize::from(u16::from_be_bytes([font[o], font[o + 1]]));
    let be32 = |o: usize| u32::from_be_bytes([font[o], font[o + 1], font[o + 2], font[o + 3]]) as usize;
    (0..be16(4))
        .map(|i| 12 + 16 * i)
        .find(|&r| &font[r..r + 4] == tag)
        .map(|r| &font[be32(r + 8)..be32(r + 8) + be32(r + 12)])
        .expect("the font has the table")
}

/// The Windows-platform (3) strings of the `name` table with this name id (UTF-16BE records).
fn font_names(font: &[u8], name_id: u16) -> Vec<String> {
    let t = font_table(font, b"name");
    let be16 = |o: usize| u16::from_be_bytes([t[o], t[o + 1]]);
    let (count, strings) = (usize::from(be16(2)), usize::from(be16(4)));
    (0..count)
        .map(|i| 6 + 12 * i)
        .filter(|&r| be16(r) == 3 && be16(r + 6) == name_id)
        .map(|r| {
            let (len, off) = (usize::from(be16(r + 8)), usize::from(be16(r + 10)));
            let units: Vec<u16> = t[strings + off..strings + off + len].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            String::from_utf16(&units).unwrap()
        })
        .collect()
}

/// WP1b (three faces since the HIG redesign): `font.family` of both built-in themes (and the default literal of
/// `tokens.slint`) is the family the bundled font files report, Regular is 400, SemiBold is 600 and Bold is 700 (so the
/// 600 of `weight-semibold` is a real semibold), and `tokens.slint` imports all three files. A Slint `Text` cannot be asked for its resolved family (the testing backend measures with a
/// fixed advance), so this is the check that the name in the theme is the name of the font.
#[test]
fn bundled_font_family_matches_the_font_files() {
    // Name id 16 (the typographic family) lists the long name and the short "JetBrainsMono NF" (which is also id 1, the
    // legacy family). The themes use the long one; the gallery pictures show Slint resolves it.
    let family = "JetBrainsMono Nerd Font";
    for (face, bytes) in [("Regular", FONT_REGULAR), ("SemiBold", FONT_SEMIBOLD), ("Bold", FONT_BOLD)] {
        assert!(font_names(bytes, 16).iter().any(|n| n == family), "{face}: typographic family names {:?}", font_names(bytes, 16));
        // Name id 2 (the legacy style) is Regular or Bold; the weights between carry their style in id 17 (typographic).
        let style = if face == "SemiBold" { font_names(bytes, 17) } else { font_names(bytes, 2) };
        assert!(!style.is_empty() && style.iter().all(|s| s == face), "{face}: the style name {style:?}");
    }
    // The legacy family (name id 1) is the short name for Regular and Bold; the weights between them carry the style in it
    // ("JetBrainsMono NF SemiBold"): that is how Windows groups four styles per legacy family, and why the themes name the
    // typographic family (id 16), which all three share.
    assert_eq!(font_names(FONT_REGULAR, 1), font_names(FONT_BOLD, 1), "one legacy family for Regular and Bold");
    assert!(font_names(FONT_SEMIBOLD, 1).iter().all(|n| n.starts_with("JetBrainsMono NF")), "{:?}", font_names(FONT_SEMIBOLD, 1));
    let weight = |font: &[u8]| u16::from_be_bytes([font_table(font, b"OS/2")[4], font_table(font, b"OS/2")[5]]);
    assert_eq!((weight(FONT_REGULAR), weight(FONT_SEMIBOLD), weight(FONT_BOLD)), (400, 600, 700), "usWeightClass");

    for id in ["liquid-dark", "liquid-light"] {
        assert_eq!(builtin_kit(id).font.family, family, "{id}");
    }
    let slint = include_str!("../../ui/tokens.slint");
    for file in ["JetBrainsMonoNerdFont-Regular.ttf", "JetBrainsMonoNerdFont-SemiBold.ttf", "JetBrainsMonoNerdFont-Bold.ttf"] {
        assert!(slint.contains(&format!("import \"fonts/{file}\";")), "tokens.slint imports {file}");
    }
    assert!(slint.contains(&format!("family: \"{family}\",")), "the default literal names the family");
    let weights = builtin_kit("liquid-dark").font;
    assert_eq!((weights.weight_regular, weights.weight_medium, weights.weight_semibold), (400, 500, 600));
}

/// The `Theme.t` default literal of `tokens.slint`, from the resolved `liquid-dark`: `in property <KitTokens> t: {…};`.
fn tokens_slint_literal() -> String {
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
                let is_float = is_float || matches!(path, "font.leading" | "font.leading-loose" | "font.scale");
                let is_int = path.starts_with("font.weight");
                let is_motion = path.starts_with("motion.");
                let f = n.as_f64().unwrap() as f32;
                let text = if is_int || is_motion || is_float { format!("{f}") } else { format!("{f}px") };
                out.push_str(&if is_motion { format!("{text}ms") } else { text });
            }
            _ => panic!("unexpected value at {path}"),
        }
    }
    // `Map` is sorted here (no serde_json `preserve_order` in this workspace), so the order is stable.
    let v = serde_json::to_value(&store().resolved().slint).unwrap();
    let mut out = String::new();
    literal("", &v, 4, &mut out);
    format!("in property <KitTokens> t: {out};")
}

const TOKENS_SLINT_BEGIN: &str = "// BEGIN GENERATED: Theme.t default (cargo test -p nuk -- --ignored write_tokens_slint_default)";
const TOKENS_SLINT_END: &str = "// END GENERATED";

/// The `(start, end)` byte range between the marker lines of `tokens.slint`: after the BEGIN line, up to the END line.
fn fenced(text: &str) -> (usize, usize) {
    let begin = text.find(TOKENS_SLINT_BEGIN).expect("tokens.slint has the BEGIN GENERATED marker");
    let start = begin + text[begin..].find('\n').expect("a newline after the BEGIN marker") + 1;
    let end = start + text[start..].find(TOKENS_SLINT_END).expect("tokens.slint has the END GENERATED marker");
    let end = text[start..end].rfind('\n').map_or(start, |n| start + n + 1);
    (start, end)
}

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// C4: the checked-in literal of `ui/tokens.slint` is the one `liquid-dark.json` resolves to. No `.slint` is compiled
/// here; the Slint side of the proof is the parity probe P1 in `nuk-tests`.
#[test]
fn tokens_slint_literal_is_current() {
    let text = include_str!("../../ui/tokens.slint");
    let (start, end) = fenced(text);
    assert_eq!(
        squeeze(&text[start..end]),
        squeeze(&tokens_slint_literal()),
        "ui/tokens.slint is out of date with liquid-dark.json; run: cargo test -p nuk -- --ignored write_tokens_slint_default"
    );
}

/// Rewrites the fenced block of `ui/tokens.slint` from `liquid-dark.json`.
/// Run: `cargo test -p nuk -- --ignored write_tokens_slint_default`.
#[test]
#[ignore = "helper: rewrites the generated literal in ui/tokens.slint"]
fn write_tokens_slint_default() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/ui/tokens.slint");
    let text = std::fs::read_to_string(path).unwrap();
    let (start, end) = fenced(&text);
    // The literal's nested lines are already indented (it starts at indent 4); only its first line needs one.
    let rewritten = format!("{}    {}\n{}", &text[..start], tokens_slint_literal(), &text[end..]);
    std::fs::write(path, rewritten).unwrap();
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


// ---- The app's own built-in themes (`ThemeStoreConfig::builtin_theme`) ---------------------------------------------

const BRAND_DARK: &str = r##"{ "name": "Brand Dark", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "accent": "#ff8a00", "focus": "#ff8a00" } }"##;
const BRAND_LIGHT: &str = r##"{ "name": "Brand Light", "mode": "light", "extends": "builtin:liquid-light", "kit": { "accent": "#a04000" } }"##;

fn brand() -> ThemeStoreConfig {
    config().builtin_theme("brand-dark", BRAND_DARK).builtin_theme("brand-light", BRAND_LIGHT)
}

/// What `ThemeStore::new` says about a config that must be refused.
fn builtin_error(cfg: ThemeStoreConfig) -> String {
    match ThemeStore::new(cfg) {
        Err(StoreError::Builtin { message, .. }) => message,
        other => panic!("expected StoreError::Builtin, got {other:?}"),
    }
}

/// B1: the app's themes are listed after the kit's, `Builtin`, clean, composed over the kit built-in they extend.
#[test]
fn b1_app_built_ins_are_listed_after_the_kit_s() {
    let s = ThemeStore::new(brand()).unwrap();
    let list = s.themes();
    let ids: Vec<&str> = list.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["builtin:liquid-dark", "builtin:liquid-light", "builtin:brand-dark", "builtin:brand-light"]);
    assert!(list.iter().all(|t| t.status == ThemeStatus::Ok && t.origin == Origin::Builtin));
    assert_eq!((list[2].name.as_str(), list[2].mode, list[3].name.as_str(), list[3].mode), ("Brand Dark", Mode::Dark, "Brand Light", Mode::Light));

    let dark = ThemeStore::new(config()).unwrap().kit();
    s.select(&ThemeId::builtin("brand-dark")).unwrap();
    let k = s.kit();
    assert_eq!((k.accent, k.focus_indicator), (rgba("#ff8a00"), rgba("#ff8a00")));
    assert_eq!(k.grouped_background, dark.grouped_background, "the rest is the kit built-in's");
    assert_eq!(k.radius.control, dark.radius.control);
    s.select(&ThemeId::builtin("brand-light")).unwrap();
    assert_eq!(s.kit().accent, rgba("#a04000"));
    // The kit's own two are untouched, and still selectable.
    s.select(&ThemeId::builtin("liquid-dark")).unwrap();
    assert_eq!(s.kit(), dark);
    assert!(s.diagnostics(&ThemeId::builtin("brand-dark")).is_empty());
}

/// An app built-in takes the app's defaults of the kit built-in it extends (`"dark"`, `"light"`), and a bad `app` key in
/// its file is a warning, so a refused theme.
#[test]
fn app_built_ins_take_the_app_defaults_of_their_base() {
    let defaults = r##"{ "hero": "#112233", "label": "x" }"##;
    let cfg = || brand().app_defaults("dark", defaults).app_defaults("light", r##"{ "hero": "#ddeeff", "label": "y" }"##);
    let s = ThemeStore::new(cfg()).unwrap();
    s.select(&ThemeId::builtin("brand-dark")).unwrap();
    assert_eq!(s.app_value()["label"], "x");
    assert_eq!(s.app_value()["hero"]["red"], 0x11);
    s.select(&ThemeId::builtin("brand-light")).unwrap();
    assert_eq!(s.app_value()["label"], "y");

    let own = r##"{ "name": "Own", "mode": "dark", "extends": "builtin:liquid-dark", "app": { "label": "own", "hero": "#010203" } }"##;
    let s = ThemeStore::new(config().app_defaults("dark", defaults).builtin_theme("own", own)).unwrap();
    s.select(&ThemeId::builtin("own")).unwrap();
    assert_eq!((s.app_value()["label"].as_str(), s.app_value()["hero"]["red"].as_u64()), (Some("own"), Some(1)), "its own app section wins");

    let typo = r##"{ "name": "Typo", "mode": "dark", "extends": "builtin:liquid-dark", "app": { "lable": "x" } }"##;
    let message = builtin_error(config().app_defaults("dark", defaults).builtin_theme("typo", typo));
    assert!(message.contains("lable"), "{message}");
}

/// B4: an app built-in that does not load without a single diagnostic is refused, with the reason.
#[test]
fn b4_a_bad_app_built_in_is_refused() {
    let cases = [
        ("a warning", r##"{ "name": "X", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "acent": "#ffffff" } }"##, "acent"),
        ("a clamped value", r##"{ "name": "X", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "radius": { "control": 99 } } }"##, "radius"),
        ("a bad colour", r##"{ "name": "X", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "accent": "red" } }"##, "accent"),
        ("an unknown key", r##"{ "name": "X", "mode": "dark", "extends": "builtin:liquid-dark", "bogus": 1 }"##, "bogus"),
        ("no extends", r##"{ "name": "X", "mode": "dark" }"##, "extends"),
        ("an unknown base", r##"{ "name": "X", "mode": "dark", "extends": "builtin:nope" }"##, "builtin:nope"),
        ("a user base", r##"{ "name": "X", "mode": "dark", "extends": "user:ocean" }"##, "user:ocean"),
        ("an extends that is no id", r##"{ "name": "X", "mode": "dark", "extends": "a:b:c" }"##, "extends"),
        ("no name", r##"{ "mode": "dark", "extends": "builtin:liquid-dark" }"##, "name"),
        ("invalid JSON", r##"{ "name": "##, "JSON"),
    ];
    for (what, json, word) in cases {
        let message = builtin_error(config().builtin_theme("x", json));
        assert!(message.contains(word), "{what}: {message}");
        let err = ThemeStore::new(config().builtin_theme("x", json)).unwrap_err();
        assert!(matches!(&err, StoreError::Builtin { id, .. } if id.as_str() == "builtin:x"), "{what}: {err:?}");
        assert!(err.to_string().contains("builtin:x"), "{err}");
    }
    // One theme extends the other: only a kit built-in is a base.
    let first = r##"{ "name": "First", "mode": "dark", "extends": "builtin:liquid-dark" }"##;
    let second = r##"{ "name": "Second", "mode": "dark", "extends": "builtin:first" }"##;
    let message = builtin_error(config().builtin_theme("first", first).builtin_theme("second", second));
    assert!(message.contains("not a kit built-in"), "{message}");
    // A good one next to a bad one is still an error, and names the bad one.
    let err = ThemeStore::new(config().builtin_theme("good", BRAND_DARK).builtin_theme("bad", r##"{ "name": "B" }"##)).unwrap_err();
    assert!(matches!(err, StoreError::Builtin { id, .. } if id.as_str() == "builtin:bad"));
}

/// B5: a user theme may extend an app built-in.
#[test]
fn b5_a_user_theme_may_extend_an_app_built_in() {
    let s = ThemeStore::new(brand()).unwrap();
    let id = s.add_theme_json("mine", &theme("Mine", Some("builtin:brand-dark"), r#"{ "radius": { "control": 12 } }"#));
    assert_eq!(status(&s, &id), ThemeStatus::Ok);
    s.select(&id).unwrap();
    let k = s.kit();
    assert_eq!(k.accent, rgba("#ff8a00"), "the app theme's accent");
    assert_eq!(k.radius.control, 12.0, "its own override");
    assert_eq!(k.grouped_background, ThemeStore::new(config()).unwrap().kit().grouped_background, "and the kit's rest, two levels down");
    // The chain is two deep: the editor's duplicate of it is still inside the limit.
    assert_eq!(s.depth_of(&id), Some(2));
    assert_eq!(s.depth_of(&ThemeId::builtin("brand-dark")), Some(1));
    assert_eq!(s.depth_of(&ThemeId::builtin("liquid-dark")), Some(0));
    // The app theme is the base the editor sees.
    assert_eq!(s.base_view(&ThemeId::builtin("brand-dark")).unwrap().root, "liquid-dark");
    // A user theme extends an app built-in that the app no longer ships: a broken base, not a crash.
    let gone = ThemeStore::new(config()).unwrap();
    let id = gone.add_theme_json("mine", &theme("Mine", Some("builtin:brand-dark"), "{}"));
    assert_eq!(status(&gone, &id), ThemeStatus::Broken(1));
}

/// B6: `default_theme` may name an app built-in; one that nobody ships is still an error.
#[test]
fn b6_default_theme_may_name_an_app_built_in() {
    let s = ThemeStore::new(brand().default_theme("builtin:brand-dark")).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:brand-dark");
    assert_eq!(s.kit().accent, rgba("#ff8a00"));
    let s = ThemeStore::new(brand().default_theme("builtin:BRAND-LIGHT")).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:brand-light", "the id is case-insensitive like the kit's");
    match ThemeStore::new(brand().default_theme("builtin:brand-nope")) {
        Err(StoreError::DefaultTheme { id, .. }) => assert_eq!(id, "builtin:brand-nope"),
        other => panic!("{other:?}"),
    }
    // Without the app's themes the same id is refused.
    assert!(matches!(ThemeStore::new(config().default_theme("builtin:brand-dark")), Err(StoreError::DefaultTheme { .. })));
}

/// B7: a stem that clashes with a kit built-in, with another app built-in, or that is not a stem, is refused.
#[test]
fn b7_a_bad_or_clashing_stem_is_refused() {
    let ok = BRAND_DARK;
    assert!(builtin_error(config().builtin_theme("liquid-dark", ok)).contains("kit built-in"));
    assert!(builtin_error(config().builtin_theme("Liquid-Light", ok)).contains("not a theme stem"), "upper case is not a stem");
    assert!(builtin_error(config().builtin_theme("brand", ok).builtin_theme("brand", ok)).contains("another app built-in"));
    for bad in ["", "Brand", "brand dark", "brand_dark", "brand.dark", "user:brand", "ünï", &"a".repeat(49)] {
        let message = builtin_error(config().builtin_theme(bad, ok));
        assert!(message.contains("not a theme stem"), "{bad:?}: {message}");
    }
    for good in ["a", "brand-dark", "0-9", &"a".repeat(48)] {
        ThemeStore::new(config().builtin_theme(good, ok)).unwrap_or_else(|e| panic!("{good:?}: {e}"));
    }
}

// ---- Schema version 2: the compatibility layer for version 1 files (HIG redesign, Q12) ----------------------------

/// Every leaf of schema version 1, frozen: the `LEAVES` table of `parse.rs` at `d6d3274` (`*` is a glass level name).
const V1_LEAVES: &[&str] = &[
    "bg", "surface", "line", "line-strong", "text", "dim",
    "faint", "text-on-glass", "dim-on-glass", "accent", "accent-soft", "on-accent",
    "danger", "warn", "focus", "fill-hover", "fill-pressed", "scrollbar-thumb",
    "scrollbar-thumb-hover", "track", "field", "on-danger", "thumb", "radius.control",
    "radius.surface", "radius.inner", "radius.pill", "space.xxs", "space.xs", "space.s",
    "space.m", "space.l", "space.xl", "space.xxl", "size.control", "size.control-small",
    "size.row", "size.titlebar", "size.caption-button", "size.icon", "size.icon-small", "font.family",
    "font.caption", "font.small", "font.body", "font.title", "font.display", "font.weight-regular",
    "font.weight-medium", "font.weight-semibold", "font.label-tracking", "motion.fast", "motion.normal", "motion.slow",
    "focus-ring.width", "focus-ring.offset", "window-backdrop", "glass.quality", "glass.legibility.backdrop", "glass.legibility.mode",
    "glass.noise", "glass.rim.width", "glass.rim.inner", "glass.rim.mid", "glass.rim.end", "glass.rim.outer",
    "glass.specular.intensity", "glass.specular.angle", "glass.specular.spread", "glass.specular.back", "glass.specular.color", "glass.lens.refraction",
    "glass.lens.depth", "glass.lens.fringe", "glass.shadow.color", "glass.shadow.blur", "glass.shadow.offset-y", "glass.shadow.spread",
    "glass.glow.color", "glass.glow.blur", "glass.glow.offset-y", "glass.glow.spread", "glass.scrim", "glass.levels.*.blur",
    "glass.levels.*.tint", "glass.levels.*.sheen", "glass.levels.*.rim.width", "glass.levels.*.rim.inner", "glass.levels.*.rim.mid", "glass.levels.*.rim.end",
    "glass.levels.*.rim.outer", "glass.levels.*.specular.intensity", "glass.levels.*.specular.angle", "glass.levels.*.specular.spread", "glass.levels.*.specular.back", "glass.levels.*.specular.color",
    "glass.levels.*.shadow.color", "glass.levels.*.shadow.blur", "glass.levels.*.shadow.offset-y", "glass.levels.*.shadow.spread", "glass.levels.*.glow.color", "glass.levels.*.glow.blur",
    "glass.levels.*.glow.offset-y", "glass.levels.*.glow.spread",
];

/// The leaves schema version 2 added (none of them has a version 1 name).
const V2_NEW_LEAVES: &[&str] = &[
    "fill", "selected-content-background", "knob", "system-green",
    "radius.group", "radius.sheet", "radius.capsule-from",
    "size.control-mini", "size.control-large", "size.control-xl", "size.form-row", "size.sidebar", "size.icon-large",
    "font.callout", "font.title2", "font.large-title", "font.weight-bold", "font.leading", "font.leading-loose",
    "motion.spring", "glass.scroll-edge",
];

/// The parity test of the rename (Q12): every version 1 leaf maps to exactly one version 2 leaf, or is listed as removed;
/// no two map to the same one; every version 2 leaf is either reached from version 1 or is one of the new ones.
#[test]
fn v1_leaves_map_to_exactly_one_v2_leaf_or_are_removed() {
    let v2: BTreeSet<&str> = parse::LEAVES.iter().map(|(p, _)| *p).collect();
    let renames: BTreeMap<&str, &str> = parse::V1_RENAMES.iter().copied().collect();
    assert_eq!(renames.len(), parse::V1_RENAMES.len(), "a version 1 leaf is renamed at most once");
    let v1: BTreeSet<&str> = V1_LEAVES.iter().copied().collect();
    assert_eq!(v1.len(), V1_LEAVES.len(), "the frozen list has no duplicate");
    assert_eq!(v1.len(), 104, "the table of Phase 4 and 5 had 104 leaf patterns");

    for old in renames.keys() {
        assert!(v1.contains(old), "`{old}` is renamed but was never a version 1 leaf");
        assert!(!v2.contains(old), "`{old}` is a version 2 leaf too: the alias would be ambiguous");
    }
    for gone in parse::V1_REMOVED {
        assert!(v1.contains(gone), "`{gone}` is listed as removed but was never a version 1 leaf");
        assert!(!v2.contains(gone) && !renames.contains_key(gone), "`{gone}` is removed: it maps to nothing");
    }

    let mut reached: BTreeMap<&str, &str> = BTreeMap::new();
    for &old in V1_LEAVES {
        if parse::V1_REMOVED.contains(&old) {
            continue;
        }
        let new = renames.get(old).copied().unwrap_or(old);
        assert!(v2.contains(new), "version 1 `{old}` maps to `{new}`, which is not a version 2 leaf");
        assert_eq!(reached.insert(new, old), None, "`{new}` is the target of two version 1 leaves");
    }
    for new in V2_NEW_LEAVES {
        assert!(v2.contains(new), "`{new}` is claimed as new but is not a leaf");
        assert!(!reached.contains_key(new), "`{new}` is claimed as new but a version 1 leaf maps to it");
    }
    let accounted: BTreeSet<&str> = reached.keys().copied().chain(V2_NEW_LEAVES.iter().copied()).collect();
    assert_eq!(accounted, v2, "every version 2 leaf comes from a version 1 leaf or is new");
    assert_eq!(V2_NEW_LEAVES.len(), 21);
    assert_eq!(v2.len(), 104 - parse::V1_REMOVED.len() + V2_NEW_LEAVES.len());
}

/// C6 (phase-hig-redesign.md 10.3): a theme file of schema version 1 (or without the key) loads through the mapping: the values arrive under the version 2
/// names, `radius.pill` becomes `radius.capsule-from` (0 or 999), `font.label-tracking` is dropped, and the file gets one
/// note, not a warning, so it stays healthy.
#[test]
fn a_schema_version_1_theme_loads_through_the_mapping() {
    let v1 = r##"{ "schema-version": 1, "name": "Old", "mode": "dark", "kit": {
        "text": "#010203", "dim": "#040506", "faint": "#070809", "bg": "#0a0b0c80", "line": "#0d0e0f", "line-strong": "#101112",
        "text-on-glass": "#131415", "dim-on-glass": "#161718", "field": "#191a1b", "surface": "#1c1d1e",
        "danger": "#ff0000", "on-danger": "#00ffff", "warn": "#ffaa00", "focus": "#123456", "accent": "#3aa0ff",
        "radius": { "pill": false, "control": 9 },
        "font": { "caption": 9, "small": 12, "title": 16, "display": 21, "label-tracking": 2 } } }"##;
    for text in [v1.to_string(), v1.replace(r#""schema-version": 1, "#, "")] {
        let s = store();
        let id = s.add_theme_json("old", &text);
        assert_eq!(status(&s, &id), ThemeStatus::Ok, "a note is not a problem: {:?}", s.diagnostics(&id));
        let d = s.diagnostics(&id);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].severity, d[0].path.as_str()), (Severity::Info, "schema-version"));
        assert!(d[0].message.contains("bg → window-background") && d[0].message.contains("and ") && d[0].message.contains("schema-version 2"), "{}", d[0].message);
        s.select(&id).unwrap();
        let k = s.kit();
        let dark = builtin_kit("liquid-dark");
        assert_eq!((k.label, k.label_secondary, k.label_tertiary), (rgba("#010203"), rgba("#040506"), rgba("#070809")));
        assert_eq!((k.window_background, k.separator, k.border), (rgba("#0a0b0c80"), rgba("#0d0e0f"), rgba("#101112")));
        assert_eq!((k.label_on_glass, k.label_secondary_on_glass), (rgba("#131415"), rgba("#161718")));
        assert_eq!((k.text_background, k.grouped_background), (rgba("#191a1b"), rgba("#1c1d1e")));
        assert_eq!((k.system_red, k.on_system_red, k.system_orange, k.focus_indicator), (rgba("#ff0000"), rgba("#00ffff"), rgba("#ffaa00"), rgba("#123456")));
        assert_eq!(k.accent, rgba("#3aa0ff"), "a leaf that kept its name");
        assert_eq!((k.font.footnote, k.font.subheadline, k.font.title3, k.font.title1), (9.0, 12.0, 16.0, 21.0));
        assert_eq!(k.radius.capsule_from, 999.0, "pill: false");
        assert_eq!(k.radius.control, 9.0);
        assert_eq!(k.fill, dark.fill, "a version 2 leaf the file does not know comes from the base");
        assert_eq!(k.font.body, dark.font.body);
    }

    // `pill: true` is every control a capsule.
    let s = store();
    let id = s.add_theme_json("pill", r##"{ "schema-version": 1, "name": "P", "mode": "dark", "kit": { "radius": { "pill": true } } }"##);
    s.select(&id).unwrap();
    assert_eq!(s.kit().radius.capsule_from, 0.0);

    // A file that uses only names that did not change has nothing to say.
    let plain = s.add_theme_json("plain", r##"{ "schema-version": 1, "name": "Plain", "mode": "dark", "kit": { "accent": "#3aa0ff", "space": { "m": 10 } } }"##);
    assert!(s.diagnostics(&plain).is_empty(), "{:?}", s.diagnostics(&plain));
}

/// In a file that says `schema-version: 2` a version 1 key still loads, with a deprecation warning; a version 2 key wins over
/// its alias (whatever the order in the file), and the removed `font.label-tracking` is ignored with a warning.
#[test]
fn a_v1_key_in_a_v2_file_is_a_deprecation_warning_and_the_v2_key_wins() {
    let s = store();
    let id = s.add_theme_json(
        "mixed",
        r##"{ "schema-version": 2, "name": "Mixed", "mode": "dark", "kit": {
            "text": "#222222", "label": "#111111", "dim": "#333333", "radius": { "pill": true }, "font": { "label-tracking": 1 } } }"##,
    );
    let d = s.diagnostics(&id);
    let by_path = |p: &str| d.iter().find(|x| x.path == p).map(|x| (x.severity, x.message.clone()));
    let (sev, m) = by_path("kit.text").expect("the shadowed alias is reported");
    assert!(sev == Severity::Warning && m.contains("ignored") && m.contains("`label`"), "{m}");
    let (sev, m) = by_path("kit.dim").expect("a deprecated key is reported");
    assert!(sev == Severity::Warning && m.contains("schema-version 1 key") && m.contains("`label-secondary`"), "{m}");
    assert!(by_path("kit.radius.pill").unwrap().1.contains("`radius.capsule-from`"));
    assert!(by_path("kit.font.label-tracking").unwrap().1.contains("removed"));
    assert_eq!(status(&s, &id), ThemeStatus::Warnings(4), "{d:?}");
    assert!(d.iter().all(|x| x.severity == Severity::Warning), "no note: the file says it is version 2");
    s.select(&id).unwrap();
    let k = s.kit();
    assert_eq!(k.label, rgba("#111111"), "the version 2 key wins over its alias");
    assert_eq!(k.label_secondary, rgba("#333333"), "an alias without a version 2 key is read");
    assert_eq!(k.radius.capsule_from, 0.0);
}

/// An app theme (`ThemeStoreConfig::builtin_theme`) written in the version 1 format still loads, without a warning (the
/// note of the mapping is not kept), and applies the values under the version 2 names. The same file with a real warning
/// is still refused.
#[test]
fn an_app_built_in_theme_in_the_v1_format_still_loads() {
    let v1 = r##"{ "schema-version": 1, "name": "Old Brand", "mode": "dark", "extends": "builtin:liquid-dark",
        "kit": { "accent": "#ff8a00", "accent-soft": "#ff8a001f", "focus": "#ff8a00", "text": "#fafafa", "radius": { "pill": true } } }"##;
    let s = ThemeStore::new(config().builtin_theme("old-brand", v1)).unwrap();
    let id = ThemeId::builtin("old-brand");
    assert_eq!(status(&s, &id), ThemeStatus::Ok);
    assert!(s.diagnostics(&id).is_empty());
    s.select(&id).unwrap();
    let k = s.kit();
    assert_eq!((k.accent, k.focus_indicator, k.label, k.radius.capsule_from), (rgba("#ff8a00"), rgba("#ff8a00"), rgba("#fafafa"), 0.0));
    assert_eq!(k.grouped_background, builtin_kit("liquid-dark").grouped_background);

    let with_warning = v1.replace(r##""accent": "#ff8a00","##, r##""acent": "#ff8a00","##);
    let message = builtin_error(config().builtin_theme("old-brand", Box::leak(with_warning.into_boxed_str())));
    assert!(message.contains("acent"), "{message}");

    // The version 2 spelling of the same theme is the same theme.
    let v2 = r##"{ "schema-version": 2, "name": "Old Brand", "mode": "dark", "extends": "builtin:liquid-dark",
        "kit": { "accent": "#ff8a00", "accent-soft": "#ff8a001f", "focus-indicator": "#ff8a00", "label": "#fafafa", "radius": { "capsule-from": 0 } } }"##;
    let s2 = ThemeStore::new(config().builtin_theme("old-brand", v2)).unwrap();
    s2.select(&id).unwrap();
    assert_eq!(s2.kit(), k);
}

/// The same v1 key in an app built-in theme that declares `schema-version: 2` is a deprecation warning, and a built-in theme must
/// load without one: `ThemeStore::new` fails (docs/upgrade-notes.md says so).
#[test]
fn a_v1_key_in_a_v2_app_built_in_theme_fails_the_store() {
    let v2_with_v1_key = r##"{ "schema-version": 2, "name": "Brand", "mode": "dark", "extends": "builtin:liquid-dark",
        "kit": { "accent": "#ff8a00", "text": "#fafafa" } }"##;
    let message = builtin_error(config().builtin_theme("brand", v2_with_v1_key));
    assert!(message.contains("kit.text") && message.contains("`label`"), "{message}");
}

/// `SystemOverrides::text_scale_percent` becomes the render form's `font.scale` (1.0 to 2.0: HIG's 200 %); the sizes of the
/// theme stay as they are, content text multiplies them (type.slint), chrome does not.
#[test]
fn the_system_text_size_becomes_font_scale() {
    let k = builtin_kit("liquid-dark");
    for (percent, scale) in [(100, 1.0), (125, 1.25), (150, 1.5), (200, 2.0), (225, 2.0), (80, 1.0), (0, 1.0)] {
        let o = SystemOverrides { text_scale_percent: percent, ..SystemOverrides::default() };
        let r = resolve(&k, Mode::Dark, &o);
        assert_eq!(r.slint.font.scale, scale, "{percent} %");
        assert_eq!((r.slint.font.body, r.slint.font.title1, r.slint.font.footnote), (k.font.body, k.font.title1, k.font.footnote), "the sizes are not scaled");
    }
    assert_eq!(SystemOverrides::default().text_scale_percent, 100);
    let s = store();
    let mut o = s.system_overrides();
    o.text_scale_percent = 150;
    s.set_system_overrides(o);
    assert_eq!(s.resolved().slint.font.scale, 1.5);
    assert_eq!(s.system_overrides().text_scale_percent, 150);
}

/// The scroll-edge fade: `glass.scroll-edge` is the height, the page colour is the page over the material's typical
/// colour (opaque for `none`), and Acrylic, which has no stable colour to fade from, gets the hard line (height 0).
#[test]
fn the_scroll_edge_fade_follows_the_window_material() {
    let k = builtin_kit("liquid-dark");
    let sys = SystemOverrides::default();
    let mica = resolve(&k, Mode::Dark, &sys).slint.glass;
    assert_eq!(mica.scroll_edge, 24.0);
    let expect = contrast::over(k.window_background, contrast::MICA_DARK[0]);
    assert_eq!(mica.page, expect.to_slint(), "bg over the typical Mica");
    assert_eq!(mica.page, rgba("#141517").to_slint());

    let acrylic = resolve(&with_material("liquid-dark", WindowBackdrop::Acrylic), Mode::Dark, &sys).slint.glass;
    assert_eq!(acrylic.scroll_edge, 0.0, "Acrylic: the hard line");

    let none = resolve(&with_material("liquid-dark", WindowBackdrop::None), Mode::Dark, &sys).slint;
    assert_eq!(none.glass.scroll_edge, 24.0);
    assert_eq!(none.glass.page, rgba("#090b0eff").to_slint(), "an opaque page fades from itself");

    // Mica Alt raises the page alpha to its floor first; the fade starts from the page as drawn.
    let alt = resolve(&with_material("liquid-light", WindowBackdrop::MicaAlt), Mode::Light, &sys);
    let drawn = Rgba { a: alt.page.alpha(), ..rgba("#f6f8fb66") };
    assert!(alt.page.raised && drawn.a > 0x66, "the floor raised the alpha");
    assert_eq!(alt.slint.glass.page, contrast::over(drawn, contrast::MICA_ALT_LIGHT[0]).to_slint());

    // A theme can ask for the hard line.
    let mut flat = builtin_kit("liquid-dark");
    flat.glass.scroll_edge = 0.0;
    assert_eq!(resolve(&flat, Mode::Dark, &sys).slint.glass.scroll_edge, 0.0);
    // Glass `off` has no backdrop either: the page is opaque and the fade is kept.
    let off = resolve_with(&k, Mode::Dark, &sys, GlassQuality::Off).slint.glass;
    assert_eq!((off.scroll_edge, off.page), (24.0, rgba("#090b0eff").to_slint()));
}

/// Animation effects off zeroes the durations and the spring.
#[test]
fn animations_off_stops_the_spring_too() {
    let k = builtin_kit("liquid-dark");
    assert!(k.motion.spring);
    let o = SystemOverrides { animations: false, ..SystemOverrides::default() };
    let m = resolve(&k, Mode::Dark, &o).slint.motion;
    assert_eq!((m.fast, m.normal, m.slow, m.spring), (0, 0, 0, false));
}
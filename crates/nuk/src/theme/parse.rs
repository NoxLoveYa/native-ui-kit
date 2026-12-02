//! Theme file pipeline: header, merge over a base, unknown-key walk, ranges, normalize, deserialize.
//!
//! Everything here works on `serde_json::Value` and is pure (no store, no disk, no Slint), so it can run
//! on any thread.

use super::tokens::{KitTokens, Rgba};
use super::{Mode, Severity};
use serde_json::{Map, Number, Value};

/// Highest `schema-version` this build understands.
pub(crate) const SUPPORTED_SCHEMA_VERSION: u64 = 1;
/// Longest `extends` chain (hops from a theme to a built-in).
pub(crate) const MAX_EXTENDS_DEPTH: usize = 4;
/// The five glass levels (the `*` in [`LEAVES`]).
pub(crate) const LEVEL_NAMES: [&str; 5] = ["regular", "thick", "lite", "clear", "solid"];

/// A problem found while reading a theme. The store adds the theme id and file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Issue {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

impl Issue {
    fn warn(path: impl Into<String>, message: impl Into<String>) -> Issue {
        Issue { severity: Severity::Warning, path: path.into(), message: message.into() }
    }
    pub(crate) fn error(path: impl Into<String>, message: impl Into<String>) -> Issue {
        Issue { severity: Severity::Error, path: path.into(), message: message.into() }
    }
}

/// What a leaf may hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Colour,
    Length(f64, f64),
    Float(f64, f64),
    Int(i64, i64),
    /// Milliseconds, `0..=max`.
    Duration(i64),
    Bool,
    /// String of `1..=max` chars.
    Str(usize),
    Enum(&'static [&'static str]),
}

const BACKDROPS: &[&str] = &["mica", "mica-alt", "acrylic", "none"];
const QUALITIES: &[&str] = &["full", "reduced", "off"];
const LEG_MODES: &[&str] = &["enforce", "warn"];

const C: Kind = Kind::Colour;
const SHADOW_BLUR: Kind = Kind::Length(0.0, 64.0);
const SHADOW_OFF: Kind = Kind::Length(-32.0, 32.0);
const RIM_W: Kind = Kind::Length(1.0, 4.0);
const SPEC_I: Kind = Kind::Float(0.0, 1.0);
const SPEC_ANGLE: Kind = Kind::Float(0.0, 359.0);
const SPEC_SPREAD: Kind = Kind::Float(10.0, 120.0);

/// Every leaf of the `kit` section: path (relative to `kit`; `*` = a glass level name) and what it holds.
/// Single source of truth for unknown-key detection, range checks and the schema drift test.
pub(crate) const LEAVES: &[(&str, Kind)] = &[
    ("bg", C), ("surface", C), ("line", C), ("line-strong", C),
    ("text", C), ("dim", C), ("faint", C), ("text-on-glass", C), ("dim-on-glass", C),
    ("accent", C), ("accent-soft", C), ("on-accent", C), ("danger", C), ("warn", C), ("focus", C),
    ("fill-hover", C), ("fill-pressed", C), ("scrollbar-thumb", C), ("scrollbar-thumb-hover", C),
    ("radius.control", Kind::Length(0.0, 32.0)),
    ("radius.surface", Kind::Length(0.0, 32.0)),
    ("radius.inner", Kind::Length(0.0, 24.0)),
    ("radius.pill", Kind::Bool),
    ("space.xxs", Kind::Length(0.0, 64.0)),
    ("space.xs", Kind::Length(0.0, 64.0)),
    ("space.s", Kind::Length(0.0, 64.0)),
    ("space.m", Kind::Length(0.0, 64.0)),
    ("space.l", Kind::Length(0.0, 64.0)),
    ("space.xl", Kind::Length(0.0, 64.0)),
    ("space.xxl", Kind::Length(0.0, 64.0)),
    ("size.control", Kind::Length(16.0, 64.0)),
    ("size.control-small", Kind::Length(16.0, 64.0)),
    ("size.row", Kind::Length(16.0, 64.0)),
    ("size.titlebar", Kind::Length(28.0, 64.0)),
    ("size.caption-button", Kind::Length(32.0, 64.0)),
    ("size.icon", Kind::Length(8.0, 48.0)),
    ("size.icon-small", Kind::Length(8.0, 48.0)),
    ("font.family", Kind::Str(64)),
    ("font.caption", Kind::Length(8.0, 48.0)),
    ("font.small", Kind::Length(8.0, 48.0)),
    ("font.body", Kind::Length(8.0, 48.0)),
    ("font.title", Kind::Length(8.0, 48.0)),
    ("font.display", Kind::Length(8.0, 48.0)),
    ("font.weight-regular", Kind::Int(100, 900)),
    ("font.weight-medium", Kind::Int(100, 900)),
    ("font.weight-semibold", Kind::Int(100, 900)),
    ("font.label-tracking", Kind::Length(0.0, 4.0)),
    ("motion.fast", Kind::Duration(2000)),
    ("motion.normal", Kind::Duration(2000)),
    ("motion.slow", Kind::Duration(2000)),
    ("focus-ring.width", Kind::Length(1.0, 4.0)),
    ("focus-ring.offset", Kind::Length(0.0, 4.0)),
    ("window-backdrop", Kind::Enum(BACKDROPS)),
    ("glass.quality", Kind::Enum(QUALITIES)),
    ("glass.legibility.backdrop", C),
    ("glass.legibility.mode", Kind::Enum(LEG_MODES)),
    ("glass.noise", Kind::Float(0.0, 0.08)),
    ("glass.rim.width", RIM_W), ("glass.rim.inner", C), ("glass.rim.mid", C), ("glass.rim.end", C), ("glass.rim.outer", C),
    ("glass.specular.intensity", SPEC_I), ("glass.specular.angle", SPEC_ANGLE), ("glass.specular.spread", SPEC_SPREAD),
    ("glass.specular.back", SPEC_I), ("glass.specular.color", C),
    ("glass.lens.refraction", SPEC_I), ("glass.lens.depth", Kind::Float(4.0, 32.0)), ("glass.lens.fringe", SPEC_I),
    ("glass.shadow.color", C), ("glass.shadow.blur", SHADOW_BLUR), ("glass.shadow.offset-y", SHADOW_OFF), ("glass.shadow.spread", SHADOW_OFF),
    ("glass.glow.color", C), ("glass.glow.blur", SHADOW_BLUR), ("glass.glow.offset-y", SHADOW_OFF), ("glass.glow.spread", SHADOW_OFF),
    ("glass.scrim", C),
    ("glass.levels.*.blur", Kind::Length(0.0, 24.0)),
    ("glass.levels.*.tint", C),
    ("glass.levels.*.sheen", Kind::Float(0.0, 0.2)),
    ("glass.levels.*.rim.width", RIM_W), ("glass.levels.*.rim.inner", C), ("glass.levels.*.rim.mid", C),
    ("glass.levels.*.rim.end", C), ("glass.levels.*.rim.outer", C),
    ("glass.levels.*.specular.intensity", SPEC_I), ("glass.levels.*.specular.angle", SPEC_ANGLE),
    ("glass.levels.*.specular.spread", SPEC_SPREAD), ("glass.levels.*.specular.back", SPEC_I),
    ("glass.levels.*.specular.color", C),
    ("glass.levels.*.shadow.color", C), ("glass.levels.*.shadow.blur", SHADOW_BLUR),
    ("glass.levels.*.shadow.offset-y", SHADOW_OFF), ("glass.levels.*.shadow.spread", SHADOW_OFF),
    ("glass.levels.*.glow.color", C), ("glass.levels.*.glow.blur", SHADOW_BLUR),
    ("glass.levels.*.glow.offset-y", SHADOW_OFF), ("glass.levels.*.glow.spread", SHADOW_OFF),
];

/// What a path inside `kit` is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Slot {
    Leaf(Kind),
    Group,
    Unknown,
}

/// Classify a path relative to `kit`, against [`LEAVES`].
pub(crate) fn classify(path: &[&str]) -> Slot {
    let mut group = false;
    for (leaf, kind) in LEAVES {
        let segs: Vec<&str> = leaf.split('.').collect();
        if path.len() > segs.len() {
            continue;
        }
        let prefix_matches = path.iter().zip(&segs).all(|(p, s)| p == s || (*s == "*" && LEVEL_NAMES.contains(p)));
        if !prefix_matches {
            continue;
        }
        if path.len() == segs.len() {
            return Slot::Leaf(*kind);
        }
        group = true;
    }
    if group { Slot::Group } else { Slot::Unknown }
}

/// All leaf paths with `*` expanded to the five level names (for tests and the schema check).
#[cfg(test)]
pub(crate) fn expanded_leaves() -> Vec<(String, Kind)> {
    let mut out = Vec::new();
    for (p, k) in LEAVES {
        if p.contains('*') {
            for l in LEVEL_NAMES {
                out.push((p.replace('*', l), *k));
            }
        } else {
            out.push((p.to_string(), *k));
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Leaf checks.
// ---------------------------------------------------------------------------------------------

fn describe(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 40 { format!("{}…", s.chars().take(40).collect::<String>()) } else { s }
}

fn as_integer(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e15).map(|f| f as i64))
}

fn clamp_f(x: f64, lo: f64, hi: f64) -> Result<(Value, Option<String>), String> {
    let c = x.clamp(lo, hi);
    let n = Number::from_f64(c).ok_or_else(|| "number is not finite".to_string())?;
    let note = (c != x).then(|| format!("{x} is out of range {lo} to {hi}; clamped to {c}"));
    Ok((Value::Number(n), note))
}

fn clamp_i(x: i64, lo: i64, hi: i64) -> (Value, Option<String>) {
    let c = x.clamp(lo, hi);
    (Value::from(c), (c != x).then(|| format!("{x} is out of range {lo} to {hi}; clamped to {c}")))
}

/// Check one leaf. `Ok((value, note))`: store `value` (colours are canonical `#rrggbbaa`), warn with `note`
/// when it is set (clamped). `Err(message)`: wrong type or invalid value.
pub(crate) fn check_leaf(kind: Kind, v: &Value) -> Result<(Value, Option<String>), String> {
    match kind {
        Kind::Colour => v
            .as_str()
            .and_then(Rgba::parse)
            .map(|c| (Value::String(c.to_hex()), None))
            .ok_or_else(|| format!("expected a colour like \"#rrggbb\" or \"#rrggbbaa\", got {}", describe(v))),
        Kind::Length(lo, hi) | Kind::Float(lo, hi) => {
            let x = v.as_f64().ok_or_else(|| format!("expected a number, got {}", describe(v)))?;
            clamp_f(x, lo, hi)
        }
        Kind::Int(lo, hi) => {
            let x = as_integer(v).ok_or_else(|| format!("expected an integer, got {}", describe(v)))?;
            Ok(clamp_i(x, lo, hi))
        }
        Kind::Duration(max) => {
            let x = as_integer(v)
                .ok_or_else(|| format!("expected whole milliseconds, got {}", describe(v)))?;
            Ok(clamp_i(x, 0, max))
        }
        Kind::Bool => v.as_bool().map(|b| (Value::Bool(b), None)).ok_or_else(|| format!("expected true or false, got {}", describe(v))),
        Kind::Str(max) => match v.as_str() {
            Some(s) if (1..=max).contains(&s.chars().count()) => Ok((v.clone(), None)),
            Some(_) => Err(format!("expected 1 to {max} characters")),
            None => Err(format!("expected a string, got {}", describe(v))),
        },
        Kind::Enum(options) => match v.as_str() {
            Some(s) if options.contains(&s) => Ok((v.clone(), None)),
            _ => Err(format!("expected one of {}, got {}", options.join(", "), describe(v))),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Merge.
// ---------------------------------------------------------------------------------------------

/// Deep merge: objects merge key by key; anything else replaces.
pub(crate) fn merge_values(base: &mut Value, over: &Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(k) {
                    Some(slot) => merge_values(slot, v),
                    None => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (slot, v) => *slot = v.clone(),
    }
}

fn join(prefix: &str, path: &[String]) -> String {
    let mut s = prefix.to_string();
    for p in path {
        s.push('.');
        s.push_str(p);
    }
    s
}

/// Merge the overlay `kit` over `base`, walking [`LEAVES`]: unknown keys warn and drop, bad values fall back
/// to the base (or are dropped when the base has none), out-of-range numbers clamp.
fn overlay_kit(base: &mut Map<String, Value>, over: &Map<String, Value>, path: &mut Vec<String>, issues: &mut Vec<Issue>) {
    for (k, v) in over {
        path.push(k.clone());
        let slot = {
            let segs: Vec<&str> = path.iter().map(String::as_str).collect();
            classify(&segs)
        };
        let here = join("kit", path);
        match slot {
            Slot::Unknown => issues.push(Issue::warn(&here, format!("unknown key '{here}'"))),
            Slot::Group => match v {
                Value::Object(o) => {
                    let entry = base.entry(k.clone()).or_insert_with(|| Value::Object(Map::new()));
                    if !entry.is_object() {
                        *entry = Value::Object(Map::new());
                    }
                    if let Value::Object(m) = entry {
                        overlay_kit(m, o, path, issues);
                    }
                }
                _ => issues.push(Issue::warn(&here, format!("expected an object, got {}; ignored", describe(v)))),
            },
            Slot::Leaf(kind) => match check_leaf(kind, v) {
                Ok((val, note)) => {
                    base.insert(k.clone(), val);
                    if let Some(n) = note {
                        issues.push(Issue::warn(&here, n));
                    }
                }
                Err(msg) => issues.push(Issue::warn(&here, format!("{msg}; using the base value"))),
            },
        }
        path.pop();
    }
}

fn json_class(v: &Value) -> u8 {
    match v {
        Value::Null => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::String(_) => 3,
        Value::Array(_) => 4,
        Value::Object(_) => 5,
    }
}

/// Merge the overlay `app` section over `base` by the base's shape. With `strict`, a key the base lacks warns
/// and is dropped; without it (no app defaults registered) every key is kept.
fn overlay_app(base: &mut Map<String, Value>, over: &Map<String, Value>, path: &mut Vec<String>, strict: bool, issues: &mut Vec<Issue>) {
    for (k, v) in over {
        path.push(k.clone());
        let here = join("app", path);
        match base.get_mut(k) {
            Some(b) => {
                if let (Value::Object(bm), Value::Object(om)) = (&mut *b, v) {
                    overlay_app(bm, om, path, strict, issues);
                } else if json_class(b) == json_class(v) {
                    *b = v.clone();
                } else {
                    issues.push(Issue::warn(&here, format!("expected the same type as the base value, got {}; using the base value", describe(v))));
                }
            }
            None if strict => issues.push(Issue::warn(&here, format!("unknown key '{here}'"))),
            None => {
                base.insert(k.clone(), v.clone());
            }
        }
        path.pop();
    }
}

/// `level.<group> = merge(glass.<group>, level.<group>)` for rim, specular, shadow and glow, so every level
/// is complete before deserializing.
pub(crate) fn normalize(kit: &mut Value) {
    let Some(glass) = kit.get_mut("glass").and_then(Value::as_object_mut) else { return };
    let defaults: Vec<(&str, Value)> =
        ["rim", "specular", "shadow", "glow"].into_iter().map(|g| (g, glass.get(g).cloned().unwrap_or(Value::Null))).collect();
    let Some(levels) = glass.get_mut("levels").and_then(Value::as_object_mut) else { return };
    for level in levels.values_mut() {
        let Some(l) = level.as_object_mut() else { continue };
        for (group, default) in &defaults {
            let mut merged = default.clone();
            if let Some(over) = l.get(*group) {
                merge_values(&mut merged, over);
            }
            l.insert((*group).to_string(), merged);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Document header.
// ---------------------------------------------------------------------------------------------

/// A parsed theme document, before it is merged over a base.
#[derive(Clone, Debug)]
pub(crate) struct Header {
    pub name: String,
    pub mode: Mode,
    pub extends: Option<String>,
    pub kit: Value,
    pub app: Value,
    pub issues: Vec<Issue>,
}

/// A document that cannot be used. `name` and `mode` are filled when they were readable (for listings).
#[derive(Clone, Debug)]
pub(crate) struct HeaderError {
    pub name: Option<String>,
    pub mode: Option<Mode>,
    pub issues: Vec<Issue>,
}

const TOP_KEYS: &[&str] = &["$schema", "schema-version", "name", "mode", "extends", "kit", "app"];

/// Parse a theme document (steps 2 of the pipeline plus the top-level rules of the file table).
pub(crate) fn parse_header(text: &str) -> Result<Header, HeaderError> {
    let value: Value = serde_json::from_str(text).map_err(|e| HeaderError {
        name: None,
        mode: None,
        issues: vec![Issue::error("", format!("invalid JSON: {e}"))],
    })?;
    let Value::Object(root) = value else {
        return Err(HeaderError { name: None, mode: None, issues: vec![Issue::error("", "the top level must be a JSON object")] });
    };

    let mut issues = Vec::new();
    let mut errors = Vec::new();
    for k in root.keys() {
        if !TOP_KEYS.contains(&k.as_str()) {
            issues.push(Issue::warn(k.clone(), format!("unknown key '{k}'")));
        }
    }

    match root.get("schema-version") {
        None => {}
        Some(v) => match v.as_u64() {
            Some(n) if n > SUPPORTED_SCHEMA_VERSION => errors.push(Issue::error(
                "schema-version",
                format!("schema-version {n} is newer than the supported version {SUPPORTED_SCHEMA_VERSION}"),
            )),
            Some(_) => {}
            None => issues.push(Issue::warn("schema-version", format!("expected a whole number, got {}; using 1", describe(v)))),
        },
    }

    let name = match root.get("name") {
        Some(Value::String(s)) if (1..=64).contains(&s.chars().count()) => Some(s.clone()),
        Some(_) => {
            errors.push(Issue::error("name", "name must be a string of 1 to 64 characters"));
            None
        }
        None => {
            errors.push(Issue::error("name", "missing required key 'name'"));
            None
        }
    };
    let mode = match root.get("mode").and_then(Value::as_str) {
        Some("dark") => Some(Mode::Dark),
        Some("light") => Some(Mode::Light),
        _ => {
            errors.push(Issue::error("mode", "mode must be \"dark\" or \"light\""));
            None
        }
    };
    let extends = match root.get("extends") {
        None => None,
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(v) => {
            errors.push(Issue::error("extends", format!("expected a theme id, got {}", describe(v))));
            None
        }
    };
    let kit = match root.get("kit") {
        None => Value::Object(Map::new()),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(v) => {
            issues.push(Issue::warn("kit", format!("expected an object, got {}; ignored", describe(v))));
            Value::Object(Map::new())
        }
    };
    let app = match root.get("app") {
        None => Value::Object(Map::new()),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(v) => {
            issues.push(Issue::warn("app", format!("expected an object, got {}; ignored", describe(v))));
            Value::Object(Map::new())
        }
    };

    if !errors.is_empty() {
        errors.extend(issues);
        return Err(HeaderError { name, mode, issues: errors });
    }
    match (name, mode) {
        (Some(name), Some(mode)) => Ok(Header { name, mode, extends, kit, app, issues }),
        _ => Err(HeaderError { name: None, mode: None, issues }), // unreachable: errors are set when either is missing
    }
}

// ---------------------------------------------------------------------------------------------
// Compose.
// ---------------------------------------------------------------------------------------------

/// The merged result of a base theme, as seen by a theme that extends it.
#[derive(Clone, Debug)]
pub(crate) struct Base {
    pub kit: Value,
    pub app: Value,
}

/// A theme merged over its base.
#[derive(Clone, Debug)]
pub(crate) struct Composed {
    /// Merged but not normalized (what a child merges over).
    pub kit_merged: Value,
    /// `None` when the merged result does not deserialize (a kit bug for complete bases, an error otherwise).
    pub kit: Option<KitTokens>,
    /// Merged `app` section (colours still strings).
    pub app: Value,
    pub issues: Vec<Issue>,
}

/// Merge `header` over `base` (`None` for a built-in, which must be complete on its own) and deserialize.
/// `app_strict`: the app registered defaults, so unknown `app` keys warn.
pub(crate) fn compose(header: &Header, base: Option<&Base>, app_strict: bool) -> Composed {
    let mut issues = header.issues.clone();

    let mut kit_merged = base.map_or_else(|| Value::Object(Map::new()), |b| b.kit.clone());
    if let (Value::Object(b), Value::Object(o)) = (&mut kit_merged, &header.kit) {
        overlay_kit(b, o, &mut Vec::new(), &mut issues);
    }

    let mut app = base.map_or_else(|| Value::Object(Map::new()), |b| b.app.clone());
    if let (Value::Object(b), Value::Object(o)) = (&mut app, &header.app) {
        overlay_app(b, o, &mut Vec::new(), app_strict, &mut issues);
    }

    let mut normalized = kit_merged.clone();
    normalize(&mut normalized);
    let kit = match serde_path_to_error::deserialize::<_, KitTokens>(&normalized) {
        Ok(k) => Some(k),
        Err(e) => {
            let p = e.path().to_string();
            let path = if p == "." { "kit".to_string() } else { format!("kit.{p}") };
            issues.push(Issue::error(path, format!("the merged theme is incomplete or invalid: {}", e.inner())));
            None
        }
    };
    Composed { kit_merged, kit, app, issues }
}

/// Strings in an `app` section that are valid colour literals become `{red, green, blue, alpha}` objects
/// (what `slint::Color` deserializes from). Other strings stay.
pub(crate) fn convert_app_colours(v: &mut Value) {
    match v {
        Value::String(s) => {
            if let Some(c) = Rgba::parse(s) {
                let mut m = Map::new();
                m.insert("red".into(), c.r.into());
                m.insert("green".into(), c.g.into());
                m.insert("blue".into(), c.b.into());
                m.insert("alpha".into(), c.a.into());
                *v = Value::Object(m);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(convert_app_colours),
        Value::Object(o) => o.values_mut().for_each(convert_app_colours),
        _ => {}
    }
}

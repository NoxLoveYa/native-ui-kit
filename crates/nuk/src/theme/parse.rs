//! Theme file pipeline, in two halves.
//!
//! 1. **Parse** ([`parse_header`]): text → [`Header`]. Content only: the JSON syntax, the top-level keys, and the
//!    `kit` overlay *sanitized* against [`LEAVES`] (unknown keys dropped, values checked, clamped and made
//!    canonical). It needs no base theme, so it can run on any thread: the theme-watch worker does it, and the
//!    result is small (valid leaves only) and cacheable by the hash of the text.
//! 2. **Compose** ([`compose`]): a [`Header`] merged over a base theme, normalized and deserialized. Cheap
//!    (a few hundred leaves), and run on the UI thread by the store, cached per theme.
//!
//! Everything here works on `serde_json::Value` and is pure (no store, no disk, no Slint).

use super::tokens::{KitTokens, Rgba};
use super::{Mode, Severity};
use serde_json::{Map, Number, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Highest `schema-version` this build understands. Version 2 (HIG redesign) renamed the colour roles and some
/// sizes; files of version 1 (or without the key) are read through [`V1_RENAMES`] and [`V1_REMOVED`].
pub(crate) const SUPPORTED_SCHEMA_VERSION: u64 = 2;
/// The `schema-version` the theme editor writes.
#[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
pub(crate) const CURRENT_SCHEMA_VERSION: u64 = 2;
/// Longest `extends` chain (hops from a theme to a built-in).
pub(crate) const MAX_EXTENDS_DEPTH: usize = 4;
/// The five glass levels (the `*` in [`LEAVES`]).
pub(crate) const LEVEL_NAMES: [&str; 5] = ["regular", "thick", "lite", "clear", "solid"];
/// At most this many warnings are kept per theme; the rest are counted in one "N more" warning.
pub(crate) const MAX_WARNINGS: usize = 50;

/// A problem found while reading a theme. The store adds the theme id and file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Issue {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

impl Issue {
    pub(crate) fn error(path: impl Into<String>, message: impl Into<String>) -> Issue {
        Issue { severity: Severity::Error, path: path.into(), message: message.into() }
    }

    /// A note that is not a problem (a theme in an older schema version was read through the compatibility layer).
    pub(crate) fn info(path: impl Into<String>, message: impl Into<String>) -> Issue {
        Issue { severity: Severity::Info, path: path.into(), message: message.into() }
    }
}

/// The issues of one theme, with the warnings capped at [`MAX_WARNINGS`]. Errors are always kept (there are
/// only a handful per theme). A warning is built only when it is kept, so a file of 26 000 unknown keys costs
/// no allocations for the dropped ones.
#[derive(Clone, Debug, Default)]
pub(crate) struct Issues {
    list: Vec<Issue>,
    warnings: usize,
    dropped: usize,
}

impl Issues {
    /// Add a warning, built by `f` as `(path, message)` only when there is room.
    pub(crate) fn warn(&mut self, f: impl FnOnce() -> (String, String)) {
        if self.warnings >= MAX_WARNINGS {
            self.dropped += 1;
            return;
        }
        let (path, message) = f();
        self.warnings += 1;
        self.list.push(Issue { severity: Severity::Warning, path, message });
    }

    /// Add an error.
    pub(crate) fn error(&mut self, issue: Issue) {
        self.list.push(issue);
    }

    /// Add a note (not counted against the warning cap).
    pub(crate) fn info(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.list.push(Issue::info(path, message));
    }

    /// `true` when nothing was reported (not even a dropped warning).
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty() && self.dropped == 0
    }

    /// `true` when something is wrong: a warning, a dropped warning or an error. Notes ([`Issue::info`]) do not count.
    pub(crate) fn has_problems(&self) -> bool {
        self.dropped > 0 || self.list.iter().any(|i| i.severity != Severity::Info)
    }

    /// The final list: the kept issues, then one "N more" warning when some were dropped.
    pub(crate) fn into_vec(mut self) -> Vec<Issue> {
        if self.dropped > 0 {
            let n = self.dropped;
            self.list.push(Issue {
                severity: Severity::Warning,
                path: String::new(),
                message: format!("{n} more warning{} not shown", if n == 1 { "" } else { "s" }),
            });
        }
        self.list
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
    ("window-background", C), ("grouped-background", C), ("fill", C), ("fill-hover", C), ("fill-pressed", C),
    ("selected-content-background", C), ("text-background", C), ("track", C), ("thumb", C), ("knob", C),
    ("separator", C), ("border", C),
    ("label", C), ("label-secondary", C), ("label-tertiary", C), ("label-on-glass", C), ("label-secondary-on-glass", C),
    ("accent", C), ("accent-soft", C), ("on-accent", C),
    ("system-red", C), ("on-system-red", C), ("system-orange", C), ("system-green", C), ("focus-indicator", C),
    ("scrollbar-thumb", C), ("scrollbar-thumb-hover", C),
    ("radius.control", Kind::Length(0.0, 32.0)),
    ("radius.inner", Kind::Length(0.0, 24.0)),
    ("radius.group", Kind::Length(0.0, 32.0)),
    ("radius.surface", Kind::Length(0.0, 32.0)),
    ("radius.sheet", Kind::Length(0.0, 32.0)),
    ("radius.capsule-from", Kind::Length(0.0, 999.0)),
    ("space.xxs", Kind::Length(0.0, 64.0)),
    ("space.xs", Kind::Length(0.0, 64.0)),
    ("space.s", Kind::Length(0.0, 64.0)),
    ("space.m", Kind::Length(0.0, 64.0)),
    ("space.l", Kind::Length(0.0, 64.0)),
    ("space.xl", Kind::Length(0.0, 64.0)),
    ("space.xxl", Kind::Length(0.0, 64.0)),
    ("size.control-mini", Kind::Length(16.0, 64.0)),
    ("size.control-small", Kind::Length(16.0, 64.0)),
    ("size.control", Kind::Length(16.0, 64.0)),
    ("size.control-large", Kind::Length(16.0, 96.0)),
    ("size.control-xl", Kind::Length(16.0, 96.0)),
    ("size.row", Kind::Length(16.0, 64.0)),
    ("size.form-row", Kind::Length(24.0, 96.0)),
    ("size.titlebar", Kind::Length(28.0, 64.0)),
    ("size.caption-button", Kind::Length(32.0, 64.0)),
    ("size.sidebar", Kind::Length(120.0, 480.0)),
    ("size.icon", Kind::Length(8.0, 48.0)),
    ("size.icon-small", Kind::Length(8.0, 48.0)),
    ("size.icon-large", Kind::Length(8.0, 48.0)),
    ("font.family", Kind::Str(64)),
    ("font.footnote", Kind::Length(8.0, 48.0)),
    ("font.subheadline", Kind::Length(8.0, 48.0)),
    ("font.callout", Kind::Length(8.0, 48.0)),
    ("font.body", Kind::Length(8.0, 48.0)),
    ("font.title3", Kind::Length(8.0, 48.0)),
    ("font.title2", Kind::Length(8.0, 48.0)),
    ("font.title1", Kind::Length(8.0, 48.0)),
    ("font.large-title", Kind::Length(8.0, 48.0)),
    ("font.weight-regular", Kind::Int(100, 900)),
    ("font.weight-medium", Kind::Int(100, 900)),
    ("font.weight-semibold", Kind::Int(100, 900)),
    ("font.weight-bold", Kind::Int(100, 900)),
    ("font.leading", Kind::Float(0.7, 1.6)),
    ("font.leading-loose", Kind::Float(0.7, 1.6)),
    ("motion.fast", Kind::Duration(2000)),
    ("motion.normal", Kind::Duration(2000)),
    ("motion.slow", Kind::Duration(2000)),
    ("motion.spring", Kind::Bool),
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
    ("glass.scroll-edge", Kind::Length(0.0, 64.0)),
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

/// [`LEAVES`] split into segments once, as a tree: walking a key is one hash lookup per level, with no
/// splitting and no allocation.
#[derive(Default)]
struct Node {
    /// Set on a leaf.
    kind: Option<Kind>,
    children: HashMap<&'static str, Node>,
    /// The `*` child: reached by any of the [`LEVEL_NAMES`].
    level: Option<Box<Node>>,
}

impl Node {
    fn child(&self, key: &str) -> Option<&Node> {
        self.children.get(key).or_else(|| if LEVEL_NAMES.contains(&key) { self.level.as_deref() } else { None })
    }
}

static LEAF_TREE: LazyLock<Node> = LazyLock::new(|| {
    let mut root = Node::default();
    for (path, kind) in LEAVES {
        let mut node = &mut root;
        for seg in path.split('.') {
            node = if seg == "*" {
                node.level.get_or_insert_with(Default::default)
            } else {
                node.children.entry(seg).or_default()
            };
        }
        node.kind = Some(*kind);
    }
    root
});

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
// Schema version 1 → 2 compatibility layer (HIG redesign, Q12).
// ---------------------------------------------------------------------------------------------

/// The leaves of schema version 1 whose name changed, with the version 2 leaf each became (paths relative to `kit`).
/// Every other version 1 leaf kept its name. Each version 1 leaf maps to exactly one version 2 leaf, or is in
/// [`V1_REMOVED`] (test `v1_leaves_map_to_exactly_one_v2_leaf_or_are_removed`).
pub(crate) const V1_RENAMES: &[(&str, &str)] = &[
    ("bg", "window-background"),
    ("surface", "grouped-background"),
    ("field", "text-background"),
    ("line", "separator"),
    ("line-strong", "border"),
    ("text", "label"),
    ("dim", "label-secondary"),
    ("faint", "label-tertiary"),
    ("text-on-glass", "label-on-glass"),
    ("dim-on-glass", "label-secondary-on-glass"),
    ("danger", "system-red"),
    ("on-danger", "on-system-red"),
    ("warn", "system-orange"),
    ("focus", "focus-indicator"),
    ("font.caption", "font.footnote"),
    ("font.small", "font.subheadline"),
    ("font.title", "font.title3"),
    ("font.display", "font.title1"),
];

/// The version 1 leaves that no longer exist. `radius.pill` is converted: `true` → `radius.capsule-from: 0` (every
/// control a capsule), `false` → `999` (none). `font.label-tracking` went with the uppercase labels and is dropped.
#[cfg_attr(not(test), allow(dead_code))] // the list the parity test checks; `migrate_v1` handles the two by hand
pub(crate) const V1_REMOVED: &[&str] = &["radius.pill", "font.label-tracking"];

/// The `radius.capsule-from` a version 1 `radius.pill` stands for.
fn capsule_from_of_pill(pill: bool) -> f64 {
    if pill { 0.0 } else { 999.0 }
}

fn get_path<'a>(m: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let mut cur = m.get(parts.next()?)?;
    for p in parts {
        cur = cur.as_object()?.get(p)?;
    }
    Some(cur)
}

/// Remove the value at `path` (and the objects it leaves empty).
fn take_path(m: &mut Map<String, Value>, path: &str) -> Option<Value> {
    match path.split_once('.') {
        None => m.remove(path),
        Some((head, rest)) => {
            let child = m.get_mut(head)?.as_object_mut()?;
            let v = take_path(child, rest)?;
            if child.is_empty() {
                m.remove(head);
            }
            Some(v)
        }
    }
}

/// Set the value at `path`, making the objects on the way (a non-object in the way is replaced).
fn put_path(m: &mut Map<String, Value>, path: &str, v: Value) {
    match path.split_once('.') {
        None => {
            m.insert(path.to_string(), v);
        }
        Some((head, rest)) => {
            let slot = m.entry(head.to_string()).or_insert_with(|| Value::Object(Map::new()));
            if !slot.is_object() {
                *slot = Value::Object(Map::new());
            }
            if let Some(child) = slot.as_object_mut() {
                put_path(child, rest, v);
            }
        }
    }
}

/// Rewrite the version 1 keys of a `kit` overlay to their version 2 names, in place, before it is sanitized.
///
/// - A version 2 key wins over its version 1 alias: the alias is dropped with a warning.
/// - In a file that declares `schema-version` 2 or more, every version 1 key is a deprecation warning of its own.
/// - In a file of version 1 (or without the key) the mapping is the file format, so it is one note ([`Severity::Info`])
///   for the file, and only when some key was actually mapped: a version 1 file that uses only names that did not
///   change loads silently.
fn migrate_v1(kit: &mut Map<String, Value>, declared: u64, issues: &mut Issues) {
    /// What the pass found, reported at the end.
    struct Pass<'a> {
        old_file: bool,
        /// `(version 1 key, what it became)`, for the note of a version 1 file.
        mapped: Vec<(String, String)>,
        issues: &'a mut Issues,
    }
    impl Pass<'_> {
        fn shadowed(&mut self, old: &str, new: &str) {
            self.issues.warn(|| (format!("kit.{old}"), format!("`{old}` is ignored: its schema-version 2 name `{new}` is set")));
        }
        /// `became` is what the note shows ("label"), `hint` what the deprecation warning tells ("use `label`").
        fn migrated(&mut self, old: &str, became: String, hint: String) {
            if self.old_file {
                self.mapped.push((old.to_string(), became));
            } else {
                self.issues.warn(|| (format!("kit.{old}"), format!("`{old}` is a schema-version 1 key: {hint}")));
            }
        }
    }
    let mut pass = Pass { old_file: declared < 2, mapped: Vec::new(), issues };

    for &(old, new) in V1_RENAMES {
        if let Some(v) = take_path(kit, old) {
            if get_path(kit, new).is_some() {
                pass.shadowed(old, new);
            } else {
                put_path(kit, new, v);
                pass.migrated(old, new.to_string(), format!("use `{new}`"));
            }
        }
    }
    if let Some(v) = take_path(kit, "radius.pill") {
        const NEW: &str = "radius.capsule-from";
        match v.as_bool() {
            _ if get_path(kit, NEW).is_some() => pass.shadowed("radius.pill", NEW),
            Some(pill) => {
                let from = capsule_from_of_pill(pill);
                put_path(kit, NEW, Value::from(from));
                pass.migrated("radius.pill", format!("{NEW}: {from}"), format!("use `{NEW}` (`true` is 0, `false` is 999)"));
            }
            None => pass.issues.warn(|| ("kit.radius.pill".into(), format!("expected true or false, got {}; ignored", describe(&v)))),
        }
    }
    if take_path(kit, "font.label-tracking").is_some() {
        pass.migrated("font.label-tracking", "dropped".into(), "removed in schema-version 2 with the uppercase labels; ignored".into());
    }

    let Pass { old_file, mapped, issues } = pass;
    if old_file && !mapped.is_empty() {
        const SHOWN: usize = 4;
        let list: Vec<String> = mapped.iter().take(SHOWN).map(|(o, n)| format!("{o} → {n}")).collect();
        let more = if mapped.len() > SHOWN { format!(", and {} more", mapped.len() - SHOWN) } else { String::new() };
        issues.info(
            "schema-version",
            format!(
                "schema-version {declared}: {} key{} read under the schema-version 2 names ({}{more}); saving in the theme editor writes schema-version 2",
                mapped.len(),
                if mapped.len() == 1 { "" } else { "s" },
                list.join(", "),
            ),
        );
    }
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
        (Value::Object(b), Value::Object(o)) => merge_maps(b, o),
        (slot, v) => *slot = v.clone(),
    }
}

fn merge_maps(base: &mut Map<String, Value>, over: &Map<String, Value>) {
    for (k, v) in over {
        match base.get_mut(k) {
            Some(slot) => merge_values(slot, v),
            None => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

/// `prefix.a.b.c`, for a diagnostic.
fn join(prefix: &str, path: &[&str]) -> String {
    let mut s = prefix.to_string();
    for p in path {
        s.push('.');
        s.push_str(p);
    }
    s
}

/// Walk the overlay `kit` against [`LEAVES`] and keep only what is valid, in canonical form: unknown keys
/// warn and are dropped, bad values warn and are dropped (so the base value stays), out-of-range numbers are
/// clamped. The result is what [`compose`] merges over the base. It depends on the text alone.
fn sanitize_kit<'a>(
    node: &Node,
    over: &'a Map<String, Value>,
    path: &mut Vec<&'a str>,
    out: &mut Map<String, Value>,
    issues: &mut Issues,
) {
    for (k, v) in over {
        path.push(k);
        match node.child(k) {
            None => issues.warn(|| {
                let here = join("kit", path);
                let message = format!("unknown key '{here}'");
                (here, message)
            }),
            Some(child) => match (child.kind, v) {
                (None, Value::Object(o)) => {
                    let mut sub = Map::new();
                    sanitize_kit(child, o, path, &mut sub, issues);
                    if !sub.is_empty() {
                        out.insert(k.clone(), Value::Object(sub));
                    }
                }
                (None, _) => issues.warn(|| (join("kit", path), format!("expected an object, got {}; ignored", describe(v)))),
                (Some(kind), _) => match check_leaf(kind, v) {
                    Ok((val, note)) => {
                        out.insert(k.clone(), val);
                        if let Some(n) = note {
                            issues.warn(|| (join("kit", path), n));
                        }
                    }
                    Err(msg) => issues.warn(|| (join("kit", path), format!("{msg}; using the base value"))),
                },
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
fn overlay_app<'a>(
    base: &mut Map<String, Value>,
    over: &'a Map<String, Value>,
    path: &mut Vec<&'a str>,
    strict: bool,
    issues: &mut Issues,
) {
    for (k, v) in over {
        path.push(k);
        match base.get_mut(k) {
            Some(b) => {
                if let (Value::Object(bm), Value::Object(om)) = (&mut *b, v) {
                    overlay_app(bm, om, path, strict, issues);
                } else if json_class(b) == json_class(v) {
                    *b = v.clone();
                } else {
                    issues.warn(|| {
                        let message = format!("expected the same type as the base value, got {}; using the base value", describe(v));
                        (join("app", path), message)
                    });
                }
            }
            None if strict => issues.warn(|| {
                let here = join("app", path);
                let message = format!("unknown key '{here}'");
                (here, message)
            }),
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

/// A parsed theme document, before it is merged over a base. Small: the `kit` overlay holds valid leaves only.
#[derive(Clone, Debug)]
pub(crate) struct Header {
    pub name: String,
    pub mode: Mode,
    pub extends: Option<String>,
    /// The sanitized `kit` overlay (see [`sanitize_kit`]).
    pub kit: Map<String, Value>,
    /// The raw `app` section: it is checked against the base's shape, which only [`compose`] knows.
    pub app: Map<String, Value>,
    pub issues: Issues,
}

impl Header {
    /// The issues so far plus one more error, as a final list (for a theme that cannot be composed).
    pub(crate) fn issues_with(&self, extra: Issue) -> Vec<Issue> {
        let mut issues = self.issues.clone();
        issues.error(extra);
        issues.into_vec()
    }
}

/// A document that cannot be used. `name` and `mode` are filled when they were readable (for listings).
#[derive(Clone, Debug)]
pub(crate) struct HeaderError {
    pub name: Option<String>,
    pub mode: Option<Mode>,
    pub issues: Vec<Issue>,
}

impl HeaderError {
    /// A problem with the whole file (syntax, too big, not UTF-8, ...).
    pub(crate) fn whole_file(message: impl Into<String>) -> HeaderError {
        HeaderError { name: None, mode: None, issues: vec![Issue::error("", message)] }
    }
}

/// The outcome of parsing one source. Shared (`Arc`) between the worker that made it and the store.
pub(crate) type Parsed = Result<Header, HeaderError>;

const TOP_KEYS: &[&str] = &["$schema", "schema-version", "name", "mode", "extends", "kit", "app"];

/// Parse a theme document: the JSON syntax, the top-level rules of the file table, and the sanitized `kit`
/// overlay. Depends on the text alone.
pub(crate) fn parse_header(text: &str) -> Parsed {
    let value: Value = serde_json::from_str(text).map_err(|e| HeaderError::whole_file(format!("invalid JSON: {e}")))?;
    let Value::Object(mut root) = value else {
        return Err(HeaderError::whole_file("the top level must be a JSON object"));
    };

    let mut issues = Issues::default();
    let mut errors = Vec::new();
    for k in root.keys() {
        if !TOP_KEYS.contains(&k.as_str()) {
            issues.warn(|| (k.clone(), format!("unknown key '{k}'")));
        }
    }

    // The version the file declares; a file without the key is version 1 (the key did not exist before Phase 4).
    let mut declared = 1;
    match root.get("schema-version") {
        None => {}
        Some(v) => match v.as_u64() {
            Some(n) if n > SUPPORTED_SCHEMA_VERSION => errors.push(Issue::error(
                "schema-version",
                format!("schema-version {n} is newer than the supported version {SUPPORTED_SCHEMA_VERSION}"),
            )),
            Some(n) => declared = n,
            None => issues.warn(|| ("schema-version".into(), format!("expected a whole number, got {}; using 1", describe(v)))),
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
    // Taken, not cloned: a 256 KiB `kit` is parsed once and then walked once.
    let kit_value = root.remove("kit");
    let app = match root.remove("app") {
        None => Map::new(),
        Some(Value::Object(o)) => o,
        Some(v) => {
            issues.warn(|| ("app".into(), format!("expected an object, got {}; ignored", describe(&v))));
            Map::new()
        }
    };

    let (name, mode) = match (name, mode) {
        (Some(name), Some(mode)) if errors.is_empty() => (name, mode),
        (name, mode) => {
            errors.extend(issues.into_vec());
            return Err(HeaderError { name, mode, issues: errors });
        }
    };

    let mut kit = Map::new();
    match kit_value {
        None => {}
        Some(Value::Object(mut o)) => {
            migrate_v1(&mut o, declared, &mut issues);
            sanitize_kit(&LEAF_TREE, &o, &mut Vec::new(), &mut kit, &mut issues);
        }
        Some(v) => issues.warn(|| ("kit".into(), format!("expected an object, got {}; ignored", describe(&v)))),
    }
    Ok(Header { name, mode, extends, kit, app, issues })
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
    if let Value::Object(b) = &mut kit_merged {
        merge_maps(b, &header.kit);
    }

    let mut app = base.map_or_else(|| Value::Object(Map::new()), |b| b.app.clone());
    if let Value::Object(b) = &mut app {
        overlay_app(b, &header.app, &mut Vec::new(), app_strict, &mut issues);
    }

    let mut normalized = kit_merged.clone();
    normalize(&mut normalized);
    let kit = match serde_path_to_error::deserialize::<_, KitTokens>(&normalized) {
        Ok(k) => Some(k),
        Err(e) => {
            let p = e.path().to_string();
            let path = if p == "." { "kit".to_string() } else { format!("kit.{p}") };
            issues.error(Issue::error(path, format!("the merged theme is incomplete or invalid: {}", e.inner())));
            None
        }
    };
    Composed { kit_merged, kit, app, issues: issues.into_vec() }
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

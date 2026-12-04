//! The theme editor's edit model (feature `theme-edit`; phase-4-themes-editor.md §6, §7, §8.2).
//!
//! [`ThemeEditor`] holds one **draft** (the sparse overlay of a theme file: only what the user set, plus name, mode and
//! `extends`), edits it token by token with undo and redo, shows it live through the store's preview slot, and saves it as
//! minimal JSON ([`write_theme`]) with an atomic write that it hands to the store at once (`write_through`), so the
//! watcher's later echo of the same bytes changes nothing.
//!
//! ```ignore
//! mod ui { slint::include_modules!(); nuk::glue!(AppWindow); nuk::theme_editor_glue!(AppWindow); }
//! let editor = nuk::theme::edit::ThemeEditor::new(&store)?;   // needs UserDir::AppData or Custom
//! editor.attach(&ui);
//! ```
//!
//! **Showing the file in its folder.** The editor has an "Open the file in its folder" action (a button in the theme list, an
//! entry of the narrow layout's More menu, a button in the broken-file and problems banners). `nuk` cannot open Explorer
//! (`nuk-shell` depends on `nuk`, not the other way), so the action only raises [`EditorEvent::Reveal`] with the absolute
//! path of the open theme's file. The app handles it:
//!
//! ```ignore
//! editor.on_event(|ev| {
//!     if let nuk::theme::edit::EditorEvent::Reveal(path) = ev {
//!         let _ = nuk_shell::dialogs::reveal_in_explorer(path);   // absolute paths only, no `"`
//!     }
//! });
//! ```
//!
//! A built-in has no file: the action is disabled and `reveal()` raises nothing.
//!
//! UI thread only. The model never holds a borrow of its own state across a call into the store (the store sends events
//! to the editor's listener while it works), and never calls into a window while it holds one.

use super::contrast::{self, PairKind, PairResult};
use super::parse::{self, Base, Header, Issues, Kind, LEAVES, LEVEL_NAMES, MAX_EXTENDS_DEPTH};
use super::tokens::{GlassQuality, KitTokens, Rgba, WindowBackdrop};
use super::{
    BaseView, Diagnostic, Listener as StoreListener, Mode, Origin, Preview, SelectError, Severity, SystemOverrides, ThemeEvent,
    ThemeId, ThemeStatus, ThemeStore, UserFile, files, resolve_with,
};
use serde_json::{Map, Number, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// Undo steps kept (§6.10).
const UNDO_LIMIT: usize = 200;
/// Key steps on one path within this time are one undo step (§6.10).
const MERGE_WINDOW: Duration = Duration::from_millis(600);
/// Longest theme name (`parse.rs`, §7.4).
const MAX_NAME: usize = 64;
/// Longest file stem made from a name (§7.4).
const MAX_STEM: usize = 48;
/// The collision suffixes `-2` … `-99` (§7.4).
const MAX_SUFFIX: usize = 99;

// ---------------------------------------------------------------------------------------------
// Public types.
// ---------------------------------------------------------------------------------------------

/// The edit model. UI thread only (`!Send`); `Clone` makes another handle to the same editor.
#[derive(Clone)]
pub struct ThemeEditor(Rc<RefCell<EditorInner>>);

/// A value for one token row.
#[derive(Clone, Debug, PartialEq)]
pub enum EditValue {
    /// A colour (`kit` colours, and `app` strings that are colours).
    Colour(Rgba),
    /// A length, a float, an integer or a duration.
    Number(f64),
    /// A flag.
    Bool(bool),
    /// A string or an enum option.
    Text(String),
    /// Any JSON value (an `app` value that has no better form).
    Json(Value),
}

/// Whether an edit is part of a gesture that is still going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditPhase {
    /// A value on the way (dragging a slider, the colour area): previewed, coalesced, not yet an undo step.
    Live,
    /// A finished change: pointer up, a key step, Enter, a preset.
    Commit,
}

/// An edit of the theme's own header.
#[derive(Clone, Debug, PartialEq)]
pub enum MetaEdit {
    /// The display name (1 to 64 characters, unique among the themes).
    Name(String),
    /// Light or dark.
    Mode(Mode),
    /// The theme this one extends.
    Extends(ThemeId),
}

/// The rows of one tab of the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The colour tokens.
    Colours,
    /// The glass tokens: the shared ones, or one level's.
    Glass(GlassView),
    /// `radius`, `space`, `size`, `focus-ring`.
    Layout,
    /// `font`.
    Type,
    /// `motion`.
    Motion,
    /// The app section.
    App,
}

/// The part of the glass tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassView {
    /// `window-backdrop` and the `glass.*` tokens that every level starts from.
    Shared,
    /// `glass.levels.regular`.
    Regular,
    /// `glass.levels.thick`.
    Thick,
    /// `glass.levels.lite`.
    Lite,
    /// `glass.levels.clear`.
    Clear,
    /// `glass.levels.solid`.
    Solid,
}

/// One row of the editor: a token, its value, and where the value comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenRow {
    /// `kit.accent`, `app.stripe-a`.
    pub path: String,
    /// The path without `kit.` (and, for a glass level, without `glass.levels.<level>.`), e.g. `accent`.
    pub label: String,
    /// The group heading, e.g. `Accent and state`.
    pub heading: String,
    /// What control the row needs.
    pub kind: RowKind,
    /// The effective value of the draft.
    pub value: EditValue,
    /// Lowest value of a number row (-1e9 for an `app` number: no range is known).
    pub min: f64,
    /// Highest value of a number row (1e9 for an `app` number).
    pub max: f64,
    /// The control's step (0 for an `app` number: free entry); values are rounded to its decimals.
    pub step: f64,
    /// `px`, `ms` or empty.
    pub unit: &'static str,
    /// The ids of a `Choice` row. `kit.window-backdrop` (the window material) has the stable ids `none`, `acrylic`, `mica`,
    /// `mica-alt`; show them in that order, as "Off · Acrylic · Mica · Mica Alt" (the leaf table's own order is different).
    pub options: Vec<String>,
    /// The draft sets this path itself.
    pub overridden: bool,
    /// The value without the draft's own override (the value of a built-in row itself).
    pub inherited: EditValue,
    /// The nearest theme in the `extends` chain that sets the path, `Shared` for a glass level key that comes from
    /// `glass.<group>`, or the built-in's own name.
    pub inherited_from: String,
    /// The row can be edited: the draft is a user theme that was read cleanly.
    pub editable: bool,
    /// A problem of this row: a diagnostic of the file, an `app` value the window rejected, or the last refused edit.
    pub issue: Option<String>,
    /// The worst required contrast pair this token takes part in: its ratio and whether it passes.
    pub contrast: Option<(f32, bool)>,
}

/// The control a [`TokenRow`] needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// A colour field.
    Colour,
    /// A slider and a number field.
    Number,
    /// A switch.
    Bool,
    /// A text field.
    Text,
    /// A segmented choice (`options`).
    Choice,
    /// An `app` value that is an array or a deeper object: "Edit this value in the file".
    ReadOnly,
}

/// What the header and the buttons of the editor show.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorState {
    /// The open theme.
    pub open: Option<ThemeId>,
    /// Its name in the draft.
    pub name: String,
    /// Its mode in the draft.
    pub mode: Mode,
    /// What it extends (`None` for a built-in).
    pub extends: Option<ThemeId>,
    /// The draft can be edited (a user theme that was read cleanly).
    pub editable: bool,
    /// The draft differs from the file.
    pub dirty: bool,
    /// Undo has a step.
    pub can_undo: bool,
    /// Redo has a step.
    pub can_redo: bool,
    /// Save would write something.
    pub can_save: bool,
    /// Why Save is not possible, when it is not.
    pub save_blocked: Option<String>,
    /// The live preview is on.
    pub preview: bool,
    /// Whether the file changed or went away under the draft.
    pub external: ExternalState,
    /// How many tokens the draft sets itself (`kit` and `app`).
    pub overrides: usize,
}

/// The file of the open draft, seen from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalState {
    /// Nothing happened to it.
    None,
    /// Another program changed it while the draft has unsaved changes: Reload or Keep mine.
    ChangedWhileDirty,
    /// It was deleted: Save again or Close.
    Deleted,
}

/// What [`ThemeEditor::on_event`] reports.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorEvent {
    /// A theme was opened as a draft.
    Opened(ThemeId),
    /// The draft was written. `bytes` is the size of the file.
    Saved {
        /// The theme (the new id after a rename).
        id: ThemeId,
        /// Size of the text written.
        bytes: usize,
    },
    /// A copy was written and opened.
    Duplicated(ThemeId),
    /// A save renamed the theme (and its file, and the `extends` of its dependants).
    Renamed {
        /// The old id.
        from: ThemeId,
        /// The new id.
        to: ThemeId,
    },
    /// A theme and its file were deleted.
    Deleted(ThemeId),
    /// The open file changed or went away under the draft (see [`ExternalState`]).
    ExternalChange(ThemeId),
    /// The open draft was clean, so it was reloaded after the file changed.
    Reloaded(ThemeId),
    /// The user asked to see the open theme's file in its folder. The path is absolute. The editor only raises the event;
    /// the app decides how to show it (on Windows `nuk_shell::dialogs::reveal_in_explorer(&path)`, which takes absolute
    /// paths only). Raised for user themes, broken ones included; a built-in has no file and raises nothing.
    Reveal(PathBuf),
}

/// Why an edit, a save or a file operation did not happen.
#[derive(Clone, Debug, PartialEq)]
pub enum EditError {
    /// The store has no user theme folder.
    NoUserDir,
    /// Built-ins, broken files and themes without a file cannot be edited.
    ReadOnly,
    /// No such theme (or no draft is open).
    Unknown(ThemeId),
    /// The theme (or the one it should extend) is broken.
    Broken(ThemeId),
    /// The path of the file that is not a theme.
    NotATheme(String),
    /// The value does not fit the token.
    BadValue {
        /// The row path.
        path: String,
        /// For example `0 to 32`.
        message: String,
    },
    /// The name is empty, too long or has control characters.
    NameInvalid(String),
    /// Another theme has this name.
    NameTaken(String),
    /// The folder holds 64 theme files.
    FolderFull,
    /// The file would be bigger than 256 KiB; the size.
    TooBig(usize),
    /// Any other file error.
    Io(String),
    /// Another program holds the file.
    Busy,
    /// The file on disk is not the one the draft was loaded from (another program wrote it): nothing was written. Keep
    /// mine or Reload first (§7.3).
    ChangedOnDisk,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::NoUserDir => f.write_str("This app has no theme folder."),
            EditError::ReadOnly => f.write_str("This theme cannot be changed."),
            EditError::Unknown(id) => write!(f, "No theme `{id}`."),
            EditError::Broken(id) => write!(f, "Theme `{id}` is broken."),
            EditError::NotATheme(p) => write!(f, "`{p}` is not a theme file."),
            EditError::BadValue { path, message } => write!(f, "{path}: {message}"),
            EditError::NameInvalid(m) => f.write_str(m),
            EditError::NameTaken(n) => write!(f, "A theme named {n} exists."),
            EditError::FolderFull => {
                write!(f, "The theme folder holds {} themes, the most this app reads. Delete one first.", files::MAX_FILES)
            }
            EditError::TooBig(n) => write!(f, "The theme file would be {} KiB, over the {} KiB limit.", n / 1024, files::MAX_FILE_BYTES / 1024),
            EditError::Io(m) => write!(f, "The file could not be written: {m}"),
            EditError::Busy => f.write_str("The file is in use by another program. Try again."),
            EditError::ChangedOnDisk => f.write_str("The file changed on disk. Choose Keep mine or Reload before saving."),
        }
    }
}
impl std::error::Error for EditError {}

impl From<files::WriteError> for EditError {
    fn from(e: files::WriteError) -> Self {
        match e {
            files::WriteError::Busy => EditError::Busy,
            files::WriteError::Io(m) => EditError::Io(m),
        }
    }
}

/// A theme file as the editor holds it: the sparse overlay, never the merged theme.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDoc {
    /// The display name.
    pub name: String,
    /// Light or dark.
    pub mode: Mode,
    /// The theme it extends; always written as a full id.
    pub extends: ThemeId,
    /// The `kit` overlay: canonical values (colours `#rrggbbaa`) at the leaf paths of the leaf table.
    pub kit: Map<String, Value>,
    /// The `app` overlay.
    pub app: Map<String, Value>,
}

/// Implemented by [`theme_editor_glue!`](crate::theme_editor_glue) for a window type.
pub trait EditorTarget {
    /// Replace one part of what the window shows. `Themes`, `Rows`, `Pairs`, `Issues`, `ExtendsOptions` and `Presets`
    /// are arrays, `State` and `View` objects (see [`EditorPart`]). Update the models in place.
    fn editor_set(&self, part: EditorPart, v: &Value);
    /// Route the window's `KitThemeEditor` callbacks to `a`.
    fn editor_wire(&self, a: Rc<dyn EditorActions>);
}

/// The parts of `KitThemeEditor` that the editor writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorPart {
    /// `themes`: an array of `KitEditorTheme`.
    Themes,
    /// `rows`: an array of `KitEditorRow` (the rows of the current tab).
    Rows,
    /// `pairs`: an array of `KitEditorPair`.
    Pairs,
    /// `issues`: an array of `KitEditorIssue`.
    Issues,
    /// `state`: a `KitEditorState`.
    State,
    /// `extends-options`: an array of `{ value, label, disabled, reason }`.
    ExtendsOptions,
    /// `presets`: an array of colours (the draft's own colour tokens, for the colour fields' preset grid).
    Presets,
    /// The in-out properties `tab`, `level`, `filter`: `{ "tab", "level", "filter" }`. Sent when the editor moves the
    /// view itself (`jump`).
    View,
}

/// One method per `KitThemeEditor` callback (§8.4).
pub trait EditorActions {
    /// Open a theme as a draft (the Unsaved dialog comes first when the draft is dirty).
    fn open(&self, id: &str);
    /// Duplicate a theme (the Unsaved dialog comes first when the draft is dirty).
    fn duplicate(&self, id: &str);
    /// Ask to delete a theme (the Delete dialog comes first).
    fn delete(&self, id: &str);
    /// Select the open theme for the whole app.
    fn use_theme(&self);
    /// A colour row changed.
    fn set_colour(&self, path: &str, c: slint::Color, commit: bool);
    /// A number row changed.
    fn set_number(&self, path: &str, v: f64, commit: bool);
    /// A flag row changed.
    fn set_flag(&self, path: &str, v: bool);
    /// A text row changed.
    fn set_text(&self, path: &str, v: &str);
    /// A choice row changed.
    fn set_choice(&self, path: &str, v: &str);
    /// Remove the override of a row.
    fn reset(&self, path: &str);
    /// Remove every override of the current tab (or glass level).
    fn reset_view(&self);
    /// The name field was applied.
    fn set_name(&self, v: &str);
    /// The mode was picked.
    fn set_mode(&self, dark: bool);
    /// The `extends` select was picked.
    fn set_extends(&self, id: &str);
    /// Undo.
    fn undo(&self);
    /// Redo.
    fn redo(&self);
    /// Save.
    fn save(&self);
    /// Reload the file and drop the draft's changes.
    fn revert(&self);
    /// Keep the draft after the file changed on disk.
    fn keep_mine(&self);
    /// The live preview switch.
    fn set_preview(&self, on: bool);
    /// The tab, the glass level or the filter changed.
    fn view_changed(&self, tab: &str, level: &str, filter: &str);
    /// Show the row of this token (a link of the Check tab).
    fn jump(&self, path: &str);
    /// `"save"`, `"discard"`, `"cancel"` or `"delete"`.
    fn dialog_answer(&self, answer: &str);
    /// Show the open theme's file in its folder (raises [`EditorEvent::Reveal`]; the app opens the folder).
    fn reveal_file(&self);
}

// ---------------------------------------------------------------------------------------------
// Pure helpers: names, stems, JSON paths, the writer.
// ---------------------------------------------------------------------------------------------

/// The text of a theme file name (§7.4): lowercase ASCII letters and digits are kept, every other run of characters
/// becomes one `-`, `-` is trimmed from both ends, at most 48 characters, nothing left gives `theme`. `schema` and the
/// Windows device names (`con`, `prn`, `aux`, `nul`, `com1`–`com9`, `lpt1`–`lpt9`) get `-theme` appended.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    let mut gap = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if gap && !s.is_empty() {
                s.push('-');
            }
            gap = false;
            s.push(c.to_ascii_lowercase());
        } else {
            gap = true;
        }
    }
    s.truncate(MAX_STEM);
    let mut s = s.trim_matches('-').to_string();
    if s.is_empty() {
        s = "theme".to_string();
    }
    let device = matches!(s.as_str(), "con" | "prn" | "aux" | "nul")
        || ((s.starts_with("com") || s.starts_with("lpt")) && s.len() == 4 && s[3..].chars().all(|c| ('1'..='9').contains(&c)));
    if s == "schema" || device {
        s.push_str("-theme");
    }
    s
}

/// `slug`, or `slug-2` … `slug-99` when `<slug>.json` exists in `dir` (any letter case) or `known` says the store has the
/// stem (§7.4). `NameTaken` when all are taken.
pub fn unique_stem(dir: &Path, slug: &str, known: &dyn Fn(&str) -> bool) -> Result<String, EditError> {
    for n in 1..=MAX_SUFFIX {
        let stem = if n == 1 { slug.to_string() } else { format!("{slug}-{n}") };
        if !known(&stem) && !files::theme_file_exists(dir, &stem) {
            return Ok(stem);
        }
    }
    Err(EditError::NameTaken(slug.to_string()))
}

fn get_in<'a>(map: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let (head, rest) = match path.split_once('.') {
        Some((h, r)) => (h, Some(r)),
        None => (path, None),
    };
    let v = map.get(head)?;
    match rest {
        None => Some(v),
        Some(r) => get_val(v, r),
    }
}

fn get_val<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |cur, key| cur.as_object()?.get(key))
}

fn set_in(map: &mut Map<String, Value>, path: &str, value: Value) {
    match path.split_once('.') {
        None => {
            map.insert(path.to_string(), value);
        }
        Some((head, rest)) => {
            let child = map.entry(head.to_string()).or_insert_with(|| Value::Object(Map::new()));
            if !child.is_object() {
                *child = Value::Object(Map::new());
            }
            if let Value::Object(m) = child {
                set_in(m, rest, value);
            }
        }
    }
}

/// Remove a leaf and the objects it leaves empty.
fn remove_in(map: &mut Map<String, Value>, path: &str) -> Option<Value> {
    match path.split_once('.') {
        None => map.remove(path),
        Some((head, rest)) => {
            let child = map.get_mut(head)?.as_object_mut()?;
            let removed = remove_in(child, rest);
            if child.is_empty() {
                map.remove(head);
            }
            removed
        }
    }
}

/// The leaf paths of an overlay, depth first. A leaf is anything but a non-empty object.
fn leaf_paths(map: &Map<String, Value>) -> Vec<String> {
    fn walk(map: &Map<String, Value>, prefix: &str, out: &mut Vec<String>) {
        for (k, v) in map {
            let path = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
            match v {
                Value::Object(o) if !o.is_empty() => walk(o, &path, out),
                _ => out.push(path),
            }
        }
    }
    let mut out = Vec::new();
    walk(map, "", &mut out);
    out
}

const LEVEL_GROUPS: [&str; 4] = ["rim", "specular", "shadow", "glow"];

/// `glass.levels.<level>.<group>.<key>`: the keys that `normalize` fills from `glass.<group>`.
fn is_level_group_path(path: &str) -> bool {
    let mut it = path.split('.');
    matches!(
        (it.next(), it.next(), it.next(), it.next(), it.next(), it.next()),
        (Some("glass"), Some("levels"), Some(l), Some(g), Some(_), None) if LEVEL_NAMES.contains(&l) && LEVEL_GROUPS.contains(&g)
    )
}

/// The value `path` would have without the draft's own override: the base's, and for a glass level key the level's own
/// override in the base or else the shared `glass.<group>` value of the base merged with the rest of the overlay.
fn inherited_value(base_merged: &Value, overlay_without: &Map<String, Value>, path: &str) -> Option<Value> {
    if is_level_group_path(path) {
        let mut merged = base_merged.clone();
        parse::merge_values(&mut merged, &Value::Object(overlay_without.clone()));
        parse::normalize(&mut merged);
        get_val(&merged, path).cloned()
    } else {
        get_val(base_merged, path).cloned()
    }
}

/// `overlay` without the paths whose value equals the one the theme would have without them (§7.1): the value in
/// `base_merged`, and for a glass level key (`glass.levels.thick.rim.inner`) the level's `glass.<group>` value. The result
/// is the minimal file.
pub fn minimal(overlay: &Map<String, Value>, base_merged: &Value) -> Map<String, Value> {
    let mut out = overlay.clone();
    for path in leaf_paths(overlay) {
        let Some(current) = get_in(&out, &path).cloned() else { continue };
        let mut without = out.clone();
        remove_in(&mut without, &path);
        if inherited_value(base_merged, &without, &path).as_ref() == Some(&current) {
            out = without;
        }
    }
    out
}

/// Two `app` values are the same: equal JSON, or two strings that are the same colour.
fn app_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(x), Value::String(y)) => x == y || matches!((Rgba::parse(x), Rgba::parse(y)), (Some(p), Some(q)) if p == q),
        _ => a == b,
    }
}

fn minimal_app(overlay: &Map<String, Value>, base_app: &Value) -> Map<String, Value> {
    let mut out = overlay.clone();
    for path in leaf_paths(overlay) {
        let Some(current) = get_in(&out, &path).cloned() else { continue };
        if get_val(base_app, &path).is_some_and(|b| app_eq(b, &current)) {
            remove_in(&mut out, &path);
        }
    }
    out
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

/// A number the way the file shows it: an integer without a fraction, else the shortest text that reads back the same.
fn fmt_f64(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{x}") }
}

fn fmt_number(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        i.to_string()
    } else if let Some(u) = n.as_u64() {
        u.to_string()
    } else {
        fmt_f64(n.as_f64().unwrap_or(0.0))
    }
}

/// `#rrggbb`, or `#rrggbbaa` when the colour is not opaque.
fn short_hex(c: Rgba) -> String {
    if c.a == 255 { format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b) } else { c.to_hex() }
}

enum Out {
    Raw(String),
    Obj(Vec<(String, Out)>),
    Arr(Vec<Out>),
}

fn emit(out: &mut String, node: &Out, depth: usize) {
    let indent = |out: &mut String, d: usize| out.push_str(&"  ".repeat(d));
    match node {
        Out::Raw(s) => out.push_str(s),
        Out::Obj(items) if items.is_empty() => out.push_str("{}"),
        Out::Arr(items) if items.is_empty() => out.push_str("[]"),
        Out::Obj(items) => {
            out.push_str("{\n");
            for (n, (k, v)) in items.iter().enumerate() {
                indent(out, depth + 1);
                out.push_str(&json_str(k));
                out.push_str(": ");
                emit(out, v, depth + 1);
                out.push_str(if n + 1 < items.len() { ",\n" } else { "\n" });
            }
            indent(out, depth);
            out.push('}');
        }
        Out::Arr(items) => {
            out.push_str("[\n");
            for (n, v) in items.iter().enumerate() {
                indent(out, depth + 1);
                emit(out, v, depth + 1);
                out.push_str(if n + 1 < items.len() { ",\n" } else { "\n" });
            }
            indent(out, depth);
            out.push(']');
        }
    }
}

fn insert_path(list: &mut Vec<(String, Out)>, path: &str, leaf: Out) {
    match path.split_once('.') {
        None => list.push((path.to_string(), leaf)),
        Some((head, rest)) => {
            let at = match list.iter().position(|(k, _)| k == head) {
                Some(p) => p,
                None => {
                    list.push((head.to_string(), Out::Obj(Vec::new())));
                    list.len() - 1
                }
            };
            if let Out::Obj(inner) = &mut list[at].1 {
                insert_path(inner, rest, leaf);
            }
        }
    }
}

/// A leaf of the `kit` overlay as the file shows it.
fn kit_leaf_text(kind: Kind, v: &Value) -> String {
    match (kind, v) {
        (Kind::Colour, Value::String(s)) => json_str(&Rgba::parse(s).map_or_else(|| s.clone(), short_hex)),
        (_, Value::Number(n)) => fmt_number(n),
        (_, Value::Bool(b)) => b.to_string(),
        (_, Value::String(s)) => json_str(s),
        (_, other) => other.to_string(),
    }
}

fn kit_out(kit: &Map<String, Value>) -> Option<Out> {
    let mut root: Vec<(String, Out)> = Vec::new();
    // The leaf table's order; the glass levels come level by level (regular, thick, lite, clear, solid), each in the
    // order of the table, so a level's keys stay together.
    let plain = LEAVES.iter().filter(|(p, _)| !p.contains('*')).map(|(p, k)| ((*p).to_string(), *k));
    let levels = LEVEL_NAMES
        .iter()
        .flat_map(|l| LEAVES.iter().filter(|(p, _)| p.contains('*')).map(move |(p, k)| (p.replace('*', l), *k)));
    for (path, kind) in plain.chain(levels) {
        if let Some(v) = get_in(kit, &path) {
            insert_path(&mut root, &path, Out::Raw(kit_leaf_text(kind, v)));
        }
    }
    (!root.is_empty()).then_some(Out::Obj(root))
}

fn app_out(v: &Value) -> Out {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Out::Obj(keys.into_iter().map(|k| (k.clone(), app_out(&m[k]))).collect())
        }
        Value::Array(a) => Out::Arr(a.iter().map(app_out).collect()),
        Value::Number(n) => Out::Raw(fmt_number(n)),
        Value::String(s) => Out::Raw(json_str(s)),
        other => Out::Raw(other.to_string()),
    }
}

/// The minimal pretty JSON of §7.1: top-level keys in the order `$schema`, `schema-version`, `name`, `mode`, `extends`,
/// `kit`, `app`; `kit` in the order of the leaf table; `app` sorted; 2-space indent, LF, a final newline. It does not rely
/// on the order of `serde_json::Map`, so it is the same with or without `preserve_order`.
pub fn write_theme(doc: &ThemeDoc) -> String {
    let mut top = vec![
        ("$schema".to_string(), Out::Raw(json_str("./schema.json"))),
        ("schema-version".to_string(), Out::Raw(parse::CURRENT_SCHEMA_VERSION.to_string())),
        ("name".to_string(), Out::Raw(json_str(&doc.name))),
        ("mode".to_string(), Out::Raw(json_str(if doc.mode == Mode::Dark { "dark" } else { "light" }))),
        ("extends".to_string(), Out::Raw(json_str(doc.extends.as_str()))),
    ];
    if let Some(k) = kit_out(&doc.kit) {
        top.push(("kit".to_string(), k));
    }
    if !doc.app.is_empty() {
        top.push(("app".to_string(), app_out(&Value::Object(doc.app.clone()))));
    }
    let mut out = String::new();
    emit(&mut out, &Out::Obj(top), 0);
    out.push('\n');
    out
}

/// Replace the string value of the top-level `extends` key in a theme file's text, leaving every other byte as it is.
/// `None` when the key is not found in plain form.
fn replace_extends(text: &str, new: &ThemeId) -> Option<String> {
    let b = text.as_bytes();
    let string_end = |from: usize| -> Option<usize> {
        let mut i = from + 1;
        while i < b.len() {
            match b[i] {
                b'\\' => i += 2,
                b'"' => return Some(i + 1),
                _ => i += 1,
            }
        }
        None
    };
    let skip_ws = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    let (mut i, mut depth) = (0, 0usize);
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'"' => {
                let end = string_end(i)?;
                let colon = skip_ws(end);
                if depth == 1 && &text[i..end] == "\"extends\"" && b.get(colon) == Some(&b':') {
                    let start = skip_ws(colon + 1);
                    if b.get(start) != Some(&b'"') {
                        return None;
                    }
                    let stop = string_end(start)?;
                    return Some(format!("{}{}{}", &text[..start], json_str(new.as_str()), &text[stop..]));
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Tokens: where a row path leads, how a value is checked and shown.
// ---------------------------------------------------------------------------------------------

/// What a row path points at.
enum Target {
    /// A `kit` leaf: the path without `kit.`, and what it holds.
    Kit(String, Kind),
    /// An `app` value: the path without `app.`.
    App(String),
}

fn leaf_matches(pattern: &str, path: &str) -> bool {
    let (p, q): (Vec<&str>, Vec<&str>) = (pattern.split('.').collect(), path.split('.').collect());
    p.len() == q.len() && p.iter().zip(&q).all(|(a, b)| a == b || (*a == "*" && LEVEL_NAMES.contains(b)))
}

fn kit_kind(rel: &str) -> Option<Kind> {
    LEAVES.iter().find(|(p, _)| leaf_matches(p, rel)).map(|(_, k)| *k)
}

fn classify(path: &str) -> Result<Target, EditError> {
    let bad = |m: &str| EditError::BadValue { path: path.to_string(), message: m.to_string() };
    if let Some(rel) = path.strip_prefix("kit.") {
        kit_kind(rel).map(|k| Target::Kit(rel.to_string(), k)).ok_or_else(|| bad("not a token"))
    } else if let Some(rel) = path.strip_prefix("app.") {
        if rel.is_empty() || rel.split('.').any(str::is_empty) { Err(bad("not a token")) } else { Ok(Target::App(rel.to_string())) }
    } else {
        Err(bad("not a token"))
    }
}

/// How many decimals a number row keeps (the decimals of its step).
fn step_for(kind: Kind) -> f64 {
    match kind {
        Kind::Length(_, hi) if hi <= 4.0 => 0.1,
        Kind::Length(..) => 0.5,
        Kind::Float(_, hi) if hi <= 0.2 => 0.001,
        Kind::Float(_, hi) if hi <= 2.0 => 0.01,
        Kind::Float(..) => 1.0,
        Kind::Int(..) => 100.0,
        Kind::Duration(_) => 10.0,
        _ => 0.0,
    }
}

fn decimals(step: f64) -> i32 {
    if step >= 1.0 {
        0
    } else if step >= 0.1 {
        1
    } else if step >= 0.01 {
        2
    } else {
        3
    }
}

fn round_to(x: f64, decimals: i32) -> f64 {
    let m = 10f64.powi(decimals);
    (x * m).round() / m
}

/// The canonical JSON a `kit` leaf of this kind holds for `v`, or why it does not fit.
fn kit_value(kind: Kind, v: &EditValue) -> Result<Value, String> {
    let range = |lo: f64, hi: f64| format!("{} to {}", fmt_f64(lo), fmt_f64(hi));
    let finite = |x: f64| if x.is_finite() { Ok(x) } else { Err("not a number".to_string()) };
    match (kind, v) {
        (Kind::Colour, EditValue::Colour(c)) => Ok(Value::String(c.to_hex())),
        (Kind::Colour, EditValue::Text(s)) => Rgba::parse(s.trim())
            .map(|c| Value::String(c.to_hex()))
            .ok_or_else(|| "use #rrggbb or #rrggbbaa".to_string()),
        (Kind::Length(lo, hi) | Kind::Float(lo, hi), EditValue::Number(x)) => {
            let r = round_to(finite(*x)?, decimals(step_for(kind)));
            if r < lo || r > hi {
                return Err(range(lo, hi));
            }
            Number::from_f64(r).map(Value::Number).ok_or_else(|| "not a number".to_string())
        }
        (Kind::Int(lo, hi), EditValue::Number(x)) => {
            let r = finite(*x)?.round();
            if r < lo as f64 || r > hi as f64 {
                return Err(range(lo as f64, hi as f64));
            }
            Ok(Value::from(r as i64))
        }
        (Kind::Duration(max), EditValue::Number(x)) => {
            let r = finite(*x)?.round();
            if r < 0.0 || r > max as f64 {
                return Err(range(0.0, max as f64));
            }
            Ok(Value::from(r as i64))
        }
        (Kind::Bool, EditValue::Bool(b)) => Ok(Value::Bool(*b)),
        (Kind::Str(max), EditValue::Text(s)) => {
            if (1..=max).contains(&s.chars().count()) { Ok(Value::String(s.clone())) } else { Err(format!("1 to {max} characters")) }
        }
        (Kind::Enum(options), EditValue::Text(s)) => {
            if options.contains(&s.as_str()) { Ok(Value::String(s.clone())) } else { Err(format!("one of {}", options.join(", "))) }
        }
        (_, EditValue::Json(j)) => parse::check_leaf(kind, j).map(|(val, _)| val),
        _ => Err("this token takes another kind of value".to_string()),
    }
}

fn app_value(v: &EditValue) -> Value {
    match v {
        EditValue::Colour(c) => Value::String(short_hex(*c)),
        EditValue::Number(x) => {
            if x.fract() == 0.0 && x.abs() < 1e15 {
                Value::from(*x as i64)
            } else {
                Number::from_f64(*x).map_or(Value::Null, Value::Number)
            }
        }
        EditValue::Bool(b) => Value::Bool(*b),
        EditValue::Text(s) => Value::String(s.clone()),
        EditValue::Json(j) => j.clone(),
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

/// A value of a row of this kind, read from the draft's JSON.
fn edit_value(kind: Kind, v: &Value) -> EditValue {
    match kind {
        Kind::Colour => v.as_str().and_then(Rgba::parse).map_or(EditValue::Json(v.clone()), EditValue::Colour),
        Kind::Length(..) | Kind::Float(..) | Kind::Int(..) | Kind::Duration(_) => {
            v.as_f64().map_or(EditValue::Json(v.clone()), EditValue::Number)
        }
        Kind::Bool => v.as_bool().map_or(EditValue::Json(v.clone()), EditValue::Bool),
        Kind::Str(_) | Kind::Enum(_) => v.as_str().map_or(EditValue::Json(v.clone()), |s| EditValue::Text(s.to_string())),
    }
}

fn show(v: &EditValue) -> String {
    match v {
        EditValue::Colour(c) => short_hex(*c),
        EditValue::Number(x) => fmt_f64(*x),
        EditValue::Bool(b) => if *b { "on" } else { "off" }.to_string(),
        EditValue::Text(s) => s.clone(),
        EditValue::Json(Value::Null) => "nothing".to_string(),
        EditValue::Json(j) => j.to_string(),
    }
}

const SURFACES: [&str; 14] = [
    "window-background", "grouped-background", "fill", "fill-hover", "fill-pressed", "selected-content-background", "text-background",
    "track", "thumb", "knob", "separator", "border", "scrollbar-thumb", "scrollbar-thumb-hover",
];
const TEXTS: [&str; 5] = ["label", "label-secondary", "label-tertiary", "label-on-glass", "label-secondary-on-glass"];
const ACCENTS: [&str; 8] =
    ["accent", "accent-soft", "on-accent", "system-red", "on-system-red", "system-orange", "system-green", "focus-indicator"];

fn level_view(l: &str) -> GlassView {
    match l {
        "regular" => GlassView::Regular,
        "thick" => GlassView::Thick,
        "lite" => GlassView::Lite,
        "clear" => GlassView::Clear,
        "solid" => GlassView::Solid,
        _ => GlassView::Shared,
    }
}

fn level_name(v: GlassView) -> &'static str {
    match v {
        GlassView::Shared => "shared",
        GlassView::Regular => "regular",
        GlassView::Thick => "thick",
        GlassView::Lite => "lite",
        GlassView::Clear => "clear",
        GlassView::Solid => "solid",
    }
}

/// The tab a `kit` leaf (path without `kit.`) belongs to, and its heading.
fn kit_view(rel: &str) -> (View, &'static str) {
    if let Some(h) = SURFACES.iter().find(|p| **p == rel).map(|_| "Surfaces") {
        return (View::Colours, h);
    }
    if TEXTS.contains(&rel) {
        return (View::Colours, "Text");
    }
    if ACCENTS.contains(&rel) {
        return (View::Colours, "Accent and state");
    }
    let mut parts = rel.split('.');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("radius"), ..) => (View::Layout, "Radius"),
        (Some("space"), ..) => (View::Layout, "Spacing"),
        (Some("size"), ..) => (View::Layout, "Size"),
        (Some("focus-ring"), ..) => (View::Layout, "Focus ring"),
        (Some("font"), ..) => (View::Type, "Font"),
        (Some("motion"), ..) => (View::Motion, "Motion"),
        (Some("window-backdrop"), ..) => (View::Glass(GlassView::Shared), "Window material"),
        (Some("glass"), Some("levels"), Some(l), Some(k)) => {
            let heading = match k {
                "blur" | "tint" | "sheen" => "Material",
                "rim" => "Rim",
                "specular" => "Specular",
                "shadow" => "Shadow",
                _ => "Glow",
            };
            (View::Glass(level_view(l)), heading)
        }
        (Some("glass"), Some(k), ..) => {
            let heading = match k {
                "quality" => "Quality",
                "legibility" => "Legibility",
                "noise" | "scrim" => "Grain and scrim",
                "rim" => "Rim",
                "specular" => "Specular",
                "lens" => "Lens (not used yet)",
                "shadow" => "Shadow",
                _ => "Glow",
            };
            (View::Glass(GlassView::Shared), heading)
        }
        _ => (View::Layout, ""),
    }
}

fn unit_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Length(..) => "px",
        Kind::Duration(_) => "ms",
        _ => "",
    }
}

/// `window-backdrop` is shown in this order, whatever the leaf table says.
const BACKDROP_ORDER: [&str; 4] = ["none", "acrylic", "mica", "mica-alt"];

/// Every `kit` leaf of the leaf table with the levels expanded, in the order of the table.
fn expanded_kit_leaves() -> Vec<(String, Kind)> {
    let mut out = Vec::new();
    for (pattern, kind) in LEAVES {
        if pattern.contains('*') {
            out.extend(LEVEL_NAMES.iter().map(|l| (pattern.replace('*', l), *kind)));
        } else {
            out.push(((*pattern).to_string(), *kind));
        }
    }
    out
}

fn colour_json(c: Rgba) -> Value {
    serde_json::json!({ "red": c.r, "green": c.g, "blue": c.b, "alpha": c.a })
}

/// `4.61:1`, cut (not rounded) to two decimals, so a value that is shown at or above its target does pass.
fn ratio_text(x: f32) -> String {
    format!("{:.2}:1", (x * 100.0).floor() / 100.0)
}

fn view_of_tab(tab: &str, level: &str) -> Option<View> {
    Some(match tab {
        "colours" => View::Colours,
        "glass" => View::Glass(level_view(level)),
        "layout" => View::Layout,
        "type" => View::Type,
        "motion" => View::Motion,
        "app" => View::App,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// The draft.
// ---------------------------------------------------------------------------------------------

/// A theme of the extends chain, for "inherited from".
struct ChainLink {
    name: String,
    kit: Map<String, Value>,
    app: Map<String, Value>,
}

/// What the draft is, tokens and all (recomputed after every edit).
struct Effective {
    kit: KitTokens,
    /// The merged and normalized `kit` as JSON (what the rows read).
    json: Value,
    /// The merged `app` section, colours still strings.
    app: Value,
    app_issues: Vec<Diagnostic>,
    pairs: Vec<PairResult>,
}

struct Draft {
    id: ThemeId,
    /// A user theme that was read cleanly and has a file.
    editable: bool,
    /// Why a theme that is not usable cannot be shown or edited.
    broken: Option<String>,
    file: Option<PathBuf>,
    /// The hash of the text the draft was loaded from, or last wrote; `None` when the file is gone.
    loaded_hash: Option<u64>,
    saved: ThemeDoc,
    doc: ThemeDoc,
    /// `None` for a built-in.
    base: Option<BaseView>,
    base_data: Option<Base>,
    chain: Vec<ChainLink>,
    /// The built-in's own name, for the rows of a built-in.
    builtin_name: Option<String>,
    load_issues: Vec<Diagnostic>,
    external: ExternalState,
    eff: Option<Effective>,
}

impl Draft {
    fn is_builtin(&self) -> bool {
        self.id.is_builtin()
    }

    fn base_kit(&self) -> Value {
        self.base.as_ref().map_or_else(|| Value::Object(Map::new()), |b| b.kit_merged.clone())
    }

    fn root(&self) -> String {
        match &self.base {
            Some(b) => b.root.clone(),
            None => self.id.stem().to_string(),
        }
    }

    /// Read the base and its chain from the store (after the open, and when `extends` changes).
    fn load_base(&mut self, store: &ThemeStore) -> Result<(), String> {
        let base = store.base_view(&self.doc.extends)?;
        self.chain = base
            .chain
            .iter()
            .filter_map(|(id, name)| store.doc_of(id).map(|d| ChainLink { name: name.clone(), kit: d.kit, app: d.app }))
            .collect();
        self.base_data = Some(Base { kit: base.kit_merged.clone(), app: base.app.clone() });
        self.base = Some(base);
        Ok(())
    }

    /// Merge the draft over its base and read the tokens, the app section and the contrast pairs.
    fn recompute(&mut self, store: &ThemeStore) {
        if self.broken.is_some() {
            self.eff = None;
            return;
        }
        let header = Header {
            name: self.doc.name.clone(),
            mode: self.doc.mode,
            extends: Some(self.doc.extends.to_string()),
            kit: self.doc.kit.clone(),
            app: self.doc.app.clone(),
            issues: Issues::default(),
        };
        let composed = parse::compose(&header, self.base_data.as_ref(), store.app_strict());
        let file = self.file.clone();
        let app_issues: Vec<Diagnostic> = composed
            .issues
            .iter()
            .map(|i| Diagnostic { severity: i.severity, theme: self.id.clone(), file: file.clone(), path: i.path.clone(), message: i.message.clone() })
            .collect();
        let Some(kit) = composed.kit else {
            self.eff = None;
            return;
        };
        let mut json = composed.kit_merged;
        parse::normalize(&mut json);
        let mut judged = kit.clone();
        if let Some(material) = store.effective_backdrop() {
            judged.window_backdrop = material;
        }
        let pairs = contrast::check(&judged, self.doc.mode);
        // A built-in has no base to merge over, so the app's own defaults (`ThemeStoreConfig::app_defaults`) would be missing
        // from the preview, and a window whose app struct has required fields would refuse it: take the store's resolved
        // app section of the built-in.
        let app = if self.is_builtin() { store.base_view(&self.id).map_or(composed.app, |b| b.app) } else { composed.app };
        self.eff = Some(Effective { kit, json, app, app_issues, pairs });
    }

    fn preview(&self) -> Option<Preview> {
        let e = self.eff.as_ref()?;
        Some(Preview { id: self.id.clone(), kit: e.kit.clone(), app: e.app.clone(), mode: self.doc.mode, root: self.root() })
    }

    fn dirty(&self) -> bool {
        self.doc != self.saved
    }

    fn overrides(&self) -> usize {
        leaf_paths(&self.doc.kit).len() + leaf_paths(&self.doc.app).len()
    }

    /// The nearest theme of the chain that sets this `kit` path.
    fn provenance(&self, rel: &str) -> Option<&str> {
        self.chain.iter().find(|l| get_in(&l.kit, rel).is_some()).map(|l| l.name.as_str())
    }

    fn app_provenance(&self, rel: &str) -> Option<&str> {
        self.chain.iter().find(|l| get_in(&l.app, rel).is_some()).map(|l| l.name.as_str())
    }

    /// Apply one change of an undo step, forward or backward.
    fn apply(&mut self, c: &Change, forward: bool, store: &ThemeStore) {
        let pick = |before: &Option<Value>, after: &Option<Value>| if forward { after.clone() } else { before.clone() };
        match c {
            Change::Kit { path, before, after } => match pick(before, after) {
                Some(v) => set_in(&mut self.doc.kit, path, v),
                None => {
                    remove_in(&mut self.doc.kit, path);
                }
            },
            Change::App { path, before, after } => match pick(before, after) {
                Some(v) => set_in(&mut self.doc.app, path, v),
                None => {
                    remove_in(&mut self.doc.app, path);
                }
            },
            Change::Name { before, after } => self.doc.name = if forward { after.clone() } else { before.clone() },
            Change::Mode { before, after } => self.doc.mode = if forward { *after } else { *before },
            Change::Extends { before, after } => {
                self.doc.extends = if forward { after.clone() } else { before.clone() };
                // The base was valid when it was chosen; if it broke since, the overlay is kept over the old one.
                let _ = self.load_base(store);
            }
        }
    }
}

#[derive(Clone, Debug)]
enum Change {
    Kit { path: String, before: Option<Value>, after: Option<Value> },
    App { path: String, before: Option<Value>, after: Option<Value> },
    Name { before: String, after: String },
    Mode { before: Mode, after: Mode },
    Extends { before: ThemeId, after: ThemeId },
}

impl Change {
    /// Keep this change's `before` and take the `after` of a later change of the same thing.
    fn extend(&mut self, later: &Change) {
        match (self, later) {
            (Change::Kit { after: a, .. }, Change::Kit { after: b, .. }) | (Change::App { after: a, .. }, Change::App { after: b, .. }) => {
                *a = b.clone();
            }
            (Change::Name { after: a, .. }, Change::Name { after: b, .. }) => *a = b.clone(),
            (Change::Mode { after: a, .. }, Change::Mode { after: b, .. }) => *a = *b,
            (Change::Extends { after: a, .. }, Change::Extends { after: b, .. }) => *a = b.clone(),
            _ => {}
        }
    }

    fn is_noop(&self) -> bool {
        match self {
            Change::Kit { before, after, .. } | Change::App { before, after, .. } => before == after,
            Change::Name { before, after } => before == after,
            Change::Mode { before, after } => before == after,
            Change::Extends { before, after } => before == after,
        }
    }
}

struct Step {
    changes: Vec<Change>,
    /// The row path (or `meta.name` ...): key steps on the same key merge.
    key: Option<String>,
    at: Instant,
    /// A key step (a `Commit` without a gesture): may merge with the next one.
    mergeable: bool,
    label: String,
}

impl Step {
    fn noop(&self) -> bool {
        self.changes.iter().all(Change::is_noop)
    }
}

/// A gesture that has sent `Live` values and waits for its `Commit`.
struct Gesture {
    key: String,
    step: Step,
}

enum Pending {
    Open(ThemeId),
    Duplicate(ThemeId),
    Close(Box<dyn FnOnce(bool)>),
}

enum Dialog {
    Unsaved(Option<Pending>),
    Delete(ThemeId),
}

struct ViewState {
    tab: String,
    level: String,
    filter: String,
}

type Listener = Rc<RefCell<Box<dyn FnMut(&EditorEvent)>>>;
type Setter = Rc<dyn Fn(EditorPart, &Value) -> bool>;

const P_THEMES: u32 = 1;
const P_ROWS: u32 = 2;
const P_PAIRS: u32 = 4;
const P_ISSUES: u32 = 8;
const P_STATE: u32 = 16;
const P_EXTENDS: u32 = 32;
const P_PRESETS: u32 = 64;
const P_VIEW: u32 = 128;
const P_ALL: u32 = 0xff & !P_VIEW;

struct EditorInner {
    store: ThemeStore,
    dir: PathBuf,
    draft: Option<Draft>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    gesture: Option<Gesture>,
    preview_on: bool,
    /// The editor's draft is in the store's preview slot.
    preview_live: bool,
    /// A preview push is scheduled for the end of this event-loop turn.
    preview_pending: bool,
    /// The editor is ending its own preview: the `Applied` that follows is not somebody else's selection.
    ending: bool,
    listeners: Vec<Listener>,
    targets: Vec<Setter>,
    view: ViewState,
    dialog: Option<Dialog>,
    notice: Option<(&'static str, String)>,
    row_errors: HashMap<String, String>,
    announce: String,
    announce_seq: i32,
    /// Added to the clock (tests move time with it).
    skew: Duration,
    /// The editor's listener in the store, taken off again when the editor is dropped.
    store_listener: Option<StoreListener>,
    /// The "unsaved" mark of the open theme in the theme list that was last built (see `after_edit`).
    listed_dirty: std::cell::Cell<bool>,
}

impl Drop for EditorInner {
    fn drop(&mut self) {
        if let Some(l) = self.store_listener.take() {
            self.store.remove_listener(&l);
        }
        // The preview ends when the editor is dropped (§6.6).
        if self.preview_live {
            let _ = self.store.set_preview(None);
        }
    }
}

impl EditorInner {
    fn now(&self) -> Instant {
        Instant::now() + self.skew
    }

    fn say(&mut self, text: impl Into<String>) {
        self.announce = text.into();
        self.announce_seq = self.announce_seq.wrapping_add(1).max(1);
    }

    /// End a gesture that never got its `Commit` (another edit or an undo came first): it is a step as it stands.
    fn flush_gesture(&mut self) {
        if let Some(g) = self.gesture.take() {
            self.push_step(g.step);
        }
    }

    fn push_step(&mut self, step: Step) {
        if step.noop() {
            return;
        }
        self.undo.push(step);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    /// Record the change of one edit as undo history (§6.10): a gesture is one step, key steps on one path within 600 ms
    /// merge, a typed value is a step. `change` is `None` when the value did not move.
    fn record(&mut self, change: Option<Change>, key: &str, label: &str, phase: EditPhase) {
        let now = self.now();
        if change.is_some() {
            self.redo.clear();
        }
        match phase {
            EditPhase::Live => {
                let Some(change) = change else { return };
                if let Some(g) = self.gesture.as_mut().filter(|g| g.key == key) {
                    for c in &mut g.step.changes {
                        c.extend(&change);
                    }
                    return;
                }
                self.flush_gesture();
                let step = Step { changes: vec![change], key: Some(key.to_string()), at: now, mergeable: false, label: label.to_string() };
                self.gesture = Some(Gesture { key: key.to_string(), step });
            }
            EditPhase::Commit => {
                if self.gesture.as_ref().is_some_and(|g| g.key == key) {
                    let mut g = self.gesture.take().expect("checked");
                    if let Some(c) = &change {
                        g.step.changes.iter_mut().for_each(|x| x.extend(c));
                    }
                    self.push_step(g.step);
                    return;
                }
                let Some(change) = change else { return };
                self.flush_gesture();
                if let Some(last) = self.undo.last_mut()
                    && last.mergeable
                    && last.key.as_deref() == Some(key)
                    && now.saturating_duration_since(last.at) <= MERGE_WINDOW
                {
                    for c in &mut last.changes {
                        c.extend(&change);
                    }
                    last.at = now;
                    if last.noop() {
                        self.undo.pop();
                    }
                    return;
                }
                let step = Step { changes: vec![change], key: Some(key.to_string()), at: now, mergeable: true, label: label.to_string() };
                self.push_step(step);
            }
        }
    }

    fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.gesture.as_ref().is_some_and(|g| !g.step.noop())
    }

    /// Why the draft cannot be saved now.
    fn save_blocked(&self) -> Option<String> {
        let d = self.draft.as_ref()?;
        if d.is_builtin() {
            return Some("Built-in themes cannot be changed. Duplicate it to make your own.".to_string());
        }
        if let Some(why) = &d.broken {
            return Some(format!("This file cannot be read: {why}"));
        }
        if !d.editable {
            return Some("This theme has no file to save to.".to_string());
        }
        // Another program wrote the file: Keep mine or Reload first (§7.3).
        if d.external == ExternalState::ChangedWhileDirty {
            return Some(EditError::ChangedOnDisk.to_string());
        }
        if let Err(e) = self.check_name(d, &d.doc.name) {
            return Some(e.to_string());
        }
        let len = write_theme(&self.minimal_doc(d)).len();
        if len as u64 > files::MAX_FILE_BYTES {
            return Some(EditError::TooBig(len).to_string());
        }
        None
    }

    /// The name is valid, and when it changed, free (§7.4).
    fn check_name(&self, d: &Draft, name: &str) -> Result<String, EditError> {
        let n = name.trim();
        if n.is_empty() {
            return Err(EditError::NameInvalid("The name cannot be empty.".to_string()));
        }
        if n.chars().count() > MAX_NAME {
            return Err(EditError::NameInvalid(format!("The name can have at most {MAX_NAME} characters.")));
        }
        if n.chars().any(char::is_control) {
            return Err(EditError::NameInvalid("The name cannot have control characters.".to_string()));
        }
        let changed = !n.eq_ignore_ascii_case(d.saved.name.trim());
        let taken = changed && self.store.themes().iter().any(|t| t.id != d.id && t.name.to_lowercase() == n.to_lowercase());
        if taken { Err(EditError::NameTaken(n.to_string())) } else { Ok(n.to_string()) }
    }

    /// The draft without the overrides that equal what it inherits (what a save writes).
    fn minimal_doc(&self, d: &Draft) -> ThemeDoc {
        let base_app = d.base.as_ref().map_or(Value::Null, |b| b.app.clone());
        ThemeDoc {
            name: d.doc.name.trim().to_string(),
            kit: minimal(&d.doc.kit, &d.base_kit()),
            app: minimal_app(&d.doc.app, &base_app),
            ..d.doc.clone()
        }
    }

    /// Save would write something: `blocked` is [`save_blocked`](Self::save_blocked), which builds the minimal file, so the
    /// caller computes it once.
    fn can_save(&self, blocked: &Option<String>) -> bool {
        let Some(d) = &self.draft else { return false };
        d.editable && blocked.is_none() && (d.dirty() || !d.load_issues.is_empty() || d.external == ExternalState::Deleted)
    }

    fn state(&self) -> EditorState {
        match &self.draft {
            None => EditorState {
                open: None,
                name: String::new(),
                mode: Mode::Dark,
                extends: None,
                editable: false,
                dirty: false,
                can_undo: false,
                can_redo: false,
                can_save: false,
                save_blocked: None,
                preview: self.preview_on,
                external: ExternalState::None,
                overrides: 0,
            },
            Some(d) => {
                // The minimal file is built once per state (it is the costly part of a drag's publish).
                let save_blocked = self.save_blocked();
                EditorState {
                    open: Some(d.id.clone()),
                    name: d.doc.name.clone(),
                    mode: d.doc.mode,
                    extends: (!d.is_builtin()).then(|| d.doc.extends.clone()),
                    editable: d.editable,
                    dirty: d.dirty(),
                    can_undo: self.can_undo(),
                    can_redo: !self.redo.is_empty(),
                    can_save: self.can_save(&save_blocked),
                    save_blocked,
                    preview: self.preview_on,
                    external: d.external,
                    overrides: d.overrides(),
                }
            }
        }
    }

    fn issues(&self) -> Vec<Diagnostic> {
        let Some(d) = &self.draft else { return Vec::new() };
        let mut out = d.load_issues.clone();
        if let Some(e) = &d.eff {
            out.extend(e.app_issues.iter().cloned());
        }
        if d.editable {
            out.extend(self.store.preview_diagnostics().into_iter().filter(|x| x.theme == d.id));
        }
        out
    }

    // -- rows -------------------------------------------------------------------------------

    /// The worst required pair of a token.
    fn contrast_of(d: &Draft, path: &str) -> Option<(f32, bool)> {
        let e = d.eff.as_ref()?;
        e.pairs
            .iter()
            .filter(|p| p.kind != PairKind::Advisory && p.tokens.contains(&path))
            .map(|p| (p.worst, p.worst >= p.target, p.worst / p.target))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(worst, pass, _)| (worst, pass))
    }

    /// The problem of each row path: the last refused edit of the row, else the first diagnostic of the path. Built once per
    /// list of rows (the diagnostics are gathered from the store).
    fn issue_lookup(&self) -> HashMap<String, String> {
        let mut found = self.row_errors.clone();
        for i in self.issues() {
            found.entry(i.path).or_insert(i.message);
        }
        found
    }

    fn kit_row(&self, d: &Draft, e: &Effective, issues: &HashMap<String, String>, rel: &str, kind: Kind) -> TokenRow {
        let path = format!("kit.{rel}");
        let (_, heading) = kit_view(rel);
        let label = match rel.strip_prefix("glass.levels.") {
            Some(r) => r.split_once('.').map_or(r, |(_, k)| k).to_string(),
            None => rel.to_string(),
        };
        let value = get_val(&e.json, rel).map_or(EditValue::Json(Value::Null), |v| edit_value(kind, v));
        let overridden = d.editable && get_in(&d.doc.kit, rel).is_some();
        let (inherited, inherited_from) = if !d.editable {
            (value.clone(), d.builtin_name.clone().unwrap_or_default())
        } else if is_level_group_path(rel) {
            // The level's own override in the base, else the shared value (with the draft's own shared override).
            let base_level = d.base.as_ref().and_then(|b| get_val(&b.kit_merged, rel));
            match base_level {
                Some(v) => (edit_value(kind, v), d.provenance(rel).unwrap_or_default().to_string()),
                None => {
                    let mut it = rel.split('.');
                    let (group, key) = (it.nth(3).unwrap_or(""), it.next().unwrap_or(""));
                    let shared = get_val(&e.json, &format!("glass.{group}.{key}")).map_or(EditValue::Json(Value::Null), |v| edit_value(kind, v));
                    (shared, "Shared".to_string())
                }
            }
        } else {
            let v = d.base.as_ref().and_then(|b| get_val(&b.kit_merged, rel));
            (v.map_or_else(|| value.clone(), |v| edit_value(kind, v)), d.provenance(rel).unwrap_or_default().to_string())
        };
        let (min, max) = match kind {
            Kind::Length(lo, hi) | Kind::Float(lo, hi) => (lo, hi),
            Kind::Int(lo, hi) => (lo as f64, hi as f64),
            Kind::Duration(m) => (0.0, m as f64),
            _ => (0.0, 0.0),
        };
        let options = match kind {
            Kind::Enum(_) if rel == "window-backdrop" => BACKDROP_ORDER.iter().map(|s| (*s).to_string()).collect(),
            Kind::Enum(o) => o.iter().map(|s| (*s).to_string()).collect(),
            _ => Vec::new(),
        };
        TokenRow {
            label,
            heading: heading.to_string(),
            kind: match kind {
                Kind::Colour => RowKind::Colour,
                Kind::Bool => RowKind::Bool,
                Kind::Str(_) => RowKind::Text,
                Kind::Enum(_) => RowKind::Choice,
                _ => RowKind::Number,
            },
            value,
            min,
            max,
            step: step_for(kind),
            unit: unit_of(kind),
            options,
            overridden,
            inherited,
            inherited_from,
            editable: d.editable,
            issue: issues.get(&path).cloned(),
            contrast: if matches!(kind, Kind::Colour) { Self::contrast_of(d, &path) } else { None },
            path,
        }
    }

    fn app_rows(&self, d: &Draft, e: &Effective, issues: &HashMap<String, String>) -> Vec<TokenRow> {
        fn walk<'a>(v: &'a Value, prefix: &str, depth: usize, out: &mut Vec<(String, &'a Value)>) {
            let Value::Object(m) = v else { return };
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            for k in keys {
                let path = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                match &m[k] {
                    Value::Object(_) if depth + 1 < 3 => walk(&m[k], &path, depth + 1, out),
                    x => out.push((path, x)),
                }
            }
        }
        let mut leaves = Vec::new();
        walk(&e.app, "", 0, &mut leaves);
        leaves
            .into_iter()
            .map(|(rel, v)| {
                let path = format!("app.{rel}");
                let (kind, value) = match v {
                    Value::String(s) => match Rgba::parse(s) {
                        Some(c) => (RowKind::Colour, EditValue::Colour(c)),
                        None => (RowKind::Text, EditValue::Text(s.clone())),
                    },
                    Value::Number(n) => (RowKind::Number, EditValue::Number(n.as_f64().unwrap_or(0.0))),
                    Value::Bool(b) => (RowKind::Bool, EditValue::Bool(*b)),
                    other => (RowKind::ReadOnly, EditValue::Json(other.clone())),
                };
                let overridden = d.editable && get_in(&d.doc.app, &rel).is_some();
                let base_value = d.base.as_ref().and_then(|b| get_val(&b.app, &rel));
                let inherited = match (&value, base_value) {
                    (_, None) => EditValue::Json(Value::Null),
                    (EditValue::Colour(_), Some(Value::String(s))) => Rgba::parse(s).map_or_else(|| EditValue::Text(s.clone()), EditValue::Colour),
                    (_, Some(Value::String(s))) => EditValue::Text(s.clone()),
                    (_, Some(Value::Number(n))) => EditValue::Number(n.as_f64().unwrap_or(0.0)),
                    (_, Some(Value::Bool(b))) => EditValue::Bool(*b),
                    (_, Some(other)) => EditValue::Json(other.clone()),
                };
                let integer = matches!(&value, EditValue::Number(x) if x.fract() == 0.0);
                TokenRow {
                    label: rel.clone(),
                    heading: "App".to_string(),
                    kind,
                    value,
                    min: -1e9,
                    max: 1e9,
                    step: if kind == RowKind::Number && integer { 1.0 } else { 0.0 },
                    unit: "",
                    options: Vec::new(),
                    overridden,
                    inherited,
                    inherited_from: d.app_provenance(&rel).map_or_else(
                        || d.builtin_name.clone().or_else(|| d.chain.last().map(|l| l.name.clone())).unwrap_or_default(),
                        str::to_string,
                    ),
                    editable: d.editable && kind != RowKind::ReadOnly,
                    issue: issues.get(&path).cloned(),
                    contrast: None,
                    path,
                }
            })
            .collect()
    }

    fn rows(&self, view: View, filter: &str) -> Vec<TokenRow> {
        let Some(d) = &self.draft else { return Vec::new() };
        let Some(e) = &d.eff else { return Vec::new() };
        let needle = filter.trim().to_lowercase();
        let keep = |r: &TokenRow| needle.is_empty() || r.path.to_lowercase().contains(&needle);
        let issues = self.issue_lookup();
        let mut rows: Vec<TokenRow> = match view {
            View::App => self.app_rows(d, e, &issues),
            _ => {
                let mut leaves: Vec<(String, Kind)> = expanded_kit_leaves().into_iter().filter(|(rel, _)| kit_view(rel).0 == view).collect();
                if view == View::Colours {
                    let order = |rel: &str| SURFACES.iter().chain(&TEXTS).chain(&ACCENTS).position(|p| *p == rel).unwrap_or(usize::MAX);
                    leaves.sort_by_key(|(rel, _)| order(rel));
                }
                leaves.into_iter().map(|(rel, kind)| self.kit_row(d, e, &issues, &rel, kind)).collect()
            }
        };
        rows.retain(keep);
        rows
    }

    // -- JSON for the windows ---------------------------------------------------------------

    fn row_json(r: &TokenRow) -> Value {
        let (mut colour, mut number, mut flag, mut text, mut choice) = (Rgba { r: 0, g: 0, b: 0, a: 0 }, 0.0, false, String::new(), String::new());
        match &r.value {
            EditValue::Colour(c) => colour = *c,
            EditValue::Number(x) => number = *x,
            EditValue::Bool(b) => flag = *b,
            EditValue::Text(s) if r.kind == RowKind::Choice => choice = s.clone(),
            EditValue::Text(s) => text = s.clone(),
            EditValue::Json(Value::Null) => {}
            EditValue::Json(j) => text = j.to_string(),
        }
        let inherited_text = if !r.editable && r.kind != RowKind::ReadOnly || r.inherited_from.is_empty() && !r.overridden {
            if r.editable { String::new() } else { format!("Value {}", show(&r.value)) }
        } else if r.overridden {
            format!("Overridden; inherited value {} from {}", show(&r.inherited), if r.inherited_from.is_empty() { "the base" } else { &r.inherited_from })
        } else {
            format!("Inherited from {}", r.inherited_from)
        };
        let (contrast_text, contrast_fail) = match r.contrast {
            Some((x, pass)) => (ratio_text(x), !pass),
            None => (String::new(), false),
        };
        serde_json::json!({
            "path": r.path, "label": r.label, "heading": r.heading,
            "kind": match r.kind { RowKind::Colour => "colour", RowKind::Number => "number", RowKind::Bool => "bool", RowKind::Text => "text", RowKind::Choice => "choice", RowKind::ReadOnly => "read-only" },
            "colour": colour_json(colour), "number": number, "flag": flag, "text": text, "choices": r.options, "choice": choice,
            "minimum": r.min, "maximum": r.max, "step": r.step, "unit": r.unit,
            "overridden": r.overridden, "inherited-text": inherited_text, "editable": r.editable,
            "issue": r.issue.clone().unwrap_or_default(), "contrast-text": contrast_text, "contrast-fail": contrast_fail,
        })
    }

    fn current_view(&self) -> Option<View> {
        view_of_tab(&self.view.tab, &self.view.level)
    }

    fn rows_json(&self) -> Value {
        match self.current_view() {
            Some(v) => Value::Array(self.rows(v, &self.view.filter).iter().map(Self::row_json).collect()),
            None => Value::Array(Vec::new()),
        }
    }

    fn pairs_json(&self) -> Value {
        let Some(e) = self.draft.as_ref().and_then(|d| d.eff.as_ref()) else { return Value::Array(Vec::new()) };
        Value::Array(
            e.pairs
                .iter()
                .map(|p| {
                    serde_json::json!({
                        "id": p.id,
                        "group": match p.id.as_bytes()[0] { b'T' => "Text", b'G' => "Glass", b'U' => "UI", _ => "Advisory" },
                        "label": p.label, "fg": colour_json(p.fg), "bg": colour_json(p.bg),
                        "typical": ratio_text(p.typical), "worst": ratio_text(p.worst),
                        "target": if p.kind == PairKind::Advisory { String::new() } else { format!("needs {}:1", fmt_f64(f64::from(p.target))) },
                        "kind": match p.kind { PairKind::Text => "text", PairKind::Ui => "ui", PairKind::Advisory => "advisory" },
                        "pass": p.pass, "tokens": p.tokens,
                    })
                })
                .collect(),
        )
    }

    fn issues_json(&self) -> Value {
        Value::Array(
            self.issues()
                .iter()
                .map(|i| {
                    serde_json::json!({
                        "severity": i.severity.as_str(),
                        "path": i.path, "message": i.message,
                    })
                })
                .collect(),
        )
    }

    fn themes_json(&self) -> Value {
        let selected = self.store.selected();
        let open = self.draft.as_ref().map(|d| (d.id.clone(), d.dirty()));
        self.listed_dirty.set(open.as_ref().is_some_and(|(_, dirty)| *dirty));
        Value::Array(
            self.store
                .themes()
                .iter()
                .map(|t| {
                    let status = match t.status {
                        ThemeStatus::Ok => String::new(),
                        ThemeStatus::Warnings(n) => format!("{n} warning{}", if n == 1 { "" } else { "s" }),
                        ThemeStatus::Broken(_) => "Broken".to_string(),
                    };
                    serde_json::json!({
                        "id": t.id.as_str(), "name": t.name, "builtin": t.id.is_builtin(), "status": status,
                        "broken": matches!(t.status, ThemeStatus::Broken(_)),
                        "open": open.as_ref().is_some_and(|(id, _)| *id == t.id),
                        "selected": t.id == selected,
                        "dirty": open.as_ref().is_some_and(|(id, dirty)| *id == t.id && *dirty),
                    })
                })
                .collect(),
        )
    }

    /// The themes the draft may extend: usable, not itself, not built on it, and not too deep.
    fn extends_json(&self) -> Value {
        let Some(d) = &self.draft else { return Value::Array(Vec::new()) };
        let below: Vec<ThemeId> = self.store.dependants(&d.id, false);
        Value::Array(
            self.store
                .themes()
                .iter()
                .filter(|t| !matches!(t.status, ThemeStatus::Broken(_)) && t.id != d.id && !below.contains(&t.id))
                .filter(|t| self.store.depth_of(&t.id).is_some_and(|depth| depth < MAX_EXTENDS_DEPTH))
                .map(|t| serde_json::json!({ "value": t.id.as_str(), "label": t.name, "disabled": false, "reason": "" }))
                .collect(),
        )
    }

    /// The draft's own colours for the preset grid of the colour fields.
    fn presets_json(&self) -> Value {
        let Some(e) = self.draft.as_ref().and_then(|d| d.eff.as_ref()) else { return Value::Array(Vec::new()) };
        let k = &e.kit;
        let list = [
            k.accent, k.system_red, k.system_orange, k.label, k.label_secondary, k.label_tertiary, k.label_on_glass,
            k.label_secondary_on_glass, k.on_accent, k.on_system_red, k.window_background, k.border,
        ];
        Value::Array(list.into_iter().map(colour_json).collect())
    }

    /// The line above the glass rows: what the legibility floor does to the tint of the shown level, or what the page
    /// floor does for the window material.
    fn floor_text(&self) -> String {
        let Some(d) = &self.draft else { return String::new() };
        let Some(e) = &d.eff else { return String::new() };
        if self.view.tab != "glass" {
            return String::new();
        }
        let mut kit = e.kit.clone();
        if let Some(m) = self.store.effective_backdrop() {
            kit.window_backdrop = m;
        }
        let r = resolve_with(&kit, d.doc.mode, &SystemOverrides::default(), GlassQuality::Full);
        let a = |x: u8| f64::from(x) / 255.0;
        match self.view.level.as_str() {
            "regular" | "thick" => {
                let l = r.legibility.iter().find(|l| l.level == self.view.level);
                let mode = if kit.glass.legibility.mode == super::tokens::LegibilityMode::Enforce { "enforce" } else { "warn" };
                match l {
                    None => String::new(),
                    Some(l) if !l.reachable => "No tint alpha keeps text readable over the legibility backdrop.".to_string(),
                    Some(l) if l.raised => format!("Tint alpha {:.2} is raised to {:.2} to keep text readable ({mode}).", a(l.tint_alpha), a(l.floor_alpha)),
                    Some(l) if l.tint_alpha < l.floor_alpha => {
                        format!("Tint alpha {:.2} is below the {:.2} that keeps text readable ({mode}).", a(l.tint_alpha), a(l.floor_alpha))
                    }
                    Some(l) => format!("Tint alpha {:.2} meets the readability floor of {:.2}.", a(l.tint_alpha), a(l.floor_alpha)),
                }
            }
            "shared" => match r.page.material {
                WindowBackdrop::None => "No window material: the page is drawn opaque.".to_string(),
                WindowBackdrop::Acrylic if r.page.raised => format!(
                    "Page alpha {:.2} is raised to {:.2} so text stays readable over Acrylic (enforce).",
                    a(r.page.bg_alpha),
                    a(r.page.floor_alpha)
                ),
                WindowBackdrop::Acrylic if r.page.bg_alpha < r.page.floor_alpha => format!(
                    "Page alpha {:.2} is below the {:.2} that keeps text readable over Acrylic (warn).",
                    a(r.page.bg_alpha),
                    a(r.page.floor_alpha)
                ),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    fn banner(&self) -> (String, &'static str) {
        if let Some((tone, text)) = &self.notice {
            return (text.clone(), tone);
        }
        let Some(d) = &self.draft else { return (String::new(), "") };
        match d.external {
            ExternalState::Deleted => return (format!("{} was deleted on disk.", d.doc.name), "warn"),
            ExternalState::ChangedWhileDirty => return (format!("{} changed on disk.", d.doc.name), "warn"),
            ExternalState::None => {}
        }
        if d.is_builtin() {
            return ("Built-in themes cannot be changed. Duplicate it to make your own.".to_string(), "info");
        }
        if let Some(why) = &d.broken {
            return (format!("This file cannot be read: {why}"), "error");
        }
        if !d.editable {
            return ("This theme has no file, so it cannot be changed.".to_string(), "info");
        }
        // A note (the store counts such a theme as healthy: a version 1 file) is not a problem.
        let n = d.load_issues.iter().filter(|i| i.severity != Severity::Info).count();
        if n > 0 {
            return (
                format!(
                    "This file has {n} problem{}. Saving rewrites it without them: unknown keys are removed and values are clamped.",
                    if n == 1 { "" } else { "s" }
                ),
                "warn",
            );
        }
        if !d.load_issues.is_empty() {
            return ("This file uses schema-version 1 names; saving rewrites it as version 2.".to_string(), "info");
        }
        (String::new(), "")
    }

    /// The banner is about the file itself (it cannot be read, or it has problems that a save would remove): it offers "Open
    /// the file in its folder" (`reveal-file`). Not for a notice, a change on disk, a built-in or a theme without a file.
    fn banner_is_about_file(&self) -> bool {
        let Some(d) = &self.draft else { return false };
        self.notice.is_none()
            && d.external == ExternalState::None
            && !d.is_builtin()
            && d.file.is_some()
            && (d.broken.is_some() || (d.editable && !d.load_issues.is_empty()))
    }

    fn dialog_json(&self) -> (&'static str, String) {
        match &self.dialog {
            None => ("", String::new()),
            Some(Dialog::Unsaved(_)) => {
                let name = self.draft.as_ref().map(|d| d.doc.name.clone()).unwrap_or_default();
                ("unsaved", format!("Save changes to {name}?"))
            }
            Some(Dialog::Delete(id)) => {
                let name = self.store.themes().iter().find(|t| &t.id == id).map_or_else(|| id.to_string(), |t| t.name.clone());
                let below: Vec<String> = self
                    .store
                    .dependants(id, false)
                    .iter()
                    .filter_map(|b| self.store.themes().into_iter().find(|t| &t.id == b).map(|t| t.name))
                    .collect();
                let mut text = format!("Delete {name}? The file is removed and this cannot be undone.");
                if !below.is_empty() {
                    text.push_str(&format!(" These themes extend it and will break: {}.", below.join(", ")));
                }
                ("delete", text)
            }
        }
    }

    fn state_json(&self) -> Value {
        let s = self.state();
        let (banner, tone) = self.banner();
        let (dialog, dialog_text) = self.dialog_json();
        // Slint cannot count over a model: the Check tab's label and the App tab's presence come as numbers (WP4).
        let eff = self.draft.as_ref().and_then(|d| d.eff.as_ref());
        let fails = eff.map_or(0, |e| e.pairs.iter().filter(|p| !p.pass && p.kind != PairKind::Advisory).count());
        let has_app = eff.is_some_and(|e| e.app.as_object().is_some_and(|m| !m.is_empty()));
        serde_json::json!({
            "open": s.open.as_ref().map(|i| i.as_str().to_string()).unwrap_or_default(),
            "name": s.name, "dark": s.mode == Mode::Dark,
            "extends": s.extends.as_ref().map(|i| i.as_str().to_string()).unwrap_or_default(),
            "editable": s.editable, "dirty": s.dirty, "can-undo": s.can_undo, "can-redo": s.can_redo,
            "can-save": s.can_save, "save-blocked": s.save_blocked.unwrap_or_default(), "preview": s.preview,
            "external": match s.external { ExternalState::None => "none", ExternalState::ChangedWhileDirty => "changed", ExternalState::Deleted => "deleted" },
            "overrides": s.overrides, "banner": banner, "banner-tone": tone,
            "dialog": dialog, "dialog-text": dialog_text,
            "announce": self.announce, "announce-seq": self.announce_seq, "floor-text": self.floor_text(),
            "fails": fails, "has-app": has_app,
            "has-file": self.draft.as_ref().is_some_and(|d| d.file.is_some()), "banner-file": self.banner_is_about_file(),
        })
    }

    fn view_json(&self) -> Value {
        serde_json::json!({ "tab": self.view.tab, "level": self.view.level, "filter": self.view.filter })
    }

    fn part_json(&self, bit: u32) -> (EditorPart, Value) {
        match bit {
            P_THEMES => (EditorPart::Themes, self.themes_json()),
            P_ROWS => (EditorPart::Rows, self.rows_json()),
            P_PAIRS => (EditorPart::Pairs, self.pairs_json()),
            P_ISSUES => (EditorPart::Issues, self.issues_json()),
            P_STATE => (EditorPart::State, self.state_json()),
            P_EXTENDS => (EditorPart::ExtendsOptions, self.extends_json()),
            P_PRESETS => (EditorPart::Presets, self.presets_json()),
            _ => (EditorPart::View, self.view_json()),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The editor.
// ---------------------------------------------------------------------------------------------

fn no_draft() -> EditError {
    EditError::Unknown(ThemeId::user(""))
}

/// The hash the store keeps of a file's text (`DocView::hash`, `UserFile::hash`).
fn text_hash(text: &str) -> u64 {
    UserFile::new("", None, Ok(text.to_string())).hash
}

/// A dependant of a renamed theme: the file, and its text before and after the `extends` moved.
struct Rewrite {
    path: PathBuf,
    stem: String,
    before: String,
    after: String,
}

impl ThemeEditor {
    /// An editor for the store's user theme folder, with the live preview on. `Err(NoUserDir)` without
    /// `UserDir::AppData` or `UserDir::Custom`. The editor listens to the store (the theme list, files that change on disk).
    pub fn new(store: &ThemeStore) -> Result<ThemeEditor, EditError> {
        let dir = store.user_dir().ok_or(EditError::NoUserDir)?;
        let inner = Rc::new(RefCell::new(EditorInner {
            store: store.clone(),
            dir,
            draft: None,
            undo: Vec::new(),
            redo: Vec::new(),
            gesture: None,
            preview_on: true,
            preview_live: false,
            preview_pending: false,
            ending: false,
            listeners: Vec::new(),
            targets: Vec::new(),
            view: ViewState { tab: "colours".to_string(), level: "shared".to_string(), filter: String::new() },
            dialog: None,
            notice: None,
            row_errors: HashMap::new(),
            announce: String::new(),
            announce_seq: 0,
            skew: Duration::ZERO,
            store_listener: None,
            listed_dirty: std::cell::Cell::new(false),
        }));
        let weak = Rc::downgrade(&inner);
        let listener = store.add_listener(move |ev| {
            if let Some(rc) = weak.upgrade() {
                ThemeEditor(rc).on_store_event(ev);
            }
        });
        inner.borrow_mut().store_listener = Some(listener);
        Ok(ThemeEditor(inner))
    }

    /// Connect a window (thin generic: boxes a weak handle). Several windows may be attached (the gallery's compare
    /// window). The window shows the current state at once, and its callbacks come back to this editor.
    pub fn attach<T: EditorTarget + slint::ComponentHandle + 'static>(&self, ui: &T) {
        let weak = ui.as_weak();
        let for_wire = weak.clone();
        self.attach_with(
            move |part, v| match weak.upgrade() {
                Some(ui) => {
                    ui.editor_set(part, v);
                    true
                }
                None => false,
            },
            move |actions| {
                if let Some(ui) = for_wire.upgrade() {
                    ui.editor_wire(actions);
                }
            },
        );
    }

    /// [`attach`](Self::attach) without the trait: `set` writes one part into the window (and returns `false` once the
    /// window is gone, which detaches it); `wire` routes the window's callbacks to the actions it is given (they hold the
    /// editor weakly).
    pub fn attach_with(&self, set: impl Fn(EditorPart, &Value) -> bool + 'static, wire: impl FnOnce(Rc<dyn EditorActions>)) {
        let set: Setter = Rc::new(set);
        let parts: Vec<(EditorPart, Value)> = {
            let mut st = self.0.borrow_mut();
            st.targets.push(set.clone());
            (0..8).map(|b| st.part_json(1 << b)).collect()
        };
        for (p, v) in &parts {
            set(*p, v);
        }
        wire(Rc::new(Actions(Rc::downgrade(&self.0))));
    }

    fn store(&self) -> ThemeStore {
        self.0.borrow().store.clone()
    }

    fn emit(&self, ev: &EditorEvent) {
        let listeners = self.0.borrow().listeners.clone();
        for l in listeners {
            if let Ok(mut f) = l.try_borrow_mut() {
                f(ev);
            }
        }
    }

    /// Watch the events of the editor.
    pub fn on_event(&self, f: impl FnMut(&EditorEvent) + 'static) {
        let l: Listener = Rc::new(RefCell::new(Box::new(f)));
        self.0.borrow_mut().listeners.push(l);
    }

    /// Write the given parts into every attached window.
    fn publish(&self, parts: u32) {
        let (jobs, targets) = {
            let st = self.0.borrow();
            let jobs: Vec<(EditorPart, Value)> = (0..8).filter(|b| parts & (1 << b) != 0).map(|b| st.part_json(1 << b)).collect();
            (jobs, st.targets.clone())
        };
        let alive: Vec<bool> = targets.iter().map(|t| jobs.iter().fold(true, |ok, (p, v)| t(*p, v) && ok)).collect();
        if alive.contains(&false) {
            let mut st = self.0.borrow_mut();
            let mut keep = alive.iter();
            st.targets.retain(|_| keep.next().copied().unwrap_or(true));
        }
    }

    fn say(&self, text: impl Into<String>) {
        self.0.borrow_mut().say(text);
    }

    /// Show an error: the banner, the announcement, and for a refused value the row.
    fn fail(&self, e: &EditError) {
        {
            let mut st = self.0.borrow_mut();
            match e {
                EditError::BadValue { path, message } => {
                    st.row_errors.insert(path.clone(), message.clone());
                }
                // The banner of the changed file (Reload, Keep mine) is the answer; a notice would hide it.
                EditError::ChangedOnDisk => {}
                other => st.notice = Some(("error", other.to_string())),
            }
            st.say(e.to_string());
        }
        self.publish(P_STATE | P_ROWS);
    }

    // -- the live preview -------------------------------------------------------------------

    /// Push the draft to the store now (or end the preview when there is nothing to show or it is off).
    fn flush_preview(&self) {
        let (store, preview, live) = {
            let mut st = self.0.borrow_mut();
            st.preview_pending = false;
            let p = if st.preview_on { st.draft.as_ref().and_then(Draft::preview) } else { None };
            (st.store.clone(), p, st.preview_live)
        };
        match preview {
            Some(p) => {
                let r = store.set_preview(Some(p));
                let mut st = self.0.borrow_mut();
                st.preview_live = r.is_ok();
                if let Err(e) = r {
                    st.notice = Some(("error", format!("The preview could not be applied: {e}")));
                }
            }
            None if live => {
                self.0.borrow_mut().ending = true;
                let _ = store.set_preview(None);
                let mut st = self.0.borrow_mut();
                st.ending = false;
                st.preview_live = false;
            }
            None => {}
        }
    }

    /// Live edits are coalesced: at most one compose and apply per event-loop turn (§6.6).
    fn schedule_preview(&self) {
        {
            let mut st = self.0.borrow_mut();
            if !st.preview_on || st.preview_pending {
                return;
            }
            st.preview_pending = true;
        }
        let weak = Rc::downgrade(&self.0);
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(rc) = weak.upgrade() {
                let ed = ThemeEditor(rc);
                let pending = ed.0.borrow().preview_pending;
                if pending {
                    ed.flush_preview();
                }
            }
        });
    }

    /// What follows an edit: the rows and the state, and the preview (at once for a finished change).
    fn after_edit(&self, phase: EditPhase) {
        match phase {
            EditPhase::Live => self.schedule_preview(),
            EditPhase::Commit => self.flush_preview(),
        }
        // A drag changes the theme list only when the open theme's "unsaved" mark flips: no republish of the list otherwise.
        let mark_flipped = {
            let st = self.0.borrow();
            st.draft.as_ref().is_some_and(Draft::dirty) != st.listed_dirty.get()
        };
        let themes = if phase == EditPhase::Commit || mark_flipped { P_THEMES } else { 0 };
        self.publish(P_ROWS | P_PAIRS | P_ISSUES | P_STATE | P_PRESETS | themes);
    }

    /// Switch the preview on or off.
    pub fn set_preview(&self, on: bool) {
        self.0.borrow_mut().preview_on = on;
        self.flush_preview();
        self.publish(P_STATE);
    }

    // -- the store's events -----------------------------------------------------------------

    fn on_store_event(&self, ev: &ThemeEvent) {
        match ev {
            ThemeEvent::ListChanged => {
                self.check_external();
                if self.refresh_base() {
                    self.publish(P_ALL);
                } else {
                    self.publish(P_THEMES | P_ISSUES | P_STATE | P_EXTENDS | P_ROWS);
                }
            }
            ThemeEvent::Applied { .. } => {
                // The store's preview slot was cleared by someone's selection: the preview is over.
                let ended = {
                    let mut st = self.0.borrow_mut();
                    let ended = st.preview_live && !st.ending;
                    if ended {
                        st.preview_live = false;
                        st.preview_on = false;
                    }
                    ended
                };
                if ended {
                    self.say("Live preview ended: another theme was selected");
                }
                self.publish(P_THEMES | P_STATE);
            }
            ThemeEvent::Fallback { .. } => self.publish(P_THEMES | P_STATE),
            _ => {}
        }
    }

    /// The theme the open draft extends (or one further down its chain) may have changed on disk: read the base again and keep
    /// the overlay on top of it, so the rows, the contrast and the preview show what a save would give. `true` when the base
    /// is not what it was. A base that broke is kept as it was (as an undo does).
    fn refresh_base(&self) -> bool {
        let store = self.store();
        let changed = {
            let mut st = self.0.borrow_mut();
            let Some(d) = st.draft.as_mut().filter(|d| d.editable && d.broken.is_none()) else { return false };
            let Some(old) = d.base.clone() else { return false };
            if d.load_base(&store).is_err() {
                return false; // `load_base` changes nothing when it fails
            }
            let moved = d.base.as_ref().is_some_and(|b| {
                b.kit_merged != old.kit_merged || b.app != old.app || b.root != old.root || b.chain != old.chain
            });
            if moved {
                d.recompute(&store);
            }
            moved
        };
        if changed {
            self.flush_preview();
        }
        changed
    }

    /// Compare the open file with what the store holds (after a `ListChanged`): §7.3.
    fn check_external(&self) {
        let (id, stem, loaded, ext, dirty, store) = {
            let st = self.0.borrow();
            let Some(d) = &st.draft else { return };
            if !d.editable || d.file.is_none() {
                return;
            }
            (d.id.clone(), d.id.stem().to_string(), d.loaded_hash, d.external, d.dirty(), st.store.clone())
        };
        let now = store.source_hash(&stem);
        match now {
            None if loaded.is_none() => {}
            None => {
                if ext != ExternalState::Deleted {
                    {
                        let mut st = self.0.borrow_mut();
                        if let Some(d) = st.draft.as_mut() {
                            d.external = ExternalState::Deleted;
                        }
                        let name = st.draft.as_ref().map(|d| d.doc.name.clone()).unwrap_or_default();
                        st.say(format!("{name} was deleted on disk"));
                    }
                    self.emit(&EditorEvent::ExternalChange(id));
                }
            }
            Some(h) if Some(h) == loaded => {
                if ext == ExternalState::Deleted
                    && let Some(d) = self.0.borrow_mut().draft.as_mut()
                {
                    d.external = ExternalState::None;
                }
            }
            Some(_) if !dirty => {
                if let Ok(draft) = self.load_draft(&id) {
                    let name = draft.doc.name.clone();
                    self.install_draft(draft);
                    self.say(format!("{name} was changed on disk and reloaded"));
                    self.publish(P_STATE);
                    self.emit(&EditorEvent::Reloaded(id));
                }
            }
            Some(_) => {
                if ext != ExternalState::ChangedWhileDirty {
                    if let Some(d) = self.0.borrow_mut().draft.as_mut() {
                        d.external = ExternalState::ChangedWhileDirty;
                    }
                    self.emit(&EditorEvent::ExternalChange(id));
                }
            }
        }
    }

    /// Keep the draft after the file changed (or went away) on disk: the next save overwrites it. The file is read as it is
    /// now (a save that was refused for a change the watcher had not reported yet has seen a newer file than the store has),
    /// so the save that follows is the user's decision about exactly that file.
    pub fn keep_mine(&self) {
        let store = self.store();
        {
            let mut st = self.0.borrow_mut();
            let Some(d) = st.draft.as_mut() else { return };
            d.loaded_hash = match d.file.as_deref().map(files::read_file) {
                Some(Ok(text)) => Some(text_hash(&text)),
                Some(Err(files::ReadError::Gone)) => None,
                _ => store.source_hash(d.id.stem()),
            };
            d.external = ExternalState::None;
        }
        self.publish(P_STATE);
    }

    // -- opening ----------------------------------------------------------------------------

    /// Read a theme into a draft (no state of the editor changes).
    fn load_draft(&self, id: &ThemeId) -> Result<Draft, EditError> {
        let store = self.store();
        let info = store.themes().into_iter().find(|t| &t.id == id).ok_or_else(|| EditError::Unknown(id.clone()))?;
        let default_base = ThemeId::builtin(if info.mode == Mode::Dark { "liquid-dark" } else { "liquid-light" });
        let issues = store.diagnostics(id);
        let blank = |name: String, mode: Mode, extends: ThemeId| ThemeDoc { name, mode, extends, kit: Map::new(), app: Map::new() };
        let broken = |why: String, file: Option<PathBuf>| Draft {
            id: id.clone(),
            editable: false,
            broken: Some(why),
            file,
            loaded_hash: None,
            saved: blank(info.name.clone(), info.mode, default_base.clone()),
            doc: blank(info.name.clone(), info.mode, default_base.clone()),
            base: None,
            base_data: None,
            chain: Vec::new(),
            builtin_name: None,
            load_issues: issues.clone(),
            external: ExternalState::None,
            eff: None,
        };
        let path = match &info.origin {
            Origin::User(p) => Some(p.clone()),
            _ => None,
        };
        if let ThemeStatus::Broken(_) = info.status {
            let why = issues.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.clone()).collect::<Vec<_>>().join("; ");
            let mut d = broken(why, path);
            d.loaded_hash = store.source_hash(id.stem());
            return Ok(d);
        }
        let Some(doc) = store.doc_of(id) else {
            return Ok(broken("the file could not be read".to_string(), path));
        };
        let theme_doc = ThemeDoc {
            name: doc.name.clone(),
            mode: doc.mode,
            extends: doc.extends.clone().unwrap_or_else(|| id.clone()),
            kit: doc.kit.clone(),
            app: doc.app.clone(),
        };
        let mut d = Draft {
            id: id.clone(),
            editable: path.is_some() && !id.is_builtin(),
            broken: None,
            file: path,
            loaded_hash: (!id.is_builtin()).then_some(doc.hash),
            saved: theme_doc.clone(),
            doc: theme_doc,
            base: None,
            base_data: None,
            chain: Vec::new(),
            builtin_name: id.is_builtin().then(|| doc.name.clone()),
            load_issues: issues,
            external: ExternalState::None,
            eff: None,
        };
        if !id.is_builtin() {
            d.load_base(&store).map_err(|_| EditError::Broken(d.doc.extends.clone()))?;
        }
        d.recompute(&store);
        Ok(d)
    }

    /// Make `draft` the open one: the stacks and the dialog are cleared, the preview follows, the windows are told.
    fn install_draft(&self, draft: Draft) {
        {
            let mut st = self.0.borrow_mut();
            st.gesture = None;
            st.undo.clear();
            st.redo.clear();
            st.dialog = None;
            st.notice = None;
            st.row_errors.clear();
            st.draft = Some(draft);
        }
        self.flush_preview();
        self.publish(P_ALL);
    }

    /// Open a theme as a draft. It does not change the app's selection. With the preview on, the windows show it.
    pub fn open(&self, id: &ThemeId) -> Result<(), EditError> {
        let draft = self.load_draft(id)?;
        let name = draft.doc.name.clone();
        self.install_draft(draft);
        self.say(format!("Opened {name}"));
        self.publish(P_STATE);
        self.emit(&EditorEvent::Opened(id.clone()));
        Ok(())
    }

    /// Drop the draft (no question) and end the preview.
    pub fn close(&self) {
        {
            let mut st = self.0.borrow_mut();
            st.draft = None;
            st.gesture = None;
            st.undo.clear();
            st.redo.clear();
            st.dialog = None;
            st.notice = None;
            st.row_errors.clear();
        }
        self.flush_preview();
        self.publish(P_ALL);
    }

    /// Reload the file and drop the draft's changes (both stacks are cleared).
    pub fn revert(&self) -> Result<(), EditError> {
        let id = self.0.borrow().draft.as_ref().map(|d| d.id.clone()).ok_or_else(no_draft)?;
        let draft = self.load_draft(&id)?;
        self.install_draft(draft);
        self.say("Reverted to the file");
        self.publish(P_STATE);
        Ok(())
    }

    /// Close the draft, asking first when it has unsaved changes: the Unsaved dialog is shown, and `done(true)` runs
    /// once the draft was closed (saved or discarded), `done(false)` when the user cancelled.
    pub fn request_close(&self, done: impl FnOnce(bool) + 'static) {
        let dirty = self.0.borrow().draft.as_ref().is_some_and(Draft::dirty);
        if dirty {
            self.0.borrow_mut().dialog = Some(Dialog::Unsaved(Some(Pending::Close(Box::new(done)))));
            self.publish(P_STATE);
        } else {
            self.close();
            done(true);
        }
    }

    // -- duplicate, delete, use --------------------------------------------------------------

    /// A copy of a theme as a new file, opened as the draft (§6.3): a built-in gives `{name "X copy", mode, extends}`; a
    /// user theme gives the same overrides. The selection does not change.
    pub fn duplicate(&self, id: &ThemeId) -> Result<ThemeId, EditError> {
        let (store, dir) = {
            let st = self.0.borrow();
            (st.store.clone(), st.dir.clone())
        };
        let info = store.themes().into_iter().find(|t| &t.id == id).ok_or_else(|| EditError::Unknown(id.clone()))?;
        if matches!(info.status, ThemeStatus::Broken(_)) {
            return Err(EditError::Broken(id.clone()));
        }
        if files::count_theme_files(&dir) >= files::MAX_FILES {
            return Err(EditError::FolderFull);
        }
        let doc = store.doc_of(id).ok_or_else(|| EditError::Broken(id.clone()))?;
        let names: Vec<String> = store.themes().iter().map(|t| t.name.to_lowercase()).collect();
        let name = (1..)
            .map(|n| {
                let suffix = if n == 1 { " copy".to_string() } else { format!(" copy {n}") };
                let base: String = doc.name.chars().take(MAX_NAME - suffix.chars().count()).collect();
                format!("{base}{suffix}")
            })
            .find(|n| !names.contains(&n.to_lowercase()))
            .unwrap_or_else(|| format!("{} copy", doc.name));
        let theme = ThemeDoc {
            name: name.clone(),
            mode: doc.mode,
            extends: doc.extends.clone().unwrap_or_else(|| id.clone()),
            kit: if id.is_builtin() { Map::new() } else { doc.kit.clone() },
            app: if id.is_builtin() { Map::new() } else { doc.app.clone() },
        };
        let stem = unique_stem(&dir, &slug(&name), &|s| store.source_hash(s).is_some())?;
        let text = write_theme(&theme);
        if text.len() as u64 > files::MAX_FILE_BYTES {
            return Err(EditError::TooBig(text.len()));
        }
        let _ = files::ensure_dir(&dir);
        let path = files::theme_file(&dir, &stem);
        files::write_atomic(&path, &text)?;
        store.write_through(vec![UserFile::new(stem.clone(), Some(path), Ok(text))], Vec::new(), None);
        let new_id = ThemeId::user(&stem);
        let draft = self.load_draft(&new_id)?;
        self.install_draft(draft);
        self.say(format!("Duplicated as {name}"));
        self.publish(P_STATE);
        self.emit(&EditorEvent::Duplicated(new_id.clone()));
        Ok(new_id)
    }

    /// Delete a user theme and its file, permanently (the UI asks first). When it is the selection, its base is selected
    /// first (persisted as any selection), so no `Fallback` is sent. Themes that extend it become Broken. Built-ins:
    /// `ReadOnly`.
    pub fn delete(&self, id: &ThemeId) -> Result<(), EditError> {
        if id.is_builtin() {
            return Err(EditError::ReadOnly);
        }
        let (store, dir) = {
            let st = self.0.borrow();
            (st.store.clone(), st.dir.clone())
        };
        let info = store.themes().into_iter().find(|t| &t.id == id).ok_or_else(|| EditError::Unknown(id.clone()))?;
        let Origin::User(path) = &info.origin else { return Err(EditError::ReadOnly) };
        if path.parent() != Some(dir.as_path()) {
            return Err(EditError::NotATheme(path.display().to_string()));
        }
        let was_selected = store.selected() == *id;
        if was_selected {
            let default_base = ThemeId::builtin(if info.mode == Mode::Dark { "liquid-dark" } else { "liquid-light" });
            let base = store.doc_of(id).and_then(|d| d.extends).filter(|b| store.base_view(b).is_ok()).unwrap_or(default_base);
            self.select_own(&base).map_err(|e| match e {
                SelectError::Unknown(i) => EditError::Unknown(i),
                SelectError::Broken(i) => EditError::Broken(i),
                SelectError::Apply(a) => EditError::Io(a.to_string()),
            })?;
        }
        // The file goes before the draft closes: when it cannot be removed (another program holds it) nothing has changed
        // for the user, so the selection is put back.
        if let Err(e) = files::remove_file(path) {
            if was_selected {
                let _ = self.select_own(id);
                self.publish(P_THEMES | P_STATE);
            }
            return Err(e.into());
        }
        let open = self.0.borrow().draft.as_ref().is_some_and(|d| &d.id == id);
        if open {
            self.close();
        }
        store.write_through(Vec::new(), vec![id.stem().to_string()], None);
        self.say(format!("Deleted {}", info.name));
        self.emit(&EditorEvent::Deleted(id.clone()));
        self.publish(P_ALL);
        Ok(())
    }

    /// Select the open theme for the whole app (persisted as any selection). The store clears its preview slot for an
    /// explicit selection; the editor pushes the draft again when the switch is on (the user turned Live preview off
    /// themselves, or not at all).
    pub fn use_theme(&self) -> Result<(), SelectError> {
        let id = self.0.borrow().draft.as_ref().map(|d| d.id.clone());
        let id = id.unwrap_or_else(|| ThemeId::user(""));
        self.select_own(&id)
    }

    /// The editor's own `store.select`: the `Applied` it causes is not somebody else's selection, so the switch stays as
    /// it is. The store clears its preview slot on success, and the editor shows the draft again when the switch is on.
    fn select_own(&self, id: &ThemeId) -> Result<(), SelectError> {
        let store = self.store();
        self.0.borrow_mut().ending = true;
        let r = store.select(id);
        {
            let mut st = self.0.borrow_mut();
            st.ending = false;
            if r.is_ok() {
                st.preview_live = false;
            }
        }
        if r.is_ok() {
            self.flush_preview();
        }
        r
    }

    // -- editing ----------------------------------------------------------------------------

    /// Set a token. `path` is a row path: `kit.accent`, `app.stripe-a`. A value equal to what the theme inherits is a reset
    /// (the override is removed). A `Live` value is previewed (coalesced) and is not an undo step until its `Commit`.
    pub fn set(&self, path: &str, value: EditValue, phase: EditPhase) -> Result<(), EditError> {
        let result = {
            let mut st = self.0.borrow_mut();
            st.set_value(path, &value, phase)
        };
        match result {
            Ok(()) => {
                self.0.borrow_mut().row_errors.remove(path);
                self.after_edit(phase);
                Ok(())
            }
            Err(e) => {
                self.fail(&e);
                Err(e)
            }
        }
    }

    /// Remove the override of one token (a step of its own).
    pub fn reset(&self, path: &str) -> Result<(), EditError> {
        let r = self.0.borrow_mut().reset_paths(&[path.to_string()], &format!("Reset {}", path.trim_start_matches("kit.").trim_start_matches("app.")));
        match r {
            Ok(changed) => {
                if changed {
                    self.0.borrow_mut().row_errors.remove(path);
                    self.after_edit(EditPhase::Commit);
                }
                Ok(())
            }
            Err(e) => {
                self.fail(&e);
                Err(e)
            }
        }
    }

    /// Remove every override of a tab (or glass level) in one undo step.
    pub fn reset_view(&self, view: View) {
        let r = {
            let mut st = self.0.borrow_mut();
            let paths: Vec<String> = match &st.draft {
                None => Vec::new(),
                Some(d) if view == View::App => leaf_paths(&d.doc.app).into_iter().map(|p| format!("app.{p}")).collect(),
                Some(d) => leaf_paths(&d.doc.kit).into_iter().filter(|p| kit_view(p).0 == view).map(|p| format!("kit.{p}")).collect(),
            };
            let n = paths.len();
            st.reset_paths(&paths, "Reset group").map(|c| (c, n))
        };
        match r {
            Ok((true, n)) => {
                self.say(format!("Reset {n} value{}", if n == 1 { "" } else { "s" }));
                self.after_edit(EditPhase::Commit);
            }
            Ok(_) => {}
            Err(e) => self.fail(&e),
        }
    }

    /// Edit the name, the mode or what the theme extends (undoable). A name that is empty, too long or taken is refused.
    pub fn set_meta(&self, m: MetaEdit) -> Result<(), EditError> {
        let store = self.store();
        let result = {
            let mut st = self.0.borrow_mut();
            st.meta_edit(&m, &store)
        };
        match result {
            Ok(()) => {
                self.after_edit(EditPhase::Commit);
                Ok(())
            }
            Err(e) => {
                self.fail(&e);
                Err(e)
            }
        }
    }

    /// Undo the last step. `false` when there is none.
    pub fn undo(&self) -> bool {
        self.step_through(true)
    }

    /// Redo the last undone step. `false` when there is none.
    pub fn redo(&self) -> bool {
        self.step_through(false)
    }

    fn step_through(&self, undo: bool) -> bool {
        let store = self.store();
        let label = {
            let mut st = self.0.borrow_mut();
            st.flush_gesture();
            let Some(step) = (if undo { st.undo.pop() } else { st.redo.pop() }) else { return false };
            let Some(mut d) = st.draft.take() else { return false };
            if undo {
                step.changes.iter().rev().for_each(|c| d.apply(c, false, &store));
            } else {
                step.changes.iter().for_each(|c| d.apply(c, true, &store));
            }
            d.recompute(&store);
            st.draft = Some(d);
            let label = step.label.clone();
            let mut step = step;
            step.mergeable = false;
            if undo { st.redo.push(step) } else { st.undo.push(step) }
            label
        };
        self.say(format!("{}: {label}", if undo { "Undo" } else { "Redo" }));
        self.after_edit(EditPhase::Commit);
        true
    }

    // -- saving -----------------------------------------------------------------------------

    /// Write the draft: minimal JSON (§7.1), atomic (§7.2), handed to the store at once (§7.3). When the name changed, the
    /// file is renamed too and the `extends` of the themes that extend it follow (§7.5); the selection follows without a
    /// `Fallback`.
    pub fn save(&self) -> Result<(), EditError> {
        self.0.borrow_mut().flush_gesture();
        let result = self.save_inner();
        if let Err(e) = &result {
            self.fail(e);
        }
        result
    }

    fn save_inner(&self) -> Result<(), EditError> {
        let (store, dir, d, doc, loaded_hash, external) = {
            let st = self.0.borrow();
            let d = st.draft.as_ref().ok_or_else(no_draft)?;
            if d.is_builtin() || !d.editable {
                return Err(if d.broken.is_some() { EditError::Broken(d.id.clone()) } else { EditError::ReadOnly });
            }
            if let Some(e) = st.check_name(d, &d.doc.name).err() {
                return Err(e);
            }
            (st.store.clone(), st.dir.clone(), (d.id.clone(), d.file.clone()), st.minimal_doc(d), d.loaded_hash, d.external)
        };
        let (id, file) = d;
        let text = write_theme(&doc);
        if text.len() as u64 > files::MAX_FILE_BYTES {
            return Err(EditError::TooBig(text.len()));
        }
        let old_stem = id.stem().to_string();
        let old_path = file.unwrap_or_else(|| files::theme_file(&dir, &old_stem));
        if old_path.parent() != Some(dir.as_path()) {
            return Err(EditError::NotATheme(old_path.display().to_string()));
        }
        // §7.3: the file must still be the one the draft was loaded from. Another program may have written it since, and
        // the watcher may not have said so yet (or theme-watch is off): a save never overwrites what it has not seen.
        let disk = files::read_file(&old_path);
        let changed = match (&disk, loaded_hash) {
            (Err(files::ReadError::Busy), _) => return Err(EditError::Busy),
            _ if external == ExternalState::ChangedWhileDirty => true,
            (_, None) | (Err(files::ReadError::Gone), _) => false,
            (Ok(t), Some(h)) => *t != text && text_hash(t) != h,
            (Err(files::ReadError::Unreadable(_)), Some(_)) => true,
        };
        if changed {
            let first = {
                let mut st = self.0.borrow_mut();
                let first = st.draft.as_ref().is_some_and(|d| d.external != ExternalState::ChangedWhileDirty);
                if let Some(d) = st.draft.as_mut() {
                    d.external = ExternalState::ChangedWhileDirty;
                }
                st.notice = None;
                first
            };
            self.publish(P_STATE | P_ROWS);
            if first {
                self.emit(&EditorEvent::ExternalChange(id));
            }
            return Err(EditError::ChangedOnDisk);
        }

        let saved_name = self.0.borrow().draft.as_ref().map(|d| d.saved.name.clone()).unwrap_or_default();
        let new_slug = slug(&doc.name);
        let renamed = !doc.name.eq_ignore_ascii_case(&saved_name) && new_slug != old_stem.to_lowercase();
        let _ = files::ensure_dir(&dir);

        let new_stem = if renamed { unique_stem(&dir, &new_slug, &|s| store.source_hash(s).is_some())? } else { old_stem.clone() };
        let new_id = ThemeId::user(&new_stem);
        let new_path = if renamed { files::theme_file(&dir, &new_stem) } else { old_path.clone() };

        let mut upserts = Vec::new();
        let mut removed = Vec::new();
        if renamed {
            // Everything that can be checked is checked before the first byte is written: the dependants are read and
            // rewritten in memory first. A write that still fails (read-only, locked) is undone, so the folder is as it was.
            let mut plan: Vec<Rewrite> = Vec::new();
            for dep in store.dependants(&id, true) {
                let Some(dd) = store.doc_of(&dep) else { continue };
                let Some(dep_path) = dd.path.clone() else { continue };
                if dep_path.parent() != Some(dir.as_path()) {
                    continue;
                }
                let before = files::read_file(&dep_path).map_err(|_| EditError::Io(format!("cannot read {}", dep_path.display())))?;
                let after = replace_extends(&before, &new_id).unwrap_or_else(|| {
                    write_theme(&ThemeDoc { name: dd.name.clone(), mode: dd.mode, extends: new_id.clone(), kit: dd.kit.clone(), app: dd.app.clone() })
                });
                let stem = files::stem_of(&dep_path).unwrap_or_else(|| dep.stem().to_string());
                plan.push(Rewrite { path: dep_path, stem, before, after });
            }
            let mut written: Vec<&Rewrite> = Vec::new();
            let undo = |written: &[&Rewrite]| {
                for r in written.iter().rev() {
                    let _ = files::write_atomic(&r.path, &r.before);
                }
                let _ = files::remove_file(&new_path);
            };
            files::write_atomic(&new_path, &text)?;
            for r in &plan {
                if r.after != r.before {
                    if let Err(e) = files::write_atomic(&r.path, &r.after) {
                        undo(&written);
                        return Err(e.into());
                    }
                    written.push(r);
                }
            }
            if let Err(e) = files::remove_file(&old_path) {
                undo(&written);
                return Err(e.into());
            }
            upserts.push(UserFile::new(new_stem.clone(), Some(new_path.clone()), Ok(text.clone())));
            upserts.extend(plan.into_iter().map(|r| UserFile::new(r.stem, Some(r.path), Ok(r.after))));
            removed.push(old_stem.clone());
        } else {
            let same = disk.as_ref().is_ok_and(|t| *t == text);
            if !same {
                files::write_atomic(&old_path, &text)?;
            }
            upserts.push(UserFile::new(old_stem.clone(), Some(old_path.clone()), Ok(text.clone())));
        }
        let hash = upserts[0].hash;

        // The draft knows its new state before the store tells the editor about the files, so the store's own events
        // are not taken for somebody else's change.
        {
            let mut st = self.0.borrow_mut();
            if let Some(d) = st.draft.as_mut() {
                d.id = new_id.clone();
                d.file = Some(new_path);
                d.loaded_hash = Some(hash);
                d.saved = doc.clone();
                d.doc = doc.clone();
                d.load_issues.clear();
                d.external = ExternalState::None;
                d.recompute(&store);
            }
            st.notice = None;
        }
        store.write_through(upserts, removed, renamed.then(|| (id.clone(), new_id.clone())));
        // Dependants were rewritten: the chain of the draft may read from them.
        let name = doc.name.clone();
        self.say(if renamed { format!("Renamed to {name} and saved") } else { format!("Saved {name}") });
        self.flush_preview();
        self.publish(P_ALL);
        if renamed {
            self.emit(&EditorEvent::Renamed { from: id, to: new_id.clone() });
        }
        self.emit(&EditorEvent::Saved { id: new_id, bytes: text.len() });
        Ok(())
    }

    // -- views ------------------------------------------------------------------------------

    /// The rows of one tab, filtered by a case-insensitive part of the key path.
    pub fn rows(&self, view: View, filter: &str) -> Vec<TokenRow> {
        self.0.borrow().rows(view, filter)
    }

    /// The contrast pairs of the draft's effective tokens (`contrast::check`), judged for the window material the windows
    /// really have: the store's effective material, else the draft's own `window-backdrop`. The floors of the draft are in
    /// `Resolved::legibility` (glass levels) and `Resolved::page` of what the store resolves for the preview.
    pub fn contrast(&self) -> Vec<PairResult> {
        self.0.borrow().draft.as_ref().and_then(|d| d.eff.as_ref()).map(|e| e.pairs.clone()).unwrap_or_default()
    }

    /// The problems of the draft: the file's diagnostics when it was read, and the `app` values the windows rejected.
    pub fn issues(&self) -> Vec<Diagnostic> {
        self.0.borrow().issues()
    }

    /// What the header and the buttons show.
    pub fn state(&self) -> EditorState {
        self.0.borrow().state()
    }

    /// Exactly what `save` writes (`None` for a theme that cannot be saved).
    pub fn draft_json(&self) -> Option<String> {
        let st = self.0.borrow();
        let d = st.draft.as_ref()?;
        (d.editable && d.broken.is_none()).then(|| write_theme(&st.minimal_doc(d)))
    }

    /// Ask the app to show the open file in its folder: the editor raises [`EditorEvent::Reveal`] with the **absolute** path of
    /// the file (a relative theme folder is made absolute against the current directory). It does nothing when the open theme
    /// has no file (a built-in, or no theme is open). The editor does not open Explorer itself (`nuk` does not depend on
    /// `nuk-shell`): the app does, with `nuk_shell::dialogs::reveal_in_explorer`. The Slint callback `reveal-file` of
    /// `KitThemeEditor` (the "Open the file in its folder" button and menu entry) calls this.
    pub fn reveal(&self) {
        let file = self.0.borrow().draft.as_ref().and_then(|d| d.file.clone());
        if let Some(f) = file {
            let f = std::path::absolute(&f).unwrap_or(f);
            self.emit(&EditorEvent::Reveal(f));
        }
    }

    fn set_view(&self, tab: &str, level: &str, filter: &str, announce_view: bool) {
        let moved = {
            let mut st = self.0.borrow_mut();
            let moved = st.view.tab != tab || st.view.level != level || st.view.filter != filter;
            st.view = ViewState { tab: tab.to_string(), level: level.to_string(), filter: filter.to_string() };
            moved
        };
        // A view that changed goes to every window (a second window follows the first). The window that made the change
        // gets its own values back, which changes nothing: the callback runs synchronously, so no key was typed since.
        self.publish(P_ROWS | P_STATE | if announce_view || moved { P_VIEW } else { 0 });
    }

    fn jump(&self, path: &str) {
        let (tab, level) = if let Some(rel) = path.strip_prefix("kit.") {
            match kit_view(rel).0 {
                View::Colours => ("colours", "shared"),
                View::Glass(g) => ("glass", level_name(g)),
                View::Layout => ("layout", "shared"),
                View::Type => ("type", "shared"),
                View::Motion => ("motion", "shared"),
                View::App => ("app", "shared"),
            }
        } else if path.starts_with("app.") {
            ("app", "shared")
        } else {
            return;
        };
        self.set_view(tab, level, "", true);
    }

    // -- the Unsaved and Delete dialogs -----------------------------------------------------

    fn dirty(&self) -> bool {
        self.0.borrow().draft.as_ref().is_some_and(Draft::dirty)
    }

    fn ui_open(&self, id: &ThemeId) {
        if self.0.borrow().draft.as_ref().is_some_and(|d| &d.id == id) {
            return;
        }
        if self.dirty() {
            self.0.borrow_mut().dialog = Some(Dialog::Unsaved(Some(Pending::Open(id.clone()))));
            self.publish(P_STATE);
        } else if let Err(e) = self.open(id) {
            self.fail(&e);
        }
    }

    fn ui_duplicate(&self, id: &ThemeId) {
        if self.dirty() {
            self.0.borrow_mut().dialog = Some(Dialog::Unsaved(Some(Pending::Duplicate(id.clone()))));
            self.publish(P_STATE);
        } else if let Err(e) = self.duplicate(id) {
            self.fail(&e);
        }
    }

    fn ui_delete(&self, id: &ThemeId) {
        if id.is_builtin() {
            self.fail(&EditError::ReadOnly);
            return;
        }
        self.0.borrow_mut().dialog = Some(Dialog::Delete(id.clone()));
        self.publish(P_STATE);
    }

    fn answer(&self, answer: &str) {
        let dialog = self.0.borrow_mut().dialog.take();
        match (dialog, answer) {
            (Some(Dialog::Delete(id)), "delete") => {
                if let Err(e) = self.delete(&id) {
                    self.fail(&e);
                }
            }
            (Some(Dialog::Unsaved(pending)), "save") => match self.save() {
                Ok(()) => self.proceed(pending, true),
                Err(_) => self.proceed(pending, false),
            },
            (Some(Dialog::Unsaved(pending)), "discard") => self.proceed(pending, true),
            (Some(Dialog::Unsaved(pending)), _) => self.proceed(pending, false),
            _ => {}
        }
        self.publish(P_STATE);
    }

    /// Carry on with what the Unsaved dialog interrupted (`go`), or give it up.
    fn proceed(&self, pending: Option<Pending>, go: bool) {
        match pending {
            Some(Pending::Open(id)) if go => {
                if let Err(e) = self.open(&id) {
                    self.fail(&e);
                }
            }
            Some(Pending::Duplicate(id)) if go => {
                if let Err(e) = self.duplicate(&id) {
                    self.fail(&e);
                }
            }
            Some(Pending::Close(done)) => {
                if go {
                    self.close();
                }
                done(go);
            }
            _ => {}
        }
    }
}

// Editing that needs only the editor's own state.
impl EditorInner {
    fn set_value(&mut self, path: &str, value: &EditValue, phase: EditPhase) -> Result<(), EditError> {
        let store = self.store.clone();
        let target = classify(path)?;
        let d = self.draft.as_mut().ok_or_else(no_draft)?;
        if !d.editable {
            return Err(EditError::ReadOnly);
        }
        let bad = |message: String| EditError::BadValue { path: path.to_string(), message };
        let (label, change) = match target {
            Target::Kit(rel, kind) => {
                let json = kit_value(kind, value).map_err(bad)?;
                let mut without = d.doc.kit.clone();
                remove_in(&mut without, &rel);
                let after = if inherited_value(&d.base_kit(), &without, &rel).as_ref() == Some(&json) { None } else { Some(json) };
                let before = get_in(&d.doc.kit, &rel).cloned();
                let change = (before != after).then(|| {
                    match &after {
                        Some(v) => set_in(&mut d.doc.kit, &rel, v.clone()),
                        None => {
                            remove_in(&mut d.doc.kit, &rel);
                        }
                    }
                    Change::Kit { path: rel.clone(), before, after }
                });
                (rel, change)
            }
            Target::App(rel) => {
                let json = app_value(value);
                let inherited = d.base.as_ref().and_then(|b| get_val(&b.app, &rel)).cloned();
                match &inherited {
                    Some(i) if json_class(i) != json_class(&json) => {
                        return Err(bad("expected the same type as the inherited value".to_string()));
                    }
                    None if store.app_strict() && get_in(&d.doc.app, &rel).is_none() => return Err(bad("unknown key".to_string())),
                    _ => {}
                }
                let after = if inherited.as_ref().is_some_and(|i| app_eq(i, &json)) { None } else { Some(json) };
                let before = get_in(&d.doc.app, &rel).cloned();
                let change = (before != after).then(|| {
                    match &after {
                        Some(v) => set_in(&mut d.doc.app, &rel, v.clone()),
                        None => {
                            remove_in(&mut d.doc.app, &rel);
                        }
                    }
                    Change::App { path: rel.clone(), before, after }
                });
                (rel, change)
            }
        };
        if change.is_some() {
            d.recompute(&store);
        }
        self.record(change, path, &label, phase);
        Ok(())
    }

    /// Remove the overrides at these row paths in one step. `Ok(false)` when none was set.
    fn reset_paths(&mut self, paths: &[String], label: &str) -> Result<bool, EditError> {
        let store = self.store.clone();
        self.flush_gesture();
        let d = self.draft.as_mut().ok_or_else(no_draft)?;
        if !d.editable {
            return Err(EditError::ReadOnly);
        }
        let mut changes = Vec::new();
        for p in paths {
            match classify(p)? {
                Target::Kit(rel, _) => {
                    if let Some(before) = remove_in(&mut d.doc.kit, &rel) {
                        changes.push(Change::Kit { path: rel, before: Some(before), after: None });
                    }
                }
                Target::App(rel) => {
                    if let Some(before) = remove_in(&mut d.doc.app, &rel) {
                        changes.push(Change::App { path: rel, before: Some(before), after: None });
                    }
                }
            }
        }
        if changes.is_empty() {
            return Ok(false);
        }
        d.recompute(&store);
        self.redo.clear();
        let now = self.now();
        let step = Step { changes, key: None, at: now, mergeable: false, label: label.to_string() };
        self.push_step(step);
        Ok(true)
    }

    fn meta_edit(&mut self, m: &MetaEdit, store: &ThemeStore) -> Result<(), EditError> {
        let key = match m {
            MetaEdit::Name(_) => "meta.name",
            MetaEdit::Mode(_) => "meta.mode",
            MetaEdit::Extends(_) => "meta.extends",
        };
        let change = {
            let d = self.draft.as_ref().ok_or_else(no_draft)?;
            if !d.editable {
                return Err(EditError::ReadOnly);
            }
            match m {
                MetaEdit::Name(n) => {
                    let name = self.check_name(d, n)?;
                    (name != d.doc.name).then(|| Change::Name { before: d.doc.name.clone(), after: name })
                }
                MetaEdit::Mode(mode) => (*mode != d.doc.mode).then_some(Change::Mode { before: d.doc.mode, after: *mode }),
                MetaEdit::Extends(e) => {
                    if *e == d.id || store.dependants(&d.id, false).contains(e) {
                        return Err(EditError::BadValue { path: "extends".to_string(), message: "that would make a cycle".to_string() });
                    }
                    let view = store.base_view(e).map_err(|_| EditError::Broken(e.clone()))?;
                    if view.depth >= MAX_EXTENDS_DEPTH {
                        return Err(EditError::BadValue { path: "extends".to_string(), message: "the chain would be too deep".to_string() });
                    }
                    (*e != d.doc.extends).then(|| Change::Extends { before: d.doc.extends.clone(), after: e.clone() })
                }
            }
        };
        self.flush_gesture();
        let Some(change) = change else { return Ok(()) };
        let mut d = self.draft.take().ok_or_else(no_draft)?;
        d.apply(&change, true, store);
        d.recompute(store);
        self.draft = Some(d);
        self.redo.clear();
        let now = self.now();
        self.push_step(Step { changes: vec![change], key: Some(key.to_string()), at: now, mergeable: false, label: key.trim_start_matches("meta.").to_string() });
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Actions for the windows.
// ---------------------------------------------------------------------------------------------

/// What a window's callbacks call; weak, so a window does not keep the editor alive.
struct Actions(Weak<RefCell<EditorInner>>);

impl Actions {
    fn ed(&self) -> Option<ThemeEditor> {
        self.0.upgrade().map(ThemeEditor)
    }

    fn run(&self, f: impl FnOnce(&ThemeEditor) -> Result<(), EditError>) {
        if let Some(ed) = self.ed() {
            // `fail` has already shown the error (the editor's methods report their own).
            let _ = f(&ed);
        }
    }
}

fn phase(commit: bool) -> EditPhase {
    if commit { EditPhase::Commit } else { EditPhase::Live }
}

impl EditorActions for Actions {
    fn open(&self, id: &str) {
        if let (Some(ed), Ok(id)) = (self.ed(), id.parse::<ThemeId>()) {
            ed.ui_open(&id);
        }
    }
    fn duplicate(&self, id: &str) {
        if let (Some(ed), Ok(id)) = (self.ed(), id.parse::<ThemeId>()) {
            ed.ui_duplicate(&id);
        }
    }
    fn delete(&self, id: &str) {
        if let (Some(ed), Ok(id)) = (self.ed(), id.parse::<ThemeId>()) {
            ed.ui_delete(&id);
        }
    }
    fn use_theme(&self) {
        if let Some(ed) = self.ed()
            && let Err(e) = ed.use_theme()
        {
            ed.fail(&EditError::Io(e.to_string()));
        }
    }
    fn set_colour(&self, path: &str, c: slint::Color, commit: bool) {
        let v = EditValue::Colour(Rgba { r: c.red(), g: c.green(), b: c.blue(), a: c.alpha() });
        self.run(|ed| ed.set(path, v, phase(commit)));
    }
    fn set_number(&self, path: &str, v: f64, commit: bool) {
        self.run(|ed| ed.set(path, EditValue::Number(v), phase(commit)));
    }
    fn set_flag(&self, path: &str, v: bool) {
        self.run(|ed| ed.set(path, EditValue::Bool(v), EditPhase::Commit));
    }
    fn set_text(&self, path: &str, v: &str) {
        self.run(|ed| ed.set(path, EditValue::Text(v.to_string()), EditPhase::Commit));
    }
    fn set_choice(&self, path: &str, v: &str) {
        self.run(|ed| ed.set(path, EditValue::Text(v.to_string()), EditPhase::Commit));
    }
    fn reset(&self, path: &str) {
        self.run(|ed| ed.reset(path));
    }
    fn reset_view(&self) {
        if let Some(ed) = self.ed() {
            let view = {
                let st = ed.0.borrow();
                st.current_view()
            };
            if let Some(v) = view {
                ed.reset_view(v);
            }
        }
    }
    fn set_name(&self, v: &str) {
        self.run(|ed| ed.set_meta(MetaEdit::Name(v.to_string())));
    }
    fn set_mode(&self, dark: bool) {
        self.run(|ed| ed.set_meta(MetaEdit::Mode(if dark { Mode::Dark } else { Mode::Light })));
    }
    fn set_extends(&self, id: &str) {
        if let Ok(id) = id.parse::<ThemeId>() {
            self.run(|ed| ed.set_meta(MetaEdit::Extends(id)));
        }
    }
    fn undo(&self) {
        if let Some(ed) = self.ed() {
            ed.undo();
        }
    }
    fn redo(&self) {
        if let Some(ed) = self.ed() {
            ed.redo();
        }
    }
    fn save(&self) {
        self.run(ThemeEditor::save);
    }
    fn revert(&self) {
        self.run(ThemeEditor::revert);
    }
    fn keep_mine(&self) {
        if let Some(ed) = self.ed() {
            ed.keep_mine();
        }
    }
    fn set_preview(&self, on: bool) {
        if let Some(ed) = self.ed() {
            ed.set_preview(on);
        }
    }
    fn view_changed(&self, tab: &str, level: &str, filter: &str) {
        if let Some(ed) = self.ed() {
            ed.set_view(tab, level, filter, false);
        }
    }
    fn jump(&self, path: &str) {
        if let Some(ed) = self.ed() {
            ed.jump(path);
        }
    }
    fn dialog_answer(&self, answer: &str) {
        if let Some(ed) = self.ed() {
            ed.answer(answer);
        }
    }
    fn reveal_file(&self) {
        if let Some(ed) = self.ed() {
            ed.reveal();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The glue macro.
// ---------------------------------------------------------------------------------------------

/// Implementation details of [`theme_editor_glue!`](crate::theme_editor_glue). Not public API.
#[doc(hidden)]
pub mod __glue {
    use serde_json::Value;
    use slint::{Model, ModelRc, VecModel};

    /// Thin generic: make the rows of `v` (a JSON array) the content of the model. A model of the same length is updated
    /// in place (`set_row_data` only where a row differs), so a focused control inside a row survives an edit; another
    /// length replaces the model.
    pub fn sync_model<T>(current: ModelRc<T>, v: &Value, set: impl FnOnce(ModelRc<T>))
    where
        T: serde::de::DeserializeOwned + Clone + PartialEq + 'static,
    {
        let rows: Vec<T> = match serde_path_to_error::deserialize(v) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("nuk: theme editor rows do not fit the Slint model: {e}");
                return;
            }
        };
        if let Some(vm) = current.as_any().downcast_ref::<VecModel<T>>()
            && vm.row_count() == rows.len()
        {
            for (i, row) in rows.into_iter().enumerate() {
                if vm.row_data(i).as_ref() != Some(&row) {
                    vm.set_row_data(i, row);
                }
            }
            return;
        }
        set(ModelRc::new(VecModel::from(rows)));
    }

    /// Thin generic: a value deserialized from JSON, or `None` (logged).
    pub fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Option<T> {
        match serde_path_to_error::deserialize(v) {
            Ok(x) => Some(x),
            Err(e) => {
                eprintln!("nuk: theme editor state does not fit the Slint struct: {e}");
                None
            }
        }
    }

    /// A string field of an object.
    pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
        v.get(key).and_then(Value::as_str).unwrap_or("")
    }
}

/// Connect a Slint window type to the theme editor: implements [`EditorTarget`](crate::theme::edit::EditorTarget) for it.
///
/// Use it in the module that holds the generated code. The window's main `.slint` file exports `KitThemeEditor` (from
/// `@nuk/theme-editor.slint`); `KitThemeEditor`, `KitEditorTheme`, `KitEditorRow`, `KitEditorPair`, `KitEditorIssue`,
/// `KitEditorState` and `SelectOption` are looked up where the macro is called (the generated structs sit in the same
/// module as the globals).
///
/// The macro keeps one model per list and updates it in place, and replaces it only when its length changes. Writing the
/// theme list (`themes`) also writes `theme-options`, the same list as `[SelectOption]` for the Select of the narrow layout
/// (Slint cannot map one model to another).
#[macro_export]
macro_rules! theme_editor_glue {
    ($ui:path) => {
        impl $crate::theme::edit::EditorTarget for $ui {
            fn editor_set(&self, part: $crate::theme::edit::EditorPart, v: &$crate::__private::Value) {
                use $crate::__private::slint::{Model, ModelRc, VecModel};
                use $crate::theme::edit::__glue as g;
                use $crate::theme::edit::EditorPart;
                let ed = <$ui as $crate::__private::slint::ComponentHandle>::global::<KitThemeEditor>(self);
                match part {
                    EditorPart::Themes => {
                        g::sync_model::<KitEditorTheme>(ed.get_themes(), v, |m| ed.set_themes(m));
                        // The Select of the narrow layout takes `[SelectOption]`, and Slint cannot map one model to another.
                        let items: ::std::vec::Vec<SelectOption> = v
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|t| {
                                        let status = g::text(t, "status");
                                        let mut s = SelectOption::default();
                                        s.value = g::text(t, "id").into();
                                        s.label = if status.is_empty() { g::text(t, "name").into() } else { format!("{} ({status})", g::text(t, "name")).into() };
                                        s.disabled = t.get("broken").and_then(|d| d.as_bool()).unwrap_or(false);
                                        s.reason = if s.disabled { "This theme file cannot be read".into() } else { "".into() };
                                        s
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let current = ed.get_theme_options();
                        let same = current.row_count() == items.len() && (0..items.len()).all(|i| current.row_data(i).as_ref() == Some(&items[i]));
                        if !same {
                            ed.set_theme_options(ModelRc::new(VecModel::from(items)));
                        }
                    }
                    EditorPart::Rows => g::sync_model::<KitEditorRow>(ed.get_rows(), v, |m| ed.set_rows(m)),
                    EditorPart::Pairs => g::sync_model::<KitEditorPair>(ed.get_pairs(), v, |m| ed.set_pairs(m)),
                    EditorPart::Issues => g::sync_model::<KitEditorIssue>(ed.get_issues(), v, |m| ed.set_issues(m)),
                    EditorPart::Presets => {
                        g::sync_model::<$crate::__private::slint::Color>(ed.get_presets(), v, |m| ed.set_presets(m));
                    }
                    EditorPart::State => {
                        if let Some(s) = g::read::<KitEditorState>(v) {
                            ed.set_state(s);
                        }
                    }
                    EditorPart::ExtendsOptions => {
                        let items: ::std::vec::Vec<SelectOption> = v
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|o| {
                                        let mut s = SelectOption::default();
                                        s.value = g::text(o, "value").into();
                                        s.label = g::text(o, "label").into();
                                        s.disabled = o.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false);
                                        s.reason = g::text(o, "reason").into();
                                        s
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let current = ed.get_extends_options();
                        let same = current.row_count() == items.len() && (0..items.len()).all(|i| current.row_data(i).as_ref() == Some(&items[i]));
                        if !same {
                            ed.set_extends_options(ModelRc::new(VecModel::from(items)));
                        }
                    }
                    EditorPart::View => {
                        ed.set_tab(g::text(v, "tab").into());
                        ed.set_level(g::text(v, "level").into());
                        ed.set_filter(g::text(v, "filter").into());
                    }
                }
            }

            fn editor_wire(&self, a: ::std::rc::Rc<dyn $crate::theme::edit::EditorActions>) {
                let ed = <$ui as $crate::__private::slint::ComponentHandle>::global::<KitThemeEditor>(self);
                let (a1, a2, a3, a4) = (a.clone(), a.clone(), a.clone(), a.clone());
                ed.on_open(move |id| a1.open(id.as_str()));
                ed.on_duplicate(move |id| a2.duplicate(id.as_str()));
                ed.on_delete(move |id| a3.delete(id.as_str()));
                ed.on_use_theme(move || a4.use_theme());
                let (a1, a2, a3, a4, a5) = (a.clone(), a.clone(), a.clone(), a.clone(), a.clone());
                ed.on_set_colour(move |p, c, commit| a1.set_colour(p.as_str(), c, commit));
                ed.on_set_number(move |p, v, commit| a2.set_number(p.as_str(), f64::from(v), commit));
                ed.on_set_flag(move |p, v| a3.set_flag(p.as_str(), v));
                ed.on_set_text(move |p, v| a4.set_text(p.as_str(), v.as_str()));
                ed.on_set_choice(move |p, v| a5.set_choice(p.as_str(), v.as_str()));
                let (a1, a2, a3, a4, a5) = (a.clone(), a.clone(), a.clone(), a.clone(), a.clone());
                ed.on_reset(move |p| a1.reset(p.as_str()));
                ed.on_reset_view(move || a2.reset_view());
                ed.on_set_name(move |v| a3.set_name(v.as_str()));
                ed.on_set_mode(move |dark| a4.set_mode(dark));
                ed.on_set_extends(move |id| a5.set_extends(id.as_str()));
                let (a1, a2, a3, a4, a5) = (a.clone(), a.clone(), a.clone(), a.clone(), a.clone());
                ed.on_undo(move || a1.undo());
                ed.on_redo(move || a2.redo());
                ed.on_save(move || a3.save());
                ed.on_revert(move || a4.revert());
                ed.on_keep_mine(move || a5.keep_mine());
                let (a1, a2, a3) = (a.clone(), a.clone(), a.clone());
                ed.on_set_preview(move |on| a1.set_preview(on));
                ed.on_jump(move |p| a2.jump(p.as_str()));
                ed.on_dialog_answer(move |answer| a3.dialog_answer(answer.as_str()));
                let a1 = a.clone();
                ed.on_reveal_file(move || a1.reveal_file());
                // `view-changed` has no arguments: the view is read from the global's own properties.
                let weak = <$ui as $crate::__private::slint::ComponentHandle>::as_weak(self);
                let acts = a.clone();
                ed.on_view_changed(move || {
                    if let Some(ui) = weak.upgrade() {
                        let g = <$ui as $crate::__private::slint::ComponentHandle>::global::<KitThemeEditor>(&ui);
                        acts.view_changed(g.get_tab().as_str(), g.get_level().as_str(), g.get_filter().as_str());
                    }
                });
            }
        }
    };
}

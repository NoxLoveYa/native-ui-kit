//! The theme editor's edit model (feature `theme-edit`; phase-4-themes-editor.md §8.2).
//!
//! STUB (Phase 4 WP1): the type names, field lists and signatures below are the contract of §8.2 and §8.4; the
//! bodies are empty. WP3 takes over this file (and `edit/tests.rs`, E1–E16). `theme_editor_glue!` implements
//! [`EditorTarget`] for a window type; its stub body does nothing.
#![allow(missing_docs)]

use super::{Diagnostic, Mode, SelectError, ThemeId, ThemeStore};
use super::{contrast, tokens::Rgba};
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The edit model. UI thread only (`!Send`); `Clone` makes another handle to the same editor.
#[derive(Clone)]
pub struct ThemeEditor {
    _inner: Rc<RefCell<EditorInner>>,
}

struct EditorInner {}

#[derive(Clone, Debug, PartialEq)]
pub enum EditValue {
    Colour(Rgba),
    Number(f64),
    Bool(bool),
    Text(String),
    Json(Value),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditPhase {
    Live,
    Commit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MetaEdit {
    Name(String),
    Mode(Mode),
    Extends(ThemeId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Colours,
    Glass(GlassView),
    Layout,
    Type,
    Motion,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassView {
    Shared,
    Regular,
    Thick,
    Lite,
    Clear,
    Solid,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TokenRow {
    /// `kit.accent`, `app.stripe-a`.
    pub path: String,
    /// The path without `kit.`, e.g. `accent`.
    pub label: String,
    /// The group heading, e.g. `Accent and state`.
    pub heading: String,
    pub kind: RowKind,
    /// The effective value of the draft.
    pub value: EditValue,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: &'static str,
    /// The ids of a `Choice` row. `kit.window-backdrop` (the window material) has the stable ids `none`, `acrylic`, `mica`,
    /// `mica-alt`; show them in that order, as "Off · Acrylic · Mica · Mica Alt" (the leaf table's own order is different).
    pub options: Vec<String>,
    pub overridden: bool,
    pub inherited: EditValue,
    pub inherited_from: String,
    pub editable: bool,
    pub issue: Option<String>,
    /// The worst required pair of this token: ratio and pass.
    pub contrast: Option<(f32, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Colour,
    Number,
    Bool,
    Text,
    Choice,
    ReadOnly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorState {
    pub open: Option<ThemeId>,
    pub name: String,
    pub mode: Mode,
    pub extends: Option<ThemeId>,
    pub editable: bool,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_save: bool,
    pub save_blocked: Option<String>,
    pub preview: bool,
    pub external: ExternalState,
    pub overrides: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalState {
    None,
    ChangedWhileDirty,
    Deleted,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditorEvent {
    Opened(ThemeId),
    Saved { id: ThemeId, bytes: usize },
    Duplicated(ThemeId),
    Renamed { from: ThemeId, to: ThemeId },
    Deleted(ThemeId),
    ExternalChange(ThemeId),
    Reloaded(ThemeId),
    Reveal(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditError {
    NoUserDir,
    ReadOnly,
    Unknown(ThemeId),
    Broken(ThemeId),
    /// The path of the file that is not a theme.
    NotATheme(String),
    BadValue { path: String, message: String },
    NameInvalid(String),
    NameTaken(String),
    FolderFull,
    TooBig(usize),
    Io(String),
    Busy,
}

impl ThemeEditor {
    /// `Err(NoUserDir)` without `UserDir::AppData` or `UserDir::Custom`.
    pub fn new(store: &ThemeStore) -> Result<ThemeEditor, EditError> {
        let _ = store;
        Err(EditError::NoUserDir)
    }

    /// Thin generic: boxes a weak handle; several windows may be attached (the gallery's compare window).
    pub fn attach<T: EditorTarget + slint::ComponentHandle + 'static>(&self, ui: &T) {
        let _ = ui;
    }

    pub fn open(&self, id: &ThemeId) -> Result<(), EditError> {
        Err(EditError::Unknown(id.clone()))
    }

    /// Writes the copy and opens it.
    pub fn duplicate(&self, id: &ThemeId) -> Result<ThemeId, EditError> {
        Err(EditError::Unknown(id.clone()))
    }

    pub fn delete(&self, id: &ThemeId) -> Result<(), EditError> {
        Err(EditError::Unknown(id.clone()))
    }

    pub fn use_theme(&self) -> Result<(), SelectError> {
        Ok(())
    }

    /// `path` is a row path: `kit.accent`, `app.stripe-a`.
    pub fn set(&self, path: &str, value: EditValue, phase: EditPhase) -> Result<(), EditError> {
        let _ = (path, value, phase);
        Ok(())
    }

    pub fn reset(&self, path: &str) -> Result<(), EditError> {
        let _ = path;
        Ok(())
    }

    pub fn reset_view(&self, view: View) {
        let _ = view;
    }

    pub fn set_meta(&self, m: MetaEdit) -> Result<(), EditError> {
        let _ = m;
        Ok(())
    }

    pub fn undo(&self) -> bool {
        false
    }

    pub fn redo(&self) -> bool {
        false
    }

    /// Includes the rename of §7.5.
    pub fn save(&self) -> Result<(), EditError> {
        Ok(())
    }

    pub fn revert(&self) -> Result<(), EditError> {
        Ok(())
    }

    /// The answer to `ExternalState::ChangedWhileDirty`.
    pub fn keep_mine(&self) {}

    pub fn set_preview(&self, on: bool) {
        let _ = on;
    }

    /// Shows the Unsaved dialog when the draft is dirty.
    pub fn request_close(&self, done: impl FnOnce(bool /* closed */) + 'static) {
        done(true);
    }

    /// Ends the preview and drops the draft, without a question.
    pub fn close(&self) {}

    pub fn rows(&self, view: View, filter: &str) -> Vec<TokenRow> {
        let _ = (view, filter);
        Vec::new()
    }

    /// `contrast::check` of the draft's effective tokens: judged for the draft's own window material (`kit.window-backdrop`).
    /// The floors of the draft are in `Resolved::legibility` (glass levels) and `Resolved::page` (the page: opaque for
    /// `none`, raised for `acrylic`) of what the store resolves for the preview.
    pub fn contrast(&self) -> Vec<contrast::PairResult> {
        Vec::new()
    }

    pub fn issues(&self) -> Vec<Diagnostic> {
        Vec::new()
    }

    pub fn state(&self) -> EditorState {
        EditorState {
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
            preview: false,
            external: ExternalState::None,
            overrides: 0,
        }
    }

    /// Exactly what `save` writes.
    pub fn draft_json(&self) -> Option<String> {
        None
    }

    pub fn on_event(&self, f: impl FnMut(&EditorEvent) + 'static) {
        let _ = f;
    }
}

/// The text of a theme file name: lowercase ASCII letters and digits, other runs → `-` (§7.4).
pub fn slug(name: &str) -> String {
    let _ = name;
    String::new()
}

/// `slug`, or `slug-2` … `slug-99` when `<slug>.json` exists in `dir` (any case) or `known` says so (§7.4).
pub fn unique_stem(dir: &Path, slug: &str, known: &dyn Fn(&str) -> bool) -> Result<String, EditError> {
    let _ = (dir, known);
    Ok(slug.to_string())
}

/// The minimal pretty JSON of §7.1.
pub fn write_theme(doc: &ThemeDoc) -> String {
    let _ = doc;
    String::new()
}

/// `overlay` without the paths whose value equals the one in `base_merged` (§7.1).
pub fn minimal(overlay: &Map<String, Value>, base_merged: &Value) -> Map<String, Value> {
    let _ = (overlay, base_merged);
    Map::new()
}

/// A theme file as the editor holds it: the sparse overlay, never the merged theme.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDoc {
    pub name: String,
    pub mode: Mode,
    pub extends: ThemeId,
    pub kit: Map<String, Value>,
    pub app: Map<String, Value>,
}

/// Implemented by `theme_editor_glue!` for the window type.
pub trait EditorTarget {
    /// `Themes`, `Rows`, `Pairs`, `Issues`: arrays; `State`: an object; `ExtendsOptions`: an array.
    fn editor_set(&self, part: EditorPart, v: &Value);
    fn editor_wire(&self, a: Rc<dyn EditorActions>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorPart {
    Themes,
    Rows,
    Pairs,
    Issues,
    State,
    ExtendsOptions,
}

/// One method per `KitThemeEditor` callback (§8.4).
pub trait EditorActions {
    fn open(&self, id: &str);
    fn duplicate(&self, id: &str);
    fn delete(&self, id: &str);
    fn use_theme(&self);
    fn set_colour(&self, path: &str, c: slint::Color, commit: bool);
    fn set_number(&self, path: &str, v: f64, commit: bool);
    fn set_flag(&self, path: &str, v: bool);
    fn set_text(&self, path: &str, v: &str);
    fn set_choice(&self, path: &str, v: &str);
    fn reset(&self, path: &str);
    fn reset_view(&self);
    fn set_name(&self, v: &str);
    fn set_mode(&self, dark: bool);
    fn set_extends(&self, id: &str);
    fn undo(&self);
    fn redo(&self);
    fn save(&self);
    fn revert(&self);
    fn keep_mine(&self);
    fn set_preview(&self, on: bool);
    fn view_changed(&self, tab: &str, level: &str, filter: &str);
    fn jump(&self, path: &str);
    /// `"save"`, `"discard"`, `"cancel"` or `"delete"`.
    fn dialog_answer(&self, answer: &str);
}

/// Connect a Slint window type to the theme editor: implements [`EditorTarget`] for it. The window's main
/// `.slint` file exports `KitThemeEditor` (from `@nuk/theme-editor.slint`).
///
/// STUB (Phase 4 WP1): the implementation is empty. WP3 fills it in (one `VecModel` per list, updated in place).
#[macro_export]
macro_rules! theme_editor_glue {
    ($ui:path) => {
        impl $crate::theme::edit::EditorTarget for $ui {
            fn editor_set(&self, _part: $crate::theme::edit::EditorPart, _v: &$crate::__private::Value) {}
            fn editor_wire(&self, _a: ::std::rc::Rc<dyn $crate::theme::edit::EditorActions>) {}
        }
    };
}

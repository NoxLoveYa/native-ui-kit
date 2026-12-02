//! Theme tokens and the live [`ThemeStore`].
//!
//! - [`tokens`]: the token types (file form [`KitTokens`], render form [`SlintKit`]).
//! - `parse`: theme files: header, merge over a base, unknown keys, ranges, normalize.
//! - `resolve`: file form → render form.
//! - [`ThemeStore`]: the built-in themes, optional user themes, the selection, and the Slint windows that
//!   follow it. UI thread only.
//!
//! A theme is data: it carries no paths, no URLs and no code.

mod parse;
mod resolve;
mod tokens;

#[cfg(feature = "theme-files")]
mod files;
#[cfg(feature = "theme-watch")]
mod watch;

#[cfg(test)]
mod tests;

pub use resolve::{Resolved, SystemOverrides, resolve};
pub use tokens::*;
#[cfg(feature = "theme-watch")]
pub use watch::{WatchError, WatchGuard};

use parse::{Base, Header, Issue};
use serde_json::{Map, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;
use std::str::FromStr;
use std::time::{Duration, Instant};

/// Built-in themes: stem and source. Both are complete on their own.
const BUILTINS: [(&str, &str); 2] = [
    ("liquid-dark", include_str!("../../themes/liquid-dark.json")),
    ("liquid-light", include_str!("../../themes/liquid-light.json")),
];

/// The built-in `schema.json` (copied into the user theme folder by the `theme-files` code).
#[cfg(feature = "theme-files")]
#[allow(dead_code)] // used by WP2's `files.rs`
pub(crate) const SCHEMA_JSON: &str = include_str!("../../themes/schema.json");

// ---------------------------------------------------------------------------------------------
// Ids, modes, status.
// ---------------------------------------------------------------------------------------------

/// A theme id: `builtin:<stem>` or `user:<file stem, lowercased>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThemeId(String);

impl ThemeId {
    /// `builtin:<stem>`.
    pub fn builtin(stem: &str) -> ThemeId {
        ThemeId(format!("builtin:{stem}"))
    }
    /// `user:<stem>`, lowercased.
    pub fn user(stem: &str) -> ThemeId {
        ThemeId(format!("user:{}", stem.to_lowercase()))
    }
    /// The full id string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
    /// `true` for `builtin:` ids.
    pub fn is_builtin(&self) -> bool {
        self.0.starts_with("builtin:")
    }
    /// The part after the colon.
    pub fn stem(&self) -> &str {
        self.0.split_once(':').map_or(&self.0, |(_, s)| s)
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A string that is not a theme id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeIdError(String);

impl fmt::Display for ThemeIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid theme id `{}`", self.0)
    }
}
impl std::error::Error for ThemeIdError {}

impl FromStr for ThemeId {
    type Err = ThemeIdError;

    /// `liquid-dark` → `builtin:liquid-dark`; `builtin:<stem>`; `user:<stem>`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || ThemeIdError(s.to_string());
        let (user, stem) = match s.split_once(':') {
            None => (false, s),
            Some(("builtin", r)) => (false, r),
            Some(("user", r)) => (true, r),
            Some(_) => return Err(bad()),
        };
        if stem.is_empty() || stem.chars().count() > 128 || stem.contains(':') || stem.chars().any(char::is_control) {
            return Err(bad());
        }
        Ok(if user { ThemeId::user(stem) } else { ThemeId::builtin(stem) })
    }
}

/// Light or dark base of a theme (also picks the DWM dark attribute).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Dark.
    Dark,
    /// Light.
    Light,
}

/// Where a theme comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Shipped with the kit.
    Builtin,
    /// A file in the user theme folder.
    User(PathBuf),
    /// Added from a string with [`ThemeStore::add_theme_json`] (no file).
    Memory,
}

/// Health of a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeStatus {
    /// No diagnostics.
    Ok,
    /// Loads, with this many warnings.
    Warnings(usize),
    /// Cannot be selected; this many errors.
    Broken(usize),
}

/// One row of the theme list.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeInfo {
    /// Id.
    pub id: ThemeId,
    /// Display name.
    pub name: String,
    /// Light or dark.
    pub mode: Mode,
    /// Where it comes from.
    pub origin: Origin,
    /// Health.
    pub status: ThemeStatus,
}

/// How bad a diagnostic is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The theme cannot be selected.
    Error,
    /// The theme loads.
    Warning,
}

/// A problem found in a theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    /// Error or warning.
    pub severity: Severity,
    /// The theme it belongs to.
    pub theme: ThemeId,
    /// The file, for user themes.
    pub file: Option<PathBuf>,
    /// Where, for example `kit.glass.rim.inner` (empty for the whole file).
    pub path: String,
    /// What is wrong.
    pub message: String,
}

/// What [`ThemeStore::on_changed`] reports.
#[derive(Clone, Debug, PartialEq)]
pub enum ThemeEvent {
    /// A theme appeared, changed, broke or disappeared.
    ListChanged,
    /// Tokens were applied to the attached windows (also re-applies of an edited file).
    Applied {
        /// The selected theme.
        id: ThemeId,
        /// How long the apply took.
        elapsed: Duration,
    },
    /// The wanted theme is broken or gone; `used` is shown instead.
    Fallback {
        /// The wanted theme.
        wanted: ThemeId,
        /// The theme in use.
        used: ThemeId,
    },
}

// ---------------------------------------------------------------------------------------------
// Errors.
// ---------------------------------------------------------------------------------------------

/// Tokens could not be applied to a window. A kit-token failure means `tokens.slint` and the Rust token
/// types drifted apart (the parity tests catch that).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplyError {
    /// JSON path of the value that failed (`.` = the whole value).
    pub path: String,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot apply theme tokens at `{}`: {}", self.path, self.message)
    }
}
impl std::error::Error for ApplyError {}

impl ApplyError {
    pub(crate) fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        ApplyError { path: path.into(), message: message.into() }
    }
}

/// Why [`ThemeStore::select`] failed. Nothing changes on failure, except for `Apply`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectError {
    /// No theme has this id.
    Unknown(ThemeId),
    /// The theme has errors.
    Broken(ThemeId),
    /// The theme was selected but applying it to a window failed.
    Apply(ApplyError),
}

impl fmt::Display for SelectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SelectError::Unknown(id) => write!(f, "unknown theme `{id}`"),
            SelectError::Broken(id) => write!(f, "theme `{id}` is broken"),
            SelectError::Apply(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for SelectError {}

/// Why [`ThemeStore::new`] failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The app id is not `^[A-Za-z0-9._-]{1,64}$`.
    InvalidAppId(String),
    /// `app_defaults` got an unknown theme tag or JSON that is not an object.
    AppDefaults {
        /// The theme tag.
        theme: String,
        /// What is wrong.
        message: String,
    },
    /// A built-in theme does not load clean. A kit bug.
    Builtin {
        /// The theme.
        id: ThemeId,
        /// What is wrong.
        message: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::InvalidAppId(id) => write!(f, "invalid app id `{id}` (allowed: A-Z a-z 0-9 . _ -, 1 to 64 characters)"),
            StoreError::AppDefaults { theme, message } => write!(f, "app_defaults(`{theme}`): {message}"),
            StoreError::Builtin { id, message } => write!(f, "built-in theme `{id}` is invalid (kit bug): {message}"),
        }
    }
}
impl std::error::Error for StoreError {}

// ---------------------------------------------------------------------------------------------
// Config.
// ---------------------------------------------------------------------------------------------

/// Where user themes are read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UserDir {
    /// `%APPDATA%\<app-id>\themes\`.
    #[cfg(feature = "theme-files")]
    AppData,
    /// This folder.
    #[cfg(feature = "theme-files")]
    Custom(PathBuf),
    /// No user themes.
    None,
}

/// How the selection is persisted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Persist {
    /// `%APPDATA%\<app-id>\nuk\theme.json`.
    #[cfg(feature = "theme-files")]
    KitFile,
    /// The app persists the selection itself (from [`ThemeStore::on_changed`]).
    None,
}

/// What a newly dropped theme file does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewFilePolicy {
    /// Only list it.
    ListOnly,
    /// Select it (when it is not broken).
    Select,
}

/// Settings for [`ThemeStore::new`].
#[derive(Clone, Debug)]
pub struct ThemeStoreConfig {
    pub(crate) app_id: String,
    pub(crate) user_dir: UserDir,
    pub(crate) persist: Persist,
    pub(crate) new_file_policy: NewFilePolicy,
    pub(crate) default_theme: String,
    pub(crate) app_defaults: Vec<(String, &'static str)>,
}

impl ThemeStoreConfig {
    /// Defaults: user folder and persisted selection when `theme-files` is on, otherwise none;
    /// [`NewFilePolicy::ListOnly`]; default theme `builtin:liquid-dark`.
    pub fn new(app_id: &str) -> Self {
        ThemeStoreConfig {
            app_id: app_id.to_string(),
            #[cfg(feature = "theme-files")]
            user_dir: UserDir::AppData,
            #[cfg(not(feature = "theme-files"))]
            user_dir: UserDir::None,
            #[cfg(feature = "theme-files")]
            persist: Persist::KitFile,
            #[cfg(not(feature = "theme-files"))]
            persist: Persist::None,
            new_file_policy: NewFilePolicy::ListOnly,
            default_theme: "builtin:liquid-dark".to_string(),
            app_defaults: Vec::new(),
        }
    }
    /// Where user themes live.
    pub fn user_dir(mut self, d: UserDir) -> Self {
        self.user_dir = d;
        self
    }
    /// How the selection is persisted.
    pub fn persist(mut self, p: Persist) -> Self {
        self.persist = p;
        self
    }
    /// What a newly dropped file does (needs `watch` to matter).
    pub fn new_file_policy(mut self, p: NewFilePolicy) -> Self {
        self.new_file_policy = p;
        self
    }
    /// The theme used when nothing is persisted (or the persisted one is broken).
    pub fn default_theme(mut self, id: &str) -> Self {
        self.default_theme = id.to_string();
        self
    }
    /// App token defaults. `theme` is `"dark"`, `"light"` or a built-in id. Later calls win per key.
    pub fn app_defaults(mut self, theme: &str, json: &'static str) -> Self {
        self.app_defaults.push((theme.to_string(), json));
        self
    }
}

// ---------------------------------------------------------------------------------------------
// The target trait (implemented by `nuk::glue!`).
// ---------------------------------------------------------------------------------------------

/// A Slint window the store can push tokens into. Implemented in the app crate by [`glue!`](crate::glue).
pub trait ThemeTarget {
    /// Set the kit tokens and the app tokens. Must not change anything when it fails.
    fn apply(&self, kit: &Value, app: &Value) -> Result<(), ApplyError>;
    /// Which top-level keys of the `app` section do not fit the app's Slint struct: `(path, message)` each.
    fn check_app(&self, app: &Value) -> Vec<(String, String)>;
}

/// Non-generic view of an attached window; holds only a `slint::Weak`.
trait AnyTarget {
    /// `None` when the window is gone.
    fn apply(&self, kit: &Value, app: &Value) -> Option<Result<(), ApplyError>>;
    fn check_app(&self, app: &Value) -> Option<Vec<(String, String)>>;
}

struct WeakTarget<T: ComponentHandle>(slint::Weak<T>);

impl<T: ThemeTarget + ComponentHandle + 'static> AnyTarget for WeakTarget<T> {
    fn apply(&self, kit: &Value, app: &Value) -> Option<Result<(), ApplyError>> {
        self.0.upgrade().map(|ui| ThemeTarget::apply(&ui, kit, app))
    }
    fn check_app(&self, app: &Value) -> Option<Vec<(String, String)>> {
        self.0.upgrade().map(|ui| ThemeTarget::check_app(&ui, app))
    }
}

#[derive(Clone)]
struct Target {
    key: u64,
    fixed: Option<ThemeId>,
    imp: Rc<dyn AnyTarget>,
}

// ---------------------------------------------------------------------------------------------
// Store internals.
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct Loaded {
    kit: KitTokens,
    /// Merged `app` section, colours still strings.
    app: Value,
    /// The base theme's `app` (what a bad key falls back to).
    app_base: Value,
}

#[derive(Clone, Debug)]
struct Entry {
    id: ThemeId,
    name: String,
    mode: Mode,
    origin: Origin,
    /// The usable tokens. For a theme that broke after loading, the last good ones.
    loaded: Option<Loaded>,
    diagnostics: Vec<Diagnostic>,
}

impl Entry {
    fn status(&self) -> ThemeStatus {
        let errors = self.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
        let warnings = self.diagnostics.len() - errors;
        if errors > 0 {
            ThemeStatus::Broken(errors)
        } else if warnings > 0 {
            ThemeStatus::Warnings(warnings)
        } else {
            ThemeStatus::Ok
        }
    }
    fn info(&self) -> ThemeInfo {
        ThemeInfo { id: self.id.clone(), name: self.name.clone(), mode: self.mode, origin: self.origin.clone(), status: self.status() }
    }
    fn usable(&self) -> bool {
        self.loaded.is_some() && !matches!(self.status(), ThemeStatus::Broken(_))
    }
}

/// A user theme source: a file (or a string) before parsing.
#[derive(Clone, Debug)]
pub(crate) struct UserFile {
    /// File stem (case-insensitive).
    pub(crate) stem: String,
    /// The file, or `None` for a theme added from a string.
    pub(crate) path: Option<PathBuf>,
    /// The text, or why it could not be read (too big, not UTF-8, sharing violation).
    pub(crate) content: Result<String, String>,
}

/// A change of the user theme set, from a scan or a watcher batch.
#[derive(Debug)]
pub(crate) enum UserFilesChange {
    /// The complete current set.
    #[cfg_attr(not(any(test, feature = "theme-files")), allow(dead_code))]
    Replace(Vec<UserFile>),
    /// Files that were added or changed, and stems that disappeared.
    Delta { upserts: Vec<UserFile>, removed: Vec<String> },
}

/// A theme after the pipeline, shared by the themes that extend it.
struct Built {
    name: String,
    mode: Mode,
    depth: usize,
    issues: Vec<Issue>,
    /// Present when the theme is usable.
    base: Option<Base>,
    kit: Option<KitTokens>,
    app_base: Value,
}

impl Built {
    fn failed(name: &str, mode: Mode, issues: Vec<Issue>) -> Built {
        Built { name: name.to_string(), mode, depth: 0, issues, base: None, kit: None, app_base: Value::Null }
    }
}

struct Compiler<'a> {
    builtins: &'a [(ThemeId, Rc<Built>)],
    sources: &'a BTreeMap<String, UserFile>,
    app_strict: bool,
    memo: HashMap<String, Rc<Built>>,
    stack: Vec<String>,
}

impl Compiler<'_> {
    fn user(&mut self, stem: &str) -> Rc<Built> {
        if let Some(b) = self.memo.get(stem) {
            return b.clone();
        }
        self.stack.push(stem.to_string());
        let built = Rc::new(self.build_user(stem));
        self.stack.pop();
        self.memo.insert(stem.to_string(), built.clone());
        built
    }

    fn lookup(&mut self, id: &ThemeId) -> Option<Rc<Built>> {
        if id.is_builtin() {
            return self.builtins.iter().find(|(b, _)| b == id).map(|(_, b)| b.clone());
        }
        self.sources.contains_key(id.stem()).then(|| self.user(id.stem()))
    }

    fn build_user(&mut self, stem: &str) -> Built {
        let src = &self.sources[stem];
        let text = match &src.content {
            Ok(t) => t,
            Err(m) => return Built::failed(stem, Mode::Dark, vec![Issue::error("", m.clone())]),
        };
        let header: Header = match parse::parse_header(text) {
            Ok(h) => h,
            Err(e) => return Built::failed(e.name.as_deref().unwrap_or(stem), e.mode.unwrap_or(Mode::Dark), e.issues),
        };
        let fail = |mut issues: Vec<Issue>, extra: Issue| {
            issues.push(extra);
            Built::failed(&header.name, header.mode, issues)
        };

        let base_id = match &header.extends {
            Some(s) => match s.parse::<ThemeId>() {
                Ok(id) => id,
                Err(e) => return fail(header.issues.clone(), Issue::error("extends", e.to_string())),
            },
            None => ThemeId::builtin(match header.mode {
                Mode::Dark => "liquid-dark",
                Mode::Light => "liquid-light",
            }),
        };
        if !base_id.is_builtin() && self.stack.iter().any(|s| s == base_id.stem()) {
            let mut chain = self.stack.clone();
            chain.push(base_id.stem().to_string());
            return fail(header.issues.clone(), Issue::error("extends", format!("extends cycle: {}", chain.join(" -> "))));
        }
        let Some(base) = self.lookup(&base_id) else {
            return fail(header.issues.clone(), Issue::error("extends", format!("unknown base theme `{base_id}`")));
        };
        let Some(base_data) = &base.base else {
            return fail(header.issues.clone(), Issue::error("extends", format!("base theme `{base_id}` is broken")));
        };
        let depth = base.depth + 1;
        if depth > parse::MAX_EXTENDS_DEPTH {
            return fail(
                header.issues.clone(),
                Issue::error("extends", format!("extends chain is too deep (at most {} levels)", parse::MAX_EXTENDS_DEPTH)),
            );
        }
        let composed = parse::compose(&header, Some(base_data), self.app_strict);
        let usable = composed.kit.is_some();
        Built {
            name: header.name.clone(),
            mode: header.mode,
            depth,
            issues: composed.issues,
            base: usable.then_some(Base { kit: composed.kit_merged, app: composed.app }),
            kit: composed.kit,
            app_base: base_data.app.clone(),
        }
    }
}

type Listener = Rc<RefCell<Box<dyn FnMut(&ThemeEvent)>>>;

pub(crate) struct Inner {
    cfg: ThemeStoreConfig,
    app_defaults: Vec<(String, Value)>,
    builtin_built: Vec<(ThemeId, Rc<Built>)>,
    builtins: Vec<Entry>,
    user: Vec<Entry>,
    user_sources: BTreeMap<String, UserFile>,
    selected: ThemeId,
    resolved: Resolved,
    overrides: SystemOverrides,
    targets: Vec<Target>,
    next_target: u64,
    listeners: Vec<Listener>,
    startup_events: Vec<ThemeEvent>,
}

impl Inner {
    fn find(&self, id: &ThemeId) -> Option<&Entry> {
        self.builtins.iter().chain(self.user.iter()).find(|e| &e.id == id)
    }

    fn find_mut(&mut self, id: &ThemeId) -> Option<&mut Entry> {
        self.builtins.iter_mut().chain(self.user.iter_mut()).find(|e| &e.id == id)
    }

    fn rebuild_user(&mut self) {
        let stems: Vec<String> = self.user_sources.keys().cloned().collect();
        let mut compiler = Compiler {
            builtins: &self.builtin_built,
            sources: &self.user_sources,
            app_strict: !self.app_defaults.is_empty(),
            memo: HashMap::new(),
            stack: Vec::new(),
        };
        let built: Vec<(String, Rc<Built>)> = stems.into_iter().map(|s| { let b = compiler.user(&s); (s, b) }).collect();

        let mut old: HashMap<ThemeId, Entry> = std::mem::take(&mut self.user).into_iter().map(|e| (e.id.clone(), e)).collect();
        let mut entries = Vec::new();
        for (stem, b) in built {
            let src = &self.user_sources[&stem];
            let id = ThemeId::user(&stem);
            let diagnostics = b
                .issues
                .iter()
                .map(|i| Diagnostic {
                    severity: i.severity,
                    theme: id.clone(),
                    file: src.path.clone(),
                    path: i.path.clone(),
                    message: i.message.clone(),
                })
                .collect();
            let loaded = match (&b.kit, &b.base) {
                (Some(kit), Some(base)) => {
                    Some(Loaded { kit: kit.clone(), app: base.app.clone(), app_base: b.app_base.clone() })
                }
                // Broken now: keep the last good tokens so a window that shows this theme does not flash.
                _ => old.remove(&id).and_then(|e| e.loaded),
            };
            entries.push(Entry {
                origin: src.path.clone().map_or(Origin::Memory, Origin::User),
                id,
                name: b.name.clone(),
                mode: b.mode,
                loaded,
                diagnostics,
            });
        }
        entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
        self.user = entries;
    }

    fn usable(&self, id: &ThemeId) -> bool {
        self.find(id).is_some_and(Entry::usable)
    }

    fn default_id(&self) -> ThemeId {
        self.cfg
            .default_theme
            .parse::<ThemeId>()
            .ok()
            .filter(|id| self.usable(id))
            .unwrap_or_else(|| ThemeId::builtin("liquid-dark"))
    }
}

fn app_root(defaults: &[(String, Value)], stem: &str, mode: Mode) -> Value {
    let mut root = Value::Object(Map::new());
    for (tag, v) in defaults {
        let applies = match tag.as_str() {
            "dark" => mode == Mode::Dark,
            "light" => mode == Mode::Light,
            t => t == stem || t.strip_prefix("builtin:") == Some(stem),
        };
        if applies {
            parse::merge_values(&mut root, v);
        }
    }
    root
}

fn valid_app_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

struct Prepared {
    resolved: Resolved,
    kit: Value,
    app: Value,
    list_changed: bool,
}

// ---------------------------------------------------------------------------------------------
// WP2 hooks. Empty here; WP2 fills the bodies (disk discovery, persisted selection, rescan).
// ---------------------------------------------------------------------------------------------

/// The resolved user theme folder (creating it and writing `schema.json` is part of the scan).
#[cfg(feature = "theme-files")]
fn hook_user_dir(cfg: &ThemeStoreConfig) -> Option<PathBuf> {
    files::user_dir(cfg)
}

/// First scan of the user folder, during `ThemeStore::new` (no events yet).
#[cfg(feature = "theme-files")]
fn hook_initial_scan(cfg: &ThemeStoreConfig) -> Vec<UserFile> {
    files::user_dir(cfg).map(|d| files::scan_dir(&d)).unwrap_or_default()
}

/// The persisted selection, when `Persist::KitFile`.
#[cfg(feature = "theme-files")]
fn hook_read_persisted(cfg: &ThemeStoreConfig) -> Option<ThemeId> {
    files::read_persisted(cfg)
}

/// Persist an explicit `select()`, when `Persist::KitFile`. Atomic write; errors are logged, not returned.
#[cfg(feature = "theme-files")]
fn hook_write_persisted(cfg: &ThemeStoreConfig, id: &ThemeId) {
    files::write_persisted(cfg, id);
}

/// A fresh scan for `reload()`: the complete current set, or `None` when there is no user folder.
#[cfg(feature = "theme-files")]
fn hook_rescan(cfg: &ThemeStoreConfig) -> Option<Vec<UserFile>> {
    files::user_dir(cfg).map(|d| files::scan_dir(&d))
}

// ---------------------------------------------------------------------------------------------
// ThemeStore.
// ---------------------------------------------------------------------------------------------

/// The live theme state. UI thread only (`!Send`). Cloning gives another handle to the same store.
#[derive(Clone)]
pub struct ThemeStore {
    inner: Rc<RefCell<Inner>>,
}

impl fmt::Debug for ThemeStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThemeStore").field("selected", &self.selected()).finish_non_exhaustive()
    }
}

impl ThemeStore {
    /// Load the built-in themes (and the user folder), and read the persisted selection.
    pub fn new(cfg: ThemeStoreConfig) -> Result<ThemeStore, StoreError> {
        if !valid_app_id(&cfg.app_id) {
            return Err(StoreError::InvalidAppId(cfg.app_id));
        }

        let mut app_defaults = Vec::new();
        for (tag, json) in &cfg.app_defaults {
            let err = |message: String| StoreError::AppDefaults { theme: tag.clone(), message };
            let known = matches!(tag.as_str(), "dark" | "light")
                || BUILTINS.iter().any(|(s, _)| tag == s || tag.strip_prefix("builtin:") == Some(s));
            if !known {
                return Err(err("expected \"dark\", \"light\" or a built-in theme id".into()));
            }
            match serde_json::from_str::<Value>(json) {
                Ok(v @ Value::Object(_)) => app_defaults.push((tag.clone(), v)),
                Ok(_) => return Err(err("the JSON must be an object".into())),
                Err(e) => return Err(err(format!("invalid JSON: {e}"))),
            }
        }

        let mut builtin_built = Vec::new();
        let mut builtins = Vec::new();
        for (stem, text) in BUILTINS {
            let id = ThemeId::builtin(stem);
            let broken = |message: String| StoreError::Builtin { id: id.clone(), message };
            let header = parse::parse_header(text).map_err(|e| broken(format!("{:?}", e.issues)))?;
            let composed = parse::compose(&header, None, false);
            if let Some(i) = composed.issues.first() {
                return Err(broken(format!("{}: {}", i.path, i.message)));
            }
            let kit = composed.kit.ok_or_else(|| broken("does not deserialize".into()))?;
            let root = app_root(&app_defaults, stem, header.mode);
            builtins.push(Entry {
                id: id.clone(),
                name: header.name.clone(),
                mode: header.mode,
                origin: Origin::Builtin,
                loaded: Some(Loaded { kit: kit.clone(), app: root.clone(), app_base: root.clone() }),
                diagnostics: Vec::new(),
            });
            builtin_built.push((
                id,
                Rc::new(Built {
                    name: header.name,
                    mode: header.mode,
                    depth: 0,
                    issues: Vec::new(),
                    base: Some(Base { kit: composed.kit_merged, app: root.clone() }),
                    kit: Some(kit),
                    app_base: root,
                }),
            ));
        }

        let placeholder = {
            let k = builtins[0].loaded.as_ref().map(|l| l.kit.clone()).ok_or_else(|| StoreError::Builtin {
                id: builtins[0].id.clone(),
                message: "not loaded".into(),
            })?;
            resolve(&k, builtins[0].mode, &SystemOverrides::default())
        };
        let mut inner = Inner {
            cfg,
            app_defaults,
            builtin_built,
            builtins,
            user: Vec::new(),
            user_sources: BTreeMap::new(),
            selected: ThemeId::builtin("liquid-dark"),
            resolved: placeholder,
            overrides: SystemOverrides::default(),
            targets: Vec::new(),
            next_target: 0,
            listeners: Vec::new(),
            startup_events: Vec::new(),
        };

        #[cfg(feature = "theme-files")]
        {
            for f in hook_initial_scan(&inner.cfg) {
                inner.user_sources.insert(f.stem.to_lowercase(), f);
            }
        }
        inner.rebuild_user();

        #[cfg(feature = "theme-files")]
        let persisted = if inner.cfg.persist == Persist::KitFile { hook_read_persisted(&inner.cfg) } else { None };
        #[cfg(not(feature = "theme-files"))]
        let persisted: Option<ThemeId> = None;

        let default = inner.default_id();
        inner.selected = match persisted {
            Some(p) if inner.usable(&p) => p,
            Some(p) => {
                inner.startup_events.push(ThemeEvent::Fallback { wanted: p, used: default.clone() });
                default
            }
            None => default,
        };
        let (kit, mode) = {
            let e = inner.find(&inner.selected).and_then(|e| e.loaded.as_ref().map(|l| (l.kit.clone(), e.mode)));
            e.ok_or_else(|| StoreError::Builtin { id: inner.selected.clone(), message: "not loaded".into() })?
        };
        inner.resolved = resolve(&kit, mode, &inner.overrides);

        Ok(ThemeStore { inner: Rc::new(RefCell::new(inner)) })
    }

    // -- attaching windows ------------------------------------------------------------------

    /// Attach a window: it follows the selected theme, and the current theme is applied at once.
    pub fn attach<T>(&self, ui: &T) -> Result<(), ApplyError>
    where
        T: ThemeTarget + ComponentHandle + 'static,
    {
        self.attach_inner(None, Rc::new(WeakTarget(ui.as_weak())))
    }

    /// Like [`attach`](Self::attach), but this window always shows `id` (the gallery's compare window).
    pub fn attach_fixed<T>(&self, ui: &T, id: &ThemeId) -> Result<(), ApplyError>
    where
        T: ThemeTarget + ComponentHandle + 'static,
    {
        self.attach_inner(Some(id.clone()), Rc::new(WeakTarget(ui.as_weak())))
    }

    fn attach_inner(&self, fixed: Option<ThemeId>, imp: Rc<dyn AnyTarget>) -> Result<(), ApplyError> {
        let (id, key) = {
            let mut i = self.inner.borrow_mut();
            let id = fixed.clone().unwrap_or_else(|| i.selected.clone());
            if !i.usable(&id) {
                return Err(ApplyError::new("", format!("theme `{id}` is unknown or broken")));
            }
            i.next_target += 1;
            let key = i.next_target;
            i.targets.push(Target { key, fixed, imp: imp.clone() });
            (id, key)
        };
        let result = self.prepare(&id, Some(&*imp)).and_then(|p| match imp.apply(&p.kit, &p.app) {
            Some(r) => r.map(|()| p.list_changed),
            None => Ok(p.list_changed),
        });
        match result {
            Ok(list_changed) => {
                if list_changed {
                    self.emit(&ThemeEvent::ListChanged);
                }
                Ok(())
            }
            Err(e) => {
                self.inner.borrow_mut().targets.retain(|t| t.key != key);
                eprintln!("nuk: {e}");
                Err(e)
            }
        }
    }

    // -- reading ----------------------------------------------------------------------------

    /// Built-ins first, then user themes by name.
    pub fn themes(&self) -> Vec<ThemeInfo> {
        let i = self.inner.borrow();
        i.builtins.iter().chain(i.user.iter()).map(Entry::info).collect()
    }

    /// The selected theme.
    pub fn selected(&self) -> ThemeId {
        self.inner.borrow().selected.clone()
    }

    /// The diagnostics of a theme (empty for an unknown id).
    pub fn diagnostics(&self, id: &ThemeId) -> Vec<Diagnostic> {
        self.inner.borrow().find(id).map(|e| e.diagnostics.clone()).unwrap_or_default()
    }

    /// The typed tokens of the selected theme (a clone, about 1 KB).
    pub fn kit(&self) -> KitTokens {
        let i = self.inner.borrow();
        // The selected theme always has tokens: `select` and the fallbacks only pick usable themes, and a
        // theme that breaks later keeps its last good tokens.
        i.find(&i.selected).and_then(|e| e.loaded.as_ref().map(|l| l.kit.clone())).unwrap_or_else(|| {
            unreachable!("the selected theme always has tokens")
        })
    }

    /// What was last applied: backdrop, mode and the render form.
    pub fn resolved(&self) -> Resolved {
        self.inner.borrow().resolved.clone()
    }

    /// The merged `app` section of the selected theme, with colour strings turned into colour objects (what
    /// the app's Slint struct deserializes from).
    pub fn app_value(&self) -> Value {
        let i = self.inner.borrow();
        let mut v = i.find(&i.selected).and_then(|e| e.loaded.as_ref().map(|l| l.app.clone())).unwrap_or(Value::Null);
        parse::convert_app_colours(&mut v);
        v
    }

    /// [`app_value`](Self::app_value) as a Rust type (optional: the Slint struct needs no Rust twin).
    pub fn app_tokens<A: serde::de::DeserializeOwned>(&self) -> Result<A, serde_json::Error> {
        serde_json::from_value(self.app_value())
    }

    /// The user theme folder, when there is one.
    pub fn user_dir(&self) -> Option<PathBuf> {
        #[cfg(feature = "theme-files")]
        return hook_user_dir(&self.inner.borrow().cfg);
        #[cfg(not(feature = "theme-files"))]
        None
    }

    // -- changing ---------------------------------------------------------------------------

    /// Select a theme and apply it at once on the UI thread. A broken or unknown theme is an error and
    /// nothing changes. The choice is persisted when configured.
    pub fn select(&self, id: &ThemeId) -> Result<(), SelectError> {
        {
            let i = self.inner.borrow();
            match i.find(id) {
                None => return Err(SelectError::Unknown(id.clone())),
                Some(e) if !e.usable() => return Err(SelectError::Broken(id.clone())),
                Some(_) => {}
            }
        }
        self.select_usable(id, true).map_err(SelectError::Apply)
    }

    fn select_usable(&self, id: &ThemeId, persist: bool) -> Result<(), ApplyError> {
        self.inner.borrow_mut().selected = id.clone();
        #[cfg(feature = "theme-files")]
        {
            if persist && self.inner.borrow().cfg.persist == Persist::KitFile {
                hook_write_persisted(&self.inner.borrow().cfg, id);
            }
        }
        #[cfg(not(feature = "theme-files"))]
        let _ = persist;
        self.apply_and_announce()
    }

    /// Rescan the user folder now.
    pub fn reload(&self) {
        #[cfg(feature = "theme-files")]
        {
            let files = hook_rescan(&self.inner.borrow().cfg);
            if let Some(files) = files {
                self.apply_user_files(UserFilesChange::Replace(files));
            }
        }
    }

    /// Store the OS accessibility state and re-apply the selected theme (no effect in Phase 2).
    pub fn set_system_overrides(&self, o: SystemOverrides) {
        self.inner.borrow_mut().overrides = o;
        let _ = self.apply_and_announce();
    }

    /// Watch the events of the store. A `Fallback` that happened while the store was created is delivered to
    /// the first listener.
    pub fn on_changed(&self, f: impl FnMut(&ThemeEvent) + 'static) {
        let listener: Listener = Rc::new(RefCell::new(Box::new(f)));
        let pending = {
            let mut i = self.inner.borrow_mut();
            i.listeners.push(listener.clone());
            std::mem::take(&mut i.startup_events)
        };
        for ev in pending {
            if let Ok(mut l) = listener.try_borrow_mut() {
                l(&ev);
            }
        }
    }

    /// Add a user theme from a string, as if a file `<stem>.json` existed (no disk). Returns its id; check
    /// [`themes`](Self::themes) and [`diagnostics`](Self::diagnostics) for the outcome. Replaces an earlier
    /// theme with the same stem.
    pub fn add_theme_json(&self, stem: &str, json: &str) -> ThemeId {
        let file = UserFile { stem: stem.to_string(), path: None, content: Ok(json.to_string()) };
        self.apply_user_files(UserFilesChange::Delta { upserts: vec![file], removed: Vec::new() });
        ThemeId::user(stem)
    }

    /// Start watching the user folder. Needs `Platform::init()` first (the watcher thread delivers through
    /// `slint::invoke_from_event_loop`).
    #[cfg(feature = "theme-watch")]
    pub fn watch(&self) -> Result<WatchGuard, WatchError> {
        watch::start(self)
    }

    // -- hand-off to WP2 --------------------------------------------------------------------

    /// A weak handle for the watcher's thread-local registry.
    #[cfg(feature = "theme-watch")]
    #[allow(dead_code)] // used by WP2's `watch.rs`
    pub(crate) fn downgrade(&self) -> std::rc::Weak<RefCell<Inner>> {
        Rc::downgrade(&self.inner)
    }

    /// Rebuild a store handle from a weak one.
    #[cfg(feature = "theme-watch")]
    #[allow(dead_code)] // used by WP2's `watch.rs`
    pub(crate) fn upgrade(weak: &std::rc::Weak<RefCell<Inner>>) -> Option<ThemeStore> {
        weak.upgrade().map(|inner| ThemeStore { inner })
    }

    /// Feed the user theme set. Parses and merges on the calling thread (a file is at most 256 KiB), then:
    /// emits `ListChanged`; with `NewFilePolicy::Select` selects a new, non-broken theme; re-applies when the
    /// selected theme's tokens changed; keeps the last good tokens when it broke; falls back to the default
    /// when it disappeared.
    pub(crate) fn apply_user_files(&self, change: UserFilesChange) {
        let (old_ids, old_selected, selected_id) = {
            let mut i = self.inner.borrow_mut();
            let old_ids: Vec<ThemeId> = i.user.iter().map(|e| e.id.clone()).collect();
            let selected_id = i.selected.clone();
            let old_selected = i.find(&selected_id).and_then(|e| e.loaded.clone());
            match change {
                UserFilesChange::Replace(files) => {
                    i.user_sources.clear();
                    for f in files {
                        i.user_sources.insert(f.stem.to_lowercase(), f);
                    }
                }
                UserFilesChange::Delta { upserts, removed } => {
                    for s in removed {
                        i.user_sources.remove(&s.to_lowercase());
                    }
                    for f in upserts {
                        i.user_sources.insert(f.stem.to_lowercase(), f);
                    }
                }
            }
            i.rebuild_user();
            // The selected theme is gone: point at the default before any event goes out, so a listener of
            // `ListChanged` that reads `kit()` never sees a selection without tokens. The windows are
            // switched (and `Fallback` is sent) below.
            if i.find(&selected_id).is_none() {
                i.selected = i.default_id();
            }
            (old_ids, old_selected, selected_id)
        };

        self.emit(&ThemeEvent::ListChanged);

        if self.inner.borrow().cfg.new_file_policy == NewFilePolicy::Select {
            let newest = {
                let i = self.inner.borrow();
                i.user.iter().filter(|e| !old_ids.contains(&e.id) && e.usable()).map(|e| e.id.clone()).next_back()
            };
            if let Some(id) = newest {
                let _ = self.select_usable(&id, true);
                return;
            }
        }

        let (exists, usable, new_loaded) = {
            let i = self.inner.borrow();
            let e = i.find(&selected_id);
            (e.is_some(), e.is_some_and(Entry::usable), e.and_then(|e| e.loaded.clone()))
        };
        if !exists {
            let used = self.inner.borrow().default_id();
            let _ = self.select_usable(&used, false);
            self.emit(&ThemeEvent::Fallback { wanted: selected_id, used });
        } else if usable && new_loaded != old_selected {
            let _ = self.apply_and_announce();
        }
    }

    // -- apply ------------------------------------------------------------------------------

    fn emit(&self, ev: &ThemeEvent) {
        let listeners = self.inner.borrow().listeners.clone();
        for l in listeners {
            // A listener that triggers another event while it runs does not see it (no re-entry).
            if let Ok(mut f) = l.try_borrow_mut() {
                f(ev);
            }
        }
    }

    fn apply_and_announce(&self) -> Result<(), ApplyError> {
        match self.apply_all() {
            Ok((id, elapsed)) => {
                self.emit(&ThemeEvent::Applied { id, elapsed });
                Ok(())
            }
            Err(e) => {
                eprintln!("nuk: {e}");
                Err(e)
            }
        }
    }

    /// Resolve the theme `id`, check the app section against a target, and build the two JSON values.
    fn prepare(&self, id: &ThemeId, checker: Option<&dyn AnyTarget>) -> Result<Prepared, ApplyError> {
        let (kit, mode, mut app, app_base, overrides) = {
            let i = self.inner.borrow();
            let e = i.find(id).ok_or_else(|| ApplyError::new("", format!("unknown theme `{id}`")))?;
            let l = e.loaded.as_ref().ok_or_else(|| ApplyError::new("", format!("theme `{id}` has no usable tokens")))?;
            (l.kit.clone(), e.mode, l.app.clone(), l.app_base.clone(), i.overrides)
        };
        let resolved = resolve(&kit, mode, &overrides);
        let kit_json = serde_json::to_value(&resolved.slint).map_err(|e| ApplyError::new("", e.to_string()))?;
        parse::convert_app_colours(&mut app);

        let mut list_changed = false;
        if let Some(failures) = checker.and_then(|t| t.check_app(&app)).filter(|f| !f.is_empty()) {
            let mut base = app_base;
            parse::convert_app_colours(&mut base);
            let mut diags = Vec::new();
            for (path, message) in failures {
                let top = path.split(['.', '[']).next().unwrap_or("").to_string();
                if let Some(map) = app.as_object_mut().filter(|_| !top.is_empty()) {
                    match base.get(&top) {
                        Some(b) => map.insert(top.clone(), b.clone()),
                        None => map.remove(&top),
                    };
                }
                diags.push((format!("app.{path}"), format!("{message}; using the base value")));
            }
            let mut i = self.inner.borrow_mut();
            if let Some(e) = i.find_mut(id) {
                let file = match &e.origin {
                    Origin::User(p) => Some(p.clone()),
                    _ => None,
                };
                for (path, message) in diags {
                    let d = Diagnostic { severity: Severity::Warning, theme: id.clone(), file: file.clone(), path, message };
                    if !e.diagnostics.contains(&d) {
                        e.diagnostics.push(d);
                        list_changed = true;
                    }
                }
            }
        }
        Ok(Prepared { resolved, kit: kit_json, app, list_changed })
    }

    /// Apply the current selection to every attached window. Returns the selected id and the elapsed time.
    fn apply_all(&self) -> Result<(ThemeId, Duration), ApplyError> {
        let start = Instant::now();
        let (targets, selected) = {
            let i = self.inner.borrow();
            (i.targets.clone(), i.selected.clone())
        };
        let checker = targets.first().map(|t| t.imp.clone());

        let mut prepared: Vec<(ThemeId, Prepared)> = Vec::new();
        let mut gone = Vec::new();
        let mut first_err: Option<ApplyError> = None;
        let mut list_changed = false;

        let wanted: Vec<ThemeId> = std::iter::once(selected.clone()).chain(targets.iter().filter_map(|t| t.fixed.clone())).collect();
        for id in wanted {
            if prepared.iter().all(|(p, _)| p != &id) {
                let p = self.prepare(&id, checker.as_deref())?;
                list_changed |= p.list_changed;
                prepared.push((id, p));
            }
        }

        for t in &targets {
            let id = t.fixed.as_ref().unwrap_or(&selected);
            let Some((_, p)) = prepared.iter().find(|(pid, _)| pid == id) else { continue };
            match t.imp.apply(&p.kit, &p.app) {
                None => gone.push(t.key),
                Some(Err(e)) => {
                    first_err.get_or_insert(e);
                }
                Some(Ok(())) => {}
            }
        }

        let sel = prepared.into_iter().find(|(id, _)| id == &selected).map(|(_, p)| p.resolved);
        {
            let mut i = self.inner.borrow_mut();
            i.targets.retain(|t| !gone.contains(&t.key));
            if let Some(r) = sel {
                i.resolved = r;
            }
        }
        if list_changed {
            self.emit(&ThemeEvent::ListChanged);
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok((selected, start.elapsed())),
        }
    }
}

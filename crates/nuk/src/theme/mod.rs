//! Theme tokens and the live [`ThemeStore`].
//!
//! - [`tokens`]: the token types (file form [`KitTokens`], render form [`SlintKit`]).
//! - `parse`: theme files: header, merge over a base, unknown keys, ranges, normalize.
//! - `resolve`: file form → render form, with the legibility floor and the quality ladder.
//! - [`contrast`]: WCAG contrast arithmetic and the table of required pairs.
//! - [`ThemeStore`]: the built-in themes, optional user themes, the selection, and the Slint windows that
//!   follow it. UI thread only.
//!
//! A theme is data: it carries no paths, no URLs and no code.

pub mod contrast;
mod parse;
mod resolve;
mod tokens;

#[cfg(feature = "theme-edit")]
pub mod edit;
#[cfg(feature = "theme-files")]
mod files;
#[cfg(feature = "theme-watch")]
mod watch;

#[cfg(test)]
mod mock;
#[cfg(test)]
mod tests;

pub use contrast::{PageLegibility, PairKind, PairResult};
pub use resolve::{LevelLegibility, Resolved, SystemOverrides, effective_quality, resolve, resolve_with};
pub use tokens::*;
#[cfg(feature = "theme-watch")]
pub use watch::{WatchError, WatchGuard};

use parse::{Base, Issue, Parsed};
use serde_json::{Map, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Built-in themes: stem and source. Both are complete on their own.
const BUILTINS: [(&str, &str); 2] = [
    ("liquid-dark", include_str!("../../themes/liquid-dark.json")),
    ("liquid-light", include_str!("../../themes/liquid-light.json")),
];

/// The built-in `schema.json` (copied into the user theme folder by the `theme-files` code).
#[cfg(feature = "theme-files")]
pub(crate) const SCHEMA_JSON: &str = include_str!("../../themes/schema.json");

// ---------------------------------------------------------------------------------------------
// Ids, modes, status.
// ---------------------------------------------------------------------------------------------

/// A theme id: `builtin:<stem>` or `user:<file stem, lowercased>`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThemeId(String);

impl ThemeId {
    /// `builtin:<stem>`, lowercased.
    pub fn builtin(stem: &str) -> ThemeId {
        ThemeId(format!("builtin:{}", stem.to_lowercase()))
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

/// Why [`ThemeStore::select`] failed. Nothing changes on failure: the selection, the persisted file and the
/// windows stay as they were (for `Apply`, the previous theme is applied again).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectError {
    /// No theme has this id.
    Unknown(ThemeId),
    /// The theme has errors.
    Broken(ThemeId),
    /// Applying the theme to a window failed.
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
    /// `default_theme` is not a theme id, or names a built-in theme that does not exist.
    DefaultTheme {
        /// The string that was given.
        id: String,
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
            StoreError::DefaultTheme { id, message } => write!(f, "default_theme(`{id}`): {message}"),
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
    /// The theme used when nothing is persisted (or the persisted one is broken). A string that is not a theme
    /// id, or a built-in id that does not exist, makes [`ThemeStore::new`] fail with
    /// [`StoreError::DefaultTheme`]. A `user:` id that has no file at hand is accepted and falls back to
    /// `builtin:liquid-dark`.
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
    /// `false` once the window is gone.
    fn alive(&self) -> bool;
}

struct WeakTarget<T: ComponentHandle>(slint::Weak<T>);

impl<T: ThemeTarget + ComponentHandle + 'static> AnyTarget for WeakTarget<T> {
    fn apply(&self, kit: &Value, app: &Value) -> Option<Result<(), ApplyError>> {
        self.0.upgrade().map(|ui| ThemeTarget::apply(&ui, kit, app))
    }
    fn check_app(&self, app: &Value) -> Option<Vec<(String, String)>> {
        self.0.upgrade().map(|ui| ThemeTarget::check_app(&ui, app))
    }
    fn alive(&self) -> bool {
        self.0.upgrade().is_some()
    }
}

#[derive(Clone)]
struct Target {
    key: u64,
    /// The theme a fixed window wants (`attach_fixed`); never changed after the attach, so a theme that comes back
    /// is shown again. `None`: the window follows the selection.
    fixed: Option<ThemeId>,
    /// What a fixed window shows now: `fixed`, or the default theme while `fixed` cannot be prepared.
    shown: Option<ThemeId>,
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
    /// Stem of the built-in theme at the end of the `extends` chain. A bad `app` key falls back to the app's
    /// registered defaults for this theme (see `app_root`).
    root: String,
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

/// A user theme source: a file (or a string) as it was read.
///
/// `Send`, so the watch worker can build it: it reads the file, hashes it and parses it
/// ([`prepare`](Self::prepare)) off the UI thread.
#[derive(Clone, Debug)]
pub(crate) struct UserFile {
    /// File stem (case-insensitive).
    pub(crate) stem: String,
    /// The file, or `None` for a theme added from a string.
    pub(crate) path: Option<PathBuf>,
    /// The text, or why it could not be read (too big, not UTF-8, sharing violation).
    pub(crate) content: Result<String, String>,
    /// Hash of `content`: the key of the store's caches.
    pub(crate) hash: u64,
    /// The parse result, when the worker made it already. Otherwise the store parses on a cache miss.
    pub(crate) parsed: Option<Arc<Parsed>>,
}

impl UserFile {
    pub(crate) fn new(stem: impl Into<String>, path: Option<PathBuf>, content: Result<String, String>) -> UserFile {
        let mut h = DefaultHasher::new();
        content.hash(&mut h);
        UserFile { stem: stem.into(), path, content, hash: h.finish(), parsed: None }
    }

    /// Parse now (idempotent). The watch worker calls this, so a changed file never costs the UI thread a parse.
    #[cfg(any(test, feature = "theme-watch"))]
    pub(crate) fn prepare(mut self) -> UserFile {
        if self.parsed.is_none() {
            self.parsed = Some(Arc::new(self.parse()));
        }
        self
    }

    fn parse(&self) -> Parsed {
        match &self.content {
            Ok(text) => parse::parse_header(text),
            Err(why) => Err(parse::HeaderError::whole_file(why.clone())),
        }
    }
}

/// A change of the user theme set, from a scan or a watcher batch.
#[derive(Debug)]
pub(crate) enum UserFilesChange {
    /// The complete current set.
    #[cfg(any(test, feature = "theme-files"))]
    Replace(Vec<UserFile>),
    /// Files that were added or changed, and stems that disappeared.
    Delta { upserts: Vec<UserFile>, removed: Vec<String> },
}

/// A user theme source inside the store: what is left of a [`UserFile`] once it is parsed.
struct Source {
    path: Option<PathBuf>,
    hash: u64,
    parsed: Arc<Parsed>,
}

impl Source {
    /// `prev`: the source this one replaces. Same hash means same text, so its parse result is reused.
    fn from_file(prev: Option<&Source>, f: UserFile) -> (String, Source) {
        let key = f.stem.to_lowercase();
        let parsed = match (&f.parsed, prev) {
            (Some(p), _) => p.clone(),
            (None, Some(p)) if p.hash == f.hash => p.parsed.clone(),
            (None, _) => Arc::new(f.parse()),
        };
        (key, Source { path: f.path, hash: f.hash, parsed })
    }
}

/// A theme after the pipeline, shared by the themes that extend it.
struct Built {
    /// Unique per build: a theme that extends this one is rebuilt when it changes.
    generation: u64,
    name: String,
    mode: Mode,
    depth: usize,
    issues: Vec<Issue>,
    /// Present when the theme is usable.
    base: Option<Base>,
    kit: Option<KitTokens>,
    /// Stem of the built-in at the end of the chain.
    root: String,
}

impl Built {
    fn failed(name: &str, mode: Mode, issues: Vec<Issue>) -> Built {
        Built { generation: 0, name: name.to_string(), mode, depth: 0, issues, base: None, kit: None, root: String::new() }
    }
}

/// A user theme composed over its base, with what it was built from. Valid while the text, the base build and
/// the strictness of the `app` merge are the same.
struct CachedBuild {
    hash: u64,
    base_generation: u64,
    app_strict: bool,
    built: Rc<Built>,
}

struct Compiler<'a> {
    builtins: &'a [(ThemeId, Rc<Built>)],
    sources: &'a BTreeMap<String, Source>,
    app_strict: bool,
    cache: &'a mut HashMap<String, CachedBuild>,
    next_generation: &'a mut u64,
    memo: HashMap<String, Rc<Built>>,
    stack: Vec<String>,
}

impl Compiler<'_> {
    fn user(&mut self, stem: &str) -> Rc<Built> {
        if let Some(b) = self.memo.get(stem) {
            return b.clone();
        }
        self.stack.push(stem.to_string());
        let built = self.build_user(stem);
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

    fn build_user(&mut self, stem: &str) -> Rc<Built> {
        let sources = self.sources;
        let src = &sources[stem];
        let header = match &*src.parsed {
            Ok(h) => h,
            Err(e) => {
                return Rc::new(Built::failed(e.name.as_deref().unwrap_or(stem), e.mode.unwrap_or(Mode::Dark), e.issues.clone()));
            }
        };
        let fail = |extra: Issue| Rc::new(Built::failed(&header.name, header.mode, header.issues_with(extra)));

        let base_id = match &header.extends {
            Some(s) => match s.parse::<ThemeId>() {
                Ok(id) => id,
                Err(e) => return fail(Issue::error("extends", e.to_string())),
            },
            None => ThemeId::builtin(match header.mode {
                Mode::Dark => "liquid-dark",
                Mode::Light => "liquid-light",
            }),
        };
        if !base_id.is_builtin() && self.stack.iter().any(|s| s == base_id.stem()) {
            let mut chain = self.stack.clone();
            chain.push(base_id.stem().to_string());
            return fail(Issue::error("extends", format!("extends cycle: {}", chain.join(" -> "))));
        }
        let Some(base) = self.lookup(&base_id) else {
            return fail(Issue::error("extends", format!("unknown base theme `{base_id}`")));
        };
        let Some(base_data) = &base.base else {
            return fail(Issue::error("extends", format!("base theme `{base_id}` is broken")));
        };
        let depth = base.depth + 1;
        if depth > parse::MAX_EXTENDS_DEPTH {
            return fail(Issue::error("extends", format!("extends chain is too deep (at most {} levels)", parse::MAX_EXTENDS_DEPTH)));
        }

        // Unchanged text over an unchanged base: nothing to do.
        if let Some(c) = self.cache.get(stem)
            && c.hash == src.hash
            && c.base_generation == base.generation
            && c.app_strict == self.app_strict
        {
            return c.built.clone();
        }
        let composed = parse::compose(header, Some(base_data), self.app_strict);
        let usable = composed.kit.is_some();
        *self.next_generation += 1;
        let built = Rc::new(Built {
            generation: *self.next_generation,
            name: header.name.clone(),
            mode: header.mode,
            depth,
            issues: composed.issues,
            base: usable.then_some(Base { kit: composed.kit_merged, app: composed.app }),
            kit: composed.kit,
            root: base.root.clone(),
        });
        self.cache.insert(
            stem.to_string(),
            CachedBuild { hash: src.hash, base_generation: base.generation, app_strict: self.app_strict, built: built.clone() },
        );
        built
    }
}

type Listener = Rc<RefCell<Box<dyn FnMut(&ThemeEvent)>>>;

pub(crate) struct Inner {
    cfg: ThemeStoreConfig,
    app_defaults: Vec<(String, Value)>,
    builtin_built: Vec<(ThemeId, Rc<Built>)>,
    builtins: Vec<Entry>,
    user: Vec<Entry>,
    /// The user themes by lowercase stem, parsed.
    user_sources: BTreeMap<String, Source>,
    /// The composed user themes, kept between rebuilds (see [`CachedBuild`]).
    build_cache: HashMap<String, CachedBuild>,
    next_generation: u64,
    selected: ThemeId,
    resolved: Resolved,
    overrides: SystemOverrides,
    /// The app's or user's glass quality ceiling ([`ThemeStore::set_glass_quality`]).
    quality_ceiling: GlassQuality,
    targets: Vec<Target>,
    next_target: u64,
    listeners: Vec<Listener>,
    /// Set when the persisted theme could not be used at startup; cleared by the next explicit selection.
    startup_fallback: Option<ThemeEvent>,
    /// The tokens of the first built-in theme: what `kit()` returns if the selection ever has none.
    fallback_kit: KitTokens,
}

impl Inner {
    fn find(&self, id: &ThemeId) -> Option<&Entry> {
        self.builtins.iter().chain(self.user.iter()).find(|e| &e.id == id)
    }

    fn find_mut(&mut self, id: &ThemeId) -> Option<&mut Entry> {
        self.builtins.iter_mut().chain(self.user.iter_mut()).find(|e| &e.id == id)
    }

    /// Take a scan or a watcher batch into `user_sources`. Parsing happens here only for text that was not
    /// parsed by the watch worker and that is not the same as before.
    fn set_sources(&mut self, change: UserFilesChange) {
        match change {
            #[cfg(any(test, feature = "theme-files"))]
            UserFilesChange::Replace(files) => {
                let old = std::mem::take(&mut self.user_sources);
                for f in files {
                    let (key, src) = Source::from_file(old.get(&f.stem.to_lowercase()), f);
                    self.user_sources.insert(key, src);
                }
            }
            UserFilesChange::Delta { upserts, removed } => {
                for s in removed {
                    self.user_sources.remove(&s.to_lowercase());
                }
                for f in upserts {
                    let (key, src) = Source::from_file(self.user_sources.get(&f.stem.to_lowercase()), f);
                    self.user_sources.insert(key, src);
                }
            }
        }
    }

    /// Lowercase stems of the themes that come from a file.
    #[cfg(feature = "theme-watch")]
    fn file_stems(&self) -> std::collections::HashSet<String> {
        self.user_sources.iter().filter(|(_, s)| s.path.is_some()).map(|(k, _)| k.clone()).collect()
    }

    /// Compose the user themes. Only a changed text, or a theme whose base was rebuilt, costs a merge; the rest
    /// comes from `build_cache`.
    fn rebuild_user(&mut self) {
        let stems: Vec<String> = self.user_sources.keys().cloned().collect();
        let mut compiler = Compiler {
            builtins: &self.builtin_built,
            sources: &self.user_sources,
            app_strict: !self.app_defaults.is_empty(),
            cache: &mut self.build_cache,
            next_generation: &mut self.next_generation,
            memo: HashMap::new(),
            stack: Vec::new(),
        };
        let built: Vec<(String, Rc<Built>)> = stems.into_iter().map(|s| { let b = compiler.user(&s); (s, b) }).collect();
        self.build_cache.retain(|stem, _| self.user_sources.contains_key(stem));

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
                (Some(kit), Some(base)) => Some(Loaded { kit: kit.clone(), app: base.app.clone(), root: b.root.clone() }),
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

    /// The tokens behind the theme each fixed window wants (`None`: the theme is gone or has no tokens), in the order
    /// of the windows. What `apply_user_files` compares before and after a change of the files.
    fn fixed_tokens(&self) -> Vec<Option<Loaded>> {
        self.targets.iter().filter_map(|t| t.fixed.as_ref()).map(|id| self.find(id).and_then(|e| e.loaded.clone())).collect()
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

        let default_error = |message: &str| StoreError::DefaultTheme { id: cfg.default_theme.clone(), message: message.to_string() };
        match cfg.default_theme.parse::<ThemeId>() {
            Err(e) => return Err(default_error(&e.to_string())),
            Ok(id) if id.is_builtin() && !BUILTINS.iter().any(|(s, _)| id.stem() == *s) => {
                return Err(default_error("no such built-in theme"));
            }
            Ok(_) => {}
        }

        let mut next_generation = 0;
        let mut builtin_built = Vec::new();
        let mut builtins = Vec::new();
        for (stem, text) in BUILTINS {
            let id = ThemeId::builtin(stem);
            let broken = |message: String| StoreError::Builtin { id: id.clone(), message };
            let header = parse::parse_header(text).map_err(|e| broken(format!("{:?}", e.issues)))?;
            if !header.issues.is_empty() {
                return Err(broken(format!("{:?}", header.issues)));
            }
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
                loaded: Some(Loaded { kit: kit.clone(), app: root.clone(), root: stem.to_string() }),
                diagnostics: Vec::new(),
            });
            next_generation += 1;
            builtin_built.push((
                id,
                Rc::new(Built {
                    generation: next_generation,
                    name: header.name,
                    mode: header.mode,
                    depth: 0,
                    issues: Vec::new(),
                    base: Some(Base { kit: composed.kit_merged, app: root }),
                    kit: Some(kit),
                    root: stem.to_string(),
                }),
            ));
        }

        let (fallback_kit, fallback_mode) = {
            let first = &builtins[0];
            let kit = first.loaded.as_ref().map(|l| l.kit.clone()).ok_or_else(|| StoreError::Builtin {
                id: first.id.clone(),
                message: "not loaded".into(),
            })?;
            (kit, first.mode)
        };
        let mut inner = Inner {
            cfg,
            app_defaults,
            builtin_built,
            builtins,
            user: Vec::new(),
            user_sources: BTreeMap::new(),
            build_cache: HashMap::new(),
            next_generation,
            selected: ThemeId::builtin("liquid-dark"),
            resolved: resolve(&fallback_kit, fallback_mode, &SystemOverrides::default()),
            overrides: SystemOverrides::default(),
            quality_ceiling: GlassQuality::Full,
            targets: Vec::new(),
            next_target: 0,
            listeners: Vec::new(),
            startup_fallback: None,
            fallback_kit,
        };

        #[cfg(feature = "theme-files")]
        if let Some(dir) = files::user_dir(&inner.cfg) {
            inner.set_sources(UserFilesChange::Replace(files::scan_dir(&dir)));
        }
        inner.rebuild_user();

        #[cfg(feature = "theme-files")]
        let persisted = if inner.cfg.persist == Persist::KitFile { files::read_persisted(&inner.cfg) } else { None };
        #[cfg(not(feature = "theme-files"))]
        let persisted: Option<ThemeId> = None;

        let default = inner.default_id();
        inner.selected = match persisted {
            Some(p) if inner.usable(&p) => p,
            Some(p) => {
                inner.startup_fallback = Some(ThemeEvent::Fallback { wanted: p, used: default.clone() });
                default
            }
            None => default,
        };
        let (kit, mode) = {
            let e = inner.find(&inner.selected).and_then(|e| e.loaded.as_ref().map(|l| (l.kit.clone(), e.mode)));
            e.ok_or_else(|| StoreError::Builtin { id: inner.selected.clone(), message: "not loaded".into() })?
        };
        inner.resolved = resolve_with(&kit, mode, &inner.overrides, inner.quality_ceiling);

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

    /// A window that follows the selection always gets one: when the selected theme cannot be applied to it,
    /// the store falls back to the default theme (not persisted, `Fallback` is sent). A window fixed to a theme
    /// is refused when that theme is unknown or broken.
    fn attach_inner(&self, fixed: Option<ThemeId>, imp: Rc<dyn AnyTarget>) -> Result<(), ApplyError> {
        let key = {
            let mut i = self.inner.borrow_mut();
            if let Some(id) = &fixed
                && !i.usable(id)
            {
                return Err(ApplyError::new("", format!("theme `{id}` is unknown or broken")));
            }
            i.next_target += 1;
            let key = i.next_target;
            i.targets.push(Target { key, fixed: fixed.clone(), shown: fixed.clone(), imp: imp.clone() });
            key
        };
        let id = fixed.clone().unwrap_or_else(|| self.selected());
        let applied = self.prepare(&id, Some(&*imp)).and_then(|p| match imp.apply(&p.kit, &p.app) {
            Some(r) => r.map(|()| p.list_changed),
            None => Ok(p.list_changed),
        });
        let error = match applied {
            Ok(list_changed) => {
                if list_changed {
                    self.emit(&ThemeEvent::ListChanged);
                }
                return Ok(());
            }
            Err(e) => e,
        };
        eprintln!("nuk: {error}");

        let default = self.inner.borrow().default_id();
        if fixed.is_none() && default != id && self.switch_to(&default, false).is_ok() {
            eprintln!("nuk: showing `{default}` instead of `{id}`");
            self.emit(&ThemeEvent::Fallback { wanted: id, used: default });
            return Ok(());
        }
        self.inner.borrow_mut().targets.retain(|t| t.key != key);
        Err(error)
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
        // The selected theme always has tokens (`select` and the fallbacks only pick usable themes, and a theme
        // that breaks later keeps its last good tokens). If that ever failed, show the first built-in.
        i.find(&i.selected).and_then(|e| e.loaded.as_ref().map(|l| l.kit.clone())).unwrap_or_else(|| i.fallback_kit.clone())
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
        return files::user_dir(&self.inner.borrow().cfg);
        #[cfg(not(feature = "theme-files"))]
        None
    }

    /// The `Fallback` event of the startup, when the persisted theme could not be used and the default was
    /// selected instead (`None` otherwise, and after the first explicit selection).
    ///
    /// Events are only sent to listeners that exist when they happen, and the startup happens inside
    /// [`new`](Self::new), before any listener can exist: so every listener, not only the first, asks for it
    /// here once it is registered:
    ///
    /// ```ignore
    /// store.on_changed(handle);
    /// if let Some(ev) = store.startup_fallback() { handle_now(&ev); }
    /// ```
    pub fn startup_fallback(&self) -> Option<ThemeEvent> {
        self.inner.borrow().startup_fallback.clone()
    }

    // -- changing ---------------------------------------------------------------------------

    /// Select a theme and apply it at once on the UI thread, then persist the choice when configured (only for
    /// a theme that comes from a file or the kit, never one from [`add_theme_json`](Self::add_theme_json)).
    ///
    /// All or nothing: a broken or unknown theme, or a failure while applying, is an error, and the selection,
    /// the persisted file and the windows stay as they were.
    pub fn select(&self, id: &ThemeId) -> Result<(), SelectError> {
        {
            let i = self.inner.borrow();
            match i.find(id) {
                None => return Err(SelectError::Unknown(id.clone())),
                Some(e) if !e.usable() => return Err(SelectError::Broken(id.clone())),
                Some(_) => {}
            }
        }
        self.switch_to(id, true).map_err(SelectError::Apply)
    }

    /// Rescan the user folder now.
    pub fn reload(&self) {
        #[cfg(feature = "theme-files")]
        {
            let dir = files::user_dir(&self.inner.borrow().cfg);
            if let Some(dir) = dir {
                self.apply_user_files(UserFilesChange::Replace(files::scan_dir(&dir)));
            }
        }
    }

    /// Store the OS accessibility state and re-apply the selected theme: transparency off makes the glass `off`,
    /// animations off zeroes the motion tokens, high contrast has no effect yet.
    pub fn set_system_overrides(&self, o: SystemOverrides) {
        self.inner.borrow_mut().overrides = o;
        let _ = self.apply_and_announce();
    }

    /// App or user ceiling for the glass: the effective quality is min(theme `glass.quality`, this, the system
    /// override). Re-applies the selected theme at once (every window), even when nothing changes.
    pub fn set_glass_quality(&self, q: GlassQuality) {
        self.inner.borrow_mut().quality_ceiling = q;
        let _ = self.apply_and_announce();
    }

    /// Watch the events of the store. Events from before the listener existed are not replayed: see
    /// [`startup_fallback`](Self::startup_fallback).
    pub fn on_changed(&self, f: impl FnMut(&ThemeEvent) + 'static) {
        let listener: Listener = Rc::new(RefCell::new(Box::new(f)));
        self.inner.borrow_mut().listeners.push(listener);
    }

    /// Add a user theme from a string, as if a file `<stem>.json` existed (no disk). Returns its id; check
    /// [`themes`](Self::themes) and [`diagnostics`](Self::diagnostics) for the outcome. Replaces an earlier
    /// theme with the same stem. With [`NewFilePolicy::Select`] it is selected, but never persisted: it has no
    /// file to come back to.
    pub fn add_theme_json(&self, stem: &str, json: &str) -> ThemeId {
        let file = UserFile::new(stem, None, Ok(json.to_string()));
        self.apply_user_files(UserFilesChange::Delta { upserts: vec![file], removed: Vec::new() });
        ThemeId::user(stem)
    }

    /// Start watching the user folder. Needs `Platform::init()` first (the watcher thread delivers through
    /// `slint::invoke_from_event_loop`).
    #[cfg(feature = "theme-watch")]
    pub fn watch(&self) -> Result<WatchGuard, WatchError> {
        watch::start(self)
    }

    /// A weak handle for the watcher's thread-local registry.
    #[cfg(feature = "theme-watch")]
    pub(crate) fn downgrade(&self) -> std::rc::Weak<RefCell<Inner>> {
        Rc::downgrade(&self.inner)
    }

    /// Rebuild a store handle from a weak one.
    #[cfg(feature = "theme-watch")]
    pub(crate) fn upgrade(weak: &std::rc::Weak<RefCell<Inner>>) -> Option<ThemeStore> {
        weak.upgrade().map(|inner| ThemeStore { inner })
    }

    /// Lowercase stems of the themes that were read from a file: what the watcher knows at its start.
    #[cfg(feature = "theme-watch")]
    pub(crate) fn file_stems(&self) -> std::collections::HashSet<String> {
        self.inner.borrow().file_stems()
    }

    /// Feed the user theme set (a scan, or a watcher batch whose files the worker already parsed). Merges on
    /// the calling thread, reusing every theme whose text and base did not change, then: emits `ListChanged`;
    /// with `NewFilePolicy::Select` selects a new, non-broken theme; re-applies when the selected theme's
    /// tokens changed; keeps the last good tokens when it broke; falls back to the default when it disappeared.
    pub(crate) fn apply_user_files(&self, change: UserFilesChange) {
        let (old_ids, old_selected, selected_id, old_fixed) = {
            let mut i = self.inner.borrow_mut();
            let old_ids: Vec<ThemeId> = i.user.iter().map(|e| e.id.clone()).collect();
            let selected_id = i.selected.clone();
            let old_selected = i.find(&selected_id).and_then(|e| e.loaded.clone());
            // The tokens behind every window fixed to a theme (None: the theme is gone or has none).
            let old_fixed = i.fixed_tokens();
            i.set_sources(change);
            i.rebuild_user();
            // The selected theme is gone: point at the default before any event goes out, so a listener of
            // `ListChanged` that reads `kit()` never sees a selection without tokens. The windows are
            // switched (and `Fallback` is sent) below.
            if i.find(&selected_id).is_none() {
                i.selected = i.default_id();
            }
            (old_ids, old_selected, selected_id, old_fixed)
        };

        self.emit(&ThemeEvent::ListChanged);

        if self.inner.borrow().cfg.new_file_policy == NewFilePolicy::Select {
            let newest = {
                let i = self.inner.borrow();
                i.user.iter().filter(|e| !old_ids.contains(&e.id) && e.usable()).map(|e| e.id.clone()).next_back()
            };
            if let Some(id) = newest {
                let _ = self.switch_to(&id, true);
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
            let _ = self.switch_to(&used, false);
            self.emit(&ThemeEvent::Fallback { wanted: selected_id, used });
        } else if (usable && new_loaded != old_selected) || self.inner.borrow().fixed_tokens() != old_fixed {
            // The selected theme changed, or the theme of a fixed window did (an edit, a deletion, a file that is
            // back): `apply_all` also brings each fixed window to what it wants, or to the default while it cannot.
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

    /// Re-apply the current selection (an edited file, new system overrides) and announce it.
    fn apply_and_announce(&self) -> Result<(), ApplyError> {
        let selected = self.selected();
        self.switch_to(&selected, false)
    }

    /// Make `id` the selection: apply it to every window first, and only when that worked commit it (the
    /// selection and what [`resolved`](Self::resolved) reports), persist it when `explicit`, and announce it.
    /// On failure nothing is committed and nothing is persisted, and the windows get the previous selection
    /// back.
    fn switch_to(&self, id: &ThemeId, explicit: bool) -> Result<(), ApplyError> {
        let previous = self.selected();
        let done = match self.apply_all(id) {
            Ok(done) => done,
            Err(e) => {
                eprintln!("nuk: {e}");
                if &previous != id && let Err(again) = self.apply_all(&previous) {
                    eprintln!("nuk: cannot put `{previous}` back: {again}");
                }
                return Err(e);
            }
        };
        if explicit {
            self.inner.borrow_mut().startup_fallback = None;
            self.persist(id);
        }
        if done.list_changed {
            self.emit(&ThemeEvent::ListChanged);
        }
        self.emit(&ThemeEvent::Applied { id: id.clone(), elapsed: done.elapsed });
        Ok(())
    }

    /// Write the selection when `Persist::KitFile` is on and the theme has a file (or is a built-in): an id
    /// that nothing can load again must not be written.
    fn persist(&self, id: &ThemeId) {
        #[cfg(feature = "theme-files")]
        {
            let i = self.inner.borrow();
            let backed = i.find(id).is_some_and(|e| e.origin != Origin::Memory);
            if backed && i.cfg.persist == Persist::KitFile {
                files::write_persisted(&i.cfg, id);
            }
        }
        #[cfg(not(feature = "theme-files"))]
        let _ = id;
    }

    /// Resolve the theme `id`, check the app section against a target, and build the two JSON values.
    fn prepare(&self, id: &ThemeId, checker: Option<&dyn AnyTarget>) -> Result<Prepared, ApplyError> {
        let (kit, mode, mut app, mut defaults, overrides, ceiling) = {
            let i = self.inner.borrow();
            let e = i.find(id).ok_or_else(|| ApplyError::new("", format!("unknown theme `{id}`")))?;
            let l = e.loaded.as_ref().ok_or_else(|| ApplyError::new("", format!("theme `{id}` has no usable tokens")))?;
            (l.kit.clone(), e.mode, l.app.clone(), app_root(&i.app_defaults, &l.root, e.mode), i.overrides, i.quality_ceiling)
        };
        let resolved = resolve_with(&kit, mode, &overrides, ceiling);
        let kit_json = serde_json::to_value(&resolved.slint).map_err(|e| ApplyError::new("", e.to_string()))?;
        parse::convert_app_colours(&mut app);

        let mut list_changed = false;
        if let Some(failures) = checker.and_then(|t| t.check_app(&app)).filter(|f| !f.is_empty()) {
            // A key the app's Slint struct rejects falls back to the app's own registered default, never to
            // what a base theme says: the base may carry the same bad value.
            parse::convert_app_colours(&mut defaults);
            let mut diags = Vec::new();
            for (path, message) in failures {
                let top = path.split(['.', '[']).next().unwrap_or("").to_string();
                if let Some(map) = app.as_object_mut().filter(|_| !top.is_empty()) {
                    match defaults.get(&top) {
                        Some(d) => map.insert(top.clone(), d.clone()),
                        None => map.remove(&top),
                    };
                }
                diags.push((format!("app.{path}"), format!("{message}; using the app default")));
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

    /// Apply `selected` to every attached window that follows the selection, and each fixed window's own theme.
    ///
    /// Only a failure on `selected` is fatal (`Err`, nothing committed). A window fixed to a theme that is gone
    /// is logged and pointed at the default theme, and the other windows carry on. On success the selection
    /// and `resolved` are committed before this returns, so a listener that runs afterwards sees them.
    fn apply_all(&self, selected: &ThemeId) -> Result<Done, ApplyError> {
        let start = Instant::now();
        let (targets, default) = {
            let mut i = self.inner.borrow_mut();
            // Dead windows go first: the first live one checks the app section.
            i.targets.retain(|t| t.imp.alive());
            (i.targets.clone(), i.default_id())
        };
        let checker = targets.first().map(|t| t.imp.clone());

        let mut prepared: Vec<(ThemeId, Prepared)> = Vec::new();
        let mut list_changed = false;
        let sel = self.prepare(selected, checker.as_deref())?;
        list_changed |= sel.list_changed;
        prepared.push((selected.clone(), sel));

        // The theme each window shows: its fixed one, if it can still be prepared, else the default.
        let mut shows: Vec<(u64, ThemeId)> = Vec::new();
        for t in &targets {
            let Some(fixed) = &t.fixed else { continue };
            let id = if prepared.iter().any(|(p, _)| p == fixed) {
                fixed.clone()
            } else {
                match self.prepare(fixed, checker.as_deref()) {
                    Ok(p) => {
                        list_changed |= p.list_changed;
                        prepared.push((fixed.clone(), p));
                        fixed.clone()
                    }
                    Err(e) => {
                        // Said once: the window already shows the default while its theme stays unusable.
                        if t.shown.as_ref() != Some(&default) {
                            eprintln!("nuk: a window fixed to `{fixed}` cannot keep it ({e}); showing `{default}` instead");
                        }
                        if prepared.iter().all(|(p, _)| p != &default) {
                            match self.prepare(&default, checker.as_deref()) {
                                Ok(p) => prepared.push((default.clone(), p)),
                                Err(e) => {
                                    eprintln!("nuk: and `{default}` cannot be prepared either ({e}); leaving that window alone");
                                    continue;
                                }
                            }
                        }
                        default.clone()
                    }
                }
            };
            shows.push((t.key, id));
        }

        let mut gone = Vec::new();
        let mut first_err: Option<ApplyError> = None;
        for t in &targets {
            let id = match &t.fixed {
                None => selected,
                Some(_) => match shows.iter().find(|(k, _)| *k == t.key) {
                    Some((_, id)) => id,
                    None => continue,
                },
            };
            let Some((_, p)) = prepared.iter().find(|(pid, _)| pid == id) else { continue };
            match t.imp.apply(&p.kit, &p.app) {
                None => gone.push(t.key),
                // Only the selected theme matters to the caller; a fixed window's failure is that window's.
                Some(Err(e)) if t.fixed.is_none() || id == selected => {
                    first_err.get_or_insert(e);
                }
                Some(Err(e)) => eprintln!("nuk: {e}"),
                Some(Ok(())) => {}
            }
        }

        let resolved = prepared.into_iter().find(|(id, _)| id == selected).map(|(_, p)| p.resolved);
        {
            let mut i = self.inner.borrow_mut();
            i.targets.retain(|t| !gone.contains(&t.key));
            for t in &mut i.targets {
                // Only what is shown changes: `fixed` stays what the window wants, so the theme comes back when its
                // file does.
                if let Some((_, id)) = shows.iter().find(|(k, _)| *k == t.key) {
                    t.shown = t.fixed.as_ref().map(|_| id.clone());
                }
            }
            if first_err.is_none() {
                i.selected = selected.clone();
                if let Some(r) = resolved {
                    i.resolved = r;
                }
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(Done { elapsed: start.elapsed(), list_changed }),
        }
    }
}

/// What a successful [`ThemeStore::apply_all`] reports.
struct Done {
    elapsed: Duration,
    list_changed: bool,
}

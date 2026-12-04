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
mod hooks_tests;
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
use std::collections::{BTreeMap, HashMap, VecDeque};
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
#[non_exhaustive]
pub enum Severity {
    /// The theme cannot be selected.
    Error,
    /// The theme loads.
    Warning,
    /// A note, not a problem: the theme loads and counts as healthy (for example a theme file of an older schema version
    /// that was read through the compatibility layer).
    Info,
}

impl Severity {
    /// The word the editors and the test channel use: `"error"`, `"warning"` or `"info"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }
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

/// What [`ThemeStore::on_changed`] reports. More variants may come: match with a `_` arm.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ThemeEvent {
    /// A theme appeared, changed, broke or disappeared.
    ListChanged,
    /// Tokens were applied to the attached windows (also re-applies of an edited file). Also sent when a preview
    /// ends: the selection is shown again.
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
    /// A draft is shown instead of the selection (the theme editor's live preview). It is not a selection: the
    /// selection and the persisted file are unchanged, so never persist on it. The windows that follow the selection,
    /// and the ones fixed to `id`, show the draft; [`ThemeStore::resolved`] reports what they show.
    Previewed {
        /// The theme the draft belongs to.
        id: ThemeId,
        /// How long the apply took.
        elapsed: Duration,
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
    /// `default_theme` is not a theme id, or names a built-in theme that does not exist (the kit's, or one the app
    /// added with [`ThemeStoreConfig::builtin_theme`]).
    DefaultTheme {
        /// The string that was given.
        id: String,
        /// What is wrong.
        message: String,
    },
    /// A built-in theme does not load clean: a kit bug for the kit's own, a bad file or stem for one the app added with
    /// [`ThemeStoreConfig::builtin_theme`].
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
            StoreError::Builtin { id, message } => write!(f, "built-in theme `{id}` is invalid: {message}"),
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
    /// The app's own read-only themes ([`builtin_theme`](ThemeStoreConfig::builtin_theme)): stem and source.
    pub(crate) app_builtins: Vec<(String, &'static str)>,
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
            app_builtins: Vec::new(),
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
    /// A read-only theme the app ships, listed after the kit's built-ins as `builtin:<stem>` ([`Origin::Builtin`]).
    ///
    /// `json` is an ordinary theme file that `extends` a kit built-in (`builtin:liquid-dark` or `builtin:liquid-light`)
    /// and loads without a warning. Otherwise [`ThemeStore::new`] fails with [`StoreError::Builtin`], and so it does for
    /// a `stem` that is not `^[a-z0-9-]{1,48}$`, that is a kit built-in's stem, or that an earlier call used.
    ///
    /// It is persisted like a kit built-in, it may be [`default_theme`](Self::default_theme), a user theme may
    /// `extends` it, and the theme editor opens it read-only (Duplicate writes `extends: builtin:<stem>`). The app's
    /// [`app_defaults`](Self::app_defaults) tags stay `"dark"`, `"light"` and the kit's built-in ids: an app theme
    /// takes the defaults of the kit built-in it extends.
    pub fn builtin_theme(mut self, stem: &str, json: &'static str) -> Self {
        self.app_builtins.push((stem.to_string(), json));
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
        let count = |s: Severity| self.diagnostics.iter().filter(|d| d.severity == s).count();
        let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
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

/// How `apply_files` treats a batch.
#[derive(Default)]
struct FilesOpts {
    /// The editor's own write ([`ThemeStore::write_through`]): not a new file for `NewFilePolicy::Select`, and the
    /// stale-echo rule does not apply to it.
    write_through: bool,
    /// A rename in the batch: the selection and the fixed windows follow it before the files are taken.
    rename: Option<(ThemeId, ThemeId)>,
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

pub(crate) type Listener = Rc<RefCell<Box<dyn FnMut(&ThemeEvent)>>>;

/// A draft that the windows show instead of the selection (the theme editor's live preview). Held by the store, set
/// with [`ThemeStore::set_preview`]; the selection and the persisted file never change because of it.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
pub(crate) struct Preview {
    /// The theme the draft belongs to: windows fixed to it show the draft too.
    pub(crate) id: ThemeId,
    /// The draft's tokens (merged and normalized, as a `Loaded` holds them).
    pub(crate) kit: KitTokens,
    /// The draft's merged `app` section, colours still strings.
    pub(crate) app: Value,
    pub(crate) mode: Mode,
    /// Stem of the built-in at the end of the draft's `extends` chain (for the app defaults).
    pub(crate) root: String,
}

/// What a theme extends, as the editor needs it: the merged result of the base theme.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
pub(crate) struct BaseView {
    /// The base's merged `kit` (not normalized: what a child merges over).
    pub(crate) kit_merged: Value,
    /// The base's merged `app` section.
    pub(crate) app: Value,
    /// Hops from the base to a built-in (0 for a built-in). A theme that extends it is one deeper.
    pub(crate) depth: usize,
    /// Stem of the built-in at the end of the chain.
    pub(crate) root: String,
    /// The base, then what it extends, up to the built-in: id and display name.
    pub(crate) chain: Vec<(ThemeId, String)>,
}

/// A theme file as the store parsed it (sanitized overlay), for the editor.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
pub(crate) struct DocView {
    pub(crate) name: String,
    pub(crate) mode: Mode,
    /// What the file extends (the default built-in of the mode when it says nothing); `None` for a built-in.
    pub(crate) extends: Option<ThemeId>,
    /// The sanitized `kit` overlay (the whole file for a built-in).
    pub(crate) kit: Map<String, Value>,
    /// The raw `app` section.
    pub(crate) app: Map<String, Value>,
    /// Hash of the text it was read from (0 for a built-in).
    pub(crate) hash: u64,
    /// The file, for a user theme that comes from one.
    pub(crate) path: Option<PathBuf>,
}

/// How many hashes of the editor's own writes the store remembers per file (see `drop_echoes`).
const RECENT_WRITES: usize = 4;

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
    /// The draft the windows show instead of the selection ([`ThemeStore::set_preview`]).
    preview: Option<Preview>,
    /// The `app`-section problems the last preview apply found (the preview has no entry to carry them).
    preview_warnings: Vec<Diagnostic>,
    /// The window material the windows really have, when it is not the theme's own (`Chrome` without a backdrop).
    backdrop_override: Option<WindowBackdrop>,
    /// The hashes of the files the editor wrote through ([`ThemeStore::write_through`]), newest last, by lowercase
    /// stem: a watcher batch that carries an older one of them is a stale echo.
    recent_writes: HashMap<String, VecDeque<u64>>,
}

impl Inner {
    /// The theme build behind `id`: a built-in's, or a user theme's from the cache (`None` for a theme without one).
    fn built_of(&self, id: &ThemeId) -> Option<Rc<Built>> {
        if id.is_builtin() {
            return self.builtin_built.iter().find(|(b, _)| b == id).map(|(_, b)| b.clone());
        }
        self.build_cache.get(&id.stem().to_lowercase()).map(|c| c.built.clone())
    }

    /// A user theme was renamed (its file too): the selection, the windows fixed to it, the preview and the configured
    /// default theme now mean `new`. `true` when the selection followed.
    fn rename_theme(&mut self, old: &ThemeId, new: &ThemeId) -> bool {
        let selection = &self.selected == old;
        if selection {
            self.selected = new.clone();
        }
        for t in &mut self.targets {
            if t.fixed.as_ref() == Some(old) {
                t.fixed = Some(new.clone());
            }
            if t.shown.as_ref() == Some(old) {
                t.shown = Some(new.clone());
            }
        }
        if let Some(p) = &mut self.preview
            && &p.id == old
        {
            p.id = new.clone();
        }
        if self.cfg.default_theme.parse::<ThemeId>().ok().as_ref() == Some(old) {
            self.cfg.default_theme = new.to_string();
        }
        selection
    }

    /// What `id` extends: `None` for a built-in or an unknown theme, else the id its header names (the default built-in
    /// of its mode when it names none, or a string that is not an id).
    fn extends_of(&self, id: &ThemeId) -> Option<ThemeId> {
        if id.is_builtin() {
            return None;
        }
        let src = self.user_sources.get(&id.stem().to_lowercase())?;
        let h = src.parsed.as_ref().as_ref().ok()?;
        Some(match &h.extends {
            Some(s) => s.parse::<ThemeId>().ok()?,
            None => ThemeId::builtin(match h.mode {
                Mode::Dark => "liquid-dark",
                Mode::Light => "liquid-light",
            }),
        })
    }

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

/// The same file: Windows paths differ only by letter case when they come from the editor and from the watcher.
fn same_path(a: &Option<PathBuf>, b: &Option<PathBuf>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b || a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
        _ => false,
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

/// A stem an app built-in theme may have (`ThemeStoreConfig::builtin_theme`).
fn valid_builtin_stem(stem: &str) -> bool {
    (1..=48).contains(&stem.len()) && stem.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// What a list of issues says, for an error message.
fn issues_text(issues: Vec<Issue>) -> String {
    issues.into_iter().map(|i| if i.path.is_empty() { i.message } else { format!("{}: {}", i.path, i.message) }).collect::<Vec<_>>().join("; ")
}

/// Load one app built-in theme (`ThemeStoreConfig::builtin_theme`): a theme file composed over the kit built-in it
/// extends, like a user theme, but it must load without a warning (a note, such as the one of a schema version 1 file,
/// is fine and is not kept). `built` holds what is loaded so far, the
/// kit's built-ins first. The `Err` is the text of [`StoreError::Builtin`].
fn app_builtin(
    stem: &str,
    text: &str,
    built: &[(ThemeId, Rc<Built>)],
    app_strict: bool,
    next_generation: &mut u64,
) -> Result<(Entry, Rc<Built>), String> {
    if !valid_builtin_stem(stem) {
        return Err(format!("`{stem}` is not a theme stem (a-z, 0-9 and -, 1 to 48 characters)"));
    }
    let id = ThemeId::builtin(stem);
    if built.iter().any(|(b, _)| *b == id) {
        return Err(if built[..BUILTINS.len()].iter().any(|(b, _)| *b == id) {
            format!("`{stem}` is the stem of a kit built-in theme")
        } else {
            format!("`{stem}` is used by another app built-in theme")
        });
    }
    let header = parse::parse_header(text).map_err(|e| issues_text(e.issues))?;
    // A note is fine (a theme file of schema version 1 loads through the compatibility layer); a warning is not.
    if header.issues.has_problems() {
        return Err(issues_text(header.issues.into_vec()));
    }
    let base_id = header
        .extends
        .as_deref()
        .ok_or("it must `extends` a kit built-in theme (builtin:liquid-dark or builtin:liquid-light)")?
        .parse::<ThemeId>()
        .map_err(|e| format!("extends: {e}"))?;
    let base = built[..BUILTINS.len()]
        .iter()
        .find(|(b, _)| *b == base_id)
        .map(|(_, b)| b.clone())
        .ok_or_else(|| format!("extends: `{base_id}` is not a kit built-in theme"))?;
    let base_data = base.base.as_ref().ok_or_else(|| format!("extends: `{base_id}` is broken"))?;
    let composed = parse::compose(&header, Some(base_data), app_strict);
    if composed.issues.iter().any(|i| i.severity != Severity::Info) {
        return Err(issues_text(composed.issues));
    }
    let kit = composed.kit.ok_or("the merged theme does not deserialize")?;
    let loaded = Loaded { kit: kit.clone(), app: composed.app.clone(), root: base.root.clone() };
    *next_generation += 1;
    let built = Rc::new(Built {
        generation: *next_generation,
        name: header.name.clone(),
        mode: header.mode,
        depth: base.depth + 1,
        issues: Vec::new(),
        base: Some(Base { kit: composed.kit_merged, app: composed.app }),
        kit: Some(kit),
        root: base.root.clone(),
    });
    let entry = Entry { id, name: header.name, mode: header.mode, origin: Origin::Builtin, loaded: Some(loaded), diagnostics: Vec::new() };
    Ok((entry, built))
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
            Ok(id)
                if id.is_builtin()
                    && !BUILTINS.iter().any(|(s, _)| id.stem() == *s)
                    && !cfg.app_builtins.iter().any(|(s, _)| ThemeId::builtin(s) == id) =>
            {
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

        // The app's own built-in themes: composed over a kit built-in, listed after the kit's.
        for (stem, text) in &cfg.app_builtins {
            let id = ThemeId::builtin(stem);
            let (entry, built) = app_builtin(stem, text, &builtin_built, !app_defaults.is_empty(), &mut next_generation)
                .map_err(|message| StoreError::Builtin { id: id.clone(), message })?;
            builtins.push(entry);
            builtin_built.push((id, built));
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
            preview: None,
            preview_warnings: Vec::new(),
            backdrop_override: None,
            recent_writes: HashMap::new(),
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
        // A window that follows the selection starts with what the others show: the draft, while one is previewed.
        let id = fixed.clone().unwrap_or_else(|| self.follow_id());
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
    /// animations off zeroes the motion tokens, `text_scale_percent` scales content text, high contrast has no effect yet.
    pub fn set_system_overrides(&self, o: SystemOverrides) {
        self.inner.borrow_mut().overrides = o;
        let _ = self.apply_and_announce();
    }

    /// The system overrides now (what [`set_system_overrides`](Self::set_system_overrides) stored last, or the default).
    /// A caller that changes one field reads, changes it and stores the whole value.
    pub fn system_overrides(&self) -> SystemOverrides {
        self.inner.borrow().overrides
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

    /// [`on_changed`](Self::on_changed) for a listener that is taken off again with [`remove_listener`](Self::remove_listener)
    /// (the theme editor's, when it is dropped).
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn add_listener(&self, f: impl FnMut(&ThemeEvent) + 'static) -> Listener {
        let listener: Listener = Rc::new(RefCell::new(Box::new(f)));
        self.inner.borrow_mut().listeners.push(listener.clone());
        listener
    }

    /// Take a listener of [`add_listener`](Self::add_listener) off. A listener that is running now finishes its event.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn remove_listener(&self, listener: &Listener) {
        self.inner.borrow_mut().listeners.retain(|l| !Rc::ptr_eq(l, listener));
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
    ///
    /// A watcher batch (a delta) is first cleaned of echoes of the editor's own writes ([`ThemeStore::write_through`]):
    /// an upsert that carries the bytes the store already has, or older bytes of a file that was written through
    /// since, and a removal of a file the store no longer lists, are dropped. A batch left empty returns without an
    /// event. A rescan (`Replace`, `reload()`) is never filtered.
    pub(crate) fn apply_user_files(&self, change: UserFilesChange) {
        self.apply_files(change, FilesOpts::default());
    }

    /// Drop the echoes from a delta (see [`apply_user_files`](Self::apply_user_files)); `(upserts, removed)` left.
    ///
    /// - An upsert whose `(path, hash)` equals the store's source for that stem: the store already has these bytes.
    /// - A watcher upsert whose hash is one of the last [`RECENT_WRITES`] written through for that stem but not the
    ///   newest: two saves within the debounce, and the watcher reports the first. The watcher reads at flush time,
    ///   so its last batch carries the newest bytes.
    /// - A watcher upsert that is accepted is a change from outside: it forgets the remembered hashes of its stem, so
    ///   an outside edit back to older bytes is not taken for an echo.
    /// - A watcher upsert that carries the newest remembered bytes (the echo of the last write, dropped by the first rule)
    ///   forgets them too: the watcher reads at flush time, so after the newest bytes nothing older can be a stale echo,
    ///   and older bytes that arrive later come from outside.
    /// - A removal of a stem the store does not list (the echo of the editor's own delete or rename).
    fn drop_echoes(&self, upserts: Vec<UserFile>, removed: Vec<String>, write_through: bool) -> (Vec<UserFile>, Vec<String>) {
        let mut i = self.inner.borrow_mut();
        let mut kept = Vec::with_capacity(upserts.len());
        for f in upserts {
            let key = f.stem.to_lowercase();
            if i.user_sources.get(&key).is_some_and(|s| s.hash == f.hash && same_path(&s.path, &f.path)) {
                // The echo of the newest write has arrived: nothing older can follow it from the watcher, so the ring is
                // done. Older bytes that show up after this are somebody else's write.
                if !write_through && i.recent_writes.get(&key).is_some_and(|r| r.back() == Some(&f.hash)) {
                    i.recent_writes.remove(&key);
                }
                continue;
            }
            if !write_through {
                let ring = i.recent_writes.get(&key);
                if ring.is_some_and(|r| r.contains(&f.hash) && r.back() != Some(&f.hash)) {
                    continue;
                }
                i.recent_writes.remove(&key);
            }
            kept.push(f);
        }
        let removed: Vec<String> = removed
            .into_iter()
            .filter(|s| {
                let key = s.to_lowercase();
                let listed = i.user_sources.contains_key(&key);
                if listed {
                    i.recent_writes.remove(&key);
                }
                listed
            })
            .collect();
        (kept, removed)
    }

    fn apply_files(&self, change: UserFilesChange, opts: FilesOpts) {
        let change = match change {
            UserFilesChange::Delta { upserts, removed } => {
                let (upserts, removed) = self.drop_echoes(upserts, removed, opts.write_through);
                if upserts.is_empty() && removed.is_empty() {
                    return;
                }
                UserFilesChange::Delta { upserts, removed }
            }
            #[cfg(any(test, feature = "theme-files"))]
            replace @ UserFilesChange::Replace(_) => replace,
        };

        let (old_ids, old_selected, selected_id, old_fixed, selection_renamed) = {
            let mut i = self.inner.borrow_mut();
            let old_ids: Vec<ThemeId> = i.user.iter().map(|e| e.id.clone()).collect();
            // What the selection showed, and what every window fixed to a theme shows (None: the theme is gone or
            // has none), before anything moves.
            let old_selected = i.find(&i.selected).and_then(|e| e.loaded.clone());
            let old_fixed = i.fixed_tokens();
            let selection_renamed = opts.rename.as_ref().is_some_and(|(old, new)| i.rename_theme(old, new));
            let selected_id = i.selected.clone();
            i.set_sources(change);
            i.rebuild_user();
            // The selected theme is gone: point at the default before any event goes out, so a listener of
            // `ListChanged` that reads `kit()` never sees a selection without tokens. The windows are
            // switched (and `Fallback` is sent) below.
            if i.find(&selected_id).is_none() {
                i.selected = i.default_id();
            }
            (old_ids, old_selected, selected_id, old_fixed, selection_renamed)
        };

        // The selection followed a rename: the persisted file must name the new theme too (only when it named the old
        // one: a selection that was never persisted stays so).
        #[cfg(feature = "theme-files")]
        if let (true, Some((old, new))) = (selection_renamed, &opts.rename) {
            let i = self.inner.borrow();
            if i.cfg.persist == Persist::KitFile && files::read_persisted(&i.cfg).as_ref() == Some(old) {
                files::write_persisted(&i.cfg, new);
            }
        }
        #[cfg(not(feature = "theme-files"))]
        let _ = selection_renamed;

        self.emit(&ThemeEvent::ListChanged);

        if !opts.write_through && self.inner.borrow().cfg.new_file_policy == NewFilePolicy::Select {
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
    ///
    /// An explicit selection ends a preview (the draft gives way to the choice); when it fails the preview is back.
    /// While a preview is set, any other switch re-applies the preview and says `Previewed`, not `Applied`.
    fn switch_to(&self, id: &ThemeId, explicit: bool) -> Result<(), ApplyError> {
        let previous = self.selected();
        let saved_preview = if explicit { self.inner.borrow_mut().preview.take() } else { None };
        let done = match self.apply_all(id) {
            Ok(done) => done,
            Err(e) => {
                eprintln!("nuk: {e}");
                let had_preview = saved_preview.is_some();
                if had_preview {
                    self.inner.borrow_mut().preview = saved_preview;
                }
                if (&previous != id || had_preview) && let Err(again) = self.apply_all(&previous) {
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
        let previewed = self.inner.borrow().preview.as_ref().map(|p| p.id.clone());
        self.emit(&match previewed {
            Some(id) => ThemeEvent::Previewed { id, elapsed: done.elapsed },
            None => ThemeEvent::Applied { id: id.clone(), elapsed: done.elapsed },
        });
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
    ///
    /// While a draft is previewed, the theme it belongs to is the draft: `id == preview.id` resolves the draft's tokens,
    /// not the file's, and the problems the target finds in its `app` section go to the preview, not to the theme.
    ///
    /// A window material that is not the theme's own ([`ThemeStore::set_effective_backdrop`]) replaces
    /// `window-backdrop` before the resolver sees the tokens, so every rule of the material (the opaque page of `none`)
    /// holds for the material the windows really have.
    fn prepare(&self, id: &ThemeId, checker: Option<&dyn AnyTarget>) -> Result<Prepared, ApplyError> {
        let (mut kit, mode, mut app, mut defaults, overrides, ceiling, previewed) = {
            let i = self.inner.borrow();
            let (kit, mode, app, root, previewed) = match i.preview.as_ref().filter(|p| &p.id == id) {
                Some(p) => (p.kit.clone(), p.mode, p.app.clone(), p.root.clone(), true),
                None => {
                    let e = i.find(id).ok_or_else(|| ApplyError::new("", format!("unknown theme `{id}`")))?;
                    let l = e.loaded.as_ref().ok_or_else(|| ApplyError::new("", format!("theme `{id}` has no usable tokens")))?;
                    (l.kit.clone(), e.mode, l.app.clone(), l.root.clone(), false)
                }
            };
            (kit, mode, app, app_root(&i.app_defaults, &root, mode), i.overrides, i.quality_ceiling, previewed)
        };
        if let Some(material) = self.inner.borrow().backdrop_override {
            kit.window_backdrop = material;
        }
        let resolved = resolve_with(&kit, mode, &overrides, ceiling);
        let kit_json = serde_json::to_value(&resolved.slint).map_err(|e| ApplyError::new("", e.to_string()))?;
        parse::convert_app_colours(&mut app);

        let mut list_changed = false;
        let failures = checker.and_then(|t| t.check_app(&app)).unwrap_or_default();
        let mut diags = Vec::new();
        if !failures.is_empty() {
            // A key the app's Slint struct rejects falls back to the app's own registered default, never to
            // what a base theme says: the base may carry the same bad value.
            parse::convert_app_colours(&mut defaults);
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
        }
        let mut i = self.inner.borrow_mut();
        let file = match i.find(id).map(|e| &e.origin) {
            Some(Origin::User(p)) => Some(p.clone()),
            _ => None,
        };
        let diagnostic = |(path, message)| Diagnostic { severity: Severity::Warning, theme: id.clone(), file: file.clone(), path, message };
        if previewed {
            // Replaced, not added to: each preview apply is one complete answer.
            let list: Vec<Diagnostic> = diags.into_iter().map(diagnostic).collect();
            if i.preview_warnings != list {
                i.preview_warnings = list;
                list_changed = true;
            }
        } else if let Some(e) = i.find_mut(id) {
            for d in diags.into_iter().map(diagnostic) {
                if !e.diagnostics.contains(&d) {
                    e.diagnostics.push(d);
                    list_changed = true;
                }
            }
        }
        drop(i);
        Ok(Prepared { resolved, kit: kit_json, app, list_changed })
    }

    /// The theme the windows that follow the selection show: the previewed draft's, else the selection.
    fn follow_id(&self) -> ThemeId {
        let i = self.inner.borrow();
        i.preview.as_ref().map_or_else(|| i.selected.clone(), |p| p.id.clone())
    }

    /// Apply `selected` to every attached window that follows the selection, and each fixed window's own theme.
    ///
    /// While a draft is previewed, the windows that follow the selection (and the ones fixed to the draft's theme) show
    /// the draft, and `resolved` is what they show; `selected` is still committed as the selection.
    ///
    /// Only a failure on what the followers show is fatal (`Err`, nothing committed). A window fixed to a theme that is
    /// gone is logged and pointed at the default theme, and the other windows carry on. On success the selection
    /// and `resolved` are committed before this returns, so a listener that runs afterwards sees them.
    fn apply_all(&self, selected: &ThemeId) -> Result<Done, ApplyError> {
        let start = Instant::now();
        let (targets, default, shown) = {
            let mut i = self.inner.borrow_mut();
            // Dead windows go first: the first live one checks the app section.
            i.targets.retain(|t| t.imp.alive());
            let shown = i.preview.as_ref().map_or_else(|| selected.clone(), |p| p.id.clone());
            (i.targets.clone(), i.default_id(), shown)
        };
        let checker = targets.first().map(|t| t.imp.clone());

        let mut prepared: Vec<(ThemeId, Prepared)> = Vec::new();
        let mut list_changed = false;
        let sel = self.prepare(&shown, checker.as_deref())?;
        list_changed |= sel.list_changed;
        prepared.push((shown.clone(), sel));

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
                None => &shown,
                Some(_) => match shows.iter().find(|(k, _)| *k == t.key) {
                    Some((_, id)) => id,
                    None => continue,
                },
            };
            let Some((_, p)) = prepared.iter().find(|(pid, _)| pid == id) else { continue };
            match t.imp.apply(&p.kit, &p.app) {
                None => gone.push(t.key),
                // Only what the followers show matters to the caller; a fixed window's failure is that window's.
                Some(Err(e)) if t.fixed.is_none() || id == &shown => {
                    first_err.get_or_insert(e);
                }
                Some(Err(e)) => eprintln!("nuk: {e}"),
                Some(Ok(())) => {}
            }
        }

        let resolved = prepared.into_iter().find(|(id, _)| id == &shown).map(|(_, p)| p.resolved);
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

// ---------------------------------------------------------------------------------------------
// The window material the windows really have, and the hooks of the theme editor.
// ---------------------------------------------------------------------------------------------

impl ThemeStore {
    /// Tell the store which window material the windows really have, when it is not the theme's own `window-backdrop`:
    /// `nuk-shell`'s `Chrome` draws no backdrop when the platform cannot do transparency, so a translucent `bg` would
    /// sit on an undefined window. With `Some(material)` every theme is resolved as if it asked for `material`
    /// (`Some(WindowBackdrop::None)` composes `bg` opaque, whatever the theme says); [`Resolved::backdrop`] and
    /// [`Resolved::page`] report it. `None` goes back to each theme's own. Re-applies the selection at once when the
    /// value changes.
    pub fn set_effective_backdrop(&self, material: Option<WindowBackdrop>) {
        {
            let mut i = self.inner.borrow_mut();
            if i.backdrop_override == material {
                return;
            }
            i.backdrop_override = material;
        }
        let _ = self.apply_and_announce();
    }

    /// The override of [`set_effective_backdrop`](Self::set_effective_backdrop) (`None`: each theme's own material).
    pub fn effective_backdrop(&self) -> Option<WindowBackdrop> {
        self.inner.borrow().backdrop_override
    }

    /// What the theme `id` is, merged: the base a theme that extends `id` merges over (see [`BaseView`]). `Err` with
    /// the reason when the theme is unknown or broken.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn base_view(&self, id: &ThemeId) -> Result<BaseView, String> {
        let i = self.inner.borrow();
        let entry = i.find(id).ok_or_else(|| format!("unknown theme `{id}`"))?;
        if !entry.usable() {
            return Err(format!("theme `{id}` is broken"));
        }
        let built = i.built_of(id).ok_or_else(|| format!("theme `{id}` has no build"))?;
        let base = built.base.as_ref().ok_or_else(|| format!("theme `{id}` is broken"))?;
        let mut chain = Vec::new();
        let mut cur = Some(id.clone());
        while let Some(c) = cur.take() {
            if chain.len() > parse::MAX_EXTENDS_DEPTH + 1 {
                break;
            }
            let name = i.find(&c).map_or_else(|| c.to_string(), |e| e.name.clone());
            cur = i.extends_of(&c);
            chain.push((c, name));
        }
        Ok(BaseView { kit_merged: base.kit.clone(), app: base.app.clone(), depth: built.depth, root: built.root.clone(), chain })
    }

    /// The hash of the text the store holds for the user theme file `stem` (any letter case); `None` when it lists none.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn source_hash(&self, stem: &str) -> Option<u64> {
        self.inner.borrow().user_sources.get(&stem.to_lowercase()).map(|s| s.hash)
    }

    /// A theme file as the store parsed it (see [`DocView`]). `None` for an unknown theme, or one whose file could not
    /// be read.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn doc_of(&self, id: &ThemeId) -> Option<DocView> {
        let i = self.inner.borrow();
        if id.is_builtin() {
            if let Some((_, text)) = BUILTINS.iter().find(|(s, _)| ThemeId::builtin(s) == *id) {
                let h = parse::parse_header(text).ok()?;
                return Some(DocView { name: h.name, mode: h.mode, extends: None, kit: h.kit, app: h.app, hash: 0, path: None });
            }
            // An app built-in: the editor reads a built-in as one complete document with no base, so it gets the merged
            // `kit` (the kit built-in it extends, overlaid) and the file's own `app` section.
            let (_, text) = i.cfg.app_builtins.iter().find(|(s, _)| ThemeId::builtin(s) == *id)?;
            let h = parse::parse_header(text).ok()?;
            let Value::Object(kit) = i.built_of(id)?.base.as_ref()?.kit.clone() else { return None };
            return Some(DocView { name: h.name, mode: h.mode, extends: None, kit, app: h.app, hash: 0, path: None });
        }
        let src = i.user_sources.get(&id.stem().to_lowercase())?;
        let h = src.parsed.as_ref().as_ref().ok()?;
        let extends = i.extends_of(id).unwrap_or_else(|| {
            ThemeId::builtin(match h.mode {
                Mode::Dark => "liquid-dark",
                Mode::Light => "liquid-light",
            })
        });
        Some(DocView {
            name: h.name.clone(),
            mode: h.mode,
            extends: Some(extends),
            kit: h.kit.clone(),
            app: h.app.clone(),
            hash: src.hash,
            path: src.path.clone(),
        })
    }

    /// The user themes that extend `id`: only the direct ones, or every one that is built on it.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn dependants(&self, id: &ThemeId, direct_only: bool) -> Vec<ThemeId> {
        let i = self.inner.borrow();
        let mut found: Vec<ThemeId> = Vec::new();
        let mut frontier = vec![id.clone()];
        while let Some(cur) = frontier.pop() {
            for e in &i.user {
                if e.id != *id && !found.contains(&e.id) && i.extends_of(&e.id).as_ref() == Some(&cur) {
                    found.push(e.id.clone());
                    frontier.push(e.id.clone());
                }
            }
            if direct_only {
                break;
            }
        }
        found
    }

    /// Hops from the theme `id` to a built-in (0 for a built-in); `None` for a theme without a build.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn depth_of(&self, id: &ThemeId) -> Option<usize> {
        self.inner.borrow().built_of(id).map(|b| b.depth)
    }

    /// The app registered defaults: user themes' `app` keys are checked against them.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn app_strict(&self) -> bool {
        !self.inner.borrow().app_defaults.is_empty()
    }

    /// The `app`-section problems the last preview apply found.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn preview_diagnostics(&self) -> Vec<Diagnostic> {
        self.inner.borrow().preview_warnings.clone()
    }

    /// Show a draft instead of the selection on every window that follows it (and on the windows fixed to the draft's
    /// theme), at once; `None` ends the preview and shows the selection again. The selection, the persisted file and
    /// [`selected`](Self::selected) do not change. Sends [`ThemeEvent::Previewed`] (or [`ThemeEvent::Applied`] for the
    /// end of a preview). A failure leaves the previous preview (or none) in place.
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn set_preview(&self, p: Option<Preview>) -> Result<(), ApplyError> {
        let previous = {
            let mut i = self.inner.borrow_mut();
            if p.is_none() {
                i.preview_warnings.clear();
            }
            std::mem::replace(&mut i.preview, p)
        };
        let applied = self.apply_and_announce();
        if applied.is_err() {
            self.inner.borrow_mut().preview = previous;
            let _ = self.apply_all(&self.selected());
        }
        applied
    }

    /// The editor wrote theme files itself: take them into the store now, so the new tokens show without waiting for
    /// the watcher. `upserts` are the files as written, `removed` the stems whose files the editor deleted, `rename`
    /// the one theme that changed its id: the selection, the windows fixed to it, the preview and the persisted
    /// selection (when it held the old id) follow it, and no `Fallback` is sent. One batch, so the store never sees a half
    /// state; a file that is not a new file for `NewFilePolicy::Select`. The hashes are remembered, so the watcher's later
    /// batch with the same bytes changes nothing and sends nothing (see `apply_user_files`).
    #[cfg_attr(not(feature = "theme-edit"), allow(dead_code))]
    pub(crate) fn write_through(&self, upserts: Vec<UserFile>, removed: Vec<String>, rename: Option<(ThemeId, ThemeId)>) {
        {
            let mut i = self.inner.borrow_mut();
            for f in &upserts {
                let ring = i.recent_writes.entry(f.stem.to_lowercase()).or_default();
                ring.push_back(f.hash);
                while ring.len() > RECENT_WRITES {
                    ring.pop_front();
                }
            }
        }
        self.apply_files(UserFilesChange::Delta { upserts, removed }, FilesOpts { write_through: true, rename });
    }
}

/// What a successful [`ThemeStore::apply_all`] reports.
struct Done {
    elapsed: Duration,
    list_changed: bool,
}

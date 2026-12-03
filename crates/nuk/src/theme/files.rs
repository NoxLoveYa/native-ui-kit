//! User theme folder: discovery, size caps, the `schema.json` copy and the persisted selection.
//!
//! `theme/mod.rs` calls into this module. Everything here is plain `std::fs`; the watcher (`watch.rs`) reuses
//! [`read_file`], [`scan`] and [`stem_of`] from a worker thread.
//!
//! Only regular files are themes. A symlink or junction is skipped by the scan and refused by the read (the
//! watcher reads single paths, so it needs the same rule there).

use super::{ThemeId, ThemeStoreConfig, UserDir, UserFile};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A theme file may be at most this big (bytes).
pub(crate) const MAX_FILE_BYTES: u64 = 256 * 1024;
/// At most this many `*.json` files are read from the folder.
pub(crate) const MAX_FILES: usize = 64;
/// The reserved name of the schema copy. Never a theme.
pub(crate) const SCHEMA_FILE: &str = "schema.json";
/// The persisted-selection file is tiny; anything bigger is not ours.
const MAX_PERSIST_BYTES: u64 = 4 * 1024;
/// Windows `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`: another process still holds the file.
const SHARING_VIOLATION: i32 = 32;
const LOCK_VIOLATION: i32 = 33;

// ---------------------------------------------------------------------------------------------
// Locations.
// ---------------------------------------------------------------------------------------------

/// `%APPDATA%`, or the test override.
fn appdata() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(p) = tests::APPDATA_OVERRIDE.with(|o| o.borrow().clone()) {
        return Some(p);
    }
    std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The user theme folder: `%APPDATA%\<app-id>\themes`, the custom folder, or `None`.
pub(crate) fn user_dir(cfg: &ThemeStoreConfig) -> Option<PathBuf> {
    match &cfg.user_dir {
        UserDir::AppData => appdata().map(|a| a.join(&cfg.app_id).join("themes")),
        UserDir::Custom(p) => Some(p.clone()),
        UserDir::None => None,
    }
}

/// `%APPDATA%\<app-id>\nuk\theme.json`.
fn persist_path(cfg: &ThemeStoreConfig) -> Option<PathBuf> {
    appdata().map(|a| a.join(&cfg.app_id).join("nuk").join("theme.json"))
}

// ---------------------------------------------------------------------------------------------
// Folder, schema copy, reading.
// ---------------------------------------------------------------------------------------------

/// Create the folder and make `schema.json` in it match the built-in one (written only when the content
/// differs, so a plain scan does not wake the watcher).
pub(crate) fn ensure_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let schema = dir.join(SCHEMA_FILE);
    if fs::read_to_string(&schema).is_ok_and(|s| s == super::SCHEMA_JSON) {
        return Ok(());
    }
    fs::write(schema, super::SCHEMA_JSON)
}

/// `true` for `*.json` (any case) that is not the reserved `schema.json`.
pub(crate) fn is_theme_path(path: &Path) -> bool {
    let is_json = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let reserved = path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(SCHEMA_FILE));
    is_json && !reserved
}

/// The file stem of a theme path, as text. `None` when it is not valid Unicode.
pub(crate) fn stem_of(path: &Path) -> Option<String> {
    path.file_stem().and_then(|s| s.to_str()).map(str::to_string)
}

/// Why a read produced no text.
#[derive(Debug)]
pub(crate) enum ReadError {
    /// The file is not there (or is not a regular file).
    Gone,
    /// Another process still holds it after the retry.
    Busy,
    /// Too big, not UTF-8, or another I/O error: the message goes into a Broken entry.
    Unreadable(String),
}

fn is_busy(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(SHARING_VIOLATION | LOCK_VIOLATION))
}

fn read_text(path: &Path) -> Result<String, io::Error> {
    // Same rule as the scan, which looks at the entry itself, not at what a link points to: `File::open`
    // would follow a symlink, and the watcher would then read a file the scan never listed.
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let file = fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "too big"));
    }
    // Read at most one byte past the cap, in case the file grows while we read.
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "too big"));
    }
    String::from_utf8(bytes).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "not utf-8"))
}

/// Read one theme file. A sharing violation (an editor still writing) is retried once after 100 ms.
pub(crate) fn read_file(path: &Path) -> Result<String, ReadError> {
    let mut result = read_text(path);
    if result.as_ref().is_err_and(is_busy) {
        std::thread::sleep(Duration::from_millis(100));
        result = read_text(path);
    }
    result.map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => ReadError::Gone,
        io::ErrorKind::InvalidData if e.to_string() == "too big" => {
            ReadError::Unreadable(format!("file is larger than {} KiB", MAX_FILE_BYTES / 1024))
        }
        io::ErrorKind::InvalidData => ReadError::Unreadable("file is not valid UTF-8".into()),
        _ if is_busy(&e) => ReadError::Busy,
        _ => ReadError::Unreadable(format!("cannot read the file: {e}")),
    })
}

/// Why there is no [`UserFile`] for a path right now.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Skip {
    /// The file is not there (or has no usable name): it counts as removed.
    Gone,
    /// Another process still holds it: leave the old state and try again later.
    Busy,
}

/// A [`UserFile`] for `path`. An oversize or unreadable file is a `UserFile` with `Err` content (it shows up
/// as Broken), so only a missing or locked file is a [`Skip`].
pub(crate) fn load_file(path: &Path) -> Result<UserFile, Skip> {
    let stem = stem_of(path).ok_or(Skip::Gone)?;
    let content = match read_file(path) {
        Ok(t) => Ok(t),
        Err(ReadError::Unreadable(m)) => Err(m),
        Err(ReadError::Gone) => return Err(Skip::Gone),
        Err(ReadError::Busy) => return Err(Skip::Busy),
    };
    Ok(UserFile::new(stem, Some(path.to_path_buf()), content))
}

/// Every `*.json` theme file in `dir` (not `schema.json`), by file name, at most [`MAX_FILES`].
pub(crate) fn scan(dir: &Path) -> Vec<UserFile> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                eprintln!("nuk: cannot read the theme folder {}: {e}", dir.display());
            }
            return Vec::new();
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| is_theme_path(p))
        .collect();
    paths.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    if paths.len() > MAX_FILES {
        eprintln!("nuk: {} has {} theme files; only the first {MAX_FILES} are read", dir.display(), paths.len());
        paths.truncate(MAX_FILES);
    }
    // A file that vanished while scanning, or is locked, is left out: the watcher picks it up when it settles.
    paths.into_iter().filter_map(|p| load_file(&p).ok()).collect()
}

/// Folder creation + schema copy + scan, for the first scan and for `reload()`.
pub(crate) fn scan_dir(dir: &Path) -> Vec<UserFile> {
    if let Err(e) = ensure_dir(dir) {
        eprintln!("nuk: cannot prepare the theme folder {}: {e}", dir.display());
    }
    scan(dir)
}

// ---------------------------------------------------------------------------------------------
// Persisted selection.
// ---------------------------------------------------------------------------------------------

/// Parse `{"version":1,"selected":"user:ocean"}`.
fn parse_persisted(text: &str) -> Option<ThemeId> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("version")?.as_u64()? != 1 {
        return None;
    }
    v.get("selected")?.as_str()?.parse().ok()
}

/// The persisted selection, or `None` when there is none or the file is unusable.
pub(crate) fn read_persisted(cfg: &ThemeStoreConfig) -> Option<ThemeId> {
    let path = persist_path(cfg)?;
    let file = fs::File::open(&path).ok()?;
    let mut text = String::new();
    file.take(MAX_PERSIST_BYTES).read_to_string(&mut text).ok()?;
    parse_persisted(&text)
}

/// Write the selection atomically (temp file, then rename over the target). Errors are logged.
pub(crate) fn write_persisted(cfg: &ThemeStoreConfig, id: &ThemeId) {
    let Some(path) = persist_path(cfg) else { return };
    if let Err(e) = write_persisted_at(&path, id) {
        eprintln!("nuk: cannot save the theme selection to {}: {e}", path.display());
    }
}

fn write_persisted_at(path: &Path, id: &ThemeId) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| io::Error::other("no parent folder"))?;
    fs::create_dir_all(dir)?;
    let body = serde_json::json!({ "version": 1, "selected": id.as_str() }).to_string();
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, body)?;
    // `rename` replaces an existing file on Windows.
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests;

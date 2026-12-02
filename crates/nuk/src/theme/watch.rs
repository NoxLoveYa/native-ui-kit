//! Live watching of the user theme folder (`notify` + debounce). Placeholder: WP2 replaces this file.

use super::ThemeStore;
use std::fmt;

use notify as _; // WP2 uses it; keeps the optional dependency from tripping the unused-dependency lint

/// Stops the watcher when dropped.
#[derive(Debug)]
pub struct WatchGuard {
    _private: (),
}

/// Why watching could not start.
#[derive(Debug)]
pub enum WatchError {
    /// Not implemented yet (WP2).
    NotImplemented,
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WatchError::NotImplemented => f.write_str("theme watching is not implemented yet"),
        }
    }
}
impl std::error::Error for WatchError {}

/// Hook called by `ThemeStore::watch`. WP2 owns the body.
pub(crate) fn start(_store: &ThemeStore) -> Result<WatchGuard, WatchError> {
    Err(WatchError::NotImplemented)
}

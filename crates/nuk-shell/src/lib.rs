//! Windows platform services for `nuk` apps: window chrome, tray, autostart, single instance and dialogs.
//!
//! Work package WP3 fills this crate. Each service sits behind its own feature, all off by default.

use nuk as _; // WP3 uses it (ThemeStore in chrome::follow_theme)

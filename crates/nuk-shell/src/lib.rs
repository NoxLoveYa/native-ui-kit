//! Windows platform services for `nuk` apps: window chrome, tray, autostart, single instance and dialogs.
//!
//! Each service sits behind its own cargo feature, all off by default, so an app compiles only what it uses:
//!
//! | Feature | Module | What it gives |
//! |---|---|---|
//! | `chrome` | [`chrome`] | Frameless Mica window: drag, caption buttons, rounded corners, shadow, snap layouts |
//! | `tray` | [`tray`] | Slint `SystemTrayIcon` support: close-to-tray |
//! | `autostart` | [`autostart`] | Start with Windows (`HKCU\...\Run`, like the Tauri autostart plugin) |
//! | `single-instance` | [`single_instance`] | One instance per user; a second launch forwards its arguments |
//! | `dialogs` | [`dialogs`] | File and message dialogs that are modal to a Slint window |
//!
//! [`window::bring_to_front`] is always there. This is the only kit crate with `unsafe` code, and every
//! `unsafe` block carries a `// SAFETY:` comment.
//!
//! `chrome` needs Slint's winit backend, and Slint does not compile that backend without a renderer. The renderer
//! comes from `nuk` (default femtovg-wgpu, the kit's only renderer), so the app's own dependency on `nuk` provides
//! it. Standalone builds of this crate (`--all-features`, the example) use the `renderer-femtovg-wgpu`
//! passthrough feature.

pub mod window;

/// Re-exports for the macros of this crate (`chrome_glue!`). Not API: the expansion reaches Slint through `nuk`'s
/// re-export, so an app's own `slint` dependency can be renamed without breaking it.
#[cfg(feature = "chrome")]
#[doc(hidden)]
pub mod __private {
    pub use nuk::__private::slint;
}

#[cfg(feature = "autostart")]
pub mod autostart;
#[cfg(feature = "chrome")]
pub mod chrome;
#[cfg(feature = "dialogs")]
pub mod dialogs;
#[cfg(feature = "single-instance")]
pub mod single_instance;
#[cfg(feature = "tray")]
pub mod tray;

//! Probe windows and fixtures for the nuk integration checks (`tests/slint.rs`).

// Phase 4: the glue macros of ColorField (WP2) and the theme editor (WP3) are called in their own files.
mod glue_color;
mod glue_editor;

/// The compiled `ui/probe.slint` with the kit glue.
pub mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::include_modules!();
    nuk::glue!(ProbeWindow, app = AppTheme: AppTokens);
    // The theme editor's probe shows the live preview (TE10): its `Theme.t` follows the store.
    nuk::glue!(ThemeEditorProbe);
    // HIG redesign WP1: the probes whose checks switch themes or the system text size.
    nuk::glue!(MotionProbe);
    nuk::glue!(TypeProbe);
    nuk::glue!(ButtonProbe);
    nuk::glue!(ScrollProbe);
    // The busy mark follows the system's "animations off" (BA4).
    nuk::glue!(BannerProbe);
    // `KitFocus` is exported by probe.slint; the focus checks (F2, F3) drive the FocusProbe window with it.
    nuk::focus_glue!(FocusProbe);
    // The toast contract compiles against `KitToast` (the checks of the toast are WP4's, on their own probe).
    nuk::toast_glue!(ProbeWindow);
}

/// App token defaults for dark themes.
pub const APP_DARK: &str =
    r##"{ "meter-green": "#36d145", "meter-amber": "#ffb84d", "meter-red": "#ff5c6c", "label": "dark", "gap": 8 }"##;
/// App token defaults for light themes.
pub const APP_LIGHT: &str =
    r##"{ "meter-green": "#1f9d2f", "meter-amber": "#b57600", "meter-red": "#d32f3f", "label": "light", "gap": 8 }"##;

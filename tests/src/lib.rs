//! Probe windows and fixtures for the nuk integration checks (`tests/slint.rs`).

/// The compiled `ui/probe.slint` with the kit glue.
pub mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::include_modules!();
    nuk::glue!(ProbeWindow, app = AppTheme: AppTokens);
}

/// App token defaults for dark themes.
pub const APP_DARK: &str =
    r##"{ "meter-green": "#36d145", "meter-amber": "#ffb84d", "meter-red": "#ff5c6c", "label": "dark", "gap": 8 }"##;
/// App token defaults for light themes.
pub const APP_LIGHT: &str =
    r##"{ "meter-green": "#1f9d2f", "meter-amber": "#b57600", "meter-red": "#d32f3f", "label": "light", "gap": 8 }"##;

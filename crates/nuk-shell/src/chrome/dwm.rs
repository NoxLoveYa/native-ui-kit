//! DWM attributes of the chrome window: system backdrop (Mica, Mica Alt, Acrylic), rounded corners, the
//! undecorated shadow and the dark title-bar tint. winit sets most of them; two are direct DWM calls because
//! winit has no API for them (the immersive dark attribute) or sets another one (`SetWindowTheme` plus an
//! undocumented attribute).

use super::Backdrop;
use slint::winit_030::winit::platform::windows::{BackdropType, CornerPreference, WindowExtWindows};
use slint::winit_030::winit::window::Window;
use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows::Win32::UI::Controls::MARGINS;

/// Diagnostic switches for the shadow x extend-frame experiment (spec risk P-R7).
///
/// `NUK_CHROME_SHADOW=0|1` and `NUK_CHROME_EXTEND=0|1` override the chosen defaults. They exist so the
/// matrix can be measured again after a Slint, winit or Windows update; apps never need them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tuning {
    /// winit `set_undecorated_shadow`.
    pub shadow: bool,
    /// `DwmExtendFrameIntoClientArea(-1)` while a backdrop is on (the documented Mica recipe).
    pub extend_frame: bool,
}

impl Tuning {
    /// Measured on Windows 11 build 26300 (matrix in `docs/design/phase-2-skeleton-notes.md`): the window gets its
    /// shadow and rounded corners from its styles whatever `set_undecorated_shadow` says, the flag only shifts the
    /// client area down by one pixel (winit's `WM_NCCALCSIZE` hack), and extending the frame makes DWM draw its own
    /// caption buttons on top of the translucent title bar. Mica works without either, because winit already
    /// enables blur-behind for the transparent window.
    const DEFAULT: Tuning = Tuning { shadow: false, extend_frame: false };

    pub(super) fn from_env() -> Tuning {
        let flag = |name: &str, default: bool| match std::env::var(name).ok().as_deref() {
            Some("0") => false,
            Some("1") => true,
            _ => default,
        };
        Tuning { shadow: flag("NUK_CHROME_SHADOW", Self::DEFAULT.shadow), extend_frame: flag("NUK_CHROME_EXTEND", Self::DEFAULT.extend_frame) }
    }
}

fn backdrop_type(b: Backdrop) -> BackdropType {
    match b {
        Backdrop::Mica => BackdropType::MainWindow,
        Backdrop::MicaAlt => BackdropType::TabbedWindow,
        Backdrop::Acrylic => BackdropType::TransientWindow,
        Backdrop::None => BackdropType::None,
    }
}

/// Everything that depends on the window existing: shadow, corners, backdrop, tint.
pub(super) fn apply_all(window: &Window, hwnd: HWND, backdrop: Backdrop, dark: bool, tuning: Tuning) {
    window.set_undecorated_shadow(tuning.shadow);
    window.set_corner_preference(CornerPreference::Round);
    set_backdrop(window, hwnd, backdrop, tuning);
    set_dark(hwnd, dark);
}

/// Set the system backdrop. With `tuning.extend_frame` the frame is extended into the client area too (off by
/// default: see [`Tuning::DEFAULT`]).
pub(super) fn set_backdrop(window: &Window, hwnd: HWND, backdrop: Backdrop, tuning: Tuning) {
    window.set_system_backdrop(backdrop_type(backdrop));
    let m = if backdrop != Backdrop::None && tuning.extend_frame { -1 } else { 0 };
    let margins = MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m };
    // SAFETY: `hwnd` is the live window handle of `window`, and `margins` outlives the call.
    let _ = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
}

/// `DWMWA_USE_IMMERSIVE_DARK_MODE` is what the Mica tint follows. winit's `set_theme` does not set it.
pub(super) fn set_dark(hwnd: HWND, dark: bool) {
    let value: i32 = dark.into();
    // SAFETY: `hwnd` is a live window handle; the attribute takes a 4-byte BOOL that outlives the call.
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const value).cast::<c_void>(), size_of::<i32>() as u32) };
}

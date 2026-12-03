//! Quiet mode (`--quiet`, env `NUK_QUIET=1`, feature `quiet`): an app that cannot take the focus, the foreground, the
//! cursor or a place on the primary monitor. For scripted and supervised runs on a machine where the owner is busy in
//! something else (a fullscreen game). `NUK_NO_ACTIVATE=1` is an older name of the same environment switch. The app
//! reads its own command-line flag and passes it to [`enabled`].
//!
//! What quiet mode does, in the order it happens:
//!
//! 1. [`platform`]: the winit window attributes hook creates every window **inactive** (`with_active(false)`, so
//!    winit shows it with `SW_SHOWNOACTIVATE`), **without a taskbar button** (`with_skip_taskbar`) and **at a fixed
//!    position on the first non-primary monitor** (`with_position`; the primary's bottom-right corner when there is
//!    only one monitor; far off every monitor when no monitor can be read). Windows start hidden (Slint's own
//!    `with_visible(false)`), so nothing appears before the position is set.
//! 2. [`show`] (two phases): Slint creates the winit window hidden on the first event-loop turn
//!    (`create_inactive_windows`). Only then is the window shown: first `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` are
//!    set (not in the taskbar or Alt+Tab, a click cannot activate it), then `Window::show()` runs, which ends in
//!    `ShowWindow(SW_SHOWNOACTIVATE)`, then the styles are set again (winit rewrites `GWL_EXSTYLE` from its own
//!    flags right after the `ShowWindow`) and the window is sent to the bottom of the z-order
//!    (`SetWindowPos(HWND_BOTTOM, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE)`).
//! 3. [`install`]: on every window event the styles are asserted again (winit rewrites `GWL_EXSTYLE` on any flag
//!    change, for example a resize or a maximize).
//! 4. The app side: a second launch and the tray only write a log line (never [`bring_to_front`](crate::window::bring_to_front)),
//!    there is no tray icon, the file dialogs and the "open folder" button are off. The app does that itself: it
//!    knows what it shows.
//!
//! The focus calls that exist in Slint 1.19.1's winit backend and in winit 0.30.13 are listed in
//! `docs/design/phase-2-skeleton-notes.md` ("Gallery: quiet mode"). None of them runs in this mode.
//!
//! The pictures and commands of a scripted run are the `control` module's (feature `control`).

use nuk::platform::Platform;
use crate::chrome::Chrome;
use serde_json::{Value, json};
use slint::ComponentHandle;
use slint::winit_030::winit;
use slint::winit_030::winit::dpi::PhysicalPosition;
use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowThreadProcessId, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowLongPtrW, SetWindowPos, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// The `log` callback of [`show`]: `(event, extra fields)`.
pub type LogFn = Rc<dyn Fn(&str, Value)>;

/// Where windows go when no monitor can be read: far outside every monitor, so they cannot be seen.
const OFF_SCREEN: i32 = -32_000;

/// The app's quiet flag was given (`flag`), or `NUK_QUIET=1` (or the old `NUK_NO_ACTIVATE=1`) is set. Quiet mode only
/// removes ways to take the focus, so an environment variable may turn it on; the stdin control channel is another
/// matter and needs the literal `--quiet` flag (`control::Options::literal_quiet`).
pub fn enabled(flag: bool) -> bool {
    flag || ["NUK_QUIET", "NUK_NO_ACTIVATE"].iter().any(|k| std::env::var(k).is_ok_and(|v| v == "1"))
}

// -- placement ----------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// One monitor, in physical px of the virtual desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mon {
    rect: Rect,
    work: Rect,
    primary: bool,
    dpi: u32,
}

/// Where the windows of a quiet run go (physical px, outer top-left).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The main window.
    pub main: (i32, i32),
    /// A second window (the gallery's compare window), beside the main one.
    pub compare: (i32, i32),
    /// The size of both windows.
    pub size: (u32, u32),
    /// `second`: a non-primary monitor was found. `primary`: the primary's bottom-right corner. `off-screen`: no
    /// monitor could be read.
    pub target: &'static str,
}

fn physical(size: (f32, f32), dpi: u32) -> (u32, u32) {
    let scale = dpi as f32 / 96.0;
    ((size.0 * scale).round() as u32, (size.1 * scale).round() as u32)
}

/// The placement rule. Pure, so it is unit-tested.
fn plan(mons: &[Mon], size: (f32, f32)) -> Layout {
    let second = mons.iter().find(|m| !m.primary);
    let Some(m) = second.or_else(|| mons.iter().find(|m| m.primary)).or_else(|| mons.first()) else {
        return Layout { main: (OFF_SCREEN, OFF_SCREEN), compare: (OFF_SCREEN, OFF_SCREEN), size: physical(size, 96), target: "off-screen" };
    };
    let scale = m.dpi as f32 / 96.0;
    let (w, h) = physical(size, m.dpi);
    let (w, h) = (w as i32, h as i32);
    let (margin, gap) = ((40.0 * scale) as i32, (8.0 * scale) as i32);
    if second.is_some() {
        // Top-left area of the second monitor; the compare window to the right, or overlapping the main one when
        // the monitor is too narrow for two (never beyond the monitor's right edge).
        let (x, y) = (m.rect.left + margin, m.rect.top + margin);
        let x2 = (x + w + gap).min(m.rect.right - w).max(m.rect.left);
        Layout { main: (x, y), compare: (x2, y), size: (w as u32, h as u32), target: "second" }
    } else {
        // Only one monitor: the bottom-right corner of its work area; the compare window to the left of the main one.
        let x = (m.work.right - w).max(m.work.left);
        let y = (m.work.bottom - h).max(m.work.top);
        let x2 = (x - w - gap).max(m.work.left);
        Layout { main: (x, y), compare: (x2, y), size: (w as u32, h as u32), target: "primary" }
    }
}

unsafe extern "system" fn collect(monitor: HMONITOR, _dc: HDC, _rect: *mut RECT, data: LPARAM) -> windows::core::BOOL {
    // SAFETY: `data` is the `&mut Vec<Mon>` that `monitors` passed to `EnumDisplayMonitors`; the vector outlives
    // that call and nothing else touches it meanwhile (the callback runs on this thread, inside the call).
    let list = unsafe { &mut *(data.0 as *mut Vec<Mon>) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: `info` is a valid MONITORINFO with `cbSize` set, and `monitor` comes from the enumeration.
    if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        let (mut dpi_x, mut dpi_y) = (96_u32, 96_u32);
        // SAFETY: both out pointers are valid for the call. On failure the 96 dpi default stays.
        let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        let r = |r: RECT| Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
        list.push(Mon { rect: r(info.rcMonitor), work: r(info.rcWork), primary: info.dwFlags & 1 != 0, dpi: dpi_x });
    }
    true.into()
}

fn monitors() -> Vec<Mon> {
    let mut list: Vec<Mon> = Vec::new();
    // SAFETY: `collect` only reads `data`, which points at `list`; `list` lives past the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut list as isize)) };
    list
}

/// The layout of this run, computed once (on first use). It must be first used after `Platform::init`, because
/// only then is the process DPI aware (winit makes it so when it creates the event loop) and the monitor
/// rectangles are physical.
pub fn layout(size: (f32, f32)) -> Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    *LAYOUT.get_or_init(|| plan(&monitors(), size))
}

// -- platform -----------------------------------------------------------------------------------------------------

/// The platform setup. With `on`, every window Slint creates (the compare window too) is created inactive, with no
/// taskbar button, at the quiet position (see the module doc). `size` is the logical size the window will get.
pub fn platform(on: bool, size: (f32, f32)) -> Platform {
    let p = Platform::new();
    if !on {
        return p;
    }
    p.customize(move |s| {
        s.with_winit_window_attributes_hook(move |attributes| {
            let l = layout(size);
            attributes.with_active(false).with_skip_taskbar(true).with_position(PhysicalPosition::new(l.main.0, l.main.1))
        })
    })
}

// -- window styles ------------------------------------------------------------------------------------------------

const QUIET_STYLES: isize = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;

fn hwnd_of(w: &winit::window::Window) -> Option<HWND> {
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut c_void)),
        _ => None,
    }
}

/// The native handle of a window (`None` before Slint has created the winit window). Only read, for pictures.
pub fn hwnd_value(window: &slint::Window) -> Option<isize> {
    window.with_winit_window(|w| hwnd_of(w).map(|h| h.0 as isize))?
}

/// Make sure the window has `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` and not `WS_EX_APPWINDOW` (winit sets that one to
/// force a taskbar button). Returns the style value that is set now.
fn assert_styles(hwnd: HWND) -> isize {
    // SAFETY: `hwnd` is a live window of this thread's event loop (callers get it from the winit window they are
    // handed). Reading and writing the extended style is plain window state; no pointers are involved.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = (style | QUIET_STYLES) & !(WS_EX_APPWINDOW.0 as isize);
        if wanted != style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
        wanted
    }
}

/// Send the window to the bottom of the z-order without activating, moving or sizing it.
fn to_bottom(hwnd: HWND) {
    // SAFETY: `hwnd` is a live window of this thread; the flags make the call a pure z-order change that never
    // activates.
    let _ = unsafe { SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
}

fn foreground_pid() -> u32 {
    let mut pid = 0_u32;
    // SAFETY: both calls only read; `pid` is a valid out pointer. A null foreground window gives pid 0.
    unsafe {
        let h = GetForegroundWindow();
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    pid
}

/// Keep the quiet styles on the window of `chrome` for good: winit rewrites `GWL_EXSTYLE` from its own flags on
/// every flag change (resize, maximize, enabled buttons), so the styles are asserted on every window event.
/// Uses the chrome's one event filter slot.
pub fn install(chrome: &Chrome) {
    chrome.on_window_event(move |window, _| {
        window.with_winit_window(|w| {
            if let Some(h) = hwnd_of(w) {
                assert_styles(h);
            }
        });
        EventResult::Propagate
    });
}

// -- showing ------------------------------------------------------------------------------------------------------

/// Apply the styles and the z-order to the window of `ui` now. Returns `(ex style, hwnd)` when it exists.
fn settle<T: ComponentHandle + 'static>(ui: &T) -> Option<(isize, isize)> {
    ui.window().with_winit_window(|w| {
        let h = hwnd_of(w)?;
        let style = assert_styles(h);
        to_bottom(h);
        Some((style, h.0 as isize))
    })?
}

/// Show the window of `ui` the quiet way (module doc, point 2). Nothing here activates a window: `show()` ends in
/// `ShowWindow(SW_SHOWNOACTIVATE)` because the window was created inactive. If the hidden window does not exist
/// after 2 s, the window is shown anyway (the same quiet attributes apply, the event filter then sets the styles).
pub fn show<T: ComponentHandle + 'static>(ui: &T, log: LogFn) {
    let shown = Rc::new(Cell::new(false));

    let weak = ui.as_weak();
    let (flag, out) = (shown.clone(), log.clone());
    let _ = slint::spawn_local(async move {
        let Some(ui) = weak.upgrade() else { return };
        // Resolves once Slint has created the winit window; the window is hidden then (it is only shown by `show`).
        let created = ui.window().winit_window().await;
        if flag.get() {
            return;
        }
        match created {
            Ok(w) => {
                // Before the first show: the quiet styles on the hidden window. The Arc is dropped before `show`.
                if let Some(h) = hwnd_of(&w) {
                    let style = assert_styles(h);
                    out("quiet-created", json!({ "ex_style": format!("{style:#x}"), "visible": w.is_visible() }));
                }
            }
            Err(e) => out("quiet-create-failed", json!({ "error": e.to_string() })),
        }
        reveal(&ui, &flag, &out);
    });

    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_secs(2), move || {
        // A no-op once the window is shown (nothing logged, nothing touched).
        if shown.get() {
            return;
        }
        if let Some(ui) = weak.upgrade() {
            log("quiet-fallback", json!({}));
            reveal(&ui, &shown, &log);
        }
    });
}

fn reveal<T: ComponentHandle + 'static>(ui: &T, shown: &Cell<bool>, log: &LogFn) {
    if shown.replace(true) {
        return;
    }
    let before = foreground_pid();
    let result = ui.show();
    // winit has rewritten GWL_EXSTYLE right after the ShowWindow: set the styles again and go to the bottom.
    let placed = settle(ui);
    log(
        "quiet-shown",
        json!({
            "show": result.map_err(|e| e.to_string()).err(),
            "fg_pid_before": before,
            "fg_pid_after": foreground_pid(),
            "ex_style": placed.map(|(s, _)| format!("{s:#x}")),
            "hwnd": placed.map(|(_, h)| h),
        }),
    );
    // The window may have been created only by the show above (the fallback path): settle again a little later.
    for ms in [50_u64, 400] {
        let weak = ui.as_weak();
        let log = log.clone();
        slint::Timer::single_shot(Duration::from_millis(ms), move || {
            if let Some(ui) = weak.upgrade() {
                let placed = settle(&ui);
                log("quiet-settled", json!({ "after_ms": ms, "ex_style": placed.map(|(s, _)| format!("{s:#x}")), "fg_pid": foreground_pid() }));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    fn primary() -> Mon {
        Mon { rect: rect(0, 0, 2560, 1440), work: rect(0, 0, 2560, 1392), primary: true, dpi: 96 }
    }

    fn left_monitor() -> Mon {
        Mon { rect: rect(-2560, 0, 0, 1440), work: rect(-2560, 0, 0, 1440), primary: false, dpi: 96 }
    }

    #[test]
    fn the_second_monitor_wins_whatever_the_enumeration_order() {
        for mons in [[primary(), left_monitor()], [left_monitor(), primary()]] {
            let l = plan(&mons, (880.0, 700.0));
            assert_eq!(l.target, "second");
            assert_eq!(l.main, (-2520, 40));
            assert_eq!(l.size, (880, 700));
            // Beside the main window, still inside the monitor.
            assert_eq!(l.compare, (-2520 + 880 + 8, 40));
        }
    }

    #[test]
    fn nothing_is_placed_on_the_primary_when_there_is_a_second_monitor() {
        let l = plan(&[primary(), left_monitor()], (880.0, 700.0));
        for (x, _) in [l.main, l.compare] {
            assert!(x >= -2560 && x + l.size.0 as i32 <= 0, "x = {x}");
        }
    }

    #[test]
    fn dpi_scales_the_size_and_the_margin() {
        let mon = Mon { dpi: 144, ..left_monitor() };
        let l = plan(&[primary(), mon], (880.0, 700.0));
        assert_eq!(l.size, (1320, 1050));
        assert_eq!(l.main, (-2560 + 60, 60));
    }

    #[test]
    fn a_narrow_monitor_overlaps_instead_of_leaving_it() {
        let narrow = Mon { rect: rect(-1000, 0, 0, 800), work: rect(-1000, 0, 0, 800), primary: false, dpi: 96 };
        let l = plan(&[primary(), narrow], (880.0, 700.0));
        assert_eq!(l.compare.0, -880);
    }

    #[test]
    fn one_monitor_uses_the_bottom_right_corner_of_the_work_area() {
        let l = plan(&[primary()], (880.0, 700.0));
        assert_eq!(l.target, "primary");
        assert_eq!(l.main, (2560 - 880, 1392 - 700));
        assert_eq!(l.compare, (2560 - 880 - 880 - 8, 1392 - 700));
    }

    #[test]
    fn no_monitor_means_off_screen() {
        let l = plan(&[], (880.0, 700.0));
        assert_eq!(l.target, "off-screen");
        assert_eq!(l.main, (OFF_SCREEN, OFF_SCREEN));
    }
}

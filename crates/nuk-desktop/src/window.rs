//! Who may take the foreground.

/// Best effort: raises the first visible top-level window of process `pid` that is no tool window; does nothing when
/// it has none. The show request is posted, so a hung window of that process can not block the caller. Windows may
/// refuse the focus change (foreground lock); the taskbar button then flashes instead.
#[cfg(windows)]
pub fn focus_process_window(pid: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
    };

    let found = app_window(pid);
    if found.is_null() {
        return;
    }
    // SAFETY: `found` was a valid window handle during the enumeration; a stale one makes the calls fail.
    unsafe {
        if IsIconic(found) != 0 {
            ShowWindowAsync(found, SW_RESTORE);
        }
        SetForegroundWindow(found);
    }
}

/// The window [`focus_process_window`] raises, or null. "Visible" alone is not enough: winit keeps a helper window
/// that counts as visible and shows nothing, and a console may have one too. Both are tool windows.
#[cfg(windows)]
fn app_window(pid: u32) -> windows_sys::Win32::Foundation::HWND {
    use std::ptr;

    use windows_sys::{
        Win32::{
            Foundation::{HWND, LPARAM},
            UI::WindowsAndMessaging::{
                EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowThreadProcessId,
                IsWindowVisible, WS_EX_TOOLWINDOW,
            },
        },
        core::BOOL,
    };

    struct Search {
        pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: `param` is the `&mut Search` passed to EnumWindows below, valid for the whole enumeration.
        let search = unsafe { &mut *(param as *mut Search) };
        let mut owner = 0u32;
        // SAFETY: `hwnd` comes from EnumWindows; `owner` is a valid out pointer.
        unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
        // SAFETY: `hwnd` comes from EnumWindows.
        if owner == search.pid
            && unsafe { IsWindowVisible(hwnd) } != 0
            // SAFETY: as above.
            && unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOOLWINDOW == 0
        {
            search.found = hwnd;
            return 0; // stop
        }
        1
    }

    let mut search = Search {
        pid,
        found: ptr::null_mut(),
    };
    // SAFETY: the callback only touches `search`, which outlives the call.
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    search.found
}

/// Does nothing on this system.
#[cfg(not(windows))]
pub fn focus_process_window(_pid: u32) {}

/// Lets any process bring its window forward. A second launch calls this before it asks the running process to show
/// itself: the launch gave it the foreground right, and the other one's `SetForegroundWindow` needs it.
/// [`acquire_with_signal`](crate::single_instance::acquire_with_signal) already does this.
#[cfg(windows)]
pub fn allow_any_foreground() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

    // SAFETY: plain Win32 call without pointers.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// Does nothing on this system.
#[cfg(not(windows))]
pub fn allow_any_foreground() {}

#[cfg(all(test, windows))]
mod tests {
    use std::ptr;

    use windows_sys::{
        Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, SW_SHOWNOACTIVATE, ShowWindow, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
        w,
    };

    use super::*;

    /// Visible, off every screen and never activated.
    fn window(extra: u32) -> HWND {
        // SAFETY: a window of a system class, no pointers but the static names.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | extra,
                w!("STATIC"),
                w!("nuk-desktop test"),
                WS_POPUP,
                -32000,
                -32000,
                1,
                1,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null());
        // SAFETY: the window was just made.
        unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        window
    }

    #[test]
    fn a_helper_window_is_not_taken_for_the_app() {
        let app = window(0);
        // Topmost, so the enumeration meets it first.
        let helper = window(WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
        let found = app_window(std::process::id());
        // SAFETY: both were made above by this thread.
        unsafe {
            DestroyWindow(helper);
            DestroyWindow(app);
        }
        assert_eq!(found, app);
    }
}

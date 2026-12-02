//! The Win32 subclass of the chrome window. It answers `WM_NCHITTEST` with `HTMAXBUTTON` over the maximize
//! button (that is what makes the Windows 11 snap layouts flyout appear) and follows the pointer over that
//! button, because Slint gets no mouse events there.
//!
//! The subclass chains beside Slint's own (it clears the redirection bitmap on `WM_ERASEBKGND`): the two use
//! different procedures, so `SetWindowSubclass` keeps both. Nothing here calls Slint from inside the window
//! procedure. State changes go to [`Shared`], which pushes them to the UI from a zero-delay timer.

use super::Shared;
use std::cell::Cell;
use std::rc::Weak;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowThreadProcessId, HTCLIENT, HTMAXBUTTON, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
    WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
};

/// "NUKC". Slint's subclass uses id 0 with another procedure.
const SUBCLASS_ID: usize = 0x4e55_4b43;

struct Data {
    shared: Weak<Shared>,
    /// A `TrackMouseEvent(TME_LEAVE | TME_NONCLIENT)` request is pending.
    tracking: Cell<bool>,
}

/// Subclass `hwnd`. Must run on the thread that created the window.
pub(super) fn install(hwnd: HWND, shared: Weak<Shared>) {
    // SAFETY: both functions have no preconditions.
    if unsafe { GetWindowThreadProcessId(hwnd, None) } != unsafe { GetCurrentThreadId() } {
        eprintln!("nuk-shell: not subclassing the window: called from a thread other than the one that created it");
        return;
    }
    let data = Box::into_raw(Box::new(Data { shared, tracking: Cell::new(false) }));
    // SAFETY: on the window's own thread (checked above). `data` is freed in `WM_NCDESTROY`, the last message the
    // window receives, or right here when the call fails.
    if !unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, data as usize) }.as_bool() {
        // SAFETY: the subclass was not installed, so nothing else owns `data`.
        drop(unsafe { Box::from_raw(data) });
    }
}

fn lparam_point(lparam: LPARAM) -> POINT {
    // The low and high words are signed screen coordinates (multi-monitor setups have negative ones).
    POINT { x: i32::from(lparam.0 as i16), y: i32::from((lparam.0 >> 16) as i16) }
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, data_raw: usize) -> LRESULT {
    // SAFETY: `data_raw` is the box leaked by `install`; it lives until `WM_NCDESTROY` and only this thread uses it.
    let data = unsafe { &*(data_raw as *const Data) };
    match msg {
        WM_NCHITTEST => {
            // SAFETY: forwards the message unchanged.
            let default = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            if default.0 == HTCLIENT as isize
                && let Some(shared) = data.shared.upgrade()
            {
                let mut pt = lparam_point(lparam);
                let mut client = RECT::default();
                // SAFETY: `hwnd` is the window this procedure runs for; `pt` and `client` outlive the calls.
                let ok = unsafe { ScreenToClient(hwnd, &mut pt).as_bool() && GetClientRect(hwnd, &mut client).is_ok() };
                if ok {
                    // SAFETY: `hwnd` is live.
                    let dpi = unsafe { GetDpiForWindow(hwnd) };
                    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
                    if shared.is_max_button(pt.x, pt.y, client.right - client.left, scale) {
                        return LRESULT(HTMAXBUTTON as isize);
                    }
                }
            }
            default
        }
        WM_NCMOUSEMOVE => {
            if let Some(shared) = data.shared.upgrade() {
                if wparam.0 as u32 == HTMAXBUTTON {
                    shared.set_max_hover(true);
                    if !data.tracking.get() {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE | TME_NONCLIENT,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        // SAFETY: `track` is initialised and outlives the call.
                        data.tracking.set(unsafe { TrackMouseEvent(&mut track) }.is_ok());
                    }
                } else {
                    shared.set_max_hover(false);
                    shared.set_max_pressed(false);
                }
            }
            // SAFETY: forwards the message unchanged.
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_NCMOUSELEAVE => {
            data.tracking.set(false);
            if let Some(shared) = data.shared.upgrade() {
                shared.set_max_hover(false);
                shared.set_max_pressed(false);
            }
            // SAFETY: forwards the message unchanged.
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        // No default caption-button tracking loop: Slint draws the button, the click is handled on button-up.
        WM_NCLBUTTONDOWN if wparam.0 as u32 == HTMAXBUTTON => {
            if let Some(shared) = data.shared.upgrade() {
                shared.set_max_pressed(true);
            }
            LRESULT(0)
        }
        WM_NCLBUTTONUP if wparam.0 as u32 == HTMAXBUTTON => {
            if let Some(shared) = data.shared.upgrade() {
                shared.max_button_released();
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: `WM_NCDESTROY` is the last message the window receives, so nothing uses `data_raw` afterwards
            // (`data` is not touched after this point).
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
                drop(Box::from_raw(data_raw as *mut Data));
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
        }
        // SAFETY: forwards the message unchanged.
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

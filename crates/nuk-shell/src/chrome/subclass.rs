//! The Win32 subclass of the chrome window. It answers `WM_NCHITTEST` with `HTMAXBUTTON` over the maximize
//! button (that is what makes the Windows 11 snap layouts flyout appear) and follows the pointer over that
//! button, because Slint gets no mouse events there.
//!
//! The subclass chains beside Slint's own (it clears the redirection bitmap on `WM_ERASEBKGND`): the two use
//! different procedures, so `SetWindowSubclass` keeps both. Nothing here calls Slint from inside the window
//! procedure. State changes go to [`Shared`], which pushes them to the UI from a zero-delay timer.

use super::Shared;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowThreadProcessId, HTCLIENT, HTMAXBUTTON, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
};

/// "NUKC". Slint's subclass uses id 0 with another procedure.
const SUBCLASS_ID: usize = 0x4e55_4b43;

struct Data {
    shared: Weak<Shared>,
    /// A `TrackMouseEvent(TME_LEAVE | TME_NONCLIENT)` request is pending.
    tracking: Cell<bool>,
}

/// `Data` that are alive (tests only): the leak and double install checks count them.
#[cfg(test)]
static LIVE_DATA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Data {
    fn new(shared: Weak<Shared>) -> Data {
        #[cfg(test)]
        LIVE_DATA.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Data { shared, tracking: Cell::new(false) }
    }
}

#[cfg(test)]
impl Drop for Data {
    fn drop(&mut self) {
        LIVE_DATA.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

thread_local! {
    /// The data each subclassed window of this thread points at (the raw `Rc` that is its reference data), by `HWND`.
    /// `GetWindowSubclass` would answer the same question, but it is not exported by name from the Common Controls v5
    /// that an app without a manifest loads: importing it would stop the app from starting.
    static INSTALLED: RefCell<HashMap<isize, *const Data>> = RefCell::new(HashMap::new());
}

/// Subclass `hwnd`. Must run on the thread that created the window.
///
/// Installing again on a window that already has this subclass (a second `Chrome::install`) replaces the data and
/// releases the old one: `SetWindowSubclass` with the same procedure and id only swaps the reference data.
pub(super) fn install(hwnd: HWND, shared: Weak<Shared>) {
    // SAFETY: both functions have no preconditions.
    if unsafe { GetWindowThreadProcessId(hwnd, None) } != unsafe { GetCurrentThreadId() } {
        eprintln!("nuk-shell: not subclassing the window: called from a thread other than the one that created it");
        return;
    }
    // The reference data is one count of an `Rc`; the window procedure takes its own count for the length of a message,
    // so replacing the data from inside a message (a nested install) cannot free what the procedure is using.
    let data = Rc::into_raw(Rc::new(Data::new(shared)));
    // SAFETY: on the window's own thread (checked above). The count behind `data` is released in `WM_NCDESTROY`, the
    // last message the window receives, or when a later install replaces it, or right here when the call fails.
    if unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, data as usize) }.as_bool() {
        if let Some(old) = INSTALLED.with(|m| m.borrow_mut().insert(hwnd.0 as isize, data)) {
            // SAFETY: `old` is the count an earlier `install` leaked for this window; the window points at `data` now.
            drop(unsafe { Rc::from_raw(old) });
        }
    } else {
        // SAFETY: the subclass was not installed, so nothing else owns the count.
        drop(unsafe { Rc::from_raw(data) });
    }
}
/// What a non-client left-button message over the maximize button asks for.
#[derive(Debug, PartialEq, Eq)]
enum MaxButtonEvent {
    /// The button goes down (a double click counts as a second press).
    Press,
    /// The button goes up: a click when it went down on the button.
    Release,
}

/// The messages the subclass swallows so `DefWindowProc` never starts its caption-button tracking loop.
fn max_button_event(msg: u32, wparam: usize) -> Option<MaxButtonEvent> {
    if wparam as u32 != HTMAXBUTTON {
        return None;
    }
    match msg {
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => Some(MaxButtonEvent::Press),
        WM_NCLBUTTONUP => Some(MaxButtonEvent::Release),
        _ => None,
    }
}

fn lparam_point(lparam: LPARAM) -> POINT {
    // The low and high words are signed screen coordinates (multi-monitor setups have negative ones).
    POINT { x: i32::from(lparam.0 as i16), y: i32::from((lparam.0 >> 16) as i16) }
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, data_raw: usize) -> LRESULT {
    // SAFETY: `data_raw` is the `Rc` count leaked by `install`; it lives until `WM_NCDESTROY` or a replacing install,
    // and the window's thread (this one) is the only user. This message takes a count of its own, so a nested install
    // that releases the window's count cannot free the data while this call runs.
    let data_rc = unsafe {
        Rc::increment_strong_count(data_raw as *const Data);
        Rc::from_raw(data_raw as *const Data)
    };
    let data = &*data_rc;
    // No default caption-button tracking loop: Slint draws the button, the click is handled on button-up. A double
    // click gets the same treatment as a press, or `DefWindowProc` would track the button on its own.
    if let Some(event) = max_button_event(msg, wparam.0) {
        if let Some(shared) = data.shared.upgrade() {
            match event {
                MaxButtonEvent::Press => shared.set_max_pressed(true),
                MaxButtonEvent::Release => shared.max_button_released(),
            }
        }
        return LRESULT(0);
    }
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
        WM_NCDESTROY => {
            // The handle value may be reused by a window that is created later.
            if let Some(shared) = data.shared.upgrade() {
                shared.hwnd_destroyed(hwnd.0 as isize);
            }
            // The window's count is released here, unless a replacing install did that already.
            let mine = INSTALLED.with(|m| {
                let mut m = m.borrow_mut();
                let key = hwnd.0 as isize;
                let is_mine = m.get(&key).copied() == Some(data_raw as *const Data);
                if is_mine {
                    m.remove(&key);
                }
                is_mine
            });
            // SAFETY: `WM_NCDESTROY` is the last message the window receives, so nothing starts to use the data
            // afterwards; the count released is the one `install` leaked, and this message holds its own (`data_rc`).
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
                if mine {
                    drop(Rc::from_raw(data_raw as *const Data));
                }
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
        }
        // SAFETY: forwards the message unchanged.
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::{ChromeOptions, ChromeState, Host, new_shared};
    use std::sync::atomic::Ordering;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HTCAPTION, HTCLOSE, HTMINBUTTON, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_NCLBUTTONDBLCLK,
        WM_LBUTTONDOWN, WM_MOUSEMOVE,
    };
    use windows::core::w;

    struct NoHost;

    impl Host for NoHost {
        fn with_window(&self, _f: &mut dyn FnMut(&slint::Window)) {}
        fn set_state(&self, _s: ChromeState) {}
    }

    /// A message-only window: no UI, never visible, never focused.
    fn message_window() -> HWND {
        // SAFETY: a plain window of the system `STATIC` class, owned by this thread and destroyed by the test.
        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("nuk-test"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }
            .expect("a message-only window")
    }

    /// L8: a double click on the maximize button is a press like a single one; other buttons and messages are not ours.
    #[test]
    fn maximize_button_messages_are_classified() {
        let max = HTMAXBUTTON as usize;
        assert_eq!(max_button_event(WM_NCLBUTTONDOWN, max), Some(MaxButtonEvent::Press));
        assert_eq!(max_button_event(WM_NCLBUTTONDBLCLK, max), Some(MaxButtonEvent::Press), "no native tracking after a double click");
        assert_eq!(max_button_event(WM_NCLBUTTONUP, max), Some(MaxButtonEvent::Release));
        for other_hit in [HTCAPTION, HTMINBUTTON, HTCLOSE, HTCLIENT] {
            for msg in [WM_NCLBUTTONDOWN, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONUP] {
                assert_eq!(max_button_event(msg, other_hit as usize), None, "hit code {other_hit} is left to the system");
            }
        }
        for msg in [WM_NCMOUSEMOVE, WM_NCMOUSELEAVE, WM_NCHITTEST, WM_LBUTTONDOWN, WM_MOUSEMOVE] {
            assert_eq!(max_button_event(msg, max), None);
        }
    }

    /// L8: a second install on one window frees the first data (no leak, no double free), the window's end frees
    /// the last one, and the end clears the handle the chrome remembers.
    #[test]
    fn install_twice_frees_the_old_data_and_destroy_clears_the_handle() {
        let base = LIVE_DATA.load(Ordering::SeqCst);
        let hwnd = message_window();
        let first = new_shared(Box::new(NoHost), ChromeOptions::default());
        let second = new_shared(Box::new(NoHost), ChromeOptions::default());
        first.hwnd.set(hwnd.0 as isize);
        second.hwnd.set(hwnd.0 as isize);

        install(hwnd, Rc::downgrade(&first));
        assert_eq!(LIVE_DATA.load(Ordering::SeqCst), base + 1);
        install(hwnd, Rc::downgrade(&second));
        assert_eq!(LIVE_DATA.load(Ordering::SeqCst), base + 1, "the first data is freed by the second install");

        // SAFETY: the window is ours; this sends the destroy messages synchronously on this thread.
        unsafe { DestroyWindow(hwnd) }.unwrap();
        assert_eq!(LIVE_DATA.load(Ordering::SeqCst), base, "WM_NCDESTROY frees the data");
        assert_eq!(second.hwnd.get(), 0, "the destroyed handle is forgotten, so a reused value gets initialised again");
        assert_eq!(first.hwnd.get(), hwnd.0 as isize, "only the chrome that owns the subclass is told");
    }

    /// L8: a handle that is not the remembered one is left alone.
    #[test]
    fn destroying_another_handle_keeps_the_remembered_one() {
        let shared = new_shared(Box::new(NoHost), ChromeOptions::default());
        shared.hwnd.set(42);
        shared.hwnd_destroyed(7);
        assert_eq!(shared.hwnd.get(), 42);
        shared.hwnd_destroyed(42);
        assert_eq!(shared.hwnd.get(), 0);
    }
}

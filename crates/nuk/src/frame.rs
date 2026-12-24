//! The custom window frame: no native title bar, the bar of the kit instead.
//!
//! The OS keeps doing the work. Dragging the bar hands the mouse to the system move loop (Aero Snap and
//! drag-to-restore included), dragging a border grip hands it to the system resize loop, and the shadow and the
//! Windows 11 rounded corners come from the OS frame the window still owns. Only Windows gets this; elsewhere the
//! native frame stays.

use std::sync::atomic::{AtomicBool, Ordering};

use slint::{
    platform::WindowEvent,
    winit_030::{
        WinitWindowAccessor,
        winit::{dpi::LogicalPosition, error::ExternalError, window::Window},
    },
};

use crate::Request;

/// [`install_backend`] got the frameless window it asked for.
static CUSTOM: AtomicBool = AtomicBool::new(false);

/// Asks the winit backend for a frameless window that keeps its shadow and rounded corners. Call before the
/// first window exists. Returns false when the platform keeps its native frame or the backend can't be picked.
pub fn install_backend() -> bool {
    if cfg!(windows) {
        install_backend_with(|selector| selector)
    } else {
        false
    }
}

/// [`install_backend`] for an app that asks more of the backend, such as wgpu to show textures of its own:
/// `install_backend_with(|selector| selector.require_wgpu_30(configuration))`. After false on Windows nothing is
/// picked yet, and the app may try again with less.
pub fn install_backend_with(
    more: impl FnOnce(slint::BackendSelector) -> slint::BackendSelector,
) -> bool {
    let selector = slint::BackendSelector::new().backend_name("winit".into());
    #[cfg(windows)]
    let selector = selector.with_winit_window_attributes_hook(|attributes| {
        use slint::winit_030::winit::platform::windows::{
            CornerPreference, WindowAttributesExtWindows,
        };
        attributes
            .with_undecorated_shadow(true)
            .with_corner_preference(CornerPreference::Round)
    });
    let selected = more(selector).select();
    if let Err(e) = &selected {
        log::warn!("custom window frame unavailable, using the native one: {e}");
    }
    let custom = cfg!(windows) && selected.is_ok();
    CUSTOM.store(custom, Ordering::Relaxed);
    custom
}
pub(crate) fn is_custom() -> bool {
    CUSTOM.load(Ordering::Relaxed)
}

/// Does what a button, the bar or a grip of the frame asks.
pub(crate) fn request(window: &slint::Window, request: Request) {
    match request {
        Request::Drag => with_os_window(window, |os| os.drag_window()),
        Request::Menu(x, y) => with_os_window(window, |os| {
            os.show_window_menu(LogicalPosition::new(f64::from(x), f64::from(y)));
            Ok(())
        }),
        Request::Resize(direction) => {
            with_os_window(window, |os| os.drag_resize_window(direction));
        }
        Request::Minimise => window.set_minimized(true),
        Request::ToggleMaximise => window.set_maximized(!window.is_maximized()),
        // Not `hide`: the app's `on_close_requested` has its say, as with Alt+F4.
        Request::Close => {
            if let Err(e) = window.dispatch_event_with_result(WindowEvent::CloseRequested) {
                log::warn!("the window did not close: {e}");
            }
        }
        Request::ToastClicked => {}
    }
}

fn with_os_window(
    window: &slint::Window,
    request: impl FnOnce(&Window) -> Result<(), ExternalError>,
) {
    if let Some(Err(e)) = window.with_winit_window(request) {
        log::debug!("window request refused: {e}");
    }
}

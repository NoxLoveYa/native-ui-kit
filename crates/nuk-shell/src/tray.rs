//! System tray support (feature `tray`).
//!
//! The icon and its menu are Slint's `SystemTrayIcon` element (`Shell_NotifyIconW` underneath; it re-adds the
//! icon when Explorer restarts). The kit ships no tray `.slint`, because the menu is app-specific:
//!
//! ```slint
//! export component AppTray inherits SystemTrayIcon {
//!     icon: @image-url("app.png");
//!     tooltip: "My app";
//!     clicked => { /* show the window */ }
//!     Menu { MenuItem { title: "Show"; activated => { /* ... */ } } MenuItem { title: "Quit"; activated => { /* ... */ } } }
//! }
//! ```
//!
//! A visible tray icon keeps Slint's event loop alive after the last window is hidden, so run the loop with
//! `slint::run_event_loop_until_quit()`. A tray component does not share globals with the window.

use slint::CloseRequestResponse;
use std::cell::Cell;
use std::rc::Rc;

/// Make the window's close button hide the window while `enabled` is true, and quit the event loop otherwise.
///
/// The close button of the kit's `TitleBar`, Alt+F4 and the taskbar's Close all end here. Quit from the tray
/// menu with `slint::quit_event_loop()`.
pub fn close_to_tray(window: &slint::Window, enabled: Rc<Cell<bool>>) {
    window.on_close_requested(move || {
        if !enabled.get() {
            // Failure means the loop is not running; there is nothing left to stop.
            let _ = slint::quit_event_loop();
        }
        CloseRequestResponse::HideWindow
    });
}

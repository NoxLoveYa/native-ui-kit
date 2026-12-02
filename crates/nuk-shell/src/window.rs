//! Window helpers that need no feature.

/// Show the window, restore it when minimized, and ask the system to focus it.
///
/// Focus needs the `chrome` feature (it goes through winit's `focus_window`). Without it the window is shown
/// and restored, and Windows decides about the foreground. Typical use: the single-instance activation handler,
/// the tray's "Show" entry.
pub fn bring_to_front(window: &slint::Window) {
    // A failed show means the window cannot appear at all; there is nothing better to do than leave it.
    let _ = window.show();
    window.set_minimized(false);
    #[cfg(feature = "chrome")]
    {
        use slint::winit_030::WinitWindowAccessor;
        window.with_winit_window(|w| w.focus_window());
    }
}

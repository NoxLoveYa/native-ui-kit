//! nuk gallery. WP1 stub: opens one window that follows the theme. WP4 builds the real gallery.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::include_modules!();
    nuk::glue!(GalleryWindow);
}

use nuk::theme::{ThemeStore, ThemeStoreConfig};
use slint::ComponentHandle;
use nuk_shell as _; // WP4 uses it

const APP_ID: &str = "dev.nuk.gallery";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    nuk::platform::Platform::new().init()?;
    let ui = ui::GalleryWindow::new()?;
    let store = ThemeStore::new(ThemeStoreConfig::new(APP_ID))?;
    store.attach(&ui)?;
    ui.show()?;
    // NUK_GALLERY_QUIT_MS closes the window after that many ms (used by scripted smoke runs).
    if let Some(ms) = std::env::var("NUK_GALLERY_QUIT_MS").ok().and_then(|v| v.parse::<u64>().ok()) {
        slint::Timer::single_shot(std::time::Duration::from_millis(ms), || {
            let _ = slint::quit_event_loop();
        });
    }
    slint::run_event_loop()?;
    Ok(())
}

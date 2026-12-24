//! The gallery in a real window: `cargo run -p gallery`.

// No console window behind it in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use slint::ComponentHandle;

fn main() -> Result<(), slint::PlatformError> {
    nuk::install_backend();
    let window = gallery::MainWindow::new()?;
    let kit = nuk::attach(&window);
    gallery::dress(&window);
    gallery::connect(&window, &kit);
    window.run()
}

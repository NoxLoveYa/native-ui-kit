//! What the widgets do with the pointer and the keys, and pictures of all of them in `target/tmp/shots`.

mod bar;
mod colours;
mod entry;
mod errors;
mod heads;
mod links;
mod lists;
mod menus;
mod notices;
mod reference;
mod screens;
mod scroll;
mod settings;
mod sizes;
mod small;
mod texts;
mod together;
mod window;

/// Where the pictures go.
const SHOTS: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/shots");

/// The window of the gallery at one of its places.
fn open(place: i32, width: u32, height: u32) -> gallery::MainWindow {
    use slint::ComponentHandle as _;
    let window = nuk::testing::open(gallery::MainWindow::new, width, height);
    gallery::dress(&window);
    window.global::<gallery::Gallery>().set_place(place);
    nuk::testing::settle();
    window
}

/// What the screens told since the last time.
fn log(window: &gallery::MainWindow) -> String {
    use slint::ComponentHandle as _;
    let gallery = window.global::<gallery::Gallery>();
    let log = gallery.get_log().to_string();
    gallery.set_log("".into());
    log
}

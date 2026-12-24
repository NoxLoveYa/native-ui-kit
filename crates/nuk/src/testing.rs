//! For the tests of an app: a Slint platform with the software renderer and no OS window, so nothing is shown, focused
//! or clicked on the desktop. It has a clock of its own, input, and pictures. Each test runs on a thread of its own and
//! so has its own platform: open the window with [`open`], the other functions are about the last one opened.

use std::{
    cell::{Cell, RefCell},
    fs, io,
    path::Path,
    rc::Rc,
    time::Duration,
};

use slint::{
    ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, SharedString,
    platform::{
        Clipboard, Key, Platform, PlatformError, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};

thread_local! {
    static ADAPTER: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
    static CLOCK_MS: Cell<u64> = const { Cell::new(0) };
    static HAS_PLATFORM: Cell<bool> = const { Cell::new(false) };
    static CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
}

struct OffScreen;

impl Platform for OffScreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        ADAPTER.with(|a| *a.borrow_mut() = Some(adapter.clone()));
        Ok(adapter)
    }

    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(CLOCK_MS.get())
    }

    fn set_clipboard_text(&self, text: &str, clipboard: Clipboard) {
        if clipboard == Clipboard::DefaultClipboard {
            set_clipboard(text);
        }
    }

    fn clipboard_text(&self, clipboard: Clipboard) -> Option<String> {
        (clipboard == Clipboard::DefaultClipboard)
            .then(self::clipboard)
            .flatten()
    }
}

fn adapter() -> Rc<MinimalSoftwareWindow> {
    ADAPTER.with(|a| a.borrow().clone().expect("a window was opened"))
}

/// Opens a window: `open(MainWindow::new, 1100, 700)`.
///
/// # Panics
/// When the thread has another Slint platform already.
pub fn open<T: ComponentHandle>(
    new: impl FnOnce() -> Result<T, PlatformError>,
    width: u32,
    height: u32,
) -> T {
    if !HAS_PLATFORM.replace(true) {
        slint::platform::set_platform(Box::new(OffScreen)).expect("first platform of the thread");
    }
    let window = new().unwrap();
    window.show().unwrap();
    resize(width, height);
    settle();
    window
}

/// The size in physical pixels.
pub fn resize(width: u32, height: u32) {
    adapter().set_size(PhysicalSize::new(width, height));
}

/// 1.5 is 150 % in the settings of Windows. The size in logical pixels stays.
pub fn set_scale(scale: f32) {
    let adapter = adapter();
    let size = adapter.size().to_logical(adapter.window().scale_factor());
    let event = WindowEvent::ScaleFactorChanged {
        scale_factor: scale,
    };
    adapter.window().dispatch_event(event);
    adapter.set_size(size.to_physical(scale));
}

// ---- Time ----

/// Moves the clock and runs what is due.
pub fn advance(ms: u64) {
    CLOCK_MS.set(CLOCK_MS.get() + ms);
    slint::platform::update_timers_and_animations();
}

/// Runs timers and animations (all well under a second) to their end: 800 ms in steps of 50. Draws first, as the real
/// window does: layout and what hangs on it (sizes, the first focus) run on a draw.
pub fn settle() {
    render();
    for _ in 0..16 {
        advance(50);
    }
}

// ---- The clipboard: one of the thread, never that of the desktop ----

/// What was copied last.
pub fn clipboard() -> Option<String> {
    CLIPBOARD.with(|c| c.borrow().clone())
}

/// As if `text` had been copied.
pub fn set_clipboard(text: &str) {
    CLIPBOARD.with(|c| *c.borrow_mut() = Some(text.to_owned()));
}

// ---- Pictures ----

/// Draws the window.
///
/// # Panics
/// When no window is open.
pub fn render() -> SharedPixelBuffer<Rgb8Pixel> {
    let adapter = adapter();
    adapter.window().request_redraw();
    let size = adapter.size();
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(size.width, size.height);
    let drew = adapter.draw_if_needed(|renderer| {
        renderer.render(buffer.make_mut_slice(), size.width as usize);
    });
    assert!(drew, "nothing was drawn");
    buffer
}

/// Writes the window to `<dir>/<name>.png`.
///
/// # Panics
/// When the file can't be written.
pub fn shot(dir: impl AsRef<Path>, name: &str) {
    // The first draw lays the window out; the pictures of the right size come after it.
    settle();
    settle();
    let buffer = render();
    fs::create_dir_all(&dir).unwrap();
    let file = fs::File::create(dir.as_ref().join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(io::BufWriter::new(file), buffer.width(), buffer.height());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(buffer.as_bytes()).unwrap();
}

// ---- The pointer, in logical pixels ----

fn send(event: WindowEvent) {
    adapter().window().dispatch_event(event);
}

fn at((x, y): (f32, f32)) -> LogicalPosition {
    LogicalPosition::new(x, y)
}

fn press_and_release(from: (f32, f32), to: (f32, f32), button: PointerEventButton) {
    let (position, end) = (at(from), at(to));
    send(WindowEvent::PointerMoved { position });
    send(WindowEvent::PointerPressed { position, button });
    if from != to {
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let p = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            send(WindowEvent::PointerMoved { position: at(p) });
        }
    }
    let position = end;
    send(WindowEvent::PointerReleased { position, button });
    settle();
}

/// Puts the pointer on a point.
pub fn move_to(to: (f32, f32)) {
    send(WindowEvent::PointerMoved { position: at(to) });
    settle();
}

/// Clicks with the left button.
pub fn click(on: (f32, f32)) {
    press_and_release(on, on, PointerEventButton::Left);
}

/// Clicks with the right button.
pub fn right_click(on: (f32, f32)) {
    press_and_release(on, on, PointerEventButton::Right);
}

/// Presses at `from`, moves in eight steps to `to` and lets go.
pub fn drag(from: (f32, f32), to: (f32, f32)) {
    press_and_release(from, to, PointerEventButton::Left);
}

/// Turns the wheel over a point: `by` below zero goes down the page.
pub fn wheel(over: (f32, f32), by: f32) {
    send(WindowEvent::PointerScrolled {
        position: at(over),
        delta_x: 0.0,
        delta_y: by,
    });
    settle();
}

// ---- The keys ----

/// A key by its text: `"a"`, or a [`Key`] such as `Key::Return`.
pub fn press(key: impl Into<SharedString>) {
    let text = key.into();
    send(WindowEvent::KeyPressed { text: text.clone() });
    send(WindowEvent::KeyReleased { text });
    settle();
}

/// `press_with(Key::Control, "s")`.
pub fn press_with(modifier: Key, key: impl Into<SharedString>) {
    let text = SharedString::from(modifier);
    send(WindowEvent::KeyPressed { text: text.clone() });
    press(key);
    send(WindowEvent::KeyReleased { text });
}

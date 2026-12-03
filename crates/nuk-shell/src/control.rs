//! The test channel (`--control stdin`, feature `control`): a script drives a running app by writing one command per
//! line to its stdin, and reads one JSON result line per command from the app's log. It replaces UI Automation, which
//! no kit app uses (see "Gallery: quiet mode" in `docs/design/phase-2-skeleton-notes.md`).
//!
//! **Security.** The channel can write PNG files to any path (`shot`), and an app's own commands may write the Run key
//! or more. That is why it is a cargo feature that is off by default (the app's `test-control = ["nuk-shell/control"]`;
//! never ship such a build), and why [`start`] refuses to run unless the app passes [`Options::literal_quiet`], which the
//! app sets only for the literal `--quiet` command-line flag: the environment variable `NUK_QUIET=1` is not enough.
//! Nothing here calls a focus API (`SetForegroundWindow`, `BringWindowToTop`, `SetFocus`, `SendInput`, ...) or moves the
//! cursor. Commands only change state inside the process, and pictures come from `PrintWindow` into a memory bitmap, which
//! touches no window state.
//!
//! The app calls [`start`] on the UI thread, before the event loop runs, with a handler for its own commands. Commands
//! run on the UI thread (`slint::invoke_from_event_loop`). Built-in commands, handled before the app's:
//!
//! ```text
//! shot <path>      PNG of the main window; every other window of the app gets <stem>-<suffix>.<ext> next to it
//! pixel <x> <y>    colour of one pixel of the main window picture (physical px from its top-left)
//! quit             end the process
//! ```
//!
//! Every command writes one line through the app's [`Log`] with the event name `control`:
//! `{"ev":"control","n":<number>,"cmd":"<line>","ok":true,"result":{..}}` or `"ok":false,"error":".."` (the log adds
//! `"t"` and `"ev"`). The numbers count commands from 1, so a script waits for its own line. A closed stdin ends the
//! process. Other events: `control-ready` when the reader runs, `control-refused` (with `why`) when it does not,
//! `control-eof` when stdin closes.

use crate::quiet::LogFn;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

/// `PW_RENDERFULLCONTENT`: also windows that are drawn through DirectComposition.
const PW_RENDERFULLCONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

/// The app's log callback: `(event, extra fields)`. The same type as [`quiet::show`](crate::quiet::show)'s.
pub type Log = LogFn;

/// What [`start`] needs to know about the run.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// The literal `--quiet` flag is on the command line (not `NUK_QUIET=1`, not an older alias): the only way the
    /// channel starts. [`start`] logs `control-refused` and does nothing when it is `false`.
    pub literal_quiet: bool,
}

/// What a command handler answers.
#[derive(Debug)]
pub enum Answer {
    /// The result, now: it becomes the `result` of the command's log line.
    Now(Value),
    /// The handler keeps the [`Reply`] and answers when it is ready, from any thread.
    Later,
}

/// The answer of a command that finishes later (on another thread, or after a few frames). Dropping it without
/// sending leaves the command without a result line.
#[derive(Debug)]
pub struct Reply {
    n: u64,
    line: String,
}

impl Reply {
    /// Send the result: any thread, it is logged on the UI thread as the command's line.
    pub fn send(self, result: Result<Value, String>) {
        let Reply { n, line } = self;
        let _ = slint::invoke_from_event_loop(move || emit(n, &line, result));
    }
}

/// A window the channel can take a picture of.
#[derive(Clone, Debug)]
pub struct Target {
    /// The native window handle ([`quiet::hwnd_value`](crate::quiet::hwnd_value)).
    pub hwnd: isize,
    /// `None` for the main window. Another window's picture goes to `<stem>-<suffix>.<ext>` next to the main one, and
    /// its entry in the `shot` result has `"compare": true` (the gallery's name for its second window, kept so the
    /// scripts that read the result keep working).
    pub suffix: Option<String>,
}

/// The windows of the app that have a native handle now, in any order: the one without a suffix is the main one.
pub type Targets = Box<dyn Fn() -> Vec<Target>>;

type Handler = Rc<dyn Fn(&str, &[&str], Reply) -> Result<Answer, String>>;

struct State {
    log: Log,
    targets: Rc<dyn Fn() -> Vec<Target>>,
    handler: Handler,
    count: u64,
}

thread_local! {
    /// The channel, on the UI thread only (the commands run there).
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Start the channel for an app with one window: `main_hwnd` gives the handle of the main window (`None` while it does
/// not exist yet). See [`start_with_targets`] for more windows. Call on the UI thread, before the event loop runs.
///
/// `handler(cmd, words, reply)` runs the app's own commands (anything that is not a built-in): `cmd` is the first word
/// of the line, `words` the rest split on whitespace. `Err(text)` becomes an `"ok":false` line. The handler may keep
/// `reply` and answer [`Answer::Later`].
pub fn start(
    opts: Options,
    log: Log,
    main_hwnd: Box<dyn Fn() -> Option<isize>>,
    handler: impl Fn(&str, &[&str], Reply) -> Result<Answer, String> + 'static,
) {
    let targets: Targets = Box::new(move || main_hwnd().map(|hwnd| Target { hwnd, suffix: None }).into_iter().collect());
    start_with_targets(opts, log, targets, handler);
}

/// [`start`] for an app with more than one window (the gallery's compare window).
pub fn start_with_targets(
    opts: Options,
    log: Log,
    targets: Targets,
    handler: impl Fn(&str, &[&str], Reply) -> Result<Answer, String> + 'static,
) {
    if !opts.literal_quiet {
        log("control-refused", json!({ "why": "the test channel needs the literal --quiet flag; NUK_QUIET=1 is not enough" }));
        return;
    }
    STATE.with(|s| {
        *s.borrow_mut() = Some(State { log: log.clone(), targets: Rc::from(targets), handler: Rc::new(handler), count: 0 });
    });
    log("control-ready", json!({ "builtin": "shot pixel quit" }));
    std::thread::spawn(|| {
        use std::io::BufRead;
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line.trim().is_empty() {
                continue;
            }
            if slint::invoke_from_event_loop(move || dispatch(&line)).is_err() {
                return;
            }
        }
        // The script is gone: do not leave an app behind.
        let _ = slint::invoke_from_event_loop(|| {
            if let Some(log) = STATE.with(|s| s.borrow().as_ref().map(|st| st.log.clone())) {
                log("control-eof", json!({}));
            }
            let _ = slint::quit_event_loop();
        });
    });
}

/// A built-in command, parsed.
#[derive(Debug, PartialEq)]
enum Builtin {
    Shot(PathBuf),
    Pixel(i32, i32),
    Quit,
}

/// The built-in a line is, `None` when it is the app's. `Some(Err)`: a built-in with bad arguments.
fn builtin(cmd: &str, words: &[&str], rest: &str) -> Option<Result<Builtin, String>> {
    Some(match cmd {
        // The path is the rest of the line, so it may hold spaces.
        "shot" if !rest.is_empty() => Ok(Builtin::Shot(PathBuf::from(rest))),
        "shot" => Err("shot takes one argument: <path>".into()),
        "pixel" => match words {
            [x, y] => (|| {
                Ok(Builtin::Pixel(
                    x.parse().map_err(|_| format!("pixel: '{x}' is not a number"))?,
                    y.parse().map_err(|_| format!("pixel: '{y}' is not a number"))?,
                ))
            })(),
            _ => Err("pixel takes two arguments: <x> <y>".into()),
        },
        "quit" if words.is_empty() => Ok(Builtin::Quit),
        "quit" => Err("quit takes no argument".into()),
        "" => Err("empty command".into()),
        _ => return None,
    })
}

/// Run one line on the UI thread.
fn dispatch(line: &str) {
    let taken = STATE.with(|s| {
        s.borrow_mut().as_mut().map(|st| {
            st.count += 1;
            (st.handler.clone(), st.targets.clone(), st.count)
        })
    });
    let Some((handler, targets, n)) = taken else { return };
    let trimmed = line.trim();
    let (cmd, rest) = trimmed.split_once(char::is_whitespace).map_or((trimmed, ""), |(c, r)| (c, r.trim()));
    let words: Vec<&str> = rest.split_whitespace().collect();
    let reply = Reply { n, line: line.to_string() };

    let result = match builtin(cmd, &words, rest) {
        Some(Ok(b)) => run(b, &targets(), reply),
        Some(Err(e)) => Err(e),
        None => handler(cmd, &words, reply).map(|a| match a {
            Answer::Now(v) => Some(v),
            Answer::Later => None,
        }),
    };
    match result {
        Ok(Some(v)) => emit(n, line, Ok(v)),
        Ok(None) => {} // answers later, from a `Reply`
        Err(e) => emit(n, line, Err(e)),
    }
}

/// Execute a built-in. `Ok(None)`: it answers later through `reply`.
fn run(b: Builtin, targets: &[Target], reply: Reply) -> Result<Option<Value>, String> {
    let main = || targets.iter().find(|t| t.suffix.is_none()).map(|t| t.hwnd).ok_or_else(|| "the main window has no native handle yet".to_string());
    match b {
        Builtin::Quit => {
            emit(reply.n, &reply.line, Ok(json!({ "quitting": true })));
            let _ = slint::quit_event_loop();
            Ok(None)
        }
        Builtin::Pixel(x, y) => {
            let hwnd = main()?;
            // PrintWindow sends WM_PRINT to the window's thread: do it from another thread, so the UI thread keeps running.
            std::thread::spawn(move || reply.send(capture(hwnd).and_then(|pic| pixel_result(&pic, x, y))));
            Ok(None)
        }
        Builtin::Shot(path) => {
            main()?;
            let targets = targets.to_vec();
            std::thread::spawn(move || reply.send(shoot(&targets, &path)));
            Ok(None)
        }
    }
}

fn pixel_result(pic: &Picture, x: i32, y: i32) -> Result<Value, String> {
    let (w, h) = (pic.width as i32, pic.height as i32);
    let at = u32::try_from(x).ok().zip(u32::try_from(y).ok()).and_then(|(x, y)| pic.pixel(x, y));
    let Some([r, g, b, a]) = at else {
        return Err(format!("({x}, {y}) is outside the {w} x {h} picture"));
    };
    Ok(json!({ "x": x, "y": y, "hex": format!("#{r:02x}{g:02x}{b:02x}"), "r": r, "g": g, "b": b, "a": a, "width": w, "height": h }))
}

/// Write one command's line, on the UI thread.
fn emit(n: u64, line: &str, result: Result<Value, String>) {
    let Some(log) = STATE.with(|s| s.borrow().as_ref().map(|st| st.log.clone())) else { return };
    match result {
        Ok(r) => log("control", json!({ "n": n, "cmd": line, "ok": true, "result": r })),
        Err(e) => log("control", json!({ "n": n, "cmd": line, "ok": false, "error": e })),
    }
}

// -- pictures ---------------------------------------------------------------------------------------------------------

/// A window picture: BGRA, top-down, `width * height * 4` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Width in physical px.
    pub width: u32,
    /// Height in physical px.
    pub height: u32,
    /// `width * height * 4` bytes: blue, green, red, alpha (PrintWindow leaves the alpha unset).
    pub bgra: Vec<u8>,
}

impl Picture {
    /// `[r, g, b, a]` of one pixel, `None` outside the picture.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let p = self.bgra.get(i..i + 4)?;
        Some([p[2], p[1], p[0], p[3]])
    }
}

/// Ask a window to paint itself into a memory bitmap (`PrintWindow`, `PW_RENDERFULLCONTENT`). Nothing of the screen is
/// read, and the window's state (focus, z-order, position) is not touched. `hwnd` comes from
/// [`quiet::hwnd_value`](crate::quiet::hwnd_value). Blocks until the window thread paints: call it from a helper
/// thread, not the UI thread.
pub fn capture(hwnd: isize) -> Result<Picture, String> {
    let hwnd = HWND(hwnd as *mut c_void);
    let mut r = RECT::default();
    // SAFETY: `r` is a valid out pointer; a stale handle only makes the call fail.
    unsafe { GetWindowRect(hwnd, &mut r) }.map_err(|e| format!("GetWindowRect: {e}"))?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return Err(format!("the window is {w} x {h}"));
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            // BI_RGB
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: a memory DC and a 32-bit DIB section of w x h px that this function owns. `bits` points into the DIB
    // section, which stays valid until `DeleteObject`; it is copied before that. Every GDI object is released.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return Err("CreateCompatibleDC failed".into());
        }
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) if !bits.is_null() => b,
            _ => {
                let _ = DeleteDC(dc);
                return Err("CreateDIBSection failed".into());
            }
        };
        let old = SelectObject(dc, bitmap.into());
        let printed = PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT).as_bool();
        let bgra = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4).to_vec();
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        if !printed {
            return Err("PrintWindow failed".into());
        }
        Ok(Picture { width: w as u32, height: h as u32, bgra })
    }
}

/// BGRA to RGBA, opaque: a window picture is not see-through (PrintWindow leaves the alpha unset).
fn rgba_opaque(bgra: &[u8]) -> Vec<u8> {
    bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect()
}

/// Write a picture as an opaque RGBA PNG, creating the folder when it is missing.
pub fn write_png(path: &Path, pic: &Picture) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pic.width, pic.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&rgba_opaque(&pic.bgra)).map_err(|e| e.to_string())
}

/// `<stem>-<suffix>.<ext>` next to `path`.
fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let stem = path.file_stem().map_or_else(|| "shot".into(), |s| s.to_string_lossy().into_owned());
    let ext = path.extension().map_or_else(|| "png".into(), |s| s.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}-{suffix}.{ext}"))
}

/// Pictures of the app's windows only: the main window to `path`, every other one next to it.
fn shoot(targets: &[Target], path: &Path) -> Result<Value, String> {
    let mut files = Vec::new();
    for t in targets {
        let file = t.suffix.as_deref().map_or_else(|| path.to_path_buf(), |s| suffixed(path, s));
        let pic = capture(t.hwnd)?;
        write_png(&file, &pic)?;
        files.push(json!({ "path": file.display().to_string(), "compare": t.suffix.is_some(), "width": pic.width, "height": pic.height }));
    }
    Ok(json!({ "files": files }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<Result<Builtin, String>> {
        let line = line.trim();
        let (cmd, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(c, r)| (c, r.trim()));
        let words: Vec<&str> = rest.split_whitespace().collect();
        builtin(cmd, &words, rest)
    }

    #[test]
    fn builtins_parse() {
        assert_eq!(parse("pixel 9 102"), Some(Ok(Builtin::Pixel(9, 102))));
        assert_eq!(parse("  pixel   -1  2 "), Some(Ok(Builtin::Pixel(-1, 2))));
        assert_eq!(parse("quit"), Some(Ok(Builtin::Quit)));
        assert_eq!(parse(r"shot C:\s\a.png"), Some(Ok(Builtin::Shot(PathBuf::from(r"C:\s\a.png")))));
    }

    #[test]
    fn a_shot_path_may_contain_spaces() {
        assert_eq!(parse(r"shot C:\a b\c.png"), Some(Ok(Builtin::Shot(PathBuf::from(r"C:\a b\c.png")))));
    }

    #[test]
    fn bad_builtin_lines_are_errors_and_the_apps_commands_are_not_builtins() {
        for bad in ["", "pixel", "pixel 1", "pixel a b", "pixel 1 2 3", "shot", "quit now"] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?} should be a refused built-in");
        }
        for app in ["ping", "page home", "theme user:ocean", "shots a", "pixels 1 2", "Quit"] {
            assert_eq!(parse(app), None, "{app:?} is the app's");
        }
    }

    #[test]
    fn the_picture_becomes_opaque_rgba() {
        assert_eq!(rgba_opaque(&[1, 2, 3, 0, 10, 20, 30, 7]), vec![3, 2, 1, 255, 30, 20, 10, 255]);
    }

    #[test]
    fn a_pixel_is_rgba_and_the_bounds_are_checked() {
        let pic = Picture { width: 2, height: 1, bgra: vec![1, 2, 3, 0, 10, 20, 30, 7] };
        assert_eq!(pic.pixel(0, 0), Some([3, 2, 1, 0]));
        assert_eq!(pic.pixel(1, 0), Some([30, 20, 10, 7]));
        assert_eq!(pic.pixel(2, 0), None);
        assert_eq!(pic.pixel(0, 1), None);
        let v = pixel_result(&pic, 1, 0).unwrap();
        assert_eq!((v["hex"].as_str(), v["width"].as_i64(), v["a"].as_u64()), (Some("#1e140a"), Some(2), Some(7)));
        assert!(pixel_result(&pic, -1, 0).unwrap_err().contains("outside the 2 x 1 picture"));
        assert!(pixel_result(&pic, 0, 5).is_err());
    }

    #[test]
    fn another_windows_picture_goes_next_to_the_main_one() {
        assert_eq!(suffixed(Path::new(r"C:\s\glass.png"), "compare"), PathBuf::from(r"C:\s\glass-compare.png"));
        assert_eq!(suffixed(Path::new("x"), "compare"), PathBuf::from("x-compare.png"));
        assert_eq!(suffixed(Path::new("a.b.jpg"), "two"), PathBuf::from("a.b-two.jpg"));
    }

    #[test]
    fn a_png_is_written_into_a_new_folder_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep").join("shot.png");
        let pic = Picture { width: 2, height: 1, bgra: vec![1, 2, 3, 0, 10, 20, 30, 7] };
        write_png(&path, &pic).unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap())).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(buf, [3, 2, 1, 255, 30, 20, 10, 255]);
        assert!(write_png(&dir.path().join("deep").join("shot.png").join("x.png"), &pic).is_err(), "a file is not a folder");
    }

    #[test]
    fn the_channel_refuses_to_start_without_the_literal_flag() {
        let lines = Rc::new(RefCell::new(Vec::new()));
        let sink = lines.clone();
        let log: Log = Rc::new(move |ev, data| sink.borrow_mut().push((ev.to_string(), data)));
        start(Options { literal_quiet: false }, log, Box::new(|| None), |_, _, _| Ok(Answer::Now(Value::Null)));
        let got = lines.borrow();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "control-refused");
        assert!(got[0].1["why"].as_str().is_some_and(|w| w.contains("--quiet")));
        assert!(STATE.with(|s| s.borrow().is_none()), "nothing was installed, no reader thread");
    }
}

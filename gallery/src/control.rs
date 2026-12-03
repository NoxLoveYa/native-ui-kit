//! `--quiet --control stdin`: the test channel. It exists only in a build with the cargo feature `test-control` (off by
//! default) and starts only when the literal `--quiet` flag is on the command line (`NUK_QUIET=1` is not enough),
//! because it can write the Run key (`autostart`) and PNG files to any path (`shot`).
//! A script drives a running gallery by writing one command per line to its
//! stdin, and reads one JSON result line per command from the `--log` file (event `control`). It replaces UI Automation,
//! which is not used on the gallery at all (see "Gallery: quiet mode" in `docs/design/phase-2-skeleton-notes.md`).
//!
//! The channel never calls a focus API: no `SetForegroundWindow`, `BringWindowToTop`, `SetFocus`, `SendInput` and so
//! on, and it never moves the cursor. It only changes state inside the process (the same calls the buttons make) and
//! reads window pictures with `PrintWindow`, which paints into a memory bitmap and touches no window state.
//!
//! ```text
//! page <id>              show a page (see src/pages.rs) in every window
//! theme <id>             select a theme (liquid-dark, builtin:liquid-light, user:ocean); result has apply_ms
//! inspect <id>           what a click on a row of the theme list does: show its diagnostics, select it if usable
//! reload                 rescan the theme folder; result has ms
//! list                   theme ids with name, mode, origin and status
//! diag <id>              every diagnostic of a theme: severity, file (full path), path, message
//! autostart on|off|query switch the HKCU Run value like the Shell page, or read it (enabled, stale)
//! compare on|off         open or close the second window
//! pixel <x> <y>          colour of one pixel of the main window picture (physical px from its top-left)
//! shot <path>            PNG of the main window; with the compare window open, also <stem>-compare.png
//! ping                   page, selected theme, windows, scale
//! quit                   end the process
//!
//! demo <page> <state>    show the page and set its demo state (`Gallery.demo`) in every window
//! demo-cmd <page> <args> a command of the page's demo (src/demo/<page>.rs)
//! events [clear]         the demo-event lines since the last clear
//! glass full|reduced|off set the glass quality ceiling (`ThemeStore::set_glass_quality`)
//! material none|acrylic|mica|mica-alt  the window material switch of the Shell page (the app's override of every
//!                        theme's `window-backdrop`)
//! geom <name>            the physical rectangle a page reported with `Gallery.report-rect`
//! stats <x> <y> <w> <h>  mean, variance and Laplacian variance of a region of the main window picture
//! profile <x0> <y0> <x1> <y1> <n>  n samples along a line of the main window picture
//! perf <frames>          force that many redraws of the main window and time them (p50, p95)
//! ```
//!
//! Each command writes `{"ev":"control","n":<number>,"cmd":"<line>","ok":true|false,"result":{..}|"error":".."}`.
//! The numbers count commands from 1, so a script waits for its own line. A closed stdin ends the process.

use crate::app::{App, AUTOSTART_VALUE};
use crate::measure::{self, Picture};
use nuk::theme::{GlassQuality, Origin, Severity, ThemeId, ThemeStatus};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

/// `PW_RENDERFULLCONTENT`: also windows that are drawn through DirectComposition.
const PW_RENDERFULLCONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

thread_local! {
    /// The app, on the UI thread only (the commands run there).
    static APP: RefCell<Weak<App>> = const { RefCell::new(Weak::new()) };
    /// Number of the last command.
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

fn with_app(f: impl FnOnce(&Rc<App>)) {
    if let Some(app) = APP.with(|a| a.borrow().upgrade()) {
        f(&app);
    }
}

#[derive(Debug, PartialEq)]
enum AutoOp {
    On,
    Off,
    Query,
}

#[derive(Debug, PartialEq)]
enum Cmd {
    Page(String),
    Theme(String),
    Inspect(String),
    Reload,
    List,
    Diag(String),
    Autostart(AutoOp),
    Compare(bool),
    Pixel(i32, i32),
    Shot(PathBuf),
    Ping,
    Quit,
    Demo(String, String),
    DemoRun(String, Vec<String>),
    Events(bool),
    Glass(GlassQuality),
    Material(String),
    Geom(String),
    Stats(i32, i32, i32, i32),
    Profile(i32, i32, i32, i32, usize),
    Perf(u32),
}

/// Exactly `n` arguments, all numbers.
fn numbers<T: std::str::FromStr>(name: &str, args: &[&str], n: usize) -> Result<Vec<T>, String> {
    if args.len() != n {
        return Err(format!("{name} takes {n} numbers"));
    }
    args.iter().map(|a| a.parse::<T>().map_err(|_| format!("{name}: '{a}' is not a number"))).collect()
}

/// One line of stdin to a command, or the text of what is wrong with it.
fn parse(line: &str) -> Result<Cmd, String> {
    let line = line.trim();
    let (name, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(n, r)| (n, r.trim()));
    let args: Vec<&str> = rest.split_whitespace().collect();
    let one = |what: &str| match args.as_slice() {
        [a] => Ok((*a).to_string()),
        _ => Err(format!("{name} takes one argument: {what}")),
    };
    let none = |c: Cmd| if args.is_empty() { Ok(c) } else { Err(format!("{name} takes no argument")) };
    match name {
        "page" => one("<page id>").map(Cmd::Page),
        "theme" => one("<theme id>").map(Cmd::Theme),
        "inspect" => one("<theme id>").map(Cmd::Inspect),
        "diag" => one("<theme id>").map(Cmd::Diag),
        "reload" => none(Cmd::Reload),
        "list" => none(Cmd::List),
        "ping" => none(Cmd::Ping),
        "quit" => none(Cmd::Quit),
        "autostart" => match one("on|off|query")?.as_str() {
            "on" => Ok(Cmd::Autostart(AutoOp::On)),
            "off" => Ok(Cmd::Autostart(AutoOp::Off)),
            "query" => Ok(Cmd::Autostart(AutoOp::Query)),
            other => Err(format!("autostart: unknown argument '{other}' (on, off or query)")),
        },
        "compare" => match one("on|off")?.as_str() {
            "on" => Ok(Cmd::Compare(true)),
            "off" => Ok(Cmd::Compare(false)),
            other => Err(format!("compare: unknown argument '{other}' (on or off)")),
        },
        "pixel" => match args.as_slice() {
            [x, y] => Ok(Cmd::Pixel(
                x.parse().map_err(|_| format!("pixel: '{x}' is not a number"))?,
                y.parse().map_err(|_| format!("pixel: '{y}' is not a number"))?,
            )),
            _ => Err("pixel takes two arguments: <x> <y>".into()),
        },
        "demo" => match args.as_slice() {
            [page, state] => Ok(Cmd::Demo((*page).to_string(), (*state).to_string())),
            _ => Err("demo takes two arguments: <page> <state>".into()),
        },
        "demo-cmd" => match args.split_first() {
            Some((page, rest)) => Ok(Cmd::DemoRun((*page).to_string(), rest.iter().map(|s| (*s).to_string()).collect())),
            None => Err("demo-cmd takes a page and its arguments".into()),
        },
        "events" => match args.as_slice() {
            [] => Ok(Cmd::Events(false)),
            ["clear"] => Ok(Cmd::Events(true)),
            _ => Err("events takes no argument, or `clear`".into()),
        },
        "glass" => match one("full|reduced|off")?.as_str() {
            "full" => Ok(Cmd::Glass(GlassQuality::Full)),
            "reduced" => Ok(Cmd::Glass(GlassQuality::Reduced)),
            "off" => Ok(Cmd::Glass(GlassQuality::Off)),
            other => Err(format!("glass: unknown argument '{other}' (full, reduced or off)")),
        },
        "material" => one("none|acrylic|mica|mica-alt").map(Cmd::Material),
        "geom" => one("<name>").map(Cmd::Geom),
        "stats" => {
            let v = numbers::<i32>(name, &args, 4)?;
            Ok(Cmd::Stats(v[0], v[1], v[2], v[3]))
        }
        "profile" => {
            let n = numbers::<i32>(name, &args, 5)?;
            let count = usize::try_from(n[4]).map_err(|_| "profile: n is not a count".to_string())?;
            Ok(Cmd::Profile(n[0], n[1], n[2], n[3], count))
        }
        "perf" => one("<frames>").and_then(|f| f.parse().map(Cmd::Perf).map_err(|_| format!("perf: '{f}' is not a number"))),
        // The path is the rest of the line, so it may hold spaces.
        "shot" if !rest.is_empty() => Ok(Cmd::Shot(PathBuf::from(rest))),
        "shot" => Err("shot takes one argument: <path>".into()),
        "" => Err("empty command".into()),
        other => Err(format!("unknown command '{other}'")),
    }
}

/// Start reading commands from stdin. Call on the UI thread, before the event loop runs.
pub(crate) fn start(app: &Rc<App>) {
    APP.with(|a| *a.borrow_mut() = Rc::downgrade(app));
    app.log(
        "control-ready",
        json!({ "commands": "page theme inspect reload list diag autostart compare pixel shot ping quit demo demo-cmd events glass material geom stats profile perf" }),
    );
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
        // The script is gone: do not leave a gallery behind.
        let _ = slint::invoke_from_event_loop(|| {
            with_app(|app| app.log("control-eof", json!({})));
            let _ = slint::quit_event_loop();
        });
    });
}

/// Run one line on the UI thread.
fn dispatch(line: &str) {
    let n = COUNT.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    with_app(|app| match parse(line).and_then(|cmd| run(app, n, line, cmd)) {
        Ok(Some(result)) => reply(app, n, line, Ok(result)),
        Ok(None) => {} // `shot` and `pixel` answer later, from `finish`
        Err(e) => reply(app, n, line, Err(e)),
    });
}

fn reply(app: &App, n: u64, line: &str, result: Result<Value, String>) {
    match result {
        Ok(r) => app.log("control", json!({ "n": n, "cmd": line, "ok": true, "result": r })),
        Err(e) => app.log("control", json!({ "n": n, "cmd": line, "ok": false, "error": e })),
    }
}

/// The answer of a command that finished on another thread.
fn finish(n: u64, line: String, result: Result<Value, String>) {
    let _ = slint::invoke_from_event_loop(move || with_app(|app| reply(app, n, &line, result)));
}

fn origin_text(o: &Origin) -> String {
    match o {
        Origin::Builtin => "built-in".into(),
        Origin::User(p) => p.display().to_string(),
        Origin::Memory => "memory".into(),
    }
}

fn status_text(s: ThemeStatus) -> String {
    format!("{s:?}")
}

fn theme_id(id: &str) -> Result<ThemeId, String> {
    id.parse::<ThemeId>().map_err(|e| e.to_string())
}

/// Execute a command. `Ok(None)`: it answers later.
fn run(app: &Rc<App>, n: u64, line: &str, cmd: Cmd) -> Result<Option<Value>, String> {
    let store = app.store();
    let value = match cmd {
        Cmd::Page(id) => {
            if crate::pages::known(&id).is_none() {
                return Err(format!("unknown page '{id}'"));
            }
            app.show_page(&id);
            json!({ "page": app.page() })
        }
        Cmd::Theme(id) => {
            app.try_select(&id)?;
            json!({ "selected": store.selected().to_string(), "apply_ms": app.last_apply_ms() })
        }
        Cmd::Inspect(id) => {
            let id = theme_id(&id)?;
            if !store.themes().iter().any(|t| t.id == id) {
                return Err(format!("unknown theme '{id}'"));
            }
            app.inspect(id.as_str());
            json!({
                "inspected": app.inspected_id().to_string(),
                "selected": store.selected().to_string(),
                "shown_paths": app.shown_diagnostic_paths(),
            })
        }
        Cmd::Reload => {
            let ms = app.reload();
            json!({ "ms": ms, "themes": store.themes().len() })
        }
        Cmd::List => {
            let selected = store.selected();
            let themes: Vec<Value> = store
                .themes()
                .iter()
                .map(|t| {
                    json!({
                        "id": t.id.to_string(),
                        "name": t.name,
                        "mode": format!("{:?}", t.mode),
                        "origin": origin_text(&t.origin),
                        "status": status_text(t.status),
                        "selected": t.id == selected,
                    })
                })
                .collect();
            json!({ "selected": selected.to_string(), "themes": themes })
        }
        Cmd::Diag(id) => {
            let id = theme_id(&id)?;
            let Some(info) = store.themes().into_iter().find(|t| t.id == id) else {
                return Err(format!("unknown theme '{id}'"));
            };
            let diagnostics: Vec<Value> = store
                .diagnostics(&id)
                .iter()
                .map(|d| {
                    json!({
                        "severity": if d.severity == Severity::Error { "error" } else { "warning" },
                        "file": d.file.as_deref().map(|p| p.display().to_string()),
                        "path": d.path,
                        "message": d.message,
                    })
                })
                .collect();
            json!({ "id": id.to_string(), "status": status_text(info.status), "diagnostics": diagnostics })
        }
        Cmd::Autostart(op) => {
            let enabled = match op {
                AutoOp::On => app.set_autostart_enabled(true)?,
                AutoOp::Off => app.set_autostart_enabled(false)?,
                AutoOp::Query => app.autostart.as_ref().ok_or("autostart is not available")?.is_enabled().map_err(|e| e.to_string())?,
            };
            let stale = app.autostart.as_ref().and_then(|a| a.is_stale().ok());
            json!({ "value": AUTOSTART_VALUE, "enabled": enabled, "stale": stale })
        }
        Cmd::Compare(on) => {
            app.set_compare(on)?;
            json!({ "compare_open": app.compare_open(), "windows": app.window_handles().len() })
        }
        Cmd::Ping => json!({
            "page": app.page(),
            "selected": store.selected().to_string(),
            "compare_open": app.compare_open(),
            "scale": app.scale(),
            "windows": app.window_handles().iter().map(|(h, compare)| json!({ "hwnd": h, "compare": compare })).collect::<Vec<_>>(),
        }),
        Cmd::Demo(page, state) => {
            let Some(page) = crate::pages::known(&page) else {
                return Err(format!("unknown page '{page}'"));
            };
            app.show_page(page);
            app.set_demo(&state);
            json!({ "page": page, "state": state })
        }
        Cmd::DemoRun(page, args) => {
            let Some(page) = crate::pages::known(&page) else {
                return Err(format!("unknown page '{page}'"));
            };
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            crate::demo::command(app, page, &args)?
        }
        Cmd::Events(clear) => {
            let events: Vec<Value> =
                app.take_events(clear).into_iter().map(|e| json!({ "page": e.page, "name": e.name, "value": e.value })).collect();
            json!({ "events": events })
        }
        Cmd::Glass(q) => {
            let apply_ms = app.set_glass_quality(q);
            json!({ "quality": format!("{:?}", store.resolved().quality).to_lowercase(), "apply_ms": apply_ms })
        }
        Cmd::Material(id) => {
            app.set_material(&id)?;
            json!({ "material": id, "backdrop": format!("{:?}", store.resolved().backdrop).to_lowercase() })
        }
        Cmd::Geom(name) => {
            let Some((x, y, w, h)) = app.rect(&name) else {
                return Err(format!("no page reported a rectangle named '{name}'"));
            };
            let s = app.scale();
            json!({ "x": x * s, "y": y * s, "w": w * s, "h": h * s, "scale": s })
        }
        Cmd::Stats(x, y, w, h) => {
            let handles = app.window_handles();
            let Some((hwnd, _)) = handles.iter().find(|(_, compare)| !compare).copied() else {
                return Err("the main window has no native handle yet".into());
            };
            let line = line.to_string();
            std::thread::spawn(move || finish(n, line, capture(hwnd).and_then(|pic| measure::stats(&pic, x, y, w, h))));
            return Ok(None);
        }
        Cmd::Profile(x0, y0, x1, y1, count) => {
            let handles = app.window_handles();
            let Some((hwnd, _)) = handles.iter().find(|(_, compare)| !compare).copied() else {
                return Err("the main window has no native handle yet".into());
            };
            let line = line.to_string();
            std::thread::spawn(move || finish(n, line, capture(hwnd).and_then(|pic| measure::profile(&pic, x0, y0, x1, y1, count))));
            return Ok(None);
        }
        Cmd::Perf(frames) => {
            let line = line.to_string();
            measure::perf(app, frames, Box::new(move |result| finish(n, line, result)))?;
            return Ok(None);
        }
        Cmd::Pixel(x, y) => {
            let handles = app.window_handles();
            let Some((hwnd, _)) = handles.iter().find(|(_, compare)| !compare).copied() else {
                return Err("the main window has no native handle yet".into());
            };
            let line = line.to_string();
            // PrintWindow sends WM_PRINT to the window's thread: do it from another thread, so the UI thread keeps running.
            std::thread::spawn(move || {
                let result = capture(hwnd).and_then(|pic| {
                    let (w, h) = (pic.width as i32, pic.height as i32);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        return Err(format!("({x}, {y}) is outside the {w} x {h} picture"));
                    }
                    let i = (y as usize * pic.width as usize + x as usize) * 4;
                    let (b, g, r, a) = (pic.bgra[i], pic.bgra[i + 1], pic.bgra[i + 2], pic.bgra[i + 3]);
                    Ok(json!({ "x": x, "y": y, "hex": format!("#{r:02x}{g:02x}{b:02x}"), "r": r, "g": g, "b": b, "a": a, "width": w, "height": h }))
                });
                finish(n, line, result);
            });
            return Ok(None);
        }
        Cmd::Shot(path) => {
            let handles = app.window_handles();
            if !handles.iter().any(|(_, compare)| !compare) {
                return Err("the main window has no native handle yet".into());
            }
            let line = line.to_string();
            std::thread::spawn(move || finish(n, line, shoot(&handles, &path)));
            return Ok(None);
        }
        Cmd::Quit => {
            reply(app, n, line, Ok(json!({ "quitting": true })));
            let _ = slint::quit_event_loop();
            return Ok(None);
        }
    };
    Ok(Some(value))
}

// -- pictures ---------------------------------------------------------------------------------------------------------

/// Ask a window to paint itself into a memory bitmap (`PrintWindow`, `PW_RENDERFULLCONTENT`). Nothing of the screen is
/// read, and the window's state (focus, z-order, position) is not touched.
fn capture(hwnd: isize) -> Result<Picture, String> {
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

fn write_png(path: &Path, pic: &Picture) -> Result<(), String> {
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

/// `<stem>-compare.<ext>` next to `path`.
fn compare_path(path: &Path) -> PathBuf {
    let stem = path.file_stem().map_or_else(|| "shot".into(), |s| s.to_string_lossy().into_owned());
    let ext = path.extension().map_or_else(|| "png".into(), |s| s.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}-compare.{ext}"))
}

/// Pictures of the gallery windows only: the main window to `path`, the compare window (when open) next to it.
fn shoot(handles: &[(isize, bool)], path: &Path) -> Result<Value, String> {
    let mut files = Vec::new();
    for (hwnd, is_compare) in handles {
        let target = if *is_compare { compare_path(path) } else { path.to_path_buf() };
        let pic = capture(*hwnd)?;
        write_png(&target, &pic)?;
        files.push(json!({ "path": target.display().to_string(), "compare": is_compare, "width": pic.width, "height": pic.height }));
    }
    Ok(json!({ "files": files }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_parse() {
        assert_eq!(parse("page glass"), Ok(Cmd::Page("glass".into())));
        assert_eq!(parse("  theme   user:ocean "), Ok(Cmd::Theme("user:ocean".into())));
        assert_eq!(parse("reload"), Ok(Cmd::Reload));
        assert_eq!(parse("list"), Ok(Cmd::List));
        assert_eq!(parse("diag user:broken"), Ok(Cmd::Diag("user:broken".into())));
        assert_eq!(parse("autostart query"), Ok(Cmd::Autostart(AutoOp::Query)));
        assert_eq!(parse("autostart on"), Ok(Cmd::Autostart(AutoOp::On)));
        assert_eq!(parse("compare off"), Ok(Cmd::Compare(false)));
        assert_eq!(parse("pixel 9 102"), Ok(Cmd::Pixel(9, 102)));
        assert_eq!(parse("quit"), Ok(Cmd::Quit));
    }

    #[test]
    fn the_phase_3_commands_parse() {
        assert_eq!(parse("demo select open"), Ok(Cmd::Demo("select".into(), "open".into())));
        assert_eq!(
            parse("demo-cmd toast show-undo Moved to step 2"),
            Ok(Cmd::DemoRun("toast".into(), ["show-undo", "Moved", "to", "step", "2"].map(String::from).to_vec()))
        );
        assert_eq!(parse("demo-cmd select pick"), Ok(Cmd::DemoRun("select".into(), vec!["pick".into()])));
        assert_eq!(parse("events"), Ok(Cmd::Events(false)));
        assert_eq!(parse("events clear"), Ok(Cmd::Events(true)));
        assert_eq!(parse("glass off"), Ok(Cmd::Glass(GlassQuality::Off)));
        assert_eq!(parse("glass reduced"), Ok(Cmd::Glass(GlassQuality::Reduced)));
        assert_eq!(parse("glass full"), Ok(Cmd::Glass(GlassQuality::Full)));
        assert_eq!(parse("material mica-alt"), Ok(Cmd::Material("mica-alt".into())));
        assert_eq!(parse("geom regular-white"), Ok(Cmd::Geom("regular-white".into())));
        assert_eq!(parse("stats 10 20 30 40"), Ok(Cmd::Stats(10, 20, 30, 40)));
        assert_eq!(parse("profile 1 2 3 4 16"), Ok(Cmd::Profile(1, 2, 3, 4, 16)));
        assert_eq!(parse("perf 300"), Ok(Cmd::Perf(300)));
    }

    #[test]
    fn bad_phase_3_lines_are_errors() {
        for bad in [
            "demo", "demo glass", "demo a b c", "demo-cmd", "events now", "glass", "glass dim", "material", "material a b", "geom", "geom a b", "stats 1 2 3",
            "stats 1 2 3 x", "profile 1 2 3 4", "profile 1 2 3 4 -1", "profile 1 2 3 4 x", "perf", "perf x", "perf -1",
        ] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn a_shot_path_may_contain_spaces() {
        assert_eq!(parse(r"shot C:\a b\c.png"), Ok(Cmd::Shot(PathBuf::from(r"C:\a b\c.png"))));
    }

    #[test]
    fn bad_lines_are_errors() {
        for bad in ["", "nope", "page", "page a b", "reload now", "autostart maybe", "compare", "pixel 1", "pixel a b", "shot"] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }

    #[test]
    fn the_picture_becomes_opaque_rgba() {
        assert_eq!(rgba_opaque(&[1, 2, 3, 0, 10, 20, 30, 7]), vec![3, 2, 1, 255, 30, 20, 10, 255]);
    }

    #[test]
    fn the_compare_picture_goes_next_to_the_main_one() {
        assert_eq!(compare_path(Path::new(r"C:\s\glass.png")), PathBuf::from(r"C:\s\glass-compare.png"));
        assert_eq!(compare_path(Path::new("x")), PathBuf::from("x-compare.png"));
    }
}

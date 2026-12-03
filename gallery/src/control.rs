//! `--quiet --control stdin`: the test channel. It exists only in a build with the cargo feature `test-control` (off by
//! default) and starts only when the literal `--quiet` flag is on the command line (`NUK_QUIET=1` is not enough),
//! because it can write the Run key (`autostart`) and PNG files to any path (`shot`).
//! A script drives a running gallery by writing one command per line to its
//! stdin, and reads one JSON result line per command from the `--log` file (event `control`). It replaces UI Automation,
//! which is not used on the gallery at all (see "Gallery: quiet mode" in `docs/design/phase-2-skeleton-notes.md`).
//!
//! The channel itself (the stdin reader, the numbering, the result lines, `shot`, `pixel` and `quit`, the window
//! pictures) is `nuk_shell::control`'s; this module is the gallery's command table. The channel never calls a focus
//! API: no `SetForegroundWindow`, `BringWindowToTop`, `SetFocus`, `SendInput` and so on, and it never moves the cursor.
//! It only changes state inside the process (the same calls the buttons make) and reads window pictures with
//! `PrintWindow`, which paints into a memory bitmap and touches no window state.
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
//! ping                   page, selected theme, windows, scale
//!
//! pixel <x> <y>          (the kit's) colour of one pixel of the main window picture (physical px from its top-left)
//! shot <path>            (the kit's) PNG of the main window; with the compare window open, also <stem>-compare.png
//! quit                   (the kit's) end the process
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
use crate::measure;
use nuk::theme::{GlassQuality, Origin, Severity, ThemeId, ThemeStatus};
use nuk_shell::control::{self, Answer, Options, Reply, Target};
use serde_json::{Value, json};
use std::rc::Rc;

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
    Ping,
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
        // `shot`, `pixel` and `quit` are `nuk_shell::control`'s built-ins: they never get here.
        "" => Err("empty command".into()),
        other => Err(format!("unknown command '{other}'")),
    }
}

/// Start the channel (`nuk_shell::control`): the gallery's commands run on the UI thread. `literal_quiet`: the literal
/// `--quiet` flag is on the command line (`main.rs` checks it first; the kit refuses without it too). Call on the UI
/// thread, before the event loop runs.
pub(crate) fn start(app: &Rc<App>, literal_quiet: bool) {
    let log: control::Log = {
        let app = Rc::downgrade(app);
        Rc::new(move |ev, data| {
            if let Some(app) = app.upgrade() {
                app.log(ev, data);
            }
        })
    };
    // The windows a picture can be taken of: the main one, and the compare window (`<stem>-compare.png`).
    let targets = {
        let app = Rc::downgrade(app);
        Box::new(move || {
            let handles = app.upgrade().map(|app| app.window_handles()).unwrap_or_default();
            handles.into_iter().map(|(hwnd, compare)| Target { hwnd, suffix: compare.then(|| "compare".to_string()) }).collect()
        })
    };
    let weak = Rc::downgrade(app);
    control::start_with_targets(Options { literal_quiet }, log, targets, move |cmd, words, reply| {
        let app = weak.upgrade().ok_or("the app is gone")?;
        // The parser works on the whole line (the kit split it on whitespace, which is all the parser does too).
        let line = if words.is_empty() { cmd.to_string() } else { format!("{cmd} {}", words.join(" ")) };
        run(&app, reply, parse(&line)?)
    });
}

/// The handle of the main window.
fn main_hwnd(app: &App) -> Result<isize, String> {
    app.window_handles().into_iter().find(|(_, compare)| !compare).map(|(hwnd, _)| hwnd).ok_or_else(|| "the main window has no native handle yet".into())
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

/// Execute a command. `Answer::Later`: it answers through `reply`, from another thread or after a few frames.
fn run(app: &Rc<App>, reply: Reply, cmd: Cmd) -> Result<Answer, String> {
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
            let hwnd = main_hwnd(app)?;
            // PrintWindow sends WM_PRINT to the window's thread: do it from another thread, so the UI thread keeps running.
            std::thread::spawn(move || reply.send(control::capture(hwnd).and_then(|pic| measure::stats(&pic, x, y, w, h))));
            return Ok(Answer::Later);
        }
        Cmd::Profile(x0, y0, x1, y1, count) => {
            let hwnd = main_hwnd(app)?;
            std::thread::spawn(move || reply.send(control::capture(hwnd).and_then(|pic| measure::profile(&pic, x0, y0, x1, y1, count))));
            return Ok(Answer::Later);
        }
        Cmd::Perf(frames) => {
            measure::perf(app, frames, Box::new(move |result| reply.send(result)))?;
            return Ok(Answer::Later);
        }
    };
    Ok(Answer::Now(value))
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
    fn bad_lines_are_errors() {
        for bad in ["", "nope", "page", "page a b", "reload now", "autostart maybe", "compare"] {
            assert!(parse(bad).is_err(), "{bad:?} should not parse");
        }
    }
}

//! nuk gallery: every kit piece in one window, in both themes. The themes, tokens, glass and shell pages (Phase 2)
//! and one page per Phase 3 widget; the pages and their demos are registered in `pages.rs` and `demo/`.
//!
//! ```text
//! nuk-gallery [--page <id>] [--theme <id>] [--compare] [--themes-dir <path>]
//!             [--log <file>] [--app-id <id>] [--pos x,y] [--size w,h] [--quiet] [--control stdin]
//! ```
//!
//! - `--page`: a page id of `src/pages.rs` (`themes`, `tokens`, `glass`, `shell`, then one page per widget).
//! - `--theme`: start with this theme (`liquid-light`, `user:ocean`). One-off: it is not saved.
//! - `--compare`: also open a window with the other built-in theme beside the first.
//! - `--themes-dir`: read user themes from this folder instead of `%APPDATA%\dev.nuk.gallery\themes`. The
//!   selection is not saved then.
//! - `--log`: append JSON lines (theme applies with their time, list changes, activations, dialog results).
//! - `--app-id`: the single-instance and storage id (default `dev.nuk.gallery`), to run an isolated copy.
//! - `--pos`, `--size`: logical position and size of the first window (`--pos` is ignored with `--quiet`).
//! - `--quiet` (or `NUK_QUIET=1`; `--no-activate` and `NUK_NO_ACTIVATE=1` still work): for scripted runs on a machine
//!   in use. Windows are created inactive and hidden, placed on the first non-primary monitor (the primary's
//!   bottom-right corner when there is only one), shown without activation as tool windows at the bottom of the
//!   z-order. A second launch and the tray only write a log line; there is no tray icon; the file dialogs and the
//!   "open folder" button are off. See `nuk_shell::quiet`.
//!
//! - `--control stdin` (only in a build with the cargo feature `test-control`, and only with the literal `--quiet` flag;
//!   `NUK_QUIET=1` alone is not enough): the test channel. One command per line on stdin, one JSON result line per
//!   command in the `--log` file. This is how test scripts drive the gallery (never UI Automation). It never calls a
//!   focus API. It can write the Run key and PNG files to any path, which is why a normal build does not have it:
//!   build with `cargo build -p nuk-gallery --features test-control`. See `src/control.rs` for the commands.
//!
//! `NUK_GALLERY_QUIT_MS=<ms>` quits after that time (scripted runs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Without the test channel some `App` methods have no caller; they are the channel's (and the scripts') hooks.
#[cfg_attr(not(feature = "test-control"), allow(dead_code))]
mod app;
#[cfg(feature = "test-control")]
mod control;
// `demo::command` is the channel's (`demo-cmd`), like several `App` methods.
#[cfg_attr(not(feature = "test-control"), allow(dead_code))]
mod demo;
#[cfg(feature = "test-control")]
mod measure;
mod pages;
mod shell;

mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::include_modules!();
    nuk::glue!(GalleryWindow, app = AppTheme: AppTokens);
    nuk_shell::chrome_glue!(GalleryWindow);
    // For the pages: focus requests and return (Dialog, Drawer), and the toast (WP4's `ToastQueue::attach`).
    nuk::focus_glue!(GalleryWindow);
    nuk::toast_glue!(GalleryWindow);
}

use app::{App, Log};
use nuk::theme::{NewFilePolicy, Persist, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
use nuk_shell::chrome::{Chrome, ChromeOptions};
use nuk_shell::single_instance::{Activation, Instance};
use serde_json::json;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

const APP_ID: &str = "dev.nuk.gallery";

#[derive(Debug, Default, PartialEq)]
struct Args {
    app_id: Option<String>,
    page: Option<String>,
    theme: Option<String>,
    compare: bool,
    /// `--quiet` or `--no-activate`.
    quiet: bool,
    /// The literal `--quiet`: what the test channel requires (an environment variable cannot turn it on).
    quiet_flag: bool,
    /// `--control stdin`: the test channel (`control.rs`, feature `test-control`), honoured only with `--quiet`.
    control: Option<String>,
    themes_dir: Option<PathBuf>,
    log: Option<PathBuf>,
    pos: Option<(f32, f32)>,
    size: Option<(f32, f32)>,
}

fn pair(s: &str) -> Option<(f32, f32)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

impl Args {
    /// Unknown arguments are ignored (a second launch may carry arguments only the first understands).
    fn parse(args: impl IntoIterator<Item = String>) -> Args {
        let mut a = Args::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--page" => a.page = it.next(),
                "--theme" => a.theme = it.next(),
                "--compare" => a.compare = true,
                "--quiet" => {
                    a.quiet = true;
                    a.quiet_flag = true;
                }
                "--no-activate" => a.quiet = true,
                "--control" => a.control = it.next(),
                "--themes-dir" => a.themes_dir = it.next().map(PathBuf::from),
                "--log" => a.log = it.next().map(PathBuf::from),
                "--app-id" => a.app_id = it.next(),
                "--pos" => a.pos = it.next().as_deref().and_then(pair),
                "--size" => a.size = it.next().as_deref().and_then(pair),
                _ => {}
            }
        }
        a
    }
}

/// What a second launch asked for: only `--page` acts on the running window.
fn on_activation(app: &Rc<App>, a: Activation) {
    let lossy = a.args_lossy();
    app.log("activation", json!({ "args": lossy, "cwd": a.cwd.display().to_string() }));
    let args = Args::parse(lossy.clone());
    if let Some(ui) = app.main_window() {
        app.bring_to_front(&ui, "activation");
    }
    if let Some(page) = args.page {
        app.show_page(&page);
    }
    app.set_activation(format!("{lossy:?}"));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `args_os`, not `args`: `args` panics on an argument that is not valid Unicode.
    let args = Args::parse(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()));
    let app_id = args.app_id.clone().unwrap_or_else(|| APP_ID.to_string());

    let guard = match nuk_shell::single_instance::acquire(&app_id)? {
        Instance::Primary(g) => g,
        Instance::Secondary => return Ok(()),
    };
    let quiet = nuk_shell::quiet::enabled(args.quiet);
    let size = args.size.unwrap_or((880.0, 700.0));
    nuk_shell::quiet::platform(quiet, size).init()?;

    let mut cfg = ThemeStoreConfig::new(&app_id)
        .new_file_policy(NewFilePolicy::Select)
        .app_defaults("dark", include_str!("../themes/app-dark.json"))
        .app_defaults("light", include_str!("../themes/app-light.json"));
    if let Some(dir) = &args.themes_dir {
        // The persisted file always lives under %APPDATA%\<app-id>, so a custom folder does not persist.
        cfg = cfg.user_dir(UserDir::Custom(dir.clone())).persist(Persist::None);
    }
    if args.theme.is_some() {
        cfg = cfg.persist(Persist::None);
    }
    let store = ThemeStore::new(cfg)?;
    let app = App::new(store.clone(), Log::new(args.log.clone()), quiet, size);
    store.on_changed({
        let app = Rc::downgrade(&app);
        move |ev| {
            if let Some(app) = app.upgrade() {
                app.on_event(ev);
            }
        }
    });
    // `on_changed` does not replay a startup `Fallback` (the persisted theme was gone): ask for it, now that the
    // listener that logs and shows it exists.
    if let Some(ev) = store.startup_fallback() {
        app.on_event(&ev);
    }
    if let Some(t) = &args.theme {
        match t.parse::<ThemeId>().map(|id| store.select(&id)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => app.log("theme-arg-failed", json!({ "theme": t, "error": e.to_string() })),
            Err(e) => app.log("theme-arg-failed", json!({ "theme": t, "error": e.to_string() })),
        }
    }

    let ui = ui::GalleryWindow::new()?;
    let page = args.page.as_deref().and_then(pages::known).unwrap_or(pages::DEFAULT_PAGE);
    ui.global::<ui::Gallery>().set_page(page.into());
    let t0 = Instant::now();
    store.attach(&ui)?;
    app.note_first_apply(t0.elapsed());
    app.bind(&ui, None);

    // The chrome follows the theme: backdrop, dark/light tint, caption metrics.
    let chrome = Chrome::install(&ui, ChromeOptions::default());
    chrome.follow_theme(&store);
    app.chrome_installed(&chrome);
    app.start_watch();
    // The Windows settings that change the look, live: Text size scales the content text of every page (not the chrome),
    // Transparency effects off makes the glass and the window material opaque, Animation effects off zeroes the motion.
    // The guard lives until the app ends.
    let _appearance = nuk_shell::appearance::follow_system_appearance(&store);

    nuk_shell::tray::close_to_tray(ui.window(), app.close_to_tray.clone());

    ui.window().set_size(slint::LogicalSize::new(size.0, size.1));
    // Quiet mode: the attributes hook already placed the window on the quiet monitor; nothing may move it.
    if !quiet && let Some((x, y)) = args.pos.or(args.compare.then_some((20.0, 20.0))) {
        ui.window().set_position(slint::LogicalPosition::new(x, y));
    }

    guard.on_activate({
        let app = Rc::downgrade(&app);
        move |a| {
            if let Some(app) = app.upgrade() {
                on_activation(&app, a);
            }
        }
    });

    // Quiet mode has no tray icon at all (nothing to click, nothing in the notification area).
    let tray = if quiet {
        None
    } else {
        let tray = ui::GalleryTray::new()?;
        tray.set_themes(app.tray_model());
        tray.on_show({
            let app = Rc::downgrade(&app);
            move || {
                if let Some(app) = app.upgrade()
                    && let Some(ui) = app.main_window()
                {
                    app.bring_to_front(&ui, "tray");
                }
            }
        });
        tray.on_select_theme({
            let app = Rc::downgrade(&app);
            move |i| {
                // The tray menu lists the same themes, in the same order, as the store.
                let Some(app) = app.upgrade() else { return };
                let themes = app.store().themes();
                if let Some(t) = usize::try_from(i).ok().and_then(|i| themes.get(i)) {
                    let _ = app.store().select(&t.id);
                }
            }
        });
        tray.on_quit(|| {
            let _ = slint::quit_event_loop();
        });
        tray.show()?;
        Some(tray)
    };

    // NUK_GALLERY_QUIT_MS closes the app after that many ms (used by scripted smoke runs).
    if let Some(ms) = std::env::var("NUK_GALLERY_QUIT_MS").ok().and_then(|v| v.parse::<u64>().ok()) {
        slint::Timer::single_shot(Duration::from_millis(ms), || {
            let _ = slint::quit_event_loop();
        });
    }

    app.show(&ui)?;
    if args.compare {
        app.open_compare()?;
    }
    app.log(
        "shown",
        json!({ "theme": store.selected().to_string(), "page": page, "backdrop": format!("{:?}", store.resolved().backdrop), "quiet": quiet }),
    );
    match args.control.as_deref() {
        #[cfg(feature = "test-control")]
        Some("stdin") if args.quiet_flag => control::start(&app, args.quiet_flag),
        Some(other) => app.log(
            "control-refused",
            json!({
                "control": other,
                "quiet": quiet,
                "quiet_flag": args.quiet_flag,
                "test_control_build": cfg!(feature = "test-control"),
                "why": "only `--control stdin`, together with the literal `--quiet`, in a build with the `test-control` feature",
            }),
        ),
        None => {}
    }
    slint::run_event_loop_until_quit()?;
    drop(tray);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Args {
        Args::parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn arguments() {
        let a = parse("--page glass --compare --theme liquid-light --themes-dir C:\\t --pos 10,20 --size 800,600 --log x.log --app-id t.id");
        assert_eq!(a.page.as_deref(), Some("glass"));
        assert!(a.compare);
        assert_eq!(a.theme.as_deref(), Some("liquid-light"));
        assert_eq!(a.themes_dir, Some(PathBuf::from("C:\\t")));
        assert_eq!(a.pos, Some((10.0, 20.0)));
        assert_eq!(a.size, Some((800.0, 600.0)));
        assert_eq!(a.log, Some(PathBuf::from("x.log")));
        assert_eq!(a.app_id.as_deref(), Some("t.id"));
    }

    #[test]
    fn unknown_and_incomplete_arguments_are_ignored() {
        assert_eq!(parse("--nope --pos 1 --page"), Args::default());
    }

    /// `themes-sample/broken.json` is the data of the manual "3 warnings" check: one unknown key, one number out of
    /// range (clamped, so it still applies), one bad colour (the base value stays). Spec section 4.5, steps 4 and 5.
    #[test]
    fn broken_sample_has_its_three_warnings() {
        use nuk::theme::{Severity, ThemeStatus};
        let store = ThemeStore::new(ThemeStoreConfig::new("dev.nuk.gallery-tests").user_dir(UserDir::None).persist(Persist::None)).unwrap();
        let base = store.kit();
        let id = store.add_theme_json("broken", include_str!("../themes-sample/broken.json"));
        assert_eq!(store.themes().iter().find(|t| t.id == id).map(|t| t.status), Some(ThemeStatus::Warnings(3)));
        let diags = store.diagnostics(&id);
        let get = |path: &str| diags.iter().find(|d| d.path == path).unwrap_or_else(|| panic!("no diagnostic for {path}: {diags:?}"));
        assert!(diags.iter().all(|d| d.severity == Severity::Warning));
        assert!(get("kit.acent").message.contains("unknown key 'kit.acent'"));
        assert!(get("kit.radius.surface").message.contains("clamped to 32"));
        assert!(get("kit.accent").message.contains("using the base value"));
        store.select(&id).unwrap();
        let kit = store.kit();
        assert_eq!(kit.radius.surface, 32.0, "out of range: clamped, not dropped");
        assert_eq!(kit.accent, base.accent, "bad colour: the base value stays");
    }

    /// A failed build of the test gallery must show the compiler's error: with plain `--message-format=json` the diagnostics are
    /// JSON lines on stdout (which the script parses for the exe), so the console showed nothing but "building ... failed".
    #[test]
    fn the_build_script_renders_the_compiler_diagnostics() {
        let script = include_str!("../scripts/build-test-gallery.ps1");
        let builds: Vec<&str> = script.lines().filter(|l| l.contains("\"build\"")).collect();
        assert_eq!(builds.len(), 2, "the debug and the release build: {builds:?}");
        for line in builds {
            assert!(line.contains("--message-format=json-render-diagnostics"), "{line}");
            assert!(!line.contains("--message-format=json\""), "{line}");
        }
    }

    #[test]
    fn control_argument() {
        assert_eq!(parse("--quiet --control stdin").control.as_deref(), Some("stdin"));
        assert_eq!(parse("--quiet").control, None);
    }

    #[test]
    fn quiet_flag() {
        assert!(parse("--quiet").quiet);
        assert!(parse("--no-activate").quiet);
        assert!(!parse("--compare").quiet);
    }

    /// L12: the test channel needs the literal `--quiet`. The old name `--no-activate` makes the run quiet but is not
    /// enough, and an environment variable never reaches `Args` at all.
    #[test]
    fn only_the_literal_quiet_flag_allows_the_control_channel() {
        assert!(parse("--quiet --control stdin").quiet_flag);
        assert!(parse("--control stdin --quiet").quiet_flag);
        assert!(!parse("--no-activate --control stdin").quiet_flag);
        assert!(parse("--no-activate --control stdin").quiet);
        assert!(!parse("--control stdin").quiet_flag);
        assert!(!parse("--compare").quiet_flag);
    }

    /// M4: arguments that are not valid Unicode do not panic (the gallery reads them with `args_os`).
    #[test]
    fn non_unicode_arguments_do_not_panic() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        let odd = OsString::from_wide(&[0x2d, 0x2d, 0x70, 0x61, 0x67, 0x65, 0xD800]);
        let args = Args::parse([odd, OsString::from("glass")].into_iter().map(|a| a.to_string_lossy().into_owned()));
        assert_eq!(args, Args::default(), "the odd argument is unknown, and `glass` is not an option");
    }
}

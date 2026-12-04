//! Manual check window for `nuk-shell` (work package WP3): chrome, tray, autostart, single instance, dialogs.
//!
//! ```powershell
//! cargo run -p nuk-shell --example chrome --all-features
//! cargo run -p nuk-shell --example chrome --all-features -- --light --tray --pos 200,150
//! ```
//!
//! Options (all optional, for scripted checks):
//!
//! - `--app-id <id>`: single-instance id (default `dev.nuk.shell-example`).
//! - `--light` / `--dark`: theme at start. `--backdrop mica|mica-alt|acrylic|none`.
//! - `--pos x,y` / `--size w,h`: logical position and size.
//! - `--fixed`: a 600x350 window that cannot be resized. `--opaque`: opaque window background.
//!   `--no-chrome`: skip `Chrome::install` (diagnostics).
//! - `--tray`: show a tray icon (Show, Quit). `--no-close-to-tray`: the close button quits.
//! - `--log <file>`: append log lines (activation arguments, dialog results).
//! - `--state-file <file>`: rewrite the chrome state every 50 ms (what Win32 told Slint).
//! - `--dialog-after <ms>`: open a file dialog after that time. `--quit-after <ms>`.
//! - `--autostart on|off|status`: handle the autostart value `nuk-shell-example-test` and exit.
//!
//! Environment `NUK_CHROME_SHADOW=0|1`, `NUK_CHROME_EXTEND=0|1` override the shadow and extend-frame defaults.

use nuk::theme::{Persist, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
use nuk_shell::autostart::Autostart;
use nuk_shell::chrome::{Backdrop, Chrome, ChromeOptions};
use nuk_shell::single_instance::{Instance, acquire};
use slint::ComponentHandle;
use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::slint! {
        #[edition = "1.19"]
        import { Theme } from "../nuk/ui/tokens.slint";
        import { WindowChrome } from "../nuk/ui/chrome.slint";
        import { TitleBar } from "../nuk/ui/title-bar.slint";
        export { Theme, KitTokens } from "../nuk/ui/tokens.slint";
        export { WindowChrome } from "../nuk/ui/chrome.slint";

        component Btn inherits Rectangle {
            in property <string> text;
            callback clicked();
            height: Theme.t.size.control;
            min-width: 96px;
            border-radius: Theme.t.radius.control;
            border-width: 1px;
            border-color: Theme.t.border;
            background: ta.pressed ? Theme.t.fill-pressed : ta.has-hover ? Theme.t.fill-hover : Theme.t.grouped-background;
            accessible-role: button;
            accessible-label: root.text;
            accessible-action-default => { root.clicked(); }
            ta := TouchArea { clicked => { root.clicked(); } }
            Text { text: root.text; color: Theme.t.label; font-size: Theme.t.font.body; }
        }

        export component ExampleWindow inherits Window {
            title: "nuk-shell chrome example";
            no-frame: true;
            in property <bool> opaque;
            background: root.opaque ? #17191a : transparent;
            resize-border-width: 6px;
            in property <bool> fixed-size;
            min-width: root.fixed-size ? 600px : 500px;
            max-width: root.fixed-size ? 600px : 100000px;
            min-height: root.fixed-size ? 350px : 240px;
            max-height: root.fixed-size ? 350px : 100000px;
            preferred-width: root.fixed-size ? 600px : 760px;
            preferred-height: root.fixed-size ? 350px : 420px;
            default-font-family: Theme.t.font.family;
            default-font-size: Theme.t.font.body;

            in-out property <string> status: "ready";
            in-out property <bool> close-to-tray;
            in-out property <bool> autostart;
            callback toggle-theme();
            callback pick-file();
            callback pick-folder();
            callback message();
            callback toggle-autostart();

            Rectangle { background: Theme.t.window-background; }
            VerticalLayout {
                TitleBar {
                    title: "nuk-shell chrome";
                    HorizontalLayout {
                        alignment: end;
                        padding-right: Theme.t.space.m;
                        spacing: Theme.t.space.s;
                        // A child with its own height centres itself in the bar.
                        Rectangle {
                            width: 96px;
                            Btn { y: (parent.height - self.height) / 2; width: parent.width; text: "Theme"; clicked => { root.toggle-theme(); } }
                        }
                    }
                }
                VerticalLayout {
                    padding: Theme.t.space.l;
                    spacing: Theme.t.space.m;
                    Text {
                        text: "maximized " + (WindowChrome.maximized ? "yes" : "no") + "   active " + (WindowChrome.active ? "yes" : "no")
                            + "   max-hover " + (WindowChrome.max-hover ? "yes" : "no") + "   max-pressed " + (WindowChrome.max-pressed ? "yes" : "no");
                        color: Theme.t.label;
                    }
                    Text { text: root.status; color: Theme.t.label-secondary; wrap: word-wrap; }
                    HorizontalLayout {
                        spacing: Theme.t.space.s;
                        alignment: start;
                        Btn { text: "Pick file"; clicked => { root.pick-file(); } }
                        Btn { text: "Pick folder"; clicked => { root.pick-folder(); } }
                        Btn { text: "Message"; clicked => { root.message(); } }
                        Btn { text: root.autostart ? "Autostart: on" : "Autostart: off"; clicked => { root.toggle-autostart(); } }
                    }
                    Rectangle { vertical-stretch: 1; }
                }
            }
        }

        export component ExampleTray inherits SystemTrayIcon {
            icon: @image-url("examples/assets/tray.png");
            tooltip: "nuk-shell chrome example";
            callback show();
            callback quit();
            clicked => { root.show(); }
            Menu {
                MenuItem { title: "Show"; activated => { root.show(); } }
                MenuItem { title: "Quit"; activated => { root.quit(); } }
            }
        }
    }
    nuk::glue!(ExampleWindow);
    nuk_shell::chrome_glue!(ExampleWindow);
}

#[derive(Default)]
struct Opts {
    app_id: Option<String>,
    light: bool,
    backdrop: Option<Backdrop>,
    pos: Option<(f32, f32)>,
    size: Option<(f32, f32)>,
    tray: bool,
    no_close_to_tray: bool,
    log: Option<PathBuf>,
    state_file: Option<PathBuf>,
    dialog_after: Option<u64>,
    quit_after: Option<u64>,
    autostart: Option<String>,
    fixed: bool,
    opaque: bool,
    no_chrome: bool,
}

fn pair(s: &str) -> Option<(f32, f32)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_args() -> Opts {
    let mut o = Opts::default();
    // `args_os`: `args` panics on an argument that is not valid Unicode.
    let mut it = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned());
    while let Some(a) = it.next() {
        match a.as_str() {
            "--app-id" => o.app_id = it.next(),
            "--light" => o.light = true,
            "--dark" => o.light = false,
            "--backdrop" => {
                o.backdrop = it.next().and_then(|b| match b.as_str() {
                    "mica" => Some(Backdrop::Mica),
                    "mica-alt" => Some(Backdrop::MicaAlt),
                    "acrylic" => Some(Backdrop::Acrylic),
                    "none" => Some(Backdrop::None),
                    _ => None,
                })
            }
            "--pos" => o.pos = it.next().as_deref().and_then(pair),
            "--size" => o.size = it.next().as_deref().and_then(pair),
            "--tray" => o.tray = true,
            "--no-close-to-tray" => o.no_close_to_tray = true,
            "--log" => o.log = it.next().map(PathBuf::from),
            "--state-file" => o.state_file = it.next().map(PathBuf::from),
            "--dialog-after" => o.dialog_after = it.next().and_then(|v| v.parse().ok()),
            "--quit-after" => o.quit_after = it.next().and_then(|v| v.parse().ok()),
            "--autostart" => o.autostart = it.next(),
            "--fixed" => o.fixed = true,
            "--opaque" => o.opaque = true,
            "--no-chrome" => o.no_chrome = true,
            _ => {}
        }
    }
    o
}

fn log_line(path: &Option<PathBuf>, line: &str) {
    println!("{line}");
    if let Some(p) = path
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p)
    {
        let _ = writeln!(f, "{line}");
    }
}

const AUTOSTART_TEST_VALUE: &str = "nuk-shell-example-test";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let opts = parse_args();

    if let Some(mode) = &opts.autostart {
        let a = Autostart::new(AUTOSTART_TEST_VALUE, &["--tray"])?;
        match mode.as_str() {
            "on" => a.set_enabled(true)?,
            "off" => a.set_enabled(false)?,
            _ => {}
        }
        println!("autostart enabled={} stale={}", a.is_enabled()?, a.is_stale()?);
        return Ok(());
    }

    let app_id = opts.app_id.clone().unwrap_or_else(|| "dev.nuk.shell-example".into());
    let guard = match acquire(&app_id)? {
        Instance::Primary(g) => g,
        Instance::Secondary => return Ok(()),
    };
    nuk::platform::Platform::new().init()?;

    let ui = ui::ExampleWindow::new()?;
    ui.set_fixed_size(opts.fixed);
    ui.set_opaque(opts.opaque);
    let store = ThemeStore::new(ThemeStoreConfig::new(&app_id).user_dir(UserDir::None).persist(Persist::None))?;
    if opts.light {
        store.select(&ThemeId::builtin("liquid-light"))?;
    }
    store.attach(&ui)?;
    let chrome = (!opts.no_chrome).then(|| Chrome::install(&ui, ChromeOptions::default()));
    if let Some(chrome) = &chrome {
        chrome.follow_theme(&store);
        if let Some(b) = opts.backdrop {
            chrome.set_backdrop(b);
        }
    }

    if let Some((w, h)) = opts.size {
        ui.window().set_size(slint::LogicalSize::new(w, h));
    }
    if let Some((x, y)) = opts.pos {
        ui.window().set_position(slint::LogicalPosition::new(x, y));
    }

    // Theme button.
    ui.on_toggle_theme({
        let store = store.clone();
        move || {
            let next = if store.selected() == ThemeId::builtin("liquid-dark") { "liquid-light" } else { "liquid-dark" };
            let _ = store.select(&ThemeId::builtin(next));
        }
    });

    // Single instance: bring the window to front and log what the second launch sent.
    let log = opts.log.clone();
    guard.on_activate({
        let w = ui.as_weak();
        let log = log.clone();
        move |a| {
            log_line(&log, &format!("activation args={:?} cwd={}", a.args, a.cwd.display()));
            if let Some(ui) = w.upgrade() {
                nuk_shell::window::bring_to_front(ui.window());
                ui.set_status(format!("activated with {:?}", a.args).into());
            }
        }
    });

    // Autostart (a test value, removed again by the check script).
    let autostart = Autostart::new(AUTOSTART_TEST_VALUE, &["--tray"])?;
    ui.set_autostart(autostart.is_enabled().unwrap_or(false));
    ui.on_toggle_autostart({
        let w = ui.as_weak();
        move || {
            if let Some(ui) = w.upgrade() {
                let on = !ui.get_autostart();
                match autostart.set_enabled(on) {
                    Ok(()) => ui.set_autostart(on),
                    Err(e) => ui.set_status(format!("autostart failed: {e}").into()),
                }
            }
        }
    });

    // Dialogs, modal to the window.
    let open_file = {
        let w = ui.as_weak();
        let log = log.clone();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let fut = nuk_shell::dialogs::pick_file(ui.window(), nuk_shell::dialogs::FileOptions { title: Some("nuk-shell example: pick a file"), ..Default::default() });
            let w = ui.as_weak();
            let log = log.clone();
            let _ = slint::spawn_local(async move {
                let picked = fut.await;
                log_line(&log, &format!("pick_file -> {picked:?}"));
                if let Some(ui) = w.upgrade() {
                    ui.set_status(format!("picked {picked:?}").into());
                }
            });
        }
    };
    ui.on_pick_file(open_file.clone());
    ui.on_pick_folder({
        let w = ui.as_weak();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let fut = nuk_shell::dialogs::pick_folder(ui.window(), Some("nuk-shell example: pick a folder"), None);
            let w = ui.as_weak();
            let _ = slint::spawn_local(async move {
                let picked = fut.await;
                if let Some(ui) = w.upgrade() {
                    ui.set_status(format!("picked {picked:?}").into());
                }
            });
        }
    });
    ui.on_message({
        let w = ui.as_weak();
        move || {
            let Some(ui) = w.upgrade() else { return };
            let fut = nuk_shell::dialogs::message(
                Some(ui.window()),
                nuk_shell::dialogs::MessageKind::Info,
                "nuk-shell example",
                "A message dialog, modal to the example window.",
                nuk_shell::dialogs::MessageButtons::OkCancel,
            );
            let w = ui.as_weak();
            let _ = slint::spawn_local(async move {
                let ok = fut.await;
                if let Some(ui) = w.upgrade() {
                    ui.set_status(format!("message -> {ok}").into());
                }
            });
        }
    });
    if let Some(ms) = opts.dialog_after {
        slint::Timer::single_shot(Duration::from_millis(ms), open_file);
    }

    // Close to tray.
    let close_to_tray = Rc::new(Cell::new(opts.tray && !opts.no_close_to_tray));
    nuk_shell::tray::close_to_tray(ui.window(), close_to_tray.clone());
    ui.set_close_to_tray(close_to_tray.get());

    // State file: what Win32 and winit told the Slint side.
    let _state_timer = opts.state_file.clone().map(|path| {
        let t = slint::Timer::default();
        let w = ui.as_weak();
        t.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
            let Some(ui) = w.upgrade() else { return };
            let c = ui.global::<ui::WindowChrome>();
            let text = format!(
                "visible={} maximized={} active={} max_hover={} max_pressed={} minimized={}\n",
                ui.window().is_visible(),
                c.get_maximized(),
                c.get_active(),
                c.get_max_hover(),
                c.get_max_pressed(),
                ui.window().is_minimized()
            );
            let _ = std::fs::write(&path, text);
        });
        t
    });

    let tray = if opts.tray {
        let tray = ui::ExampleTray::new()?;
        tray.on_show({
            let w = ui.as_weak();
            move || {
                if let Some(ui) = w.upgrade() {
                    nuk_shell::window::bring_to_front(ui.window());
                }
            }
        });
        tray.on_quit(|| {
            let _ = slint::quit_event_loop();
        });
        tray.show()?;
        Some(tray)
    } else {
        None
    };

    if let Some(ms) = opts.quit_after {
        slint::Timer::single_shot(Duration::from_millis(ms), || {
            let _ = slint::quit_event_loop();
        });
    }

    if std::env::var_os("NUK_CHROME_TRACE").is_some() {
        let ms = |_: ()| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        eprintln!("nuk-shell chrome: example before ui.show() at {} ms", ms(()));
    }
    ui.show()?;
    if std::env::var_os("NUK_CHROME_TRACE").is_some() {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        eprintln!("nuk-shell chrome: example after ui.show() at {ms} ms");
    }
    log_line(&log, &format!("shown backdrop={:?} transparent_ok={}", store.resolved().backdrop, nuk::platform::Platform::transparent_ok()));
    slint::run_event_loop_until_quit()?;
    drop(tray);
    Ok(())
}

//! {{display_name}}: {{description}}.
//!
//! ```text
//! {{project-name}} [--page <home|settings>]{% if tray %} [--background]{% endif %}
//! ```
//!
//! - `--page`: the page to show first. A second launch forwards it to the running window.
{%- if tray %}
//! - `--background`: start hidden in the tray (what "Start with Windows" passes).
{%- endif %}
//!
//! Unknown arguments are ignored: a second launch may carry arguments only the first understands.
//!
//! A build with the cargo feature `test-control` (`cargo build --features test-control`) adds the focus-safe test
//! hooks of native-ui-kit, for scripted runs on a machine in use (README, "Test hooks"):
//! `--quiet`, `--control stdin`, `--quiet-tray`, `--log <file>`, `--app-id <id>`, `--themes-dir <dir>`, `--theme <id>`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Without the test channel some `App` methods have no caller; they are the channel's hooks.
#[cfg_attr(not(feature = "test-control"), allow(dead_code))]
mod app;
#[cfg(feature = "test-control")]
mod control;
mod meta;
mod settings;
{%- if tray %}
mod tray;
{%- endif %}

mod ui {
    #![allow(missing_docs, unreachable_pub, clippy::all)]
    slint::include_modules!();
    nuk::glue!(AppWindow, app = AppTheme: AppTokens);
    nuk_shell::chrome_glue!(AppWindow);
    nuk::toast_glue!(AppWindow);
    nuk::focus_glue!(AppWindow);
    {%- if theme_editor %}
    nuk::color_glue!(AppWindow);
    nuk::theme_editor_glue!(AppWindow);
    {%- endif %}
}

use app::App;
use nuk::theme::{NewFilePolicy, ThemeStore, ThemeStoreConfig};
use nuk_shell::chrome::{Chrome, ChromeOptions};
{%- if single_instance %}
use nuk_shell::single_instance::{Activation, Instance};
{%- endif %}
use serde_json::json;
// Needed for `ui.window()`, which only the tray and the test hooks call.
#[allow(unused_imports)]
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;
{%- if tray %}
use std::cell::Cell;
{%- endif %}

/// The logical size of the window (the quiet layout of a scripted run is computed from it).
#[cfg(feature = "test-control")]
const WINDOW_SIZE: (f32, f32) = (960.0, 640.0);

// The test hooks' fields are read only in a `test-control` build.
#[cfg_attr(not(feature = "test-control"), allow(dead_code))]
#[derive(Debug, Default, PartialEq)]
struct Args {
    background: bool,
    page: Option<String>,
    /// The literal `--quiet`: what the test channel requires (an environment variable cannot turn it on).
    quiet: bool,
    control: Option<String>,
    quiet_tray: bool,
    log: Option<PathBuf>,
    app_id: Option<String>,
    themes_dir: Option<PathBuf>,
    theme: Option<String>,
}

// The fields below the first two belong to the test hooks of a `test-control` build.
#[cfg_attr(not(feature = "test-control"), allow(dead_code))]
impl Args {
    /// Unknown arguments are ignored; a flag that needs a value and has none is ignored too.
    fn parse(args: impl IntoIterator<Item = String>) -> Args {
        let mut a = Args::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--background" => a.background = true,
                "--page" => a.page = it.next(),
                "--quiet" => a.quiet = true,
                "--control" => a.control = it.next(),
                "--quiet-tray" => a.quiet_tray = true,
                "--log" => a.log = it.next().map(PathBuf::from),
                "--app-id" => a.app_id = it.next(),
                "--themes-dir" => a.themes_dir = it.next().map(PathBuf::from),
                "--theme" => a.theme = it.next(),
                _ => {}
            }
        }
        a
    }

    /// `--app-id` in a `test-control` build, else the app's own id.
    fn app_id(&self) -> String {
        if cfg!(feature = "test-control")
            && let Some(id) = &self.app_id
        {
            return id.clone();
        }
        meta::APP_ID.to_string()
    }

    /// Quiet mode (`--quiet`, or `NUK_QUIET=1`): only in a `test-control` build.
    fn quiet(&self) -> bool {
        quiet_enabled(self.quiet)
    }

    /// `--log <file>`: only in a `test-control` build.
    fn log_path(&self) -> Option<PathBuf> {
        if cfg!(feature = "test-control") { self.log.clone() } else { None }
    }

    /// The tray icon is created in a quiet run too (the proof only). Only the tray code calls it.
    #[allow(dead_code)]
    fn quiet_tray(&self) -> bool {
        cfg!(feature = "test-control") && self.quiet_tray
    }

    /// `--control stdin` together with the literal `--quiet`: the only way the test channel starts.
    fn control_allowed(&self) -> bool {
        self.control.as_deref() == Some("stdin") && self.quiet
    }
}

#[cfg(feature = "test-control")]
fn quiet_enabled(flag: bool) -> bool {
    nuk_shell::quiet::enabled(flag)
}
#[cfg(not(feature = "test-control"))]
fn quiet_enabled(_flag: bool) -> bool {
    false
}

/// A quiet run creates its windows inactive, on the quiet monitor (nuk_shell::quiet).
#[cfg(feature = "test-control")]
fn platform(quiet: bool) -> nuk::platform::Platform {
    nuk_shell::quiet::platform(quiet, WINDOW_SIZE)
}
#[cfg(not(feature = "test-control"))]
fn platform(_quiet: bool) -> nuk::platform::Platform {
    nuk::platform::Platform::new()
}

/// The theme store of the app: the app's own two themes next to the kit's, the app tokens' defaults, and a dropped
/// theme file that is listed and not selected (nothing switches under the user).
fn store_config(app_id: &str, args: &Args) -> ThemeStoreConfig {
    let name = env!("CARGO_PKG_NAME");
    #[allow(unused_mut)]
    let mut cfg = ThemeStoreConfig::new(app_id)
        .builtin_theme(&format!("{name}-dark"), include_str!("../themes/brand-dark.json"))
        .builtin_theme(&format!("{name}-light"), include_str!("../themes/brand-light.json"))
        .default_theme(&format!("builtin:{name}-dark"))
        .new_file_policy(NewFilePolicy::ListOnly)
        .app_defaults("dark", include_str!("../themes/app-dark.json"))
        .app_defaults("light", include_str!("../themes/app-light.json"));
    #[cfg(feature = "test-control")]
    {
        // The persisted selection always lives under %APPDATA%\<app-id>, so a custom folder does not persist it.
        if let Some(dir) = &args.themes_dir {
            cfg = cfg.user_dir(nuk::theme::UserDir::Custom(dir.clone())).persist(nuk::theme::Persist::None);
        }
        if args.theme.is_some() {
            cfg = cfg.persist(nuk::theme::Persist::None);
        }
    }
    #[cfg(not(feature = "test-control"))]
    let _ = args;
    cfg
}
{%- if single_instance %}

/// What a second launch asked for: it brings this window to the front, and `--page` shows that page.
fn on_activation(app: &Rc<App>, a: Activation) {
    let lossy = a.args_lossy();
    app.log("activation", json!({ "args": lossy, "cwd": a.cwd.display().to_string() }));
    let args = Args::parse(lossy);
    app.bring_to_front("activation");
    if let Some(page) = args.page {
        app.show_page(&page);
    }
}
{%- endif %}
{%- if dialogs %}

/// Runs a future to its end on the calling thread (there is no event loop yet when startup fails).
fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    struct ThreadWaker(std::thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let mut fut = std::pin::pin!(fut);
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::park();
    }
}
{%- endif %}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `args_os`, not `args`: `args` panics on an argument that is not valid Unicode.
    let args = Args::parse(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()));
    {%- if dialogs %}
    let result = run(&args);
    if let Err(e) = &result
        && !args.quiet()
    {
        // The window does not exist (yet), and a release build has no console: say what went wrong.
        let text = format!("{} could not start.\n\n{e}", meta::DISPLAY_NAME);
        block_on(nuk_shell::dialogs::message(
            None,
            nuk_shell::dialogs::MessageKind::Error,
            meta::DISPLAY_NAME,
            &text,
            nuk_shell::dialogs::MessageButtons::Ok,
        ));
    }
    result
    {%- else %}
    run(&args)
    {%- endif %}
}

fn run(args: &Args) -> Result<(), Box<dyn std::error::Error>> {
    let app_id = args.app_id();
    {%- if single_instance %}
    // First, before anything else exists: a second launch forwards its arguments and ends here.
    let guard = match nuk_shell::single_instance::acquire(&app_id)? {
        Instance::Primary(g) => g,
        Instance::Secondary => return Ok(()),
    };
    {%- endif %}
    let quiet = args.quiet();
    platform(quiet).init()?;

    let store = ThemeStore::new(store_config(&app_id, args))?;
    let app = App::new(store.clone(), args, quiet, &app_id);
    store.on_changed({
        let app = Rc::downgrade(&app);
        move |ev| {
            if let Some(app) = app.upgrade() {
                app.on_theme_event(ev);
            }
        }
    });
    // `on_changed` does not replay a startup `Fallback` (the saved theme was gone): ask for it, now that the listener
    // that shows it exists.
    if let Some(ev) = store.startup_fallback() {
        app.on_theme_event(&ev);
    }
    #[cfg(feature = "test-control")]
    if let Some(t) = &args.theme {
        match t.parse::<nuk::theme::ThemeId>().map(|id| store.select(&id)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => app.log("theme-arg-failed", json!({ "theme": t, "error": e.to_string() })),
            Err(e) => app.log("theme-arg-failed", json!({ "theme": t, "error": e.to_string() })),
        }
    }

    let ui = ui::AppWindow::new()?;
    store.attach(&ui)?;
    // The chrome follows the theme: backdrop, dark or light tint, caption metrics. It comes after the material
    // override of `App::new`, so its "no transparency on this PC" fallback wins.
    let chrome = Chrome::install(&ui, ChromeOptions::default());
    chrome.follow_theme(&store);
    // The Windows settings that change the look, live: Text size scales the content text of every page (not the chrome),
    // Transparency effects off makes the glass and the window material opaque, Animation effects off zeroes the motion.
    // The guard lives until `run` ends (the event loop below).
    let _appearance = nuk_shell::appearance::follow_system_appearance(&store);
    #[cfg(feature = "test-control")]
    if quiet {
        nuk_shell::quiet::install(&chrome);
        ui.window().set_size(slint::LogicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1));
    }
    app.start_watch();
    app.bind(&ui);
    if let Some(page) = &args.page {
        app.show_page(page);
    }
    {%- if single_instance %}
    guard.on_activate({
        let app = Rc::downgrade(&app);
        move |a| {
            if let Some(app) = app.upgrade() {
                on_activation(&app, a);
            }
        }
    });
    {%- endif %}
    {%- if tray %}

    // A quiet run has no tray icon (it would show in the owner's notification area); `--quiet-tray` makes one for
    // the proof. A tray that could not be created must not leave the app without a way out: then the close button quits.
    let tray = tray::create(&app, quiet && !args.quiet_tray())?;
    let hides = if tray.is_some() || quiet { app.close_to_tray.clone() } else { Rc::new(Cell::new(false)) };
    nuk_shell::tray::close_to_tray(ui.window(), hides);
    // `--background` stays in the tray; without a tray icon there would be no way to reach the window.
    if !(args.background && (tray.is_some() || quiet)) {
        app.show(&ui)?;
    }
    {%- else %}
    app.show(&ui)?;
    {%- endif %}
    app.log("shown", json!({ "theme": store.selected().to_string(), "quiet": quiet }));
    #[cfg(feature = "test-control")]
    control::start(&app, args);

    {%- if tray %}
    // The tray icon keeps the loop alive after the last window is hidden; Quit in its menu ends it.
    slint::run_event_loop_until_quit()?;
    drop(tray);
    {%- else %}
    // Ends when the window closes.
    slint::run_event_loop()?;
    {%- endif %}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuk::theme::contrast::{self, PairKind};
    use nuk::theme::{Persist, Rgba, ThemeId, UserDir};

    fn parse(s: &str) -> Args {
        Args::parse(s.split_whitespace().map(String::from))
    }

    /// A store of the app's own config with no folder and no saved selection.
    fn store() -> ThemeStore {
        ThemeStore::new(store_config(meta::APP_ID, &Args::default()).user_dir(UserDir::None).persist(Persist::None)).unwrap()
    }

    /// T1: a placeholder accent that is unreadable fails here, by the name of the pair.
    #[test]
    fn brand_themes_pass_contrast() {
        let store = store();
        let name = env!("CARGO_PKG_NAME");
        for (mode, hero) in [("dark", include_str!("../themes/app-dark.json")), ("light", include_str!("../themes/app-light.json"))] {
            let id = ThemeId::builtin(&format!("{name}-{mode}"));
            store.select(&id).unwrap();
            let info = store.themes().into_iter().find(|t| t.id == id).unwrap();
            let failing: Vec<String> = contrast::check(&store.kit(), info.mode)
                .into_iter()
                .filter(|p| !p.pass && p.kind != PairKind::Advisory)
                .map(|p| format!("{} {} ({:.2}:1, needs {})", p.id, p.label, p.worst, p.target))
                .collect();
            assert!(failing.is_empty(), "{id}: failing contrast pairs: {failing:?}");

            // The app's own pair: the text on the hero band, on both of its colours.
            let hero: serde_json::Value = serde_json::from_str(hero).unwrap();
            let colour = |k: &str| Rgba::parse(hero[k].as_str().unwrap()).unwrap();
            for band in ["hero-a", "hero-b"] {
                let r = contrast::ratio(colour("on-hero"), colour(band));
                assert!(r >= 4.5, "{mode}: on-hero on {band} is {r:.2}:1, needs 4.5:1");
            }
        }
    }

    /// T2: the app token files fit the Slint struct (a renamed or missing key fails here, not at run time).
    #[test]
    fn app_token_files_match_the_struct() {
        let store = store();
        let name = env!("CARGO_PKG_NAME");
        for mode in ["dark", "light"] {
            store.select(&ThemeId::builtin(&format!("{name}-{mode}"))).unwrap();
            store.app_tokens::<ui::AppTokens>().unwrap_or_else(|e| panic!("themes/app-{mode}.json does not fit AppTokens: {e}"));
        }
    }

    /// T3: the settings file.
    #[test]
    fn settings_round_trip() {
        use settings::{Material, Pane, Settings};
        // Garbage, a missing file and wrong types give the defaults, with a word for the log (none for a missing file).
        assert_eq!(Settings::parse("not json"), (Settings::default(), Some("not a JSON object; using the defaults".into())));
        assert_eq!(Settings::parse("[]").0, Settings::default());
        let (s, problem) = Settings::parse(r#"{ "close-to-tray": 3, "window-material": "glass", "last-pane": 7 }"#);
        assert_eq!(s, Settings::default());
        assert!(problem.is_some_and(|p| p.contains("last-pane is not text")));
        // A pane that is not one of the three keeps the default pane and is named in the log.
        let (s, problem) = Settings::parse(r#"{ "last-pane": "advanced" }"#);
        assert_eq!(s, Settings::default());
        assert!(problem.is_some_and(|p| p.contains("last-pane is not general, appearance or about")));
        // Unknown keys are ignored, known ones read; a file from before `last-pane` reads the default pane.
        let (s, problem) = Settings::parse(r#"{ "version": 9, "close-to-tray": true, "window-material": "mica-alt", "last-pane": "about", "later": [1] }"#);
        assert_eq!(s, Settings { close_to_tray: true, material: Material::MicaAlt, last_pane: Pane::About });
        assert_eq!(problem, None);
        let (s, problem) = Settings::parse(r#"{ "version": 1, "close-to-tray": true, "window-material": "none" }"#);
        assert_eq!(s, Settings { close_to_tray: true, material: Material::Off, last_pane: Pane::General });
        assert_eq!(problem, None);
        // Save, load: the same; an unknown key is not written back.
        let dir = std::env::temp_dir().join(format!("{}-settings-test-{}", env!("CARGO_PKG_NAME"), std::process::id()));
        let path = dir.join("settings.json");
        assert_eq!(Settings::load(&path), (Settings::default(), None), "no file: the defaults, nothing to log");
        let saved = Settings { close_to_tray: true, material: Material::Off, last_pane: Pane::Appearance };
        saved.save(&path).unwrap();
        assert_eq!(Settings::load(&path), (saved.clone(), None));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"version\": 1") && text.contains("\"window-material\": \"none\"") && text.contains("\"last-pane\": \"appearance\""), "{text}");
        assert!(!dir.join("settings.json.tmp").exists(), "the temp file is gone after the rename");
        let _ = std::fs::remove_dir_all(&dir);
        // Every material and every pane has an id that parses back.
        for m in Material::ALL {
            assert_eq!(Material::parse(m.id()), Some(m));
        }
        for p in [Pane::General, Pane::Appearance, Pane::About] {
            assert_eq!(Pane::parse(p.id()), Some(p));
        }
    }
    {%- if dialogs %}

    /// The name of an imported theme file: a slug, and a number when the name is taken.
    #[test]
    fn imported_theme_names_are_free() {
        let dir = std::env::temp_dir().join(format!("{}-import-test-{}", env!("CARGO_PKG_NAME"), std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(settings::free_stem(&dir, "My Ocean!").as_deref(), Some("my-ocean"));
        std::fs::write(dir.join("my-ocean.json"), "{}").unwrap();
        assert_eq!(settings::free_stem(&dir, "My Ocean!").as_deref(), Some("my-ocean-2"));
        assert_eq!(settings::free_stem(&dir, "***").as_deref(), Some("theme"));
        let _ = std::fs::remove_dir_all(&dir);
    }
    {%- endif %}

    /// T4: the arguments of the module comment.
    #[test]
    fn arguments() {
        let a = parse("--page settings --background --quiet --control stdin --quiet-tray --log x.log --app-id t.id --themes-dir C:\\t --theme liquid-light");
        assert_eq!(a.page.as_deref(), Some("settings"));
        assert!(a.background && a.quiet && a.quiet_tray);
        assert_eq!(a.control.as_deref(), Some("stdin"));
        assert_eq!(a.log, Some(PathBuf::from("x.log")));
        assert_eq!(a.app_id.as_deref(), Some("t.id"));
        assert_eq!(a.themes_dir, Some(PathBuf::from("C:\\t")));
        assert_eq!(a.theme.as_deref(), Some("liquid-light"));
        // Unknown and incomplete arguments are ignored.
        assert_eq!(parse("--nope --page"), Args::default());
        assert_eq!(parse("positional --log"), Args::default());
    }

    /// The test channel needs `--control stdin` and the literal `--quiet`; an environment variable never reaches `Args`.
    #[test]
    fn the_control_channel_needs_the_literal_quiet_flag() {
        assert!(parse("--quiet --control stdin").control_allowed());
        assert!(parse("--control stdin --quiet").control_allowed());
        assert!(!parse("--control stdin").control_allowed());
        assert!(!parse("--quiet").control_allowed());
        assert!(!parse("--quiet --control tcp").control_allowed());
    }

    /// Arguments that are not valid Unicode do not panic (`main` reads them with `args_os`).
    #[test]
    fn non_unicode_arguments_do_not_panic() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        let odd = OsString::from_wide(&[0x2d, 0x2d, 0x70, 0x61, 0x67, 0x65, 0xD800]);
        let args = Args::parse([odd, OsString::from("settings")].into_iter().map(|a| a.to_string_lossy().into_owned()));
        assert_eq!(args, Args::default(), "the odd argument is unknown, and `settings` is not an option");
    }

    /// T5: a bad app id fails here, before any user sees it. The store also loads the app's built-in themes: one that
    /// does not load without a warning is an error.
    #[test]
    fn app_id_is_valid() {
        let store = ThemeStore::new(store_config(meta::APP_ID, &Args::default()).user_dir(UserDir::None).persist(Persist::None));
        assert!(store.is_ok(), "{:?}", store.err());
    }
}

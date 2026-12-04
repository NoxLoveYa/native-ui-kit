# nuk-shell: Windows services

`nuk-shell` holds the parts of an app that talk to Windows: the window chrome, the tray, autostart, single instance,
dialogs and the Windows appearance settings (text size, transparency and animation effects), plus two test hooks. Each service is a Cargo feature, **off by default**, so an app
compiles only what it uses. It is the only kit crate with `unsafe` code; every `unsafe` block carries a `// SAFETY:`
comment.

```toml
nuk-shell = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v0.1.0", features = ["chrome", "tray", "autostart", "single-instance"] }
```

| Feature | Module | Page section |
|---|---|---|
| `chrome` | `nuk_shell::chrome` | [Window chrome](#window-chrome-chrome) |
| `tray` | `nuk_shell::tray` | [Tray](#tray-tray) |
| `autostart` | `nuk_shell::autostart` | [Autostart](#autostart-autostart) |
| `single-instance` | `nuk_shell::single_instance` | [Single instance](#single-instance-single-instance) |
| `dialogs` | `nuk_shell::dialogs` | [Dialogs](#dialogs-dialogs) |
| `system-appearance` | `nuk_shell::appearance` | [System appearance](#system-appearance-system-appearance) |
| `quiet`, `control` | `nuk_shell::quiet`, `nuk_shell::control` | [Test hooks](#test-hooks-quiet-and-control) |
| (always) | `nuk_shell::window` | `bring_to_front(&window)`: show, restore and focus a window |

`chrome` needs Slint's winit backend, which needs a renderer. The renderer comes from `nuk`'s default feature
`renderer-femtovg-wgpu`, so an app that depends on `nuk` has it. Standalone builds of `nuk-shell` use its own
`renderer-femtovg-wgpu` pass-through feature.

## Call order

This is the order the app template uses (`templates/app/src/main.rs`). Steps for services you did not enable drop out.

```rust
fn run() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Single instance: first, before anything else exists. A second launch forwards its arguments and ends here.
    let guard = match nuk_shell::single_instance::acquire(APP_ID)? {
        Instance::Primary(g) => g,
        Instance::Secondary => return Ok(()),
    };

    // 2. Platform: femtovg-wgpu on Direct3D 12, before the first window.
    nuk::platform::Platform::new().init()?;

    // 3. Theme store, and its listener (plus the startup fallback the listener missed).
    let store = ThemeStore::new(ThemeStoreConfig::new(APP_ID))?;
    store.on_changed(|ev| { /* ... */ });
    if let Some(ev) = store.startup_fallback() { /* show it */ }

    // 4. The window, attached to the store.
    let ui = ui::AppWindow::new()?;
    store.attach(&ui)?;

    // 5. Chrome, after the store: it follows the theme's material and mode.
    let chrome = Chrome::install(&ui, ChromeOptions::default());
    chrome.follow_theme(&store);

    // 6. Live theme files (feature nuk/theme-watch) and the Windows appearance settings (feature system-appearance).
    let _watch = store.watch()?;
    let _appearance = nuk_shell::appearance::follow_system_appearance(&store);

    // 7. The app's own wiring: toasts, focus return, theme editor, callbacks.

    // 8. Activations from later launches: after the platform and the window exist.
    guard.on_activate(|a| { /* bring the window to front, read a.args */ });

    // 9. Tray and close-to-tray, then show the window (unless started in the background).
    let tray = ui::AppTray::new()?;
    tray.show()?;
    nuk_shell::tray::close_to_tray(ui.window(), close_to_tray_setting);
    ui.show()?;

    // 10. The event loop. With a tray icon the loop must outlive the hidden window.
    slint::run_event_loop_until_quit()?;
    Ok(())
}
```

## Window chrome (`chrome`)

A frameless window that still looks and behaves like a Windows 11 window: Mica (or Mica Alt, Acrylic, none), the dark or
light tint, rounded corners, the DWM shadow, drag, the caption buttons and the snap layouts flyout.

Who does what:

- **Slint** draws the window without a frame (`no-frame: true`), the resize band (`resize-border-width`), the drag area
  and the caption buttons (the kit's `TitleBar`).
- **winit** sets the DWM backdrop, the corners and the shadow. A direct DWM call sets the dark tint
  (`DWMWA_USE_IMMERSIVE_DARK_MODE`). The frame is not extended into the client area.
- **A Win32 subclass** answers `WM_NCHITTEST` with `HTMAXBUTTON` over the maximize button only, so hovering it opens the
  snap layouts flyout. Every other point of the bar is `HTCLIENT`. Win32 reports hover and press there, and the chrome
  forwards them to the `WindowChrome` global (`max-hover`, `max-pressed`).

### Setup

In the main `.slint` file:

```slint
export { WindowChrome } from "@nuk/chrome.slint";

export component AppWindow inherits Window {
    no-frame: true;
    background: transparent;      // an alpha swapchain: the material shows through
    resize-border-width: 6px;
    min-width: 500px;             // smaller windows make the snap layout zones hard to use
    KitRoot {
        Rectangle { background: Theme.t.window-background; }
        VerticalLayout { TitleBar { title: "My App"; } /* ... */ }
    }
}
```

In Rust:

```rust
mod ui {
    slint::include_modules!();
    nuk::glue!(AppWindow);
    nuk_shell::chrome_glue!(AppWindow);    // once per window type
}

let chrome = nuk_shell::chrome::Chrome::install(&ui, ChromeOptions::default());
chrome.follow_theme(&store);
```

### API

| Item | What it does |
|---|---|
| `Chrome::install(&ui, opts) -> Chrome` | Wires `WindowChrome`, installs the winit event filter, applies DWM attributes and the subclass when the window first exists (no startup flash). The returned handle is only needed for the setters. |
| `ChromeOptions { backdrop, dark, maximizable, snap_layouts }` | Default: `Backdrop::Mica`, dark, maximizable, snap layouts on. `snap_layouts` needs `maximizable`. |
| `Backdrop` | `Mica`, `MicaAlt`, `Acrylic`, `None`. `From<nuk::theme::WindowBackdrop>`. |
| `chrome.follow_theme(&store)` | Backdrop, dark tint and caption metrics follow what the window shows: now, on every `Applied` and every `Previewed` event. If the platform has no transparency, tells the store to draw opaque pages. |
| `chrome.set_backdrop(b)`, `set_dark(bool)`, `set_maximizable(bool)` | Change one thing now. |
| `chrome.set_caption_metrics(button_width, titlebar_height)` | Logical px for the hit test. `follow_theme` feeds them from `size.caption-button` and `size.titlebar`. |
| `chrome.on_window_event(f)` | winit allows one window event filter per window; the chrome owns it and calls `f` after its own work. |
| `chrome_glue!(AppWindow)` | Implements `ChromeTarget` for the window type through the exported `WindowChrome` global. |

`WindowChrome` (in `@nuk/chrome.slint`) is the Rust ↔ Slint contract: `in` properties `maximized`, `active`,
`maximizable`, `max-hover`, `max-pressed`; callbacks `minimize()`, `toggle-maximize()`, `close()`,
`system-menu(x, y)`. The `TitleBar` reads and calls them; apps rarely touch it. `close()` becomes a normal close request,
so the app's close handler (close-to-tray) runs.

Keys stay native: Alt+Space opens the system menu, Alt+F4 closes, Win+arrows snap. The caption buttons are not Tab stops.

## Tray (`tray`)

The tray icon and its menu are Slint's `SystemTrayIcon` element (it re-adds the icon when Explorer restarts). The kit
ships no tray `.slint`: the menu belongs to the app.

```slint
// ui/tray.slint, exported from the main file: export { AppTray } from "tray.slint";
export component AppTray inherits SystemTrayIcon {
    in property <string> tip;
    callback show();
    callback quit();
    icon: @image-url("assets/tray.png");
    tooltip: root.tip;
    clicked => { root.show(); }
    Menu {
        MenuItem { title: "Show"; activated => { root.show(); } }
        MenuSeparator { }
        MenuItem { title: "Quit"; activated => { root.quit(); } }
    }
}
```

```rust
let tray = ui::AppTray::new()?;
tray.on_show({ let w = ui.as_weak(); move || if let Some(ui) = w.upgrade() { nuk_shell::window::bring_to_front(ui.window()); } });
tray.on_quit(|| { let _ = slint::quit_event_loop(); });
tray.show()?;

let hide_on_close = Rc::new(Cell::new(true));     // the "Keep running in the tray" setting
nuk_shell::tray::close_to_tray(ui.window(), hide_on_close.clone());
slint::run_event_loop_until_quit()?;
```

- `close_to_tray(window, enabled)`: the close button, Alt+F4 and the taskbar's Close hide the window while `enabled` is
  true, and quit the event loop when it is false.
- A visible tray icon keeps the event loop alive after the last window is hidden: run the loop with
  `run_event_loop_until_quit()` and quit with `slint::quit_event_loop()`.
- A tray component does not share globals with the window. Feed it from Rust.
- If the tray icon cannot be shown, make the close button quit (the template sets `enabled` to false), or the user has
  no way back to the window.

## Autostart (`autostart`)

"Start with Windows" through `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, the same semantics as the
`auto-launch` crate (used by Tauri's autostart plugin). Current user only; it never touches `HKLM` and needs no admin
rights.

```rust
use nuk_shell::autostart::Autostart;

let entry = Autostart::new("My App", &["--background"])?;   // starts the current exe with these arguments
if entry.is_stale()? { entry.set_enabled(true)?; }           // the exe moved: rewrite the command
let on = entry.is_enabled()?;
entry.set_enabled(!on)?;
```

| Method | What it does |
|---|---|
| `Autostart::new(value_name, args)` | `value_name` is 1–128 characters without `\`. Fails when the exe path is not valid Unicode or holds `"`. Arguments are quoted by the `CommandLineToArgvW` rules. |
| `is_enabled()` | The Run value exists and Task Manager's Startup apps page has not turned it off (the `StartupApproved\Run` value is absent or says enabled). |
| `set_enabled(true)` | Writes the Run value, and marks it enabled in `StartupApproved\Run` when that key exists. |
| `set_enabled(false)` | Removes both values. |
| `is_stale()` | The Run value exists but holds another command. Call `set_enabled(true)` again. |

Pass `--background` (or your own flag) so a start with Windows goes straight to the tray. A value that another tool
wrote under `HKLM` is invisible to this module and stays in place.

## Single instance (`single-instance`)

One instance per user session. A second launch hands its command line and working directory to the first one and
exits.

```rust
use nuk_shell::single_instance::{acquire, Instance};

// First thing in main, before Platform::init():
let guard = match acquire("dev.example.my-app")? {
    Instance::Primary(g) => g,             // keep the guard for the life of the app
    Instance::Secondary => return Ok(()),  // the arguments went to the first instance
};
// ... after Platform::init() and creating the window, on the UI thread:
guard.on_activate(move |a| {
    let args: Vec<String> = a.args_lossy();   // a.args: Vec<OsString>, lossless; a.cwd: PathBuf
    // bring the window to the front, handle the arguments
});
```

- Activations that arrive before `on_activate` are queued (up to 16, oldest dropped) and delivered when it is called.
- `guard.can_activate()` is false when the pipe name was taken by someone else: the app runs, but gets no activations.
- Dropping the guard releases the mutex and stops the pipe threads.

### Security model

A named mutex marks ownership; a named pipe `\\.\pipe\nuk.<app-id>.<session>` carries the arguments. The pipe name is
predictable, so neither side trusts the other without checking:

- **The first instance (server)** creates the pipe as the first instance of that name, rejects remote clients, and sets
  an explicit security descriptor: owned by the current user, one access entry for that user with only what a client
  needs (no right to create further pipe instances), and a mandatory integrity label at the server's own level
  (no write-up). After reading a message and before parsing it, it impersonates the client at identification level,
  reads its token, and drops the message unless the client runs in the same session, as the same user, at an integrity
  level not below the server's. A slow or silent client holds one of three pipe instances for at most 2 s.
- **The second launch (client)** opens the pipe at identification level (the server cannot act as it), and writes only
  when the process behind the pipe runs in the same session, as the same user, at an integrity level not below its own,
  and the pipe object is owned by the same user. Only then does it let that process take the foreground.
- **Wire format:** `NUK2`, a count, then the working directory and each argument as UTF-16 with a length prefix. At most
  128 KiB. The reader rejects anything malformed or too large and never panics.
- **When the check fails** (no trusted server within 2 s, a squatted name, a first instance at a higher integrity level)
  the second launch tries the mutex once more and then runs as an instance of its own, without activation. An elevated
  instance and a normal one never drive each other.
- Treat activation arguments as untrusted input anyway: parse them, ignore unknown ones (the template does).

## Dialogs (`dialogs`)

File and message dialogs modal to a Slint window, on `rfd` 0.18. The functions build the dialog at once (the parent
window handle is read on the calling thread) and return a `'static` future, so the window is not borrowed across the
`await`. Run them inside `slint::spawn_local`; no nested modal loop runs inside a Slint callback.

```rust
use nuk_shell::dialogs::{self, FileFilter, FileOptions};

let w = ui.as_weak();
slint::spawn_local(async move {
    let Some(ui) = w.upgrade() else { return };
    let fut = dialogs::pick_file(ui.window(), FileOptions {
        title: Some("Import Theme"),
        filters: &[FileFilter { name: "Theme", extensions: &["json"] }],
        ..Default::default()
    });
    drop(ui);
    if let Some(path) = fut.await { /* ... */ }
})?;
```

| Function | Result |
|---|---|
| `pick_file(&window, FileOptions)` | `Option<PathBuf>` |
| `pick_files(&window, FileOptions)` | `Vec<PathBuf>` |
| `pick_folder(&window, title, start_dir)` | `Option<PathBuf>` |
| `save_file(&window, FileOptions)` | `Option<PathBuf>` |
| `message(parent, MessageKind, title, text, MessageButtons)` | `bool` (OK or Yes). For fatal paths before the UI exists; in-app questions use the kit's `Dialog`. |
| `reveal_in_explorer(&path)` | Opens Explorer with the file selected. Absolute paths only, no `"`; the path never goes through a shell. The theme editor's `EditorEvent::Reveal` is meant for it. |

`FileOptions { title, start_dir, file_name, filters }`; `MessageKind`: `Info`, `Warning`, `Error`; `MessageButtons`:
`Ok`, `OkCancel`, `YesNo`.

## System appearance (`system-appearance`)

Follows three Windows settings, live, without a restart:

```rust
let _appearance = nuk_shell::appearance::follow_system_appearance(&store);   // hold the guard as long as the app should follow
```

| Windows setting | Read with | Override | What the app does |
|---|---|---|---|
| Settings › Accessibility › Text size (100 % to 225 %) | `UISettings.TextScaleFactor` | `text_scale_percent` | Content text scales (capped at 2.0); chrome text keeps its size, as HIG asks. |
| Settings › Personalization › Colors › Transparency effects | `UISettings.AdvancedEffectsEnabled` | `transparency` | Off: every glass level is opaque (quality `off`), the window material is `none` and the chrome drops it, the page is opaque. |
| Settings › Accessibility › Visual effects › Animation effects | `UISettings.AnimationsEnabled` | `animations` | Off: `motion.fast`, `normal` and `slow` are 0, `motion.spring` is false: nothing moves. |

- **At the call** the three values are read and stored in `SystemOverrides`, so an app that starts with a setting off
  starts in that state. Other overrides (high contrast) are kept.
- **A change** raises `TextScaleFactorChanged`, `AdvancedEffectsEnabledChanged` or `AnimationsEnabledChanged` on a WinRT
  thread. The events carry no value: each one hops to Slint's event loop (`slint::invoke_from_event_loop`) and reads all
  three settings again, then calls `ThemeStore::set_system_overrides` only if something differs. The store announces an
  `Applied` event, so every attached window re-renders and the chrome follows the new material. No polling, no
  `WM_SETTINGCHANGE` listener.
- `AnimationsEnabledChanged` needs Windows 11. Where it is missing that setting is read once, at the call, and the other
  two keep following.
- The guard holds a strong handle to the store; dropping it, on the UI thread that made it, removes the three handlers
  and lets go of the store. One store at a time: a second call replaces the first one's store.
- `None` means the settings could not be read or watched (the store keeps what it had).
- Lower-level parts: `current_appearance() -> Appearance` (the three values as Windows reports them, `Appearance::to_overrides`),
  `text_scale_percent()`, `watch_text_scale(callback)` (the callback runs on the WinRT thread and must be `Send`),
  `percent_from_factor(f64)`, `TEXT_SCALE_MIN`, `TEXT_SCALE_MAX`. `follow_text_scale(&store)` is the text size only (what
  the call did before); prefer `follow_system_appearance`.

The gallery and the app template call it. An app that keeps its own "Glass effects" setting uses
`ThemeStore::set_glass_quality`: the effective quality is still the lowest of the theme, that ceiling and this override.

## Test hooks (`quiet` and `control`)

Two features that let scripts drive an app on a machine someone is using, without stealing the focus. They are test
infrastructure: put them behind an app feature that is off by default, and never ship such a build.

```toml
[features]
test-control = ["nuk-shell/quiet", "nuk-shell/control"]
```

### Quiet mode (`quiet`)

`nuk_shell::quiet::enabled(flag)` is true for the app's `--quiet` flag or `NUK_QUIET=1`. Then:

1. `quiet::platform(true, size)` returns a `Platform` whose windows are created inactive, without a taskbar button, on
   the first non-primary monitor (or off screen), and hidden until placed.
2. `quiet::install(&chrome)` keeps the no-activate styles set on every window event.
3. `quiet::show(&ui, log)` shows the window without activation and sends it to the bottom of the z-order.
4. The app does the rest: no tray icon, no `bring_to_front`, no file dialogs.

No focus API is called in this mode.

### The control channel (`control`)

`nuk_shell::control::start(Options { literal_quiet }, log, main_hwnd, handler)` reads one command per line from stdin and
writes one JSON result line per command through the app's log. Built-in commands: `shot <path>` (PNG of the window,
taken with `PrintWindow`), `pixel <x> <y>`, `quit`. The app's handler gets every other command and answers now or later.

**Security.** `shot` writes a file to any path and an app's own commands may change settings, so:

- the feature is off by default and belongs to a test build only;
- `start` refuses to run unless `literal_quiet` is true, which the app sets only for the literal `--quiet` flag on its
  command line. The environment variable is not enough;
- nothing in the channel calls a focus API or moves the cursor.

`start_with_targets` covers apps with more than one window. `capture(hwnd)` and `write_png(path, &picture)` are the
picture helpers.

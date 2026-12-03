# Phase 2 build notes

Status: December 2, 2026. This file records what the work packages found while building Phase 2 (spec: `phase-2-skeleton.md`).
WP3 (`nuk-shell`, the chrome `.slint` files, the P4 test) wrote the section below. Later work packages add their own.

Test machine for the numbers: Windows 11 Insider build 10.0.26300, one monitor 2560 x 1392 work area at 100 % scale, femtovg-wgpu on DX12.
Everything below that says "measured" was measured on it, by driving the real example window with real input (scripts in
`crates/nuk-shell/scripts/`, screenshots in `docs/design/phase-2-shots/`).

## WP2: theme store, disk themes, theme-watch (after the Phase 2 audit)

The audit found that a hostile or just large theme folder could block the UI thread and that a few failures left the store half-changed. This section records what changed in `crates/nuk/src/theme/` and `crates/nuk-build/`, and why.

### Where parsing happens now

A theme is built in two halves (`parse.rs`):

1. **Parse** (`parse_header`): text â†’ `Header`. It needs the text and nothing else: JSON syntax, the top-level keys, and the `kit` overlay *sanitized* against the leaf table (unknown keys dropped, wrong types dropped, numbers clamped, colours made canonical). The result is small (valid leaves only; the raw `serde_json::Value` of a 256 KiB file is dropped at once) and cacheable by the hash of the text. **The theme-watch worker does this** (`UserFile::prepare`, called in `watch.rs` `flush`), so a changed file arrives on the UI thread already parsed, as spec 5.3 says. The first scan in `ThemeStore::new` and `reload()` parse on the UI thread, only for files whose text differs from what the store already holds (`Source::from_file`: same hash, same result).
2. **Compose** (`compose`): `Header` merged over the base theme, normalized, deserialized into `KitTokens`, `app` section merged. This stays **on the UI thread**. Spec 5.3 wanted the merge in the worker too, but it depends on every theme a file extends, and those live in the single-threaded `ThemeStore` (`Rc`, `!Send`). A second copy of the whole store state in the worker would have to be kept in step. Instead the merge is made cheap and incremental: the sanitized overlay is a few hundred leaves, and `Inner::build_cache` keeps each user theme's `Built` keyed by (hash of its text, generation of the base build, strictness of the `app` merge). A batch re-merges only the changed themes and the ones that extend them (`rebuild_touches_only_what_changed`).

Measured (release, this machine, 64 files of 250 KB of unknown keys, the case that took 6.96 s before): building all 64 from scratch on the UI thread 250 ms (4 ms a file, parse included; a rare event: first scan, `reload()` after changes); **one changed file delivered by the worker 0.8 ms**; `reload()` of 64 unchanged files 2.7 ms. Debug build, 64 files of 120 KB: 709 ms, 1.2 ms, 2.3 ms. The test `a_rebuild_with_64_large_files_stays_fast` asserts a relative bound in every build and under 50 ms for the changed file in release.

`classify` split every leaf path for every key; it is now a tree built once (`LEAF_TREE`), one hash lookup per path segment, no allocation per key.

### Diagnostics cap

At most `MAX_WARNINGS` (50) warnings are kept per theme, then **one** extra warning with an empty path and the text `N more warnings not shown`. So a capped theme has `Warnings(51)`. Errors are never dropped. A dropped warning is not even formatted (`Issues::warn` takes a closure), which is what made the old 256 KiB file cost 118 ms. The cap spans the parse and the compose half (the `app` merge continues the same counter).

### Soft file cap

The folder scan reads the first 64 `*.json` files by name (and skips symlinks and junctions). The watcher counts the **stems the store read at its scan** (`ThemeStore::file_stems`, passed to `start_with_sink`), not every file in the folder: with 70 files, touching `t66.json` adds nothing. The cap is soft while running: a file that is deleted frees a slot, and the next new file is taken, whichever name it has. `reload()` is the hard reset (it scans by name again). The watcher's single-path read refuses a symlink or junction the way the scan skips it (`read_text` checks `symlink_metadata`); before, `File::open` followed it, and a junction named `x.json` showed up as a Broken theme.

### Behaviour changes that callers can see

- `select` is all or nothing: apply first, then commit the selection, persist, announce. A failure leaves `selected()`, the persisted file and the windows as they were (the previous theme is applied again). `attach` falls back to the default theme (not persisted, `Fallback` sent) instead of failing, and works while the selected theme is Broken (it shows the last good tokens).
- A bad `app` value that the Slint struct rejects falls back **per key to the app's registered defaults** for the theme's built-in root and mode, not to the base theme's `app` section.
- A window fixed with `attach_fixed` to a theme that is gone is pointed at the default theme (logged); it no longer makes every later apply fail. Only a failure on the selected theme is an error.
- `ThemeStore::startup_fallback()` replaces "the first listener gets the startup `Fallback`". Events go to listeners that exist when they happen; the startup happens inside `new`. Every listener calls the getter after `on_changed`. The first explicit selection clears it.
- Themes added with `add_theme_json` are never persisted (no file to come back to), with `NewFilePolicy::Select` or an explicit `select`.
- `ThemeStoreConfig::default_theme` that is not a theme id, or names a built-in that does not exist, makes `ThemeStore::new` return `StoreError::DefaultTheme`. `ThemeId::builtin` lowercases.
- `nuk::glue!` takes paths (`ui::AppWindow`, `ui::AppTheme: ui::AppTokens`) and reaches slint through `nuk::__private::slint`.
- `nuk-build`: `extra_libraries` merges with `nuk` and `app`; `nuk` and `app` are rejected (`Error::ReservedLibrary`), and so is a repeated name. **Not fixed:** a `with_library_paths` that the app sets on `Config::slint` is still replaced, because `slint_build::CompilerConfiguration` has no getter and cannot be merged. The doc comment on `extra_libraries` says to give libraries there.

## WP3: `nuk-shell`

### What exists

- `crates/nuk/ui/chrome.slint` (`WindowChrome` global) and `crates/nuk/ui/title-bar.slint` (`TitleDragArea`, `TitleBar`).
- `crates/nuk-shell`: `window::bring_to_front` (always), `chrome`, `tray`, `autostart`, `single_instance`, `dialogs` (each a cargo feature).
- `crates/nuk-shell/examples/chrome.rs`: the manual-check window (`cargo run -p nuk-shell --example chrome --all-features`; its options are listed in the doc comment at the top of the file).
- Tests: 8 unit tests in `nuk-shell` (hit test, autostart on a private registry subtree, single instance over a real pipe, wire format), and P4 in `nuk-tests`.

### [U] outcomes

| Spec item | Outcome |
|---|---|
| **P-R3** `WM_NC*` handling vs winit's mouse tracking (stale hover) | **Works, no code change.** Max button to client area, max to the close button, and 5 quick enter/leave cycles all clear `max_hover` within 1 s (checked on the Slint side through the state file). Inferred from that result: Windows sends `WM_MOUSELEAVE` to winit when the pointer enters the `HTMAXBUTTON` area, and `WM_NCMOUSELEAVE` to the subclass when it leaves. |
| **P-R7** shadow x extend-frame matrix | See "P-R7 matrix". **Chosen: `shadow = false`, `extend_frame = false`.** |
| **P-R8** startup flash | **None.** 8 trials sampled every 3.7 ms from before launch: the pixels go from the backdrop straight into DWM's monotonic show fade (about 60 ms dark, 200 ms light), and no sample leaves the range between the old and the new colour. The 9.5 attributes-hook variant is not needed. The DWM attributes are applied from the first winit window event, which arrives in the same event-loop turn that shows the window. |
| 9.5 Mica tint follows the theme: does winit `set_theme` set `DWMWA_USE_IMMERSIVE_DARK_MODE`? | **No.** winit 0.30.13 `set_theme` calls `SetWindowTheme` plus the undocumented `SetWindowCompositionAttribute(26)`. The kit calls `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)` itself. Read back from outside the process: attribute 20 is 1 for Liquid Dark and 0 for Liquid Light, and switches live with the Theme button (187 ms from click to the new interior colour, click included). |
| 9.5 extend-frame is needed for Mica [V-3p] | **Not needed here, and harmful.** Slint's transparent window already makes winit call `DwmEnableBlurBehindWindow` with an empty region, and Mica shows without extending the frame. With `DwmExtendFrameIntoClientArea(-1)` DWM draws its own native min/max/close glyphs through the translucent `lite` title bar: every caption glyph shows twice (a faint copy about 8 px up). Shot: `p-r7-extend-frame-ghost-matrix.png`. |
| 9.5 Alt+Space system menu on a frameless winit window | **Works natively** (a `#32768` menu window appears). No `WM_SYSKEYDOWN` code was needed. |
| 9.5 Slint's own subclass (transparent erase) and the kit's subclass chain | **Works.** Two `SetWindowSubclass` procedures, different procedures, ids 0 and `0x4e554b43`. |
| 9.4 `AllowSetForegroundWindow(ASFW_ANY)` so the first instance can take the foreground | **Works** in the test: first instance minimized, second launch from another process, the first was restored and was the foreground window. Not isolated from winit's own `focus_window` (`force_window_active`), which `bring_to_front` also calls. |
| 9.6 rfd async dialog: modal, owner disabled, on its own thread | **Works.** The `#32770` dialog is owned by the example window, the owner reads `IsWindowEnabled == false` while it is open and `true` after the dialog is closed, and the future resolves into the Slint callback (`pick_file -> None` after `WM_CLOSE`). |
| Q6 caption buttons through UIA | Found by accessible label (`Minimize`, `Maximize` / `Restore`, `Close`) on Slint's testing backend and invoked through the default action (P4). Narrator itself is not tested (S-B item 8). |
| Tray icon registers | **Yes.** UI Automation finds a `SystemTray.NormalButton` named by the tooltip in the overflow flyout (`scripts/tray-uia.ps1`). Closing with close-to-tray ON hides the window and keeps the process alive. A second launch shows it again. With it OFF, close quits the loop. |

### P-R7 matrix

Window 760 x 420 at (200, 150), Mica, resizable. All four cells give the same pixels in every place that was measured:
interior `#17191a` (dark) / `#f4f5f6` (light), uniform (standard deviation 0.00); DWM's 1 px border on all four sides
(top row and left column have the same colour, so there is no extra line at the top); about 8 px rounded corners
(the corner diagonal turns from desktop to window colour at pixel 3); the same shadow ramp on a white backdrop;
maximized to the work area with no line. A fixed-size window (no `WS_THICKFRAME`) has the same shadow too.

| `set_undecorated_shadow` | `DwmExtendâ€¦(-1)` | Mica | Corners | Shadow | Other |
|---|---|---|---|---|---|
| on | on | yes | yes | yes | client area starts 1 px lower (winit's `WM_NCCALCSIZE` hack); **DWM caption glyphs ghost through the title bar** |
| on | off | yes | yes | yes | client area starts 1 px lower |
| off | on | yes | yes | yes | **DWM caption glyphs ghost** |
| **off** | **off** | yes | yes | yes | client area = whole window. **Chosen** |

The window style is `WS_CAPTION | WS_SYSMENU | ...` in every cell, so `set_undecorated_shadow` changes nothing visible on this build.
The two switches stay as diagnostics: `NUK_CHROME_SHADOW=0|1` and `NUK_CHROME_EXTEND=0|1` override the defaults, so the matrix
can be measured again after a Slint, winit or Windows update (`scripts/look.ps1`, `scripts/ghost2.ps1`, `scripts/shadow.ps1`).
`NUK_CHROME_TRACE=1` prints when the attributes were applied.

### Deviations from the spec (each is the smallest change that keeps the Â§9 public API)

1. **Renderer vs `chrome` (the question in the brief).** `chrome` does **not** pull a renderer (that would compile femtovg-wgpu into a Skia
   app and change what `Platform::new()` picks). `nuk-shell` gets a passthrough feature `renderer-femtovg-wgpu = ["nuk/renderer-femtovg-wgpu"]`, which `--all-features`
   enables, so the required `--all-features` commands build. The per-feature check is
   `--no-default-features --features chrome,renderer-femtovg-wgpu`; `chrome` alone fails with Slint's own "select a renderer" `compile_error`,
   which is correct for a crate that has no renderer of its own.
2. `nuk` is an **optional** dependency of `nuk-shell`, enabled by `chrome` (`dep:nuk`). Only `Chrome::follow_theme` uses it, and Cargo warns
   "unused dependency" for every feature set without it.
3. Feature lists in 3.4 were short: `autostart` also needs `windows/Win32_Security` (`RegCreateKeyExW` takes `SECURITY_ATTRIBUTES`), `single-instance` also needs
   `windows/Win32_System_IO` (`OVERLAPPED`).
4. **`Chrome::install` initialises from the first winit window event**, not from `slint::spawn_local` + `winit_window().await`. The future would keep a strong
   handle to the component until the window exists, and Slint documents that holding the `Arc<winit::Window>` it returns keeps a hidden window alive. The event
   filter also re-initialises when the `HWND` changes (a recreated window). If the window already exists at `install`, it initialises at once.
5. **Defaults `shadow = false`, `extend_frame = false`** (9.5 said winit sets the shadow and the frame is extended): see the matrix.
6. **Single instance:** one pipe instance (`nMaxInstances = 1`) reused for every client, overlapped I/O with a 2 s read deadline per client and a stop event, so a client that connects and never writes
   cannot block activation, and dropping the guard stops the thread. The spec's blocking loop could not do either. `ERROR_NO_DATA` from `ConnectNamedPipe` (client wrote and closed before the
   call) is handled; the first version lost that race in one of its first two test runs, and 60 runs of the test after the fix passed. The mutex is created with `bInitialOwner = true` as specified. `InstanceGuard::can_activate()` was added (false when the pipe name was squatted).
7. `tests/build.rs` sets `SLINT_EMIT_DEBUG_INFO=1`: the testing backend's `ElementHandle` search API needs the compiler's debug info (P-R5's isolated helper is `find_by_label` in `tests/tests/slint.rs`).
   `tests/ui/probe.slint` got the two imports, one export (`WindowChrome`) and one `TitleBar` element (P4 needs an element to find).
8. `Cargo.lock` gained the entries `slint/system-tray` pulls in (`ksni` and friends, Linux-only crates, no `cargo update`).
9. `TitleBar`'s `@children` sit in one `Rectangle` that fills the space between the title and the caption buttons: the app gives it **one root element** (usually a `HorizontalLayout`), and a child with its own height must centre itself (`y: (parent.height - self.height) / 2`).
10. `TitleBar` exposes `title`, `icon`, `show-minimize` as specified; the title text uses `Theme.t.font.weight-medium`.

### Known quirks

- `GlassSurface` (Phase 2 placeholder, `lite`) draws its 1 px `rim.inner` border around the title bar. It is the placeholder's, not the chrome's; Phase 3 replaces it.
- Only 100 % scale was available. The hit-test geometry is unit-tested at 1.0, 1.5 and 2.0 and reads `GetDpiForWindow` per message, but the flyout position at other scales is a manual check.
- `chrome_glue!` resolves `WindowChrome` at the call site, like `glue!` resolves `Theme` and `KitTokens`: the main `.slint` file must `export { WindowChrome } from "@nuk/chrome.slint";`.

### Manual checks, and who did them

Done programmatically (real mouse and keyboard through `SetCursorPos` / `mouse_event` / `keybd_event`, screenshots, Win32 and UIA queries; `scripts/interact.ps1`, `services.ps1`, `theme.ps1`, `flash.ps1`, `tray-uia.ps1`):
Mica dark and light, Acrylic, Mica Alt, none; rounded corners; shadow; no 1 px line; no startup flash; `WM_NCHITTEST` = `HTMAXBUTTON` over the max button (and not over min, close, the top resize band, or below the bar);
hover and press state reach Slint; the max button fill changes on hover; the snap layouts flyout appears on hover (screenshot `snap-flyout-hover.png`);
click maximizes and restores; double-click maximizes and restores; right-click opens the system menu; drag moves; resize from all 4 edges and 2 corners; Alt+Space;
live theme switch; DWM attribute read-back; file dialog modal and owned; single-instance forwarding, wake from minimized, foreground, and the race where the first instance is still starting;
autostart on and off on the test value `nuk-shell-example-test` (Run value and StartupApproved pattern checked with `reg query`; nothing left behind); tray registration; close-to-tray both ways.

**Owner to verify by hand** (a script cannot judge them):

1. *Snap layouts, the flyout itself.* `cargo run -p nuk-shell --example chrome --all-features`. Rest the pointer on the maximize button for about a second: the flyout must appear under it, the button must show the hover fill, and picking a cell must snap the window. Click the button: it maximizes, and again: it restores. Also check the pressed look (hold the button down, then move away and release: nothing happens).
2. *Hover visuals.* Hover each of the three caption buttons in both themes (the Theme button in the title bar switches): the close button turns the Windows red `#c42b1c` with a white glyph; the others show the neutral fill.
3. *Dialog modality by feel.* Click "Pick file", then try to click, drag and Alt+Tab to the example window: it must stay blocked and flash, with the dialog in front.
4. *Tray by hand.* `-- --tray`: left-click the icon shows the window, right-click opens the menu (Show, Quit), Quit exits. Close with the window's X: it hides. Restart Explorer (`taskkill /f /im explorer.exe`, then `explorer.exe`): the icon comes back.
5. *Autostart in Task Manager.* Click "Autostart: off" in the example, open Task Manager, Startup apps: "nuk-shell-example-test" is listed and Enabled. Disable it there: the example's label is stale until restart, and `-- --autostart status` prints `enabled=false`. Click the button again to switch it off. Remove it for good with `-- --autostart off`.
6. *Other DPI.* Windows scale 125 % / 150 % and a second monitor with another scale: the flyout must still open from the maximize button, and the 6 px resize band must still work at every edge.
7. *Keyboard and Narrator.* Win+Arrow snapping, and Narrator reading "Minimize, button", "Maximize, button", "Close, button" (S-B item 8).
8. *Look.* Compare `chrome-dark.png` and `chrome-light.png` with the live window on a light and a dark wallpaper (Mica takes its colour from the wallpaper), and with the window inactive (Mica falls back to a flat colour).

### What WP4 (the gallery) calls

```rust
// Cargo.toml: nuk-shell = { features = ["chrome", "tray", "autostart", "single-instance", "dialogs"] }; the gallery's own
// `renderer-*` features forward to nuk, so nuk-shell needs no renderer feature there.

// gallery.slint
export { WindowChrome } from "@nuk/chrome.slint";           // plus Theme, KitTokens, AppTheme, AppTokens as before
// window: no-frame: true; background: transparent; resize-border-width: 6px; min-width: 500px;
//         Rectangle { background: Theme.t.bg; }  VerticalLayout { TitleBar { title: "nuk gallery"; HorizontalLayout { â€¦ } } â€¦ }

// main.rs
mod ui { #![allow(...)] slint::include_modules!(); nuk::glue!(GalleryWindow, app = AppTheme: AppTokens); nuk_shell::chrome_glue!(GalleryWindow); }

let guard = match nuk_shell::single_instance::acquire(APP_ID)? { Instance::Primary(g) => g, Instance::Secondary => return Ok(()) };
nuk::platform::Platform::new().init()?;
let ui = ui::GalleryWindow::new()?;
store.attach(&ui)?;
let chrome = nuk_shell::chrome::Chrome::install(&ui, ChromeOptions::default());   // once per window, also for the compare window
chrome.follow_theme(&store);                                  // backdrop, dark/light tint and caption metrics follow Applied events
guard.on_activate({ let w = ui.as_weak(); move |a| if let Some(ui) = w.upgrade() { nuk_shell::window::bring_to_front(ui.window()); /* log a.args */ } });
nuk_shell::tray::close_to_tray(ui.window(), close_to_tray.clone());             // Rc<Cell<bool>>
let tray = ui::GalleryTray::new()?; tray.on_show(â€¦bring_to_frontâ€¦); tray.on_quit(|| { let _ = slint::quit_event_loop(); }); tray.show()?;
ui.show()?;
slint::run_event_loop_until_quit()?;                                            // exists in 1.19.1

// shell page
let a = nuk_shell::autostart::Autostart::new("nuk-gallery", &[])?; a.is_enabled()?; a.set_enabled(on)?;
slint::spawn_local(async move { let f = nuk_shell::dialogs::pick_file(ui.window(), FileOptions::default()); /* f is 'static: drop the handle before awaiting */ if let Some(p) = f.await { â€¦ } })?;
nuk_shell::dialogs::reveal_in_explorer(&path)?;
```

`Chrome::on_window_event` is the only way to add a window event filter once the chrome is installed (winit allows one per window).
The `SystemTrayIcon` icon path in `slint!` / `.slint` is relative to the file that declares it (the example's `examples/assets/tray.png`).

### Re-running the checks

```powershell
cargo build -p nuk-shell --example chrome --all-features
foreach ($s in "interact","services","theme","flash","tray-uia","look","shadow","ghost2") { powershell -NoProfile -ExecutionPolicy Bypass -File crates\nuk-shell\scripts\$s.ps1 }
```

They move the mouse and open windows for about 5 minutes in total. Screenshots go to `docs/design/phase-2-shots/` (`look.ps1` writes `look-*.png`; the committed shots were renamed by hand). Windows opened by the scripts are placed above other windows without taking focus.

## Gallery: quiet mode

WP4's gallery (`gallery/`, bin `nuk-gallery`) has a quiet mode for scripted runs on a machine where the owner may be in a fullscreen game (`--quiet`, or `NUK_QUIET=1`; `--no-activate` and `NUK_NO_ACTIVATE=1` are older names). The code and its comments are in `crates/nuk-shell/src/quiet.rs (moved from gallery/src/quiet.rs in Phase 5)`. What it does: windows are created inactive and hidden with no taskbar button, placed on the first non-primary monitor (the primary's bottom-right corner when there is only one), shown in two phases without activation as `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` windows at the bottom of the z-order, with the styles asserted again on every window event. There is no tray icon, a second launch and the tray's Show only write a log line, and the file dialogs and "open folder" are off.

Focus-call findings (sources in the local cargo registry), which explain why quiet mode is built the way it is:

- winit 0.30.13 `force_window_active` (`platform_impl/windows/window.rs:1537-1575`) does `SendInput` (a synthetic Alt press and release) and then `SetForegroundWindow`. It is reached only through `focus_window` (`:1016-1026`) or when a window is created fullscreen (`:1399-1401`). A quiet window is never created fullscreen, so only `focus_window` matters.
- Slint 1.19.1 `bring_to_front` (`i-slint-backend-winit/winitwindowadapter.rs:2552-2556`) calls `set_minimized(false)` and `focus_window`. The kit's `nuk_shell::window::bring_to_front` calls `focus_window` too. Quiet mode never calls either (the gallery logs `bring-to-front-suppressed` instead).
- winit shows a window with `SW_SHOWNOACTIVATE` only when it was created with `with_active(false)` (`window_state.rs:328-335`: the first visible state uses `SW_SHOWNOACTIVATE` when `MARKER_ACTIVATE` is unset, every later show uses `SW_SHOW`). So the window must be created inactive, and a quiet window that is hidden and shown a second time would be activated.
- winit's `apply_diff` rewrites `GWL_EXSTYLE` from its own flags on every flag change (`window_state.rs:398-407`), right after the `ShowWindow` and again on a resize or maximize. That drops `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW` and brings `WS_EX_APPWINDOW` back, so the styles are set again after the show and on every window event.
- Slint's system tray calls `SetForegroundWindow` itself when it opens its menu (`i-slint-core/items/system_tray/windows.rs:306`, Microsoft KB Q135788). That is one more reason there is no tray in quiet mode.

Proof of a plain quiet run (supervised with `scripts\fg-watch.ps1`, 50 ms rows): 18.2 s, 0 foreground-pid, foreground-window or cursor-clip changes.

**Finding (December 3, 2026), cause confirmed below: a quiet run that drives the window through UI Automation took the foreground once.** `scripts\run-watched.ps1 -Script check-themes.ps1` (quiet gallery, `--app-id nuk-gallery-quiet-test`, 19.7 s, a fullscreen game in the foreground) reported 2 foreground-pid changes and 4 cursor-clip changes. The gallery's own log shows `fg_pid_before == fg_pid_after` (the game's pid) at startup, and the `quiet-settled` lines at +50 ms and +400 ms still had the game in front. The foreground changed to `nuk gallery` about 1 s after the last `quiet-settled` line, at the moment the script made its first UI Automation calls (`AutomationElement.FromHandle`, `FindAll` over all descendants, then `Invoke` on the "Themes" nav item). It stayed there for 14.7 s (295 rows) until the script closed the window with `WM_CLOSE`, and then went back to the game. The game's cursor clip was released in the same row as the foreground change. The window had `WS_EX_NOACTIVATE` (the script checked it) and the gallery calls no focus API in quiet mode. That run's cause was not known then; the A/B run below found it. All GUI runs were stopped at that point, as the rules say.

Results of that same run that do not depend on the foreground: the Liquid Dark â†’ Liquid Light apply took 0.80 ms in the store (15 ms from the Invoke to the log line); `ocean.json` copied into a `--themes-dir` was listed and selected 158 ms after the copy; an edit of its accent applied 164 ms after the save; `broken.json` was listed with 3 warnings after 161 ms; Reload took 2.09 ms. The window pictures of this run (`PrintWindow` of the gallery window only) are `docs/design/phase-2-shots/gallery-{dark,light}-{themes,tokens,glass,shell,widgets}.png`, `gallery-ocean-{themes,glass}.png` and `gallery-warnings-themes.png`. One check of that run failed: the diagnostics list was searched for the path `kit.radius.surface` at the end of an element name and it was not found (`kit.acent` and `kit.accent` were). Resolved below: the kit reports all three warnings; the third row was below the fold of the Themes page.

### Test channel: `--control stdin`

**Rule: test scripts drive the gallery through `--control stdin`, never UI Automation.** UI Automation on the gallery window can take the foreground (A/B result below), and a script must not do that while the owner is in a game. `gallery/scripts/` has no UI Automation any more (they load only `tools/win/W.Read.cs`, which reads window properties: find, title, rect, style, DWM attribute, foreground). The control channel needs `cargo build -p nuk-gallery --features test-control` and the literal `--quiet` flag.

`nuk-gallery --quiet --control stdin --log <file>` reads one command per line on stdin and runs it on the UI thread (`slint::invoke_from_event_loop`). It is refused without `--quiet` (a `control-refused` log line). Each command writes `{"ev":"control","n":<number>,"cmd":"...","ok":true,"result":{...}}` (or `"ok":false,"error":"..."`) to the log; a script waits for its own `n`. A closed stdin ends the process. The channel calls no focus API, moves no cursor and sends no input. Commands (`crates/nuk-shell/src/control.rs (moved from gallery/src/control.rs in Phase 5; the gallery keeps its command table there)`): `page <id>`, `theme <id>`, `inspect <id>`, `reload`, `list`, `diag <id>`, `autostart on|off|query`, `compare on|off`, `pixel <x> <y>`, `shot <path>`, `ping`, `quit`. `shot` and `pixel` use `PrintWindow` (`PW_RENDERFULLCONTENT`) on a helper thread into a memory bitmap, for the gallery's own windows only; `shot` also writes `<stem>-compare.png` when the compare window is open.

Scripts (`run-watched.ps1 -Script <name>` runs one under `fg-watch.ps1`): `check-themes.ps1` (WP4 steps 1 to 3), `check-compare.ps1` (step 4), `check-autostart.ps1` (the registry half of step 7; it skips when the Run value already exists, and removes only what it saw appear).

Results of the first run of each (watcher rows every 50 ms; CSVs in `docs/design/phase-2-shots/gallery-fg-control-*.csv`, logs `gallery-*-control.log`):

| Run | Length | Foreground pid changes | Foreground window changes | Cursor clip changes |
|---|---|---|---|---|
| `check-themes.ps1` (24 checks) | 20.0 s | 0 | 0 | 0 |
| `check-compare.ps1` (11 checks) | 5.8 s | 0 | 0 | 0 |
| `check-autostart.ps1` (6 checks) | 3.0 s | 0 | 0 | 0 |

- Dark â†’ Light applied in 0.57 ms in the store (4 ms from the command to the log line); back to dark 0.53 ms; `reload` 1.98 ms (5 ms to the log line).
- `ocean.json` copied into the `--themes-dir` was listed and selected 156 ms after the copy; an edit of its accent applied 170 ms after the save; the accent pixel read `#3aa0ff`, then `#ff8a3a`.
- `broken.json` was listed with `Warnings(3)` 154 ms after the copy.
- Compare view (`--compare --page glass`): two windows on the second monitor (x -2520 and -1632, 880 x 700), one dark and one light (DWM attribute 1 and 0), both `WS_EX_NOACTIVATE`, none in the foreground. Pictures: `gallery-compare-glass.png` (Liquid Dark) and `gallery-compare-glass-compare.png` (Liquid Light). `compare off` and `compare on` work over the channel.
- Autostart: `autostart on` wrote `HKCU\...\Run\nuk-gallery = "<repo>\target\debug\nuk-gallery.exe"` (and `StartupApproved\Run\nuk-gallery = 02 00 ... 00`, because that key exists on this machine); `query` said enabled, not stale; `autostart off` left no Run value, and `reg query` says it is not found. One quirk of `nuk_shell::autostart`: `set_enabled(false)` removes only the Run value, so the `StartupApproved\Run` value stays behind (harmless, and it is the semantics of `auto-launch`). The script removed it.

**`broken.json` diagnostics (spec section 4.5).** The file has three leaves that break rules: `kit.acent` (unknown key: step 4, warning, key dropped), `kit.radius.surface: 99` (range 0 to 32: step 5, warning, clamped to 32) and `kit.accent: "not-a-colour"` (bad colour: step 5, warning, base value kept). `diag user:broken` returns exactly these three warnings, in the order `kit.accent`, `kit.acent`, `kit.radius.surface`, with the full file path and the messages `expected a colour like ...; using the base value`, `unknown key 'kit.acent'` and `99 is out of range 0 to 32; clamped to 32`. The Themes page model holds the same three rows. **The kit drops nothing; no fix was needed.** The earlier miss was the UI: the Themes page is a `Flickable`, and at 880 x 700 the third row is below the fold (see `gallery-warnings-themes.png`: two rows visible), so the UI Automation tree walk did not list it. The gallery test `broken_sample_has_its_three_warnings` (`gallery/src/main.rs`) now locks the three warnings, the clamp to 32 and the kept base accent.

**A/B: does the old UI Automation sequence change the foreground? Yes.** One run, `run-watched.ps1` on a quiet gallery (`--quiet --app-id nuk-gallery-quiet-test`, no control channel), the same calls as before: wait 1.5 s after the window settled, `AutomationElement.FromHandle`, `FindAll(Descendants, TrueCondition)` (43 elements), then `Invoke` on the "Themes" nav item. Watcher: foreground pid 9584 (another app) â†’ 42384 (`nuk gallery`) between the watcher rows at Unix ms 1796252831324 (still pid 9584) and 1796252831372 (gallery). `FromHandle` ran at â€¦831293 (before the last unchanged row), `FindAll` at â€¦831345 to â€¦831360 and `Invoke` at â€¦831365 to â€¦831372, so the switch happened during `FindAll` or `Invoke` (rows are 50 ms apart, so the two cannot be told apart in this one run). The foreground went back to pid 9584 1.76 s later while the gallery was still running (not caused by the gallery; someone else took it back). 2 cursor-clip changes came 5 s later, with the foreground going to another pid (15684, `another app`, the game of the earlier incident); the gallery had lost the foreground by then and does not own that window, so they are not counted against it. Evidence: `gallery-fg-ab-uia.csv`, `gallery-ab-uia.log`. The window had `WS_EX_NOACTIVATE`, and the gallery's own code calls no focus API in quiet mode. The three control-channel runs above (the same state changes: page switches, theme switches, 38 commands in the first run) show 0 changes in 29 s of watching. So the cause is UI Automation on the gallery window (Slint's accesskit adapter answers `Click` and `Focus` requests: `i-slint-backend-winit/accesskit.rs`, `DeferredAccessKitAction::SetFocus` â†’ `set_focus_item`); which of the two calls does it is not isolated, and no accesskit fix was tried. The non-UIA path (`page`, `theme` over the channel) is the proof that the same actions do not take the foreground.

## Gallery: owner checks

Quiet mode switches these off, and a script must not drive them, so the owner checks them by hand. Run the gallery normally (`cargo run -p nuk-gallery`), not with `--quiet`.

1. **Tray menu.** Left-click the tray icon (notification area, maybe inside the overflow flyout): the window comes to the front. Right-click: the menu has Show, Theme â–¸ (Liquid Dark, Liquid Light and any user themes, a check mark on the current one, broken themes greyed out) and Quit. Pick Liquid Light in the Theme submenu: the window switches at once and the footer shows the apply time. Then Shell page â†’ switch "Close button hides the window to the tray" on and press the window's close button: the window hides and the process stays; left-click the icon and it comes back. Quit from the menu: the process ends and the icon goes away.
2. **Second launch comes to the front.** Leave the gallery open and put another window on top of it (or minimise it). In a terminal run `target\debug\nuk-gallery.exe --page tokens`. The first window must come to the front (and restore from minimised), switch to the Tokens page, and the Shell page must show `Last activation: ["--page", "tokens"]`. The second process must exit at once. With `--log <file>` on the first process, an `activation` line is written.
3. **File dialogs.** Shell page â†’ "Pick file", "Pick folder", "Save file", "Message". Each dialog must be modal to the gallery window: the gallery stays disabled and cannot be clicked or dragged while the dialog is open, Alt+Tab goes to the dialog, and the result (a path, `cancelled`, `ok` or `cancel`) shows under the buttons. "Save file" writes nothing.
4. **Snap layouts flyout.** Rest the pointer on the maximise button for about a second: the Windows 11 snap layouts flyout must appear under it, the button must show its hover fill, and picking a cell must snap the window (the gallery's minimum width is 500 px). Click the button: maximise; click again: restore. Hold the button down, move away and release: nothing happens.
5. **Narrator.** Start Narrator (Win+Ctrl+Enter) and Tab through the window: the title bar buttons read "Minimize, button", "Maximize, button", "Close, button"; the page list reads the page names as buttons; the theme chips read their names; the switches on the Shell page read their text and their state (on or off); the diagnostics rows of the Themes page read as text.
6. **125 % and 150 % scaling.** Settings â†’ System â†’ Display â†’ Scale. At each value start the gallery and check: the window is not clipped, the title bar buttons and the 6 px resize band work on every edge, the snap flyout still opens from the maximise button, the text on the Tokens page is sharp, and the Glass page still blurs the stripe board. With a second monitor at another scale, drag the window across and check again. `--compare --page glass` at each scale shows both themes.
7. **Autostart in Task Manager.** Shell page â†’ "Start with Windows" on. Task Manager â†’ Startup apps: `nuk-gallery` is listed and Enabled. Switch it off in the gallery: the entry is gone, and `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v nuk-gallery` says it is not found.
8. **Look.** Compare the window with `docs/design/phase-2-shots/gallery-*.png` on a light and a dark wallpaper (Mica takes its colour from the wallpaper), and with the window inactive (Mica falls back to a flat colour).

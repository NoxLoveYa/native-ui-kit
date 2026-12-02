# Phase 2 build notes

Status: December 2, 2026. This file records what the work packages found while building Phase 2 (spec: `phase-2-skeleton.md`).
WP3 (`nuk-shell`, the chrome `.slint` files, the P4 test) wrote the section below. Later work packages add their own.

Test machine for the numbers: Windows 11 Insider build 10.0.26300, one monitor 2560 x 1392 work area at 100 % scale, femtovg-wgpu on DX12.
Everything below that says "measured" was measured on it, by driving the real example window with real input (scripts in
`crates/nuk-shell/scripts/`, screenshots in `docs/design/phase-2-shots/`).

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

| `set_undecorated_shadow` | `DwmExtend…(-1)` | Mica | Corners | Shadow | Other |
|---|---|---|---|---|---|
| on | on | yes | yes | yes | client area starts 1 px lower (winit's `WM_NCCALCSIZE` hack); **DWM caption glyphs ghost through the title bar** |
| on | off | yes | yes | yes | client area starts 1 px lower |
| off | on | yes | yes | yes | **DWM caption glyphs ghost** |
| **off** | **off** | yes | yes | yes | client area = whole window. **Chosen** |

The window style is `WS_CAPTION | WS_SYSMENU | ...` in every cell, so `set_undecorated_shadow` changes nothing visible on this build.
The two switches stay as diagnostics: `NUK_CHROME_SHADOW=0|1` and `NUK_CHROME_EXTEND=0|1` override the defaults, so the matrix
can be measured again after a Slint, winit or Windows update (`scripts/look.ps1`, `scripts/ghost2.ps1`, `scripts/shadow.ps1`).
`NUK_CHROME_TRACE=1` prints when the attributes were applied.

### Deviations from the spec (each is the smallest change that keeps the §9 public API)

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
//         Rectangle { background: Theme.t.bg; }  VerticalLayout { TitleBar { title: "nuk gallery"; HorizontalLayout { … } } … }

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
let tray = ui::GalleryTray::new()?; tray.on_show(…bring_to_front…); tray.on_quit(|| { let _ = slint::quit_event_loop(); }); tray.show()?;
ui.show()?;
slint::run_event_loop_until_quit()?;                                            // exists in 1.19.1

// shell page
let a = nuk_shell::autostart::Autostart::new("nuk-gallery", &[])?; a.is_enabled()?; a.set_enabled(on)?;
slint::spawn_local(async move { let f = nuk_shell::dialogs::pick_file(ui.window(), FileOptions::default()); /* f is 'static: drop the handle before awaiting */ if let Some(p) = f.await { … } })?;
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

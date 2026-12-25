# How the kit is built

One look and one set of widgets for several desktop apps (Rust and Slint 1.19): warm neutrals, no accent colour, no
borders, Hanken Grotesk, dark and light. `docs/DESIGN.md` is the rule for every size, colour, state and key.

## Parts

| Path | What it is |
|---|---|
| `crates/nuk/ui/` | The Slint library `@nuk`: tokens, font, widgets (`parts/`), window frame and screens (`shell/`). `nuk.slint` exports all of it. |
| `crates/nuk/src/` | The Rust side: window frame, theme, reduced motion, messages. The look without a window (`look`). Feature `testing`: windows without a screen, input, pictures and a clipboard of its own. |
| `crates/nuk-build/` | One call for `build.rs` that makes `@nuk` known to the Slint compiler. |
| `crates/nuk-desktop/` | Tray icon with a menu, start with Windows, one instance. No UI toolkit, so a process without a window can use it. |
| `gallery/` | Shows every widget in every state. Its tests look at the widgets as an app has them. |
| `template/` | The smallest app. Copy it to start a new one. |
| `installer/` | A window that installs, updates and removes an app. Copy it into an app; `README.md` has the steps. |

An app compiles the `.slint` files of the kit together with its own, so each app has its own generated types. The kit
therefore never names a generated type: `nuk::glue!(MainWindow)` writes the few lines that connect them.

## What belongs in the kit

A widget is here when it means nothing about one app: no keyboard, no video, no transcript. What an app adds itself goes
in as children, as text, or as an image. A widget only one app uses stays in that app until a second one needs it.

- The kit has no enum of screens. An app has its own, and tells the bar the names of its places.
- Pictures on cards belong to a `group`, a string the app chooses. The kit tells the app size and visibility through
  the global `Covers`; the app draws.
- The kit picks no renderer. An app turns on `renderer-software` or another one of Slint in its own `Cargo.toml`
  (`cargo build -p nuk` on its own therefore fails). `install_backend_with` lets it ask the backend for more, such as wgpu.

## The contract between Slint and Rust

Rust reaches the kit only through these globals. The main `.slint` file of an app exports them; `Texts` only when Rust
sets the words. The tests of `crates/nuk/tests/kit` (feature `testing`) hold the contract.

| Global | For Rust |
|---|---|
| `Tokens` | `dark`, `reduced-motion` |
| `Frame` | `custom` (the app draws its frame), callbacks `drag`, `menu(x, y)`, `resize(ResizeEdge)`, `minimise`, `toggle-maximise`, `close` |
| `Shell` | `toast-open`, `toast-text`, `toast-action`, `toast-error`, callback `toast-clicked`; `undo-text` and `close-text` (read), `wheels` (counted up at every turn of the wheel); for the app: callbacks `back`, `escape`, `save`, `veiled(bool)`, `theme-changed` |
| `Texts` | For the app: the fixed words, when it sets them from Rust |
| `CardMenu`, `Covers` | For the app, not for the kit's Rust |

```rust
slint::include_modules!();
nuk::glue!(MainWindow);

fn main() -> Result<(), slint::PlatformError> {
    nuk::install_backend();              // before the first window
    let window = MainWindow::new()?;
    let kit = nuk::attach(&window);      // frame, theme, reduced motion, messages
    kit.toast("Saved");
    window.run()
}
```

`README.md` has the lines of `Cargo.toml`, `build.rs` and the main `.slint` file. An app with a `Frame`, `Shell` or
`Tokens` type of its own puts the first two lines in a module of their own.

## The look without a window

For what an app draws with its own renderer, such as a floating overlay: `nuk::look` holds the colours (`DARK`,
`LIGHT`), the sizes, weights and motion values that do not depend on the window size, the font file and the icon paths;
`nuk::system_dark()` and `nuk::system_reduced_motion()` say what the system wants. None of it needs a window, but the
crate still builds Slint, so the app turns on a renderer like any other.

`crates/nuk/build/look.rs` writes these constants from `tokens.slint` and `parts/icon.slint`, so a new token or icon is
there after the next build. A line it cannot read stops the build. A token that depends on the window size goes into its
list `LEFT_OUT`.

## The `Kit`

`attach` follows the theme of the system until `set_theme`. It takes the one winit event hook of the window.

| Method | What it does |
|---|---|
| `set_theme(Theme)` | `System`, `Light` or `Dark`. |
| `reduced_motion()` | The system asks for no animation. |
| `on_visible(f)` | `f(false)` when the window is minimised, `f(true)` when it is restored. Hiding it is not told. |
| `on_window_event(f)` | Every winit event of the window. |
| `toast`, `toast_with`, `toast_undo`, `drop_undo` | A short message, with a button, with "Undo". |
| `error`, `dismiss_error` | What went wrong, for a while. |
| `show_lasting`, `end_lasting` | An error that stays until it is closed or ended. |

## The installer

Inno Setup does the work, the window shows it. `app.iss` says everything about the app, and both read it: Inno Setup as a
part of the script, `build.rs` as constants for the window.

- **One program, two uses.** `build.ps1` builds the window once. Without a package it is `{app}\uninstall.exe`. The setup is the
  same exe with the package of Inno Setup added as a resource, so a signature made after that covers both.
- **What happens** goes one way: `window.iss` adds lines to a file the window made for it (`step copy`, `progress 420`,
  `held C:\...`), and `src/engine.rs` reads them until Inno Setup ends. The exit code says whether an installation worked, the
  uninstall entry whether a removal did. No pipe and no window message: whatever happens to the window, Inno Setup goes on to
  the end.
- **The package** is written to a new folder in the temporary folder with a random name, which only the user and the system
  may open, and is deleted after the run.
- **Removal** can't run from the folder that is to go, so `uninstall.exe` starts a copy of itself from the temporary folder.
  Windows deletes no program that runs. The copy therefore passes the handle that deletes it to a program of Windows that ends
  two seconds later. The uninstaller of Inno Setup leaves a copy of itself in its temporary folder, so it gets the folder above
  for that.
- **Libraries** come from System32 only, also those the loader brings in before `main` (`/DEPENDENTLOADFLAG:0x800` in `build.rs`):
  a setup runs from the folder of downloads, where anything may lie beside it. The C runtime is linked in. The one exception is
  the common controls of version 6, which `setup.manifest` asks for: Windows takes them from its own `WinSxS`.
- **The icon** is loaded with `LoadIconWithScaleDown`: a size the `.ico` has no frame of is scaled down from its largest one.
- **The icons Windows keeps** of the installed app are dropped at the end of an installation and of a removal
  (`ChangesAssociations` in `setup.iss`, which sends `SHCNE_ASSOCCHANGED`): after an update with a new icon Windows may
  otherwise go on to show the old one at 64 px and more.
- `src/window.rs` decides what the buttons and keys do and `src/words.rs` what is said. The tests of both need no screen;
  `test.ps1` does the real thing.

## Known limits

- The system menu of the window and the tray menu stay light in dark mode. winit and `tray-icon` do not theme them,
  and Windows offers only undocumented calls for it.

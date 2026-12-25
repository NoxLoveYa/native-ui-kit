# native-ui-kit

One look and one set of widgets for desktop apps in Rust and [Slint](https://slint.dev) 1.19: warm neutrals, no accent
colour, dark and light. It comes with the window frame, the theme, short messages, a tray icon, start with Windows and
one instance per Windows session. It is built and tried on Windows.

![A screen about one picture, dark](docs/images/stage-dark.png)
![A page of pictures, light](docs/images/page-light.png)
![The widgets, dark](docs/images/widgets-dark.png)

`docs/DESIGN.md` is the rule for every size, colour, state and key. `docs/ARCHITECTURE.md` says how the kit is built.

Version 1 was another design. It stays at the tag `v0.1.0`.

## Start an app

You need Rust 1.95 or newer. Copy the folder `template/`. It is a window with a settings page (theme, start with Windows), a tray icon with "Open"
and "Quit", and one instance: a second start brings the first to the front. Closing the window hides it in the tray;
"Quit" ends the app. The settings are not saved, except "Start with Windows", which Windows keeps.

Then change three lines of its `Cargo.toml`:

```toml
nuk = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.5.1" }
nuk-desktop = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.5.1" }
nuk-build = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.5.1" }
```

The name and the id of the app are two constants at the top of `src/main.rs`. Give the package a name of its own in
`Cargo.toml`.

## Add the kit to an app

```toml
[dependencies]
nuk = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.5.1" }
# The kit picks no renderer: the app turns one on. With Slint's default features it would draw with FemtoVG.
slint = { version = "1.19", default-features = false, features = ["std", "compat-1-2", "renderer-software"] }

[build-dependencies]
nuk-build = { git = "https://github.com/NoxLoveYa/native-ui-kit", tag = "v2.5.1" }
```

`build.rs`:

```rust
fn main() {
    nuk_build::compile("ui/main.slint");
}
```

`ui/main.slint` imports from `@nuk/nuk.slint` and exports the globals the Rust side uses:

```slint
import { AppWindow, Frame, Shell, Tokens } from "@nuk/nuk.slint";

export { Frame, Shell, Tokens }

export component MainWindow inherits AppWindow { }
```

Rust can't set a property the window inherits, such as `notices`: `MainWindow` declares its own
`in property <[Notice]>` and binds `notices` to it.

`src/main.rs`:

```rust
slint::include_modules!();
nuk::glue!(MainWindow);

fn main() -> Result<(), slint::PlatformError> {
    nuk::install_backend(); // before the first window
    let window = MainWindow::new()?;
    let kit = nuk::attach(&window);
    kit.toast("Saved");
    window.run()
}
```

An app that shows wgpu textures of its own turns on `renderer-femtovg-wgpu` and `unstable-wgpu-30` of `slint` (pinned to
`~1.19`) and starts with `nuk::install_backend_with(|selector| selector.require_wgpu_30(WGPUConfiguration::default()))`.
It returns false without a GPU; `install_backend` can still follow. Nothing is drawn while other windows cover this one.

An app with a `Frame`, `Shell` or `Tokens` type of its own puts `include_modules!` and `glue!` in a module of their own:

```rust
mod ui {
    slint::include_modules!();
    nuk::glue!(MainWindow);
}
use slint::ComponentHandle; // for `window.run()`
use ui::MainWindow;
```

An app that compiles its `.slint` files with options of its own takes `@nuk` from `nuk_build::library_paths()`.

The fixed English words of the kit ("Undo", "Close", "{} chosen" and the rest) are the global `Texts`. An app in
another language exports it and sets them at the start:

```rust
let texts = window.global::<Texts>();
texts.set_undo("Annuler".into());
```

For tests without a screen, add `nuk` with the feature `testing` to `[dev-dependencies]`: `nuk::testing` has windows,
input, pictures and a clipboard of its own.

For what an app draws itself, without a window, `nuk::look` has the colours, sizes, font and icons of the kit.

## An installer

`installer/` is a setup made of the kit: a small window that installs, updates and removes an app, with
[Inno Setup 6](https://jrsoftware.org/isdl.php) at work behind it. It installs for one user, without administrator
rights, on 64-bit Windows from version 1809. One file, `Lumen-Setup-1.4.0.exe`, holds the window and the package.

```
installer\build.ps1        # the sample app "Lumen", into target\setup
installer\test.ps1         # installs, updates and removes a test app for real, on a desktop of its own
```

For an app of your own:

1. Copy the folder and add it to `members` of your workspace. In its `Cargo.toml` give the package a name, and turn the
   three lines with `workspace = true` into git dependencies as above. Delete `sample/` and `examples/`, with the line of
   `png` in `Cargo.toml`.
2. Fill in `app.iss`: names, version, icon (an `.ico` that exists before the build), folders, up to two switches and the
   sentences of the app. The window reads the same file, so nothing is said twice. Never change `AppId` later. For an app
   that is out already, take the `AppId` it has: the new setup then updates it. A GUID in braces, as the wizard of Inno
   Setup makes it, is written here with one brace on each side (the wizard's script doubles the first). The `AppId` is
   also the AppUserModelID of the shortcuts, except one with a brace: those shortcuts get none, which suits an app that
   sets none on its windows. `setup.iss` says what to do for one that does. An `AppId` has at most 57 characters.
3. `setup.iss` is a plain script of Inno Setup. Add what else the app needs: a task for each switch, registry entries, code of
   its own. Keep the last line, `#include "window.iss"`, which does the rest: it closes the running app, stops before anything
   is changed when a file is in use, tells the window how far it is, and makes "Uninstall" in Windows open the window.
4. The app needs an argument that ends the running one and may take a while (`QuitArgument`). Without one, people are asked
   to close it.
5. `build.ps1 -Stage <folder with exactly the files to install>`, and `-Version`, `-Icon`, `-Out` or `-Sign` when you need them.
   A warning of Inno Setup ends the build. Give the icon frames up to 256 px: the window scales one down to the size the
   screen needs, and can only make a picture larger than every frame soft.

What setup leaves alone:

- A folder below the folder of the app that has become a junction or a symbolic link is unlinked before an installation,
  an update or a removal touches a file: the link goes, what is behind it stays. Where the link can't be removed, a file
  stands there or Windows won't say what does, setup changes nothing and says why. Only the folders of the version that is
  installed or removed are looked at. `build.ps1` passes them as `/DFolders`; `setup.iss` and `window.iss` stop the
  compilation without it.
- The folder of the app itself may be a link. Inno Setup's RedirectionGuard, which is on, follows only a junction that an
  administrator made: with one made without admin rights, setup stops on recent Windows.
- A shortcut with the app's name, in the Start menu or on the desktop, is replaced or removed only if it leads to this
  installation.
- "Delete my data" deletes the whole data folder, but nothing behind a link. A data folder that is a link, or that can't
  be looked at, stays, and the window says so.

**A copy of 2.5.1 or older** takes these fixes like this. Take `build.ps1` and `src/icon.rs` again, add
`"Win32_UI_Controls"` to the features of `windows-sys` in `Cargo.toml`, and take the `<dependency>` of `setup.manifest`
(without it the program does not start). In your `setup.iss` take over the line `#define ShortcutId` and write
`"{#ShortcutId}"` where `[Icons]` has `"{#AppId}"`. Add `ChangesAssociations=yes` to its `[Setup]`, so that a new
icon shows at every size after an update. From `build.rs` take the check of the length of `AppId`, and from
`src/tests.rs` the test `the_icon_is_scaled_down_well`. Take `test.ps1` again if you kept it as it was.

**A copy of 2.5.0 or older** takes the fixes above too, and these like this. Take `window.iss`, `build.ps1`, `src/engine.rs` and
`src/installed.rs` again (or merge them, where you changed them), and add `"Win32_System_Threading"` to the features of
`windows-sys` in `Cargo.toml`. In your `setup.iss` add `|| !Defined(Folders)` to the check at the top, take over its
`[Code]` section, and give the desktop line of `[InstallDelete]` its `Check: IsOurShortcut(...)` and both lines of
`[Icons]` their `Check: IsShortcutFree(...)` and `Flags: uninsneveruninstall`, with your own folder constants if you
changed them. A script of your own that calls ISCC passes `/DFolders` as `build.ps1` does. One thing stays for PCs that
installed with the older setup: Inno Setup noted then that both shortcuts are deleted by name, so removing the app there
still deletes a shortcut of that name, wherever it leads.

In the code of `setup.iss`, `SayWhy('...')` before a failure of your own is the sentence the window shows, and
`DeletesData := False` in an uninstall event keeps the data. The other sentences of the window are in `src/words.rs`.

Scripts and winget run the setup without a window:

| Argument | What it does |
|---|---|
| `/SILENT` (also `/VERYSILENT`) | No window. It returns when it is done. |
| `/TASKS=a,b` | The switches that are on, by the name of their task. Without it they stay as they were. |
| `/REMOVE` | Removes the app. Its data stays. |
| `/DELETEDATA` | With `/REMOVE`: the data goes too. |
| `/LOG=file` | Writes a log. Without it there is one only after a failure, in the temporary folder. |

It returns 0 when it is done, 1 when it failed, 2 for an argument it does not know, 3 when the window for this app is open, and
4 when the app is removed but some of its data is still there. `uninstall.exe` in the folder of the app hands over to a copy
of itself and returns at once; scripts take `QuietUninstallString` from the uninstall entry (`unins000.exe /VERYSILENT`, with
`/DELETEDATA` when the data is to go).

## Crates

| Crate | What it is |
|---|---|
| `nuk` | The widgets (`.slint`) and their Rust side: window frame, theme, reduced motion, messages, the look without a window. |
| `nuk-build` | One call for `build.rs` that makes `@nuk` known to the Slint compiler. |
| `nuk-desktop` | Tray icon with a menu, start with Windows, one instance. No UI toolkit. |

`gallery/`, `template/` and `installer/` are apps of this repository, not libraries.

## Widgets

| Kind | Names |
|---|---|
| Window and screens | `AppWindow`, `SmallWindow`, `Notice`, `Bar`, `Head`, `StageScreen`, `Side`, `SideGroup`, `Dock`, `PageScreen`, `FilterRow`, `PageBody`, `Columns` |
| Text and icons | `Words`, `Soft`, `Label`, `H1`, `H2`, `H3`, `GroupTitle`, `Link`, `Icon`, `Icons` |
| Controls | `Button`, `Choice`, `Segments`, `Chip`, `Chips`, `ToggleChips`, `Switch`, `Slider`, `SliderRow`, `Field`, `Search`, `MenuButton`, `Menu` |
| Text, secrets and keys | `TextBox`, `ReadText`, `SecretField`, `KeyCap`, `KeyField` |
| Lists and choices | `ListView`, `ListRow`, `ListLook`, `PickList`, `PickButton`, `Pick`, `ChoiceCards`, `ChoiceCard`, `ColourField` |
| Settings | `SettingGroup`, `SettingRow` |
| Cards | `Card`, `LargeCard`, `GroupCard`, `CardGrid`, `Picture`, `PictureRing`, `Badge`, `CardMenu`, `MenuArea`, `Covers` |
| State and messages | `Progress`, `Mark`, `MarkRow`, `MarkPill`, `Band`, `Empty`, `Toast`, `Dialog` |
| For controls of an app | `Control`, `Ground`, `ScrollArea`, `FocusMode`, `FocusRing`, `KeyScope`, `FieldScope`, `OnOpened`, `TipCard` |
| Values | `Tokens`, `Curve`, `Texts` |

## Gallery and tests

```
cargo run -p gallery       # every widget, and one screen of each kind
cargo test --workspace --all-features    # no window opens
cargo test -p nuk-desktop -- --ignored    # puts an icon in the tray for a moment
cargo run -p nuk-desktop --example tray   # the tray, to check by hand
```

The tests draw the screens into `target/tmp/shots`. The tests of `nuk` itself need its feature `testing`: the whole
workspace has it (the gallery turns it on), but `cargo test -p nuk` alone skips them without saying so. Add
`--all-features`.

`cargo build -p nuk` on its own fails, because no renderer is turned on. Build the workspace, or an app.

## Windows only

- The own window frame. Elsewhere the native frame stays.
- Following the system theme before the window exists, and reduced motion.
- All of `nuk-desktop`: elsewhere its calls return "unsupported".

Nothing is tried on other systems.

Known limit: the menu Windows opens for the window (right click on the bar) and the tray menu stay light, also in
dark mode.

## Licences

The kit is MIT OR Apache-2.0, at your choice (`LICENSE-MIT`, `LICENSE-APACHE`).

The font, Hanken Grotesk, is under the SIL Open Font License 1.1. Its text is in `crates/nuk/ui/fonts/OFL.txt`.

The kit uses Slint and does not choose a licence of Slint for you. An app must take one of these:

- GPL-3.0.
- The Slint Royalty-free License 2.0, for desktop, mobile and web apps, not embedded systems. It asks you to show
  Slint's `AboutSlint` widget in the app, or its badge on the public page where the app is downloaded.
- The paid Slint Software License.

Their texts come with Slint: <https://github.com/slint-ui/slint/tree/master/LICENSES>.

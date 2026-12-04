# {{display_name}}

{{description}}. A Windows 11 app on Rust, Slint 1.19.1 and [native-ui-kit](https://github.com/NoxLoveYa/native-ui-kit) (the `nuk` crates): frameless window with Mica, title bar, theme store with live theme files, theme picker{% if theme_editor %}, theme editor{% endif %}{% if tray %}, tray icon{% endif %}{% if autostart %}, "Start with Windows"{% endif %}{% if single_instance %}, single instance{% endif %}.

Windows 11 only. Rust 1.100.1 (`rust-toolchain.toml`; rustup installs it on the first build).

## Build and run

```text
cargo run                      debug build
cargo build --release          optimized, windowed (no console)
cargo test                     headless tests: contrast of the brand themes, the token files, the settings, the arguments
```

The build puts the icon (`assets/app.ico`) and the version info (`[package]` and `[package.metadata.winresource]` of `Cargo.toml`) into the exe with `rc.exe` of the **Windows 10/11 SDK**. If the SDK is missing the build stops with a message that says so. Install it with the Visual Studio Installer ("Windows 11 SDK") or `winget install Microsoft.WindowsSDK.10.0.26100`.

## Where things are

| Path | What |
|---|---|
| `ui/app.slint` | the window: the unified title bar and its toolbar, the sidebar, the pages, the licenses sheet, the toast |
| `ui/pages/home.slint` | **the page to replace** |
| `ui/pages/settings.slint` | Settings, in panes chosen in the toolbar: {% if autostart or tray %}General (startup{% if tray %} and tray{% endif %}), {% endif %}Appearance (theme, window material{% if dialogs %}, import{% endif %}), About |
{%- if theme_editor %}
| `ui/pages/themes.slint` | the theme editor page (reached from Settings) |
{%- endif %}
| `ui/state.slint` | `AppState`: what Rust and the pages say to each other |
| `ui/widgets/hero-card.slint` | an app-owned widget built on kit parts (`@app/widgets/hero-card.slint`) |
| `ui/app-tokens.slint`, `themes/app-*.json` | the app's own theme tokens (`AppTheme`) and their defaults |
| `themes/brand-*.json` | the app's two themes, `{{project-name}}-dark` and `{{project-name}}-light`: the kit's Liquid themes with this accent |
| `src/main.rs` | arguments, startup order, event loop, tests |
| `src/app.rs`, `src/settings.rs` | app state; `settings.json` (including the pane Settings was left on); the settings page wiring |
| `src/meta.rs` | the identity you gave the template |
{%- if tray %}
| `src/tray.rs`, `ui/tray.slint` | the tray icon |
{%- endif %}
| `assets/app.ico`, `ui/assets/app.png`{% if tray %}, `ui/assets/tray.png`{% endif %} | the icons: **replace them** with yours ({% if tray %}the tray icon must read at 16 px; {% endif %}`app.ico` should hold 16, 32, 48 and 256 px) |

Add a page: a file in `ui/pages/`, an import and an `if AppState.page == "<id>": <Page> { }` line in `ui/app.slint`, an item in its `nav-items` (the sidebar), and the id in `known_page` of `src/app.rs`. A page that belongs to another one, like the theme editor inside Settings, has no sidebar item and keeps its parent selected (`page-wanted` in `ui/app.slint`). Put a page's toolbar buttons in the `TitleBar` slot of `ui/app.slint`, next to the ones of Home and Settings.

Add an app widget: a file in `ui/widgets/`, imported as `@app/widgets/<file>.slint` (the `ui/` folder is the `@app` library). Widgets read only `Theme.t.*` and their own `AppTheme.t.*`, and draw no rims, tints or blur of their own: the glass is the kit's.

Every window sets `default-font-family: Theme.t.font.family`: it is the font the kit bundles (JetBrains Mono). A window without it falls back to the system font.

## Themes

The two themes of this app and the kit's Liquid Dark and Liquid Light are in the picker. Users add themes by dropping a `.json` file into `%APPDATA%\{{app_id}}\themes\` (Settings > Appearance > Open Folder); the app lists it at once and applies edits of the selected file live. A dropped file is listed, not selected.{% if theme_editor %} Settings > Appearance > Edit Themes… opens the editor.{% endif %}

The app follows three Windows settings while it runs, with no restart (`nuk_shell::appearance::follow_system_appearance` in `src/main.rs`): Transparency effects off makes the glass and the window material opaque, Animation effects off stops all motion, and Accessibility > Text size scales the content text (not the chrome).

## Settings and data

`%APPDATA%\{{app_id}}\settings.json` (close button, window material, the Settings pane that was open last), `%APPDATA%\{{app_id}}\nuk\theme.json` (the selected theme, kept by the kit), `%APPDATA%\{{app_id}}\themes\`.
{%- if autostart %}

"Start with Windows" writes the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `{{display_name}}`{% if tray %} with `--background`: the app starts hidden in the tray{% endif %}. Task Manager's Startup apps page can switch it off; the setting follows.
{%- endif %}

## native-ui-kit: git or a local checkout

This app was generated with `kit_source = {{kit_source}}`.
{%- if kit_source == "git" %}

`Cargo.toml` takes the three kit crates from `{{kit_git}}` at the tag `{{kit_tag}}`. `Cargo.lock` records the commit. To build against a local kit checkout while you work on both, copy `.cargo/config.toml.example` to `.cargo/config.toml` and fix the path (the copy is git-ignored).
{%- else %}

`Cargo.toml` takes the three kit crates from `{{kit_path}}` (path dependencies). To use a released kit instead, replace the three lines with `{ git = "{{kit_git}}", tag = "{{kit_tag}}", … }` and keep the feature lists. `.cargo/config.toml.example` shows the `[patch]` route for a git dependency. `slint-project.json` points the Slint language server at the kit's `.slint` files (git-ignored).
{%- endif %}

The `slint` version is pinned (`=1.19.1`) to the kit's: keep them equal. To build with exactly the dependency versions the kit was tested with, copy the `Cargo.lock` of the kit tag.

## Test hooks

`cargo build --features test-control` adds the focus-safe hooks that native-ui-kit uses to test its own gallery, for scripted runs on a machine that is in use (the owner may be in a fullscreen game):

- `--quiet` (or `NUK_QUIET=1`): the window is created inactive, without a taskbar button, on the second monitor (the bottom-right corner of the primary when there is only one), shown without activation; no tray icon, a second launch and the tray only write a log line, no dialogs, no Explorer.
- `--control stdin`, with the literal `--quiet`: one command per line on stdin, one JSON result line per command in the `--log` file. The commands are in `src/control.rs`. The channel calls no focus API, moves no cursor, sends no input. It can write the Run key and PNG files to any path, which is why a normal build does not have it: **never ship a `test-control` build.**
- `--log <file>`, `--app-id <id>` (an isolated single-instance name, `%APPDATA%` folder and autostart value), `--themes-dir <dir>` (nothing is saved), `--theme <id>`, `--quiet-tray` (create the tray icon in a quiet run).

Drive such a run from a script, never with UI Automation (it can take the foreground).

## Licence
{%- if license == "gpl-3.0" %}

© {{year}} {{publisher}}. GNU General Public License, version 3 or later (`LICENSE`). This app uses Slint under the GNU GPL v3, native-ui-kit (MIT OR Apache-2.0) and the JetBrains Mono font (OFL 1.1); Settings > About > Third-Party Licenses… shows the notices. Keep them with any binary you distribute.

**If this app is ever not GPL:** Slint's royalty-free licence (Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0) then applies instead, and it requires the `AboutSlint` widget in an About screen of the app. Generate the template with `license = slint-royalty-free` to see how `ui/widgets/slint-credit.slint` does that.
{%- else %}

© {{year}} {{publisher}}. Closed source: this app uses Slint under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0, native-ui-kit (MIT OR Apache-2.0) and the JetBrains Mono font (OFL 1.1). No licence for the app itself is generated: add your own.

The Slint licence requires (condition 2a) that the `AboutSlint` widget is shown in an "About" screen or dialog that the user reaches from the app's top level menu. Here that is the About pane of Settings (`ui/widgets/slint-credit.slint`): **do not remove it**. The notices of the font and the kit are in Settings > About > Third-Party Licenses…; ship them with the binary.
{%- endif %}

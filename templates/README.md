# Templates

## `app/`: a new native-ui-kit app

A [cargo-generate](https://cargo-generate.github.io/cargo-generate/) template. It starts a Rust + Slint 1.19.1 Windows 11 app with the unified title bar (sidebar header, toolbar, caption buttons) and Mica chrome, a sidebar of pages, the tray, the "Start with Windows" toggle, single instance, a Settings page in three panes, the theme picker, the theme editor, live theme files and the window material already wired. Spec: `docs/design/phase-5-app-template.md` (the v2 layout: `docs/design/phase-hig-redesign.md` section 8); build notes: `docs/design/phase-5-notes-wp2.md`, `docs/design/phase-hig-notes-wp6.md`.

Install the tool once (about 6 minutes; it needs no system library):

```text
cargo install cargo-generate --locked --version 0.26.0
```

### Use it

From git (the app takes the kit as a git dependency pinned by tag):

```text
cargo generate --git https://github.com/NoxLoveYa/native-ui-kit --tag v0.1.0 templates/app --name my-app
```

From a local checkout of this repository (`<repo>` is its path; `kit_path` takes forward slashes):

```text
cargo generate --path <repo>\templates\app --name my-app --define kit_source=path --define kit_path=<repo with forward slashes>
```

cargo-generate prompts for every placeholder that has no `--define`. Non-interactive: add `--silent` (it needs `--name`) and a `--define` for every placeholder you want to change from its default. Add `--no-workspace` when the destination is inside another Cargo workspace (cargo-generate would add the new crate to its members; the generated app is its own workspace root).

Then `cd my-app` and `cargo run`. No file needs a hand edit before the first run. The build needs the Windows SDK's `rc.exe` (the icon and version info of the exe); the build says so when it is missing.

### Placeholders

`project-name` is cargo-generate's own (`--name`): kebab-case, becomes the package name, the exe name and the stem of the app's built-in theme ids (`<name>-dark`, `<name>-light`). `pre.rhai` rejects names that start with a non-letter, are longer than 40 characters, or are `nuk`, `nuk-shell`, `nuk-build` or `slint`.

| Name | Default | Allowed | Used in |
|---|---|---|---|
| `display_name` | `My App` | `^[A-Za-z0-9][A-Za-z0-9 ._+&'()-]{0,63}$` | window title, tray tooltip, About, README, theme names, the exe's product name and Task Manager name |
| `app_id` | `dev.example.my-app` | `^[A-Za-z0-9._-]{1,64}$` | single instance, `%APPDATA%\<app_id>\`, theme folder |
| `publisher` | empty | `^[A-Za-z0-9 ._+&'(),-]{0,64}$` | About, README, the exe's company and copyright |
| `description` | `A native Windows 11 app built on native-ui-kit` | one line | `Cargo.toml`, the exe's comments, the README |
| `version` | `0.1.0` | `^[0-9]+\.[0-9]+\.[0-9]+$` | `Cargo.toml`, the exe's file and product version, About |
| `accent` | `#2ee6d6` | `#rrggbb` | the dark theme's accent, soft accent and focus colour; the app tokens |
| `accent_light` | `#077066` | `#rrggbb` | the same for the light theme |
| `license` | `gpl-3.0` | `gpl-3.0`, `slint-royalty-free` | see "Licence choice" |
| `tray` | `true` | bool | tray icon, the "Keep running in the tray" row, `--background` |
| `autostart` | `true` | bool | "Start with Windows" row and registry code |
| `single_instance` | `true` | bool | one instance per user; a second launch shows the first |
| `dialogs` | `false` | bool | file dialogs (`rfd`); the "Import…" button and the startup error box |
| `theme_editor` | `true` | bool | the editor page (about 4.7 MB of executable) |
| `kit_source` | `git` | `git`, `path` | how `Cargo.toml` reaches the kit |
| `kit_git` | `https://github.com/NoxLoveYa/native-ui-kit` | `https://…` | the git dependency, `.cargo/config.toml.example` |
| `kit_tag` | `v0.1.0` | `vX.Y.Z` | the git dependency |
| `kit_path` | a path on the maintainer's machine: always pass your own | no quote, no backslash | asked only for `kit_source = path` |

`year` is set by `pre.rhai` from the date.

A service that is off leaves no code, no Cargo feature and no `.slint` file behind. The theme editor off also leaves out `nuk/theme-edit`.

### Licence choice

- `gpl-3.0` (default): the app is GPL-3.0-or-later. `LICENSE` holds the GNU GPL v3 text; the About pane of Settings carries the three GPL lines and "Built with Slint 1.19.1 (GPLv3)".
- `slint-royalty-free`: for a closed-source app under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0. No `LICENSE` is written and no `license` key goes into `Cargo.toml`. The About pane shows Slint's `AboutSlint` widget (`ui/widgets/slint-credit.slint`), as condition 2(a) of that licence requires. Condition 2(b), the "Made with Slint" badge on a public web page, is the alternative to 2(a); an in-app static badge is neither.

### Regenerating a sample (what the proof does)

```text
cargo generate --path templates\app --silent --vcs none --no-workspace --destination target\template-check --name tpl-full --define display_name="Template Full" ...
```

Samples go to `target\template-check\` (git-ignored). `docs/design/phase-5-notes-wp2.md` has the exact commands.

### Files of the template

`templates/app/` has no `Cargo.toml` (only `Cargo.toml.liquid`), so neither Cargo nor rust-analyzer treats it as a crate of this workspace. Only the files listed under `include` in `cargo-generate.toml` go through Liquid; every other file is copied byte for byte (the PNGs, the ICO, `LICENSE`, `tray.rs`, the pages).


### v1 → v2

The kit's HIG redesign (`docs/design/phase-hig-redesign.md`, migration M6) changed the template. **A generated app is not updated in place**: an app made from the v1 template keeps working against the v1 kit; to move it to v2 take the kit with the HIG tokens (`schema-version: 2`, the old theme files still load) and change these six files, or generate a new app and move your pages over. What changed in them:

| File | v1 | v2 |
|---|---|---|
| `ui/app.slint` | title bar with a Settings button; the page below it | the unified title bar (the sidebar header, the page title, a toolbar per page, the caption buttons restyled on the right), a docked `Sidebar` of pages (Home; "App": Settings) that hides under 760 px and opens as an overlay from the toolbar's toggle, the page, the licenses `Sheet`, the toast. Window minimum 560 × 400. Escape leaves the theme editor. |
| `ui/state.slint` | `page`, the settings values | gains `settings-pane` (General, Appearance or About), `notices-open` (the licenses Sheet) and the callback `pane-changed` |
| `ui/pages/home.slint` | a title, the HeroCard, two buttons | a Large Title, a `FormSection` ("Getting Started": a `LinkRow` to Settings and a row with a "Show Toast" button), the HeroCard |
| `ui/pages/settings.slint` | one scrolling page of three `Card`s | three panes as `FormSection`s of `FormRow`s: General (Startup), Appearance (Theme, Theme Files), About (icon, name, version, licence, "Third-Party Licenses…" opening a `Sheet`). The panes are chosen by a segmented picker in the toolbar, and the toolbar's title names the pane. |
| `src/settings.rs` | `settings.json`: `close-to-tray`, `window-material` | gains `last-pane`: Settings reopens on the pane that was open last (`version` stays 1; a file without the key reads General, or Appearance in a build without the General pane) |
| `src/app.rs` | `show_page`, `refresh` | gains `pane()` and `set_pane()`, and `refresh` writes `AppState.settings-pane` |

Also touched: `ui/pages/themes.slint` (only the editor: Back and the title moved into the toolbar), `ui/widgets/slint-credit.slint` (centred), `src/control.rs` and `src/main.rs` (the `pane` and `notices` commands and the extended T3 settings test), the generated README, and every button, row and pane title now in Title Case ("Open Folder", "Import…", "Show Problems", "Edit Themes…", "Third-Party Licenses…"; the kit's own strings are `@tr`, so an app can translate or change them). `ui/app-tokens.slint`, `themes/*.json` and the HeroCard are unchanged: the app's theme files are schema 1 and load through the kit's compatibility layer (one info line in the log); save them from the theme editor to write schema 2.

The proof (`templates/scripts/check-template.ps1`) writes the pictures of both themes to `docs/design/phase-hig-shots/template-*`. The glass stays on the content layer (cards, buttons, the HeroCard), as the owner decided.

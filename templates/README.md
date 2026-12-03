# Templates

## `app/`: a new native-ui-kit app

A [cargo-generate](https://cargo-generate.github.io/cargo-generate/) template. It starts a Rust + Slint 1.19.1 Windows 11 app with the title bar and Mica chrome, the tray, the "Start with Windows" toggle, single instance, a settings page, the theme picker, the theme editor, live theme files and the window material already wired. Spec: `docs/design/phase-5-app-template.md`; build notes: `docs/design/phase-5-notes-wp2.md`.

Install the tool once (about 6 minutes; it needs no system library):

```text
cargo install cargo-generate --locked --version 0.26.0
```

### Use it

From a local checkout of this repository (what works today: the repository has no remote yet):

```text
cargo generate --path <repo>\templates\app --name my-app --define kit_source=path --define kit_path=<repo>
```

From git, once the repository is pushed and tagged (the app then takes the kit as a git dependency pinned by tag):

```text
cargo generate --git https://github.com/NoxLoveYa/native-ui-kit --tag v0.1.0 templates/app --name my-app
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
| `tray` | `true` | bool | tray icon, close-to-tray row, `--background` |
| `autostart` | `true` | bool | "Start with Windows" row and registry code |
| `single_instance` | `true` | bool | one instance per user; a second launch shows the first |
| `dialogs` | `false` | bool | file dialogs (`rfd`); the "Import theme file…" button and the startup error box |
| `theme_editor` | `true` | bool | the editor page (about 4.7 MB of executable) |
| `kit_source` | `git` | `git`, `path` | how `Cargo.toml` reaches the kit |
| `kit_git` | `https://github.com/NoxLoveYa/native-ui-kit` | `https://…` | the git dependency, `.cargo/config.toml.example` |
| `kit_tag` | `v0.1.0` | `vX.Y.Z` | the git dependency |
| `kit_path` | `<repo>` | no quote, no backslash | asked only for `kit_source = path` |

`year` is set by `pre.rhai` from the date.

A service that is off leaves no code, no Cargo feature and no `.slint` file behind. The theme editor off also leaves out `nuk/theme-edit`.

### Licence choice

- `gpl-3.0` (default): the app is GPL-3.0-or-later. `LICENSE` holds the GNU GPL v3 text; the About card carries the three GPL lines and "Built with Slint 1.19.1 (GPLv3)".
- `slint-royalty-free`: for a closed-source app under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0. No `LICENSE` is written and no `license` key goes into `Cargo.toml`. The About card shows Slint's `AboutSlint` widget (`ui/widgets/slint-credit.slint`), as condition 2(a) of that licence requires. Condition 2(b), the "Made with Slint" badge on a public web page, is the alternative to 2(a); an in-app static badge is neither.

### Regenerating a sample (what the proof does)

```text
cargo generate --path templates\app --silent --vcs none --no-workspace --destination target\template-check --name tpl-full --define display_name="Template Full" ...
```

Samples go to `target\template-check\` (git-ignored). `docs/design/phase-5-notes-wp2.md` has the exact commands.

### Files of the template

`templates/app/` has no `Cargo.toml` (only `Cargo.toml.liquid`), so neither Cargo nor rust-analyzer treats it as a crate of this workspace. Only the files listed under `include` in `cargo-generate.toml` go through Liquid; every other file is copied byte for byte (the PNGs, the ICO, `LICENSE`, `tray.rs`, the pages).

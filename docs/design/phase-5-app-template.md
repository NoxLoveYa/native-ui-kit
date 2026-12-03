# Phase 5: the app template (build spec)

Status: design, December 3, 2026. Nothing here is built. A dev builds Phase 5 from this file, in the work packages of section 12.

Inputs:

- `<workspace>\native-ui-kit-design\DESIGN.md` §3 (load only what you use, release profile, `panic = "unwind"`), §4 (repository layout, how an app uses the kit, extension without forking, git tags and the `[patch]` route), §7 (the migration order: Better-Mic first).
- `docs\design\phase-2-skeleton.md` §5 (`ThemeStore`), §6 (`nuk::glue!`), §9 (`nuk-shell`: tray, autostart, single instance, chrome, dialogs) and `phase-2-skeleton-notes.md` ("What WP4 calls", "Gallery: quiet mode", "Test channel: `--control stdin`").
- `docs\design\phase-3-widgets.md` §4 (`KitRoot`, popups, conventions) and §5.9 (Toast placement).
- `docs\design\phase-4-themes-editor.md` §6.1, §8, §9 and the notes `phase-4-notes-wp3.md` (the glue macro, preview, `set_effective_backdrop`) and `phase-4-notes-wp4.md` (the `image-decoders` fix, the editor's root sizes, exe sizes).
- Code at `3a3192f`: `gallery/{Cargo.toml,build.rs,src/main.rs,src/app.rs,src/shell.rs,src/quiet.rs,src/control.rs,src/demo/theme_editor.rs,ui/gallery.slint,ui/tray.slint,ui/app-tokens.slint,themes/app-*.json,scripts/run-watched.ps1,scripts/common.ps1,scripts/check-autostart.ps1}`, `crates/nuk-build/src/lib.rs`, `crates/nuk/{Cargo.toml,src/lib.rs,src/color.rs,src/toast.rs,src/theme/mod.rs}`, `crates/nuk-shell/{Cargo.toml,src/autostart.rs}`, `crates/nuk/ui/{switch,select,segmented,card,button,dialog,root,toast,theme-editor}.slint`, root `Cargo.toml`, `rust-toolchain.toml`, `NOTICE.md`, `.gitignore`.
- cargo-generate 0.26.0: the guide (<https://cargo-generate.github.io/cargo-generate/>, print version) and the `GenerateArgs` source on docs.rs (`src/cargo_generate/args.rs`).

Claim marks, as in Phases 2 to 4:

- **[V]**: checked on 2026-12-03 in the named local file, command output or upstream page.
- **[U]**: unverified. The work package that first depends on it confirms it and records the outcome in its notes file.

Tooling found on this machine [V, 2026-12-03]: `cargo generate --version` → `error: no such command: 'generate'`. `cargo install --list` shows only `aftman`, `espflash`, `espup`, `ldproxy`. cargo-generate is **not installed**; WP2 installs it (section 2.4).

---

## 0. Decisions applied (not reopened)

| Decision | Effect here |
|---|---|
| femtovg-wgpu only, Slint `=1.19.1`, Windows 11 only, rustc `1.100.1` (`rust-toolchain.toml` [V]) | The template pins the same Slint and toolchain; no renderer choice. |
| Apps take the kit as a git dependency pinned by tag; `Cargo.lock` records the commit; never `branch =` (DESIGN §4d) | The generated `Cargo.toml` uses `git` + `tag` by default. |
| No remote exists yet; nothing is pushed or published | The proof cannot fetch the kit from git. It uses a local path (section 2.3). |
| Users drop theme files into `%APPDATA%\<app-id>\themes\`; live switch (`theme-files`, `theme-watch`) | The template turns both on, in release too (DESIGN §3a allows it "if users may drop in theme files"). |
| Test scripts never take the focus: `--quiet`, `--control stdin`, `fg-watch.ps1`, no UI Automation (phase-2 notes, "Test channel") | The template's test hooks follow the same rules, and the proof runs under the watcher. |
| Apps use Slint under GPLv3 (DESIGN, open question 1 answered for the GPL apps) | The template defaults to GPL-3.0-or-later. |
| Kit licence MIT OR Apache-2.0 (root `Cargo.toml` [V]) | Unchanged; the template's own files are part of the kit repo and carry the kit licence, the generated app carries its own (section 4.11). |

---

## 1. Recommendation (key decisions)

1. **Mechanism: a `cargo-generate` template in the kit repo at `templates/app/`.** Real use later: `cargo generate --git <kit url> --tag <tag> templates/app`. Now: `cargo generate --path templates/app`. cargo-generate gives typed placeholders with prompts, regexes and defaults, file-level conditionals, non-interactive `--define`, and works straight from a git URL and tag without a kit checkout. A home-made copy script would need its own templating and conditionals and a kit checkout. (Section 2.)
2. **The generated sample points at the local kit through a placeholder, not a hand edit:** `kit_source = "git"` (default: `git` + `tag`) or `kit_source = "path"` (path dependencies on `kit_path`). The `[patch]` route of DESIGN §4d ships as `.cargo/config.toml.example` for co-development once the remote exists; it is not used for the proof, because Cargo is likely to try to fetch the patched git URL on the first resolution and there is no remote [U]. (Section 2.3.)
3. **The generated app is its own workspace root** (an empty `[workspace]` table), so it can live anywhere, including under the kit's `target\`. The proof generates into `target\template-check\` (already ignored by `.gitignore` `target/` [V]) with `--no-workspace` [V `args.rs:182-185`]. (Section 7.)
4. **Only what is used is loaded:** each service (tray, autostart, single instance, dialogs) and the theme editor is a `bool` placeholder. A service that is off leaves no code, no Cargo feature and no `.slint` file behind (Liquid blocks and conditional `ignore`). The template's own files carry Liquid only where a placeholder lands (an explicit `include` list, table 4.13).
5. **The settings page** is one scrolling page of three kit `Card`s: *Appearance* (theme `Select`, window material `Select`, "Edit themes…", "Open themes folder", "Import theme file…" with `dialogs`, "Reload"), *Startup and tray* (`ToggleRow`s for autostart and close-to-tray), *About* (name, version, publisher, licence, "Built with Slint" notice, "Third-party licences…" dialog). The editor is a separate full-width page reached from Settings, with a Back button that asks before dropping unsaved changes. (Section 5.)
6. **Quiet mode and the control channel move into the kit** (`nuk-shell` features `quiet` and `control`, taken out of the gallery unchanged in behaviour), so every generated app gets the same focus-safe test hooks behind one app feature, `test-control`, off in normal builds. The gallery switches to the kit copies. (Section 6.)
7. **The accent colour becomes the app's own built-in themes.** The kit gets one additive API, `ThemeStoreConfig::builtin_theme(stem, json)`: read-only themes that an app ships, extending a kit built-in, listed and persisted like the kit's. The template ships `<name>-dark` and `<name>-light` with the `accent` placeholders and makes `<name>-dark` the default. Fallback if that store change proves invasive: the accent becomes an app token only (section 4.9). (Owner question Q2.)
8. **Three work packages:** WP1 kit additions (quiet, control, app built-in themes, third-party notices) ∥ WP2 the template → WP3 the proof script, the run, the notes. (Section 12.)

---

## 2. Mechanism

### 2.1 Options

| | `cargo-generate` template (`templates/app/`) | Plain `templates/app/` + a copy script or `xtask` |
|---|---|---|
| Use from git later | `cargo generate --git <url> --tag v0.x.y templates/app` [V guide "Templates in subfolders", `args.rs:268-270` `--tag`]; no kit checkout | Clone the kit first, then run the script |
| Use now (local) | `cargo generate --path <kit>\templates\app` [V guide "Generating using a local template"] | The script reads the folder |
| Placeholders | typed (`string`, `bool`, `array`), `prompt`, `default`, `regex`, `choices` [V guide "Template Defined Placeholders"]; `--define k=v` for scripts [V] | Own replace code, own validation |
| Services on/off | `[conditional.'<rhai expr>'] ignore = [...]` [V guide "Conditional template settings"] plus Liquid `{% if %}` | Own conditional code |
| Non-interactive | `--silent --name n --define ...` (`--silent` requires `--name`) [V `args.rs:121-124`] | yes |
| Template files compile as they are | no: Liquid tags in some files | yes, if the script only replaces names |
| Extra tool | cargo-generate, installed once; 0.24+ is pure Rust, `cargo install cargo-generate --locked` needs no system library [V guide "Installation"] | none |
| Maintenance | none of our code | the script and its tests |

### 2.2 Choice: `cargo-generate`

It is what the owner named first, it covers every placeholder and conditional this template needs without code of ours, and it is the only option that works from the future git URL without a kit checkout. Its one cost, template files that do not compile as they stand, is covered by the proof script (section 9), which generates and builds two variants on every run.

Rules for the template folder:

- `cargo-generate.toml` at `templates/app/` sets `[template] cargo_generate_version = ">=0.26.0, <0.27.0"` (0.26.0 is what was read [V docs.rs]); `--no-workspace` and the built-in rustfmt step are 0.26 behaviour [V `args.rs`, guide "Formatting"].
- **Only the files of the `include` list are processed by Liquid** [V guide "Include / Exclude": "These files will be processed for Liquid syntax"]. Every other file (PNG, GPL text, most `.slint` and `.rs` files) is copied byte for byte. An included file must not contain `{{` or `{%` except as a placeholder: WP2's check greps the generated tree for leftovers (section 9, S6). Rust `format!("{{")` is forbidden in included files.
- The manifest is `Cargo.toml.liquid`; cargo-generate strips the `.liquid` ending [V guide "Introduction"]. So the template folder never holds a `Cargo.toml`: neither Cargo nor rust-analyzer ever treats it as a crate inside the kit workspace.
- Whether a binary file outside `include` is copied untouched is [U]; WP2 compares the generated PNG hashes with the template's.

### 2.3 How the generated app reaches the kit

| `kit_source` | `Cargo.toml` writes | Use |
|---|---|---|
| `git` (default) | `nuk = { git = "{{kit_git}}", tag = "{{kit_tag}}", … }`, same for `nuk-shell`, `nuk-build` | real apps, once the repo exists |
| `path` | `nuk = { path = "{{kit_path}}/crates/nuk", … }`, same for the others | the proof now; co-development without a remote |

Why not the `[patch]` route for the proof: a `[patch."<url>"]` in `.cargo/config.toml` is supported by Cargo [U for this toolchain; DESIGN §4d marks it U too], but on the first resolution Cargo's registry queries the original source of a patched dependency unless the dependency is already locked, which means fetching a git URL that does not exist yet [U: recollection of `PackageRegistry::query` in Cargo; not tested here]. The proof cannot depend on that. The template still ships the route for later:

- `.cargo/config.toml.example` (included, Liquid): the `[patch."{{kit_git}}"]` table with `nuk`, `nuk-shell` and `nuk-build` pointing at `{{kit_path}}/crates/…`, and a comment: copy to `.cargo/config.toml` to build against a local kit checkout.
- `.gitignore` lists `.cargo/config.toml` (never committed: it holds a local path).
- WP3 records, as a note and not a check, that the patch route waits for the remote (owner check P5).

`git` mode is still validated now: the proof generates a third variant with `kit_source = git` and runs `cargo metadata --no-deps --format-version 1` on it, which parses the manifest without resolving dependencies [U: `--no-deps` does not fetch git sources; if it does, the step is replaced by a TOML parse of the file with `cargo read-manifest`'s successor or a PowerShell TOML check, recorded].

### 2.4 Placeholders (`cargo-generate.toml`)

All names are lower case (cargo-generate lower-cases environment variable names on Windows [V guide]).

| Name | Type | Default | Regex / choices | Used in |
|---|---|---|---|---|
| `project-name` (built-in) | string | prompt | kebab-cased by cargo-generate [V]; `pre.rhai` aborts on `nuk`, `nuk-shell`, `nuk-build`, `slint` | package and exe name, built-in theme stems (`<name>-dark`) |
| `display_name` | string | prompt | `^[A-Za-z0-9][A-Za-z0-9 ._+&'()-]{0,63}$` (safe inside TOML, Rust, JSON and Slint strings) | window title, tray tooltip, About, README, theme names |
| `app_id` | string | prompt ("reverse DNS, e.g. dev.example.my-app") | `^[A-Za-z0-9._-]{1,64}$`, the kit's rule [V `single_instance.rs:244`, `ThemeStore::new` → `valid_app_id`] | single instance, `%APPDATA%\<app_id>\` |
| `publisher` | string | `""` | `^[A-Za-z0-9 ._+&'(),-]{0,64}$` | About, README copyright line |
| `accent` | string | `#2ee6d6` (the kit's dark accent) | `^#[0-9a-fA-F]{6}$` | `themes/brand-dark.json`, `themes/app-dark.json`, `ui/app-tokens.slint` |
| `accent_light` | string | `#077066` (the kit's light accent, phase-4 §1 [V]) | `^#[0-9a-fA-F]{6}$` | `themes/brand-light.json`, `themes/app-light.json` |
| `license` | string | `GPL-3.0-or-later` | choices `GPL-3.0-or-later`, `GPL-3.0-only` | `Cargo.toml`, About, README |
| `tray` | bool | `true` | | section 4.13 |
| `autostart` | bool | `true` | | section 4.13 |
| `single_instance` | bool | `true` | | section 4.13 |
| `dialogs` | bool | `false` | | section 4.13 (only "Import theme file…" uses it) |
| `theme_editor` | bool | `true` | | section 4.13 (+4.7 MB, phase-4 WP4 size table [V]) |
| `kit_source` | string | `git` | choices `git`, `path` | `Cargo.toml`, `slint-project.json` |
| `kit_git` | string | `https://github.com/OWNER/native-ui-kit` (Q1) | `^https://[^"\s]+$` | `Cargo.toml`, `.cargo/config.toml.example` |
| `kit_tag` | string | `v0.1.0` (Q1) | `^v\d+\.\d+\.\d+$` | `Cargo.toml` |
| `kit_path` | string, asked only when `kit_source == "path"` (conditional placeholder [V guide]) | `<repo>` | `^[^"\\]+$` (forward slashes: a TOML basic string would need `\\`) | `Cargo.toml`, `.cargo/config.toml.example`, `slint-project.json` |

Hooks: `pre = ["pre.rhai"]`. It (a) aborts on a reserved `project-name`, (b) sets `year` from `system::date()` [V guide "Rhai extensions"], (c) sets `kit_path` to `""` when it was not asked, so the example file still renders. No `system::command` (it would need `--allow-commands` [V]).

Conditionals:

```toml
[conditional.'!tray']
ignore = ["ui/tray.slint", "src/tray.rs", "ui/assets/tray.png"]

[conditional.'!theme_editor']
ignore = ["ui/pages/themes.slint"]

[conditional.'kit_source == "git"']
ignore = ["slint-project.json"]
```

Install: `cargo install cargo-generate --locked --version 0.26.0` (WP2, once; ~2–4 min build [U]). The template README names the same command.

---

## 3. Requirements and constraints found

| # | Requirement | Source |
|---|---|---|
| R1 | Title bar and Mica chrome: `no-frame`, transparent background, `resize-border-width: 6px`, `min-width` ≤ 500 px for snap layouts, `KitRoot` > `Rectangle { background: Theme.t.bg }` > `TitleBar`; `Chrome::install` + `follow_theme` | phase-2 §8.2, notes "What WP4 calls" [V gallery.slint:77-99] |
| R2 | `default-font-family: Theme.t.font.family` (the bundled JetBrains Mono) and `default-font-size: Theme.t.font.body` on the window | phase-4 WP1b; gallery.slint:91-92 [V] |
| R3 | Startup order: single instance → `Platform::init` → store → window → `attach` → chrome → watch → activation → tray → close handler → show → loop | phase-2 §9.5, notes [V main.rs:133-277] |
| R4 | Main `.slint` exports what Rust reaches: `Theme`, `KitTokens`, `WindowChrome`, `KitToast`, `KitThemeEditor`, `KitColorText`, `KitColorParse`, `AppTheme`, `AppTokens` | phase-2 §6.1, phase-3 §4.1, phase-4 §6.1 [V gallery.slint:44-51] |
| R5 | `nuk::glue!(W, app = AppTheme: AppTokens)`, `nuk_shell::chrome_glue!(W)`, `nuk::toast_glue!(W)`, `nuk::color_glue!(W)` + `ui.wire_color()`, `nuk::theme_editor_glue!(W)` in the module of the generated code | [V lib.rs:90-131, color.rs:89-105, edit.rs:3228, chrome/mod.rs:119] |
| R6 | App tokens: `@rust-attr(derive(nuk::__private::serde::Deserialize))` + `serde(crate = "nuk::__private::serde", rename_all = "kebab-case", deny_unknown_fields)`; `AppTheme` global default literal = `themes/app-dark.json`; `app_defaults("dark"/"light", include_str!)` | phase-2 §5.4 [V app-tokens.slint] |
| R7 | The `nuk` dependency must not be renamed (generated structs name `nuk::__private::serde`) | [V lib.rs:15-16] |
| R8 | An app crate builds alone: an app has a window backend (winit with any renderer, or the testing backend), and that switches on `i-slint-core/image-decoders` by itself; the kit needs no line for it (only `nuk-tests`, which has no backend, carries one: `tests/Cargo.toml`) | phase-4 WP4 notes, "Audit fixes" [V a throwaway app on `nuk` with its default renderer builds alone] |
| R9 | The `ThemeEditor` root has fixed min/max/preferred sizes (360×240 min, 880×640 preferred); its wide layout needs ≥ 760 px | [V theme-editor.slint:1181, 1268-1273] |
| R10 | The editor's live preview restyles the whole app: leaving the editor page must end it (`set_preview(false)` or `request_close`) | phase-4 WP4 notes "The live preview and pages" |
| R11 | `set_effective_backdrop` is one slot shared with the chrome's no-transparency fallback; the chrome sets `Some(None)` when `Platform::transparent_ok()` is false | phase-4 WP3 notes "Chrome fallback" [V mod.rs:1754; platform.rs:46] |
| R12 | Release profile: `opt-level 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`; a dependency's profile does not apply to the app | DESIGN §3a [V root Cargo.toml] |
| R13 | Slint: `default-features = false`, `std`, `compat-1-18` (mandatory), `backend-winit`, `accessibility`; `system-tray` via `nuk-shell/tray`; `unstable-winit-030` via `nuk-shell/chrome` | DESIGN §3b [V nuk-shell/Cargo.toml:17-30] |
| R14 | Quiet mode: windows created inactive, no taskbar button, second monitor, `WS_EX_NOACTIVATE \| WS_EX_TOOLWINDOW` re-asserted on every window event; no tray, no `bring_to_front`, no dialogs, no explorer; a hidden quiet window must not be shown again (winit then uses `SW_SHOW`) | phase-2 notes "Gallery: quiet mode" [V quiet.rs] |
| R15 | Test channel only in a `test-control` build and only with the literal `--quiet` flag; JSON result lines `{"ev":"control","n":…}`; never a focus API | phase-2 notes "Test channel" [V control.rs:1-39] |
| R16 | `Autostart::set_enabled(false)` removes both the Run value and the `StartupApproved\Run` value | [V autostart.rs:85-108]; the phase-2 note that it left the StartupApproved value is out of date |
| R17 | The bundled font is OFL 1.1: its licence text must go with every binary that embeds it | [V NOTICE.md, fonts/README.md] |
| R18 | A generated app must never join a parent workspace; cargo-generate adds a generated crate to a parent workspace's members unless `--no-workspace` | [V `args.rs:182-185`]; cargo-generate guide "Template Authoring" (cargo#9922) |
| R19 | Startup: the window shows inactive-safe and the store applies in ≤ 100 ms of a switch (phase-2 Q5) | phase-2 §5.2 |
| R20 | Accessibility: every control labelled (kit widgets carry `label`), Tab order top to bottom, Narrator reads the settings | phase-3 §4.9 |

---

## 4. The generated app

### 4.1 Tree

```
<project-name>/
├─ Cargo.toml                    (from Cargo.toml.liquid)
├─ build.rs
├─ rust-toolchain.toml           channel = "1.100.1"
├─ LICENSE                       GNU GPL v3 text, verbatim
├─ README.md
├─ .gitignore
├─ .cargo/config.toml.example    [patch] route of DESIGN §4d
├─ slint-project.json            only with kit_source = path (LSP / live preview)
├─ src/
│  ├─ main.rs                    args, startup order, event loop
│  ├─ meta.rs                    APP_ID, DISPLAY_NAME, PUBLISHER, LICENSE, YEAR
│  ├─ app.rs                     App: store, editor, toasts, settings, windows; ThemeEvent handling
│  ├─ settings.rs                persisted app settings + the settings page wiring
│  ├─ tray.rs                    (tray) AppTray wiring
│  └─ control.rs                 (cfg feature test-control) the app's command table
├─ ui/
│  ├─ app.slint                  AppWindow, exports
│  ├─ state.slint                AppState global (Rust ↔ Slint contract)
│  ├─ app-tokens.slint           AppTokens, AppTheme
│  ├─ tray.slint                 (tray) AppTray
│  ├─ pages/home.slint
│  ├─ pages/settings.slint
│  ├─ pages/themes.slint         (theme_editor) the editor page
│  ├─ widgets/hero-card.slint    the example app widget
│  └─ assets/app.png, assets/tray.png
└─ themes/
   ├─ app-dark.json, app-light.json        app token defaults (R6)
   └─ brand-dark.json, brand-light.json    the app's built-in themes (section 4.9)
```

### 4.2 `Cargo.toml` (rendered for `kit_source = path`, all services on)

```toml
[package]
name = "nuk-sample"
version = "0.1.0"
edition = "2024"
rust-version = "1.100"
license = "GPL-3.0-or-later"
description = "nuk Sample"
publish = false

# Its own workspace root: never joins the workspace of a parent folder (R18).
[workspace]

[features]
default = []
# The focus-safe test hooks: `--quiet` and `--control stdin` (section 6). Off in normal builds.
test-control = ["nuk-shell/control"]

[dependencies]
nuk = { path = "<repo>/crates/nuk", default-features = false, features = ["renderer-femtovg-wgpu", "theme-files", "theme-watch", "theme-edit"] }
nuk-shell = { path = "<repo>/crates/nuk-shell", features = ["chrome", "tray", "autostart", "single-instance"] }
slint = { version = "=1.19.1", default-features = false, features = ["std", "compat-1-18", "backend-winit", "accessibility"] }
serde = { version = "1", features = ["derive"] }   # settings.json
serde_json = "1"

[build-dependencies]
nuk-build = { path = "<repo>/crates/nuk-build" }

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
panic = "unwind"
```

- `git` mode: the three kit lines become `{ git = "{{kit_git}}", tag = "{{kit_tag}}", … }` with the same features.
- Liquid: `"theme-edit"` only with `theme_editor`; `nuk-shell` features list exactly the services that are on (`chrome` always; `dialogs` adds `"dialogs"`).
- `slint = "=1.19.1"` must equal the kit's `[workspace.dependencies]` pin [V root Cargo.toml]. WP3's script compares the two strings (S5).
- No `windows` dependency: everything Win32 is in the kit (quiet and the channel move there, section 6).
- serde and serde_json are already in the tree through `nuk` (no new package).

### 4.3 `build.rs`

```rust
//! Compiles ui/app.slint with the @nuk (kit) and @app (ui/) libraries.
fn main() {
    nuk_build::compile("ui/app.slint").expect("compiling ui/app.slint");
}
```

### 4.4 `src/main.rs`: arguments and startup order

Arguments (`args_os`, read lossily; unknown ones are ignored, because a second launch may carry arguments only the first understands [V gallery main.rs:92]):

| Argument | Build | Effect |
|---|---|---|
| `--background` | tray on | start hidden in the tray (what autostart passes) |
| `--page <home\|settings>` | always | the first page; a second launch forwards it to the running window |
| `--quiet` | `test-control` | quiet mode (R14); `NUK_QUIET=1` too |
| `--control stdin` | `test-control` | the channel; refused without the literal `--quiet` (R15) |
| `--quiet-tray` | `test-control` | create the tray icon even in quiet mode (proof only, section 9 G2) |
| `--log <file>` | `test-control` | JSON lines of what happened |
| `--app-id <id>` | `test-control` | isolated single-instance name, `%APPDATA%` folder and autostart value |
| `--themes-dir <dir>` | `test-control` | user theme folder; persists nothing (`Persist::None`) |
| `--theme <id>` | `test-control` | one-off theme, not persisted |

Startup, in this order (the gallery's [V main.rs:133-277] minus the gallery-only parts):

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse(std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()));
    let app_id = args.app_id();                                   // meta::APP_ID unless --app-id (test-control)
    // {% if single_instance %}
    let guard = match nuk_shell::single_instance::acquire(&app_id)? {
        Instance::Primary(g) => g,
        Instance::Secondary => return Ok(()),                     // args already forwarded
    };
    // {% endif %}
    let quiet = args.quiet();                                     // false without test-control
    platform(quiet, WINDOW_SIZE).init()?;                         // nuk::platform::Platform, or nuk_shell::quiet::platform
    let settings = Settings::load(&app_id);                       // %APPDATA%\<app-id>\settings.json; defaults on any error
    let store = ThemeStore::new(store_config(&app_id, &args))?;   // 4.9: app built-ins, app defaults, ListOnly
    if let Some(m) = settings.material { store.set_effective_backdrop(Some(m)); }   // before attach: first apply has it
    let app = App::new(store.clone(), settings, log, quiet);
    store.on_changed(/* weak app → app.on_theme_event */);
    if let Some(ev) = store.startup_fallback() { app.on_theme_event(&ev); }
    let ui = ui::AppWindow::new()?;
    store.attach(&ui)?;
    let chrome = Chrome::install(&ui, ChromeOptions::default());
    chrome.follow_theme(&store);                                  // after the material override: its no-transparency fallback wins (R11)
    if quiet { nuk_shell::quiet::install(&chrome); }              // test-control only
    app.start_watch();                                            // store.watch(); an error is logged, not fatal
    app.bind(&ui);                                                // toasts, editor + wire_color, settings page, pages
    // {% if single_instance %}
    guard.on_activate(/* weak app → app.on_activation(a) */);     // bring_to_front, or a log line in quiet mode; --page
    // {% endif %}
    // {% if tray %}
    let tray = tray::create(&app, quiet && !args.quiet_tray)?;    // None in quiet mode unless --quiet-tray
    nuk_shell::tray::close_to_tray(ui.window(), app.close_to_tray.clone());
    // {% endif %}
    // {% if tray %} if !args.background { app.show(&ui)?; }      // --background: stay in the tray
    // {% else %}    app.show(&ui)?;
    // {% endif %}                                                // quiet: nuk_shell::quiet::show
    #[cfg(feature = "test-control")] control::start(&app, &args); // refused without the literal --quiet
    // {% if tray %} slint::run_event_loop_until_quit()?; drop(tray);
    // {% else %}    slint::run_event_loop()?;                    // ends when the window closes
    // {% endif %}
    Ok(())
}
```

- `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` at the top, like the gallery [V main.rs:30].
- Without the tray, closing the window ends `run_event_loop()` (Slint quits when the last window closes [U for 1.19.1; WP2 confirms in the minimal variant]); with the tray, `close_to_tray` decides [V phase-2 §9.2] and the tray keeps the loop alive.
- The `mod ui` block:

  ```rust
  mod ui {
      #![allow(clippy::all)]
      slint::include_modules!();
      nuk::glue!(AppWindow, app = AppTheme: AppTokens);
      nuk_shell::chrome_glue!(AppWindow);
      nuk::toast_glue!(AppWindow);
      // {% if theme_editor %}
      nuk::color_glue!(AppWindow);
      nuk::theme_editor_glue!(AppWindow);
      // {% endif %}
  }
  ```

- A fatal error before the window exists ends `main` with `Err` (exit code 1, no dialog). With `dialogs` on, `nuk_shell::dialogs::message(None, Error, …)` shows it first (phase-2 §9.6: "message is for fatal paths before the UI exists" [V]).

### 4.5 `src/meta.rs`

```rust
//! Identity of the app. Generated from the template's placeholders.
pub const APP_ID: &str = "{{app_id}}";
pub const DISPLAY_NAME: &str = "{{display_name}}";
pub const PUBLISHER: &str = "{{publisher}}";
pub const LICENSE: &str = "{{license}}";
pub const YEAR: &str = "{{year}}";
/// The HKCU Run value name. The display name, as Task Manager-friendly text; a test run (--app-id) uses the test id.
pub const AUTOSTART_NAME: &str = DISPLAY_NAME;
```

Built-in theme stems come from `env!("CARGO_PKG_NAME")` at run time (`format!("{}-dark", env!("CARGO_PKG_NAME"))`), so `main.rs` needs no Liquid for them.

### 4.6 `src/app.rs`

`App` (`Rc`, UI thread only, the gallery's pattern without the compare window): `store`, `editor: Option<ThemeEditor>` (theme_editor), `toasts: ToastQueue`, `settings: RefCell<Settings>`, `close_to_tray: Rc<Cell<bool>>` (tray), `autostart: Option<Autostart>` (autostart), `window: Weak<AppWindow>`, `watch: RefCell<Option<WatchGuard>>`, `quiet: bool`, `log: Log`.

| Method | Does |
|---|---|
| `bind(&ui)` | `toasts.attach(&ui)`; with the editor: `ThemeEditor::new(&store)` (needs `UserDir::AppData`/`Custom` [V phase-4 §6.1]), `editor.attach(&ui)`, `ui.wire_color()`; `settings::wire(self, &ui)`; page callbacks; first `refresh()` |
| `show_page(id)` | `home`, `settings`, `themes`. Leaving `themes` goes through `editor.request_close(done)` (the Unsaved dialog when dirty; the preview ends with the draft [V phase-4 §8.2]); the page changes in `done(true)`. Entering `themes` opens the selected theme in the editor (`editor.open(&store.selected())`) |
| `on_theme_event(ev)` | `ListChanged`, `Applied`, `Fallback` → `refresh()` (theme options, problem banner, material label); `Fallback` also shows a toast "‹wanted› is not available; showing ‹used›"; `_ => {}` (the enum is `#[non_exhaustive]` [V phase-4 WP3 notes]) |
| `on_activation(a)` | `bring_to_front` (or log `bring-to-front-suppressed` in quiet mode); `--page` of the second launch |
| `show(&ui)` | `ui.show()`, or `nuk_shell::quiet::show(&ui, log)` |
| `start_watch()` | restart the watcher (a deleted folder ends a watch; `reload()` recreates it [V phase-2 §5.3]) |
| `refresh()` | writes `AppState` (section 5.2) from the store, the settings and the services |
| `log(ev, json)` | JSON line to the `--log` file (test-control) and to stderr in debug builds |

### 4.7 `src/settings.rs`

Persisted app settings, separate from the kit's persisted theme selection (`%APPDATA%\<app-id>\nuk\theme.json` [V phase-2 §5.1]):

```json
{ "version": 1, "close-to-tray": false, "window-material": "theme" }
```

- File `%APPDATA%\<app-id>\settings.json`; written atomically (temp file in the same folder, then `std::fs::rename`, which replaces on Windows [V phase-2 §5.1 uses the same]); written only on a user change.
- `window-material`: `theme` (no override) | `none` | `acrylic` | `mica` | `mica-alt` → `store.set_effective_backdrop(None | Some(..))`.
- A missing, unreadable or unknown file gives the defaults and one log line; unknown keys are ignored (a newer app version may add keys); `version` > 1 is read as far as known.
- Autostart is **not** stored here: the registry is the truth (`Autostart::is_enabled`, which also sees Task Manager's switch [V autostart.rs:71-83]).
- `wire(app, ui)` connects the settings page callbacks (section 5.3).

### 4.8 `src/tray.rs` and `ui/tray.slint` (tray)

```slint
// ui/tray.slint. A tray component does not share globals with the window [V phase-2 §9.2]: Rust feeds it.
export component AppTray inherits SystemTrayIcon {
    in property <string> tip;
    callback show();  callback settings();  callback quit();
    icon: @image-url("assets/tray.png");     // relative to this file [V phase-2 notes]
    tooltip: root.tip;
    clicked => { root.show(); }
    Menu {
        MenuItem { title: "Show"; activated => { root.show(); } }
        MenuItem { title: "Settings"; activated => { root.settings(); } }
        MenuSeparator { }
        MenuItem { title: "Quit"; activated => { root.quit(); } }
    }
}
```

The theme submenu of the gallery is left out (the picker lives in Settings); an app adds it from `gallery/ui/tray.slint` if it wants one. `tray::create(app, suppressed)` returns `None` when suppressed (quiet mode), else wires `show` → `app.on_show("tray")`, `settings` → `show_page("settings")` + show, `quit` → `slint::quit_event_loop()`, calls `tray.show()` and logs `tray-shown {ok}`.

### 4.9 Themes: the app's built-ins and app tokens

**Kit addition (WP1), additive:**

```rust
impl ThemeStoreConfig {
    /// A read-only theme the app ships, listed after the kit's built-ins as `builtin:<stem>`.
    /// `json` must `extends` a kit built-in and load without a warning; otherwise `ThemeStore::new`
    /// fails with `StoreError::Builtin`. `stem`: `^[a-z0-9-]{1,48}$`, not a kit built-in's stem.
    /// It may be the `default_theme`, it is persisted like a kit built-in, the editor opens it read-only.
    pub fn builtin_theme(self, stem: &str, json: &'static str) -> Self;
}
```

The template's `themes/brand-dark.json` (Liquid):

```json
{
  "$schema": "./schema.json",
  "schema-version": 1,
  "name": "{{display_name}} Dark",
  "mode": "dark",
  "extends": "builtin:liquid-dark",
  "kit": { "accent": "{{accent}}", "focus": "{{accent}}" }
}
```

`brand-light.json` the same with `liquid-light` and `{{accent_light}}`. (`accent-soft` and `on-accent` stay the kit's; the generated app's test T1 checks every required contrast pair, so a bad accent fails `cargo test` with the pair's name.)

`store_config`:

```rust
let name = env!("CARGO_PKG_NAME");
ThemeStoreConfig::new(app_id)
    .builtin_theme(&format!("{name}-dark"), include_str!("../themes/brand-dark.json"))
    .builtin_theme(&format!("{name}-light"), include_str!("../themes/brand-light.json"))
    .default_theme(&format!("builtin:{name}-dark"))
    .new_file_policy(NewFilePolicy::ListOnly)          // a dropped file is listed, not selected
    .app_defaults("dark", include_str!("../themes/app-dark.json"))
    .app_defaults("light", include_str!("../themes/app-light.json"))
// test-control: --themes-dir → .user_dir(UserDir::Custom(d)).persist(Persist::None); --theme → .persist(Persist::None)
```

`NewFilePolicy::ListOnly` instead of the gallery's `Select`: a user who drops a file sees it in the picker; nothing switches under them. Edits of the *selected* file still re-apply live [V phase-2 §5.3].

**App tokens** (the DESIGN §4c pattern): `ui/app-tokens.slint` with the two attribute lines of R6:

```slint
export struct AppTokens { hero-a: color, hero-b: color, on-hero: color }
export global AppTheme { in property <AppTokens> t: { hero-a: {{accent}}, hero-b: #7a5cff, on-hero: #0b0d10 }; }
```

`themes/app-dark.json` = the same three values; `app-light.json` = `{{accent_light}}`, `#5b3fd6`, `#ffffff`. The hero colours are the example; the generated test T2 checks the JSON against the struct and T1 checks `on-hero` on both hero colours (4.5:1).

**Fallback if WP1 drops `builtin_theme`** (it touches the five `BUILTINS` sites of `theme/mod.rs` [V lines 52-54, 1025, 1039, 1048, 1813] and the editor's read-only rule; WP1 stops and reports if the change grows beyond the store's built-in loading and the editor's `base_view`): no brand themes; `accent` goes only into the app tokens (`AppTokens.brand`), used by the app's own widgets, and the kit widgets keep the teal. The template README then says so. (Q2.)

### 4.10 Icons

`ui/assets/app.png` (window icon, title bar icon, 64×64) and `ui/assets/tray.png` (tray, 64×64): both start as copies of `gallery/ui/assets/app.png` [V 64×64; the gallery uses it for the title bar, the window and the tray]. The README tells the app to replace them (a 16 px-legible tray glyph). The window icon is `icon: @image-url("assets/app.png")` on `AppWindow` [U: winit takes it as the taskbar and Alt+Tab icon; WP2 checks the taskbar button in owner check P3]. The **exe file icon** (Explorer, Task Manager) needs a Windows resource and a build dependency (`embed-resource` or `winresource`, plus `rc.exe` from the Windows SDK) [U]; not in Phase 5 (Q3).

### 4.11 LICENSE, README, `.gitignore`

- `LICENSE`: the GNU GPL v3 text, verbatim (<https://www.gnu.org/licenses/gpl-3.0.txt>), not Liquid. `license` in `Cargo.toml` and About carries `-or-later` / `-only`.
- `README.md` (Liquid): what the app is, build and run (`cargo run`, `cargo build --release`), where themes live, how to switch from `path` to `git` mode, the `.cargo/config.toml.example` route, how to add a page and an app widget, the test hooks (`cargo build --features test-control`, the rules of section 6), the copyright line `© {{year}} {{publisher}}`, the licence, and "Built with Slint (GPLv3) and native-ui-kit (MIT OR Apache-2.0)". A section "If this app is ever not GPL": Slint's royalty-free licence then requires `AboutSlint` or the Slint badge (DESIGN, open question 1).
- `.gitignore`: `/target`, `.cargo/config.toml`, `slint-project.json` (it holds a local path).

### 4.12 Tests in the generated app (`cargo test`, headless)

| Id | Test | Why |
|---|---|---|
| T1 | `brand_themes_pass_contrast`: a `ThemeStore` (`UserDir::None`, `Persist::None`) selects `builtin:<name>-dark`, then `-light`; `nuk::theme::contrast::check(&store.kit(), mode)` has no failing `Text` or `Ui` pair; `ratio(on-hero, hero-a)` and `ratio(on-hero, hero-b)` ≥ 4.5 [V API phase-4 §8.1] | a placeholder accent that is unreadable fails here, by pair name |
| T2 | `app_token_files_match_the_struct`: `serde_json::from_str::<ui::AppTokens>` of both JSON files | R6 parity without a Slint backend |
| T3 | `settings_round_trip`: garbage → defaults; save → load; unknown key kept out | 4.7 |
| T4 | `arguments`: the table of 4.4; unknown and incomplete arguments ignored; `--control` without the literal `--quiet` refused | R15 |
| T5 | `app_id_is_valid`: `ThemeStore::new(ThemeStoreConfig::new(meta::APP_ID))` succeeds | a bad id fails before any user sees it |

### 4.13 Where Liquid and the service switches land

| File | Liquid (`include`) | Off-switch effect |
|---|---|---|
| `Cargo.toml.liquid` | names, licence, kit source, feature lists | each service drops its `nuk-shell` feature; `theme_editor` drops `theme-edit` |
| `src/meta.rs` | app id, names, publisher, licence, year | |
| `src/main.rs` | `single_instance`, `tray`, `theme_editor` blocks | |
| `src/app.rs` | `autostart`, `tray`, `theme_editor` blocks | |
| `src/settings.rs` | `autostart`, `tray`, `dialogs` blocks | |
| `src/control.rs` | `autostart`, `tray`, `theme_editor` command arms | |
| `ui/app.slint` | `theme_editor` exports + page line, `tray` export | |
| `ui/app-tokens.slint`, `themes/*.json` | accent values, names | |
| `README.md`, `.cargo/config.toml.example`, `slint-project.json` | names, URLs, paths | |
| `ui/tray.slint`, `src/tray.rs`, `ui/assets/tray.png` | none | ignored without `tray` |
| `ui/pages/themes.slint` | none | ignored without `theme_editor` |
| everything else (`build.rs`, `state.slint`, pages, widget, `LICENSE`, PNGs, `rust-toolchain.toml`, `.gitignore`) | none | the settings page hides rows by `AppState.has-*` flags that Rust sets, so the `.slint` stays Liquid-free |

---

## 5. The settings page

### 5.1 Layout

The window (`AppWindow`, preferred 960×640, min 480×360) is the R1 pattern. The title bar's children area holds one ghost, small, toggle `Button` with the `sliders` icon, label "Settings", `checked: AppState.page == "settings"` (Better-Mic's place for Settings, phase-2 §8.2 [V]). No nav rail: two pages and a sub-page do not need one. `Ctrl+,` opens Settings (`KeyBinding` in `AppWindow`, like `KitRoot`'s Ctrl+Z [V phase-3 §4.5]). `Toast { }` is the last child of `KitRoot` (bottom centre [V phase-3 §5.9]).

```
┌ [icon] nuk Sample ─────────────────────────────── [⚙] [–][□][×] ┐
│ Settings                                                          │  font.title
│ ┌ Appearance ───────────────────────────────────────────────────┐ │  Card, collapsible: false
│ │ Theme            [ nuk Sample Dark                     ▾ ]    │ │  Select
│ │ ⚠ Ocean has 3 problems. Edit themes… to see them.            │ │  Banner (warn), only when the selection has diagnostics
│ │ Window material  [ Theme default                       ▾ ]    │ │  Select; disabled + reason without transparency
│ │ [Edit themes…] [Open themes folder] [Import theme file…] [Reload] │  Buttons (primary, standard, standard, ghost)
│ │ Theme files: C:\Users\…\AppData\Roaming\dev.x.app\themes       │ │  caption (dim, small, elide middle)
│ └───────────────────────────────────────────────────────────────┘ │
│ ┌ Startup and tray ─────────────────────────────────────────────┐ │
│ │ Start with Windows                                      [ ●○] │ │  ToggleRow (autostart)
│ │   Starts in the tray.                                         │ │  hint
│ │ Close button hides the window to the tray               [○●] │ │  ToggleRow (tray)
│ │   Quit from the tray menu.                                    │ │
│ └───────────────────────────────────────────────────────────────┘ │
│ ┌ About ────────────────────────────────────────────────────────┐ │
│ │ nuk Sample 0.1.0 · © 2026 Example                             │ │
│ │ GPL-3.0-or-later. This program comes with ABSOLUTELY NO        │ │
│ │ WARRANTY; it is free software, and you may redistribute it    │ │
│ │ under the terms of the GNU GPL, version 3 or later.           │ │
│ │ Built with Slint 1.19.1 (GPLv3) and native-ui-kit.            │ │  "Built with Slint" notice
│ │ [Third-party licences…]                                       │ │  Dialog with the notices
│ └───────────────────────────────────────────────────────────────┘ │
└───────────────────────────────────────────────────────────────────┘
```

The page is a kit `ScrollArea` with content padding `space.xl` and spacing `space.l`, the cards `limit-width` 720 px centred (readable at 960 and at 480).

### 5.2 `AppState` (`ui/state.slint`, the Rust ↔ Slint contract)

```slint
import { SelectOption } from "@nuk/select.slint";
export global AppState {
    in-out property <string> page: "home";                    // home | settings | themes
    in property <string> display-name;  in property <string> version;  in property <string> about;  // about: the 3 licence lines
    in property <[SelectOption]> themes;  in property <string> theme-id;
    in property <string> theme-problem;                        // "" or the banner text
    in property <[SelectOption]> materials;  in property <string> material;   // theme | none | acrylic | mica | mica-alt
    in property <bool> material-enabled: true;  in property <string> material-reason;
    in property <string> themes-dir;
    in property <bool> has-editor;  in property <bool> has-dialogs;  in property <bool> has-autostart;  in property <bool> has-tray;
    in property <bool> autostart;  in property <string> autostart-hint;
    in property <bool> close-to-tray;
    in property <string> notices;                              // nuk::notices::THIRD_PARTY
    callback page-changed(string);
    callback select-theme(string);  callback choose-material(string);
    callback edit-themes();  callback open-themes-folder();  callback import-theme();  callback reload-themes();
    callback autostart-toggled(bool);  callback close-to-tray-toggled(bool);
    callback toast-demo();                                     // Home's example button
}
```

### 5.3 Rows and behaviour

| Row | Widget | Value / action | Notes |
|---|---|---|---|
| Theme | `Select { label: "Theme" }` | `options: AppState.themes`, `value: AppState.theme-id`; `selected(id)` → `store.select` | Options from `store.themes()`: kit built-ins, the app's built-ins, user themes by name [V phase-2 §5.2 order]. Label "Ocean" or "Ocean · 3 warnings"; a broken theme is `disabled` with `reason` "Broken: 2 errors. Fix the file, or open it in the theme editor." [V `SelectOption { value, label, disabled, reason }`]. A failed select shows a toast with the error text. The binding trap (a control that writes its own value ends a one-way binding [V phase-4 WP4 notes]) is handled as in the editor: a small wrapper keeps a mirror and re-assigns it from a `changed` handler |
| Problem banner | `Banner` (warn) | `AppState.theme-problem` | "‹name› has N problems." + action "Edit themes…" when the editor is on; hidden when empty |
| Window material | `Select { label: "Window material" }` | `theme` = "Theme default", `none` = "Off", `acrylic`, `mica`, `mica-alt` (the editor's words [V phase-4 WP4 notes]) | → `store.set_effective_backdrop`, saved to `settings.json`. A `Select`, not the gallery's `Segmented`, because "Theme default" is a fifth state and five monospace segments do not fit 480 px. Disabled with reason "This PC cannot show window materials." when `Platform::transparent_ok()` is false (R11) |
| Edit themes… | `Button { kind: primary }` | `show_page("themes")` | only `has-editor` |
| Open themes folder | `Button` | `explorer.exe <dir>` (one argument, no shell [V app.rs:478-492]) | creates the folder first; off in quiet mode (log `open-folder-suppressed`) |
| Import theme file… | `Button` | `dialogs::pick_file` (filter `*.json`), then copy into the themes folder under a free stem (`nuk::theme::edit::unique_stem` when the editor is on, else `<stem>-2`, `-3`…), then the watcher lists it; toast "Imported ‹name›" | only `has-dialogs`; refuses files > 256 KiB (the store's cap); off in quiet mode (log `dialog-suppressed`) |
| Reload | `Button { kind: ghost }` | `store.reload()` + `start_watch()` | the cheap way out when the folder was deleted |
| Theme files | caption | `store.user_dir()` | |
| Start with Windows | `ToggleRow` | `Autostart::set_enabled(on)`, then the state read back (Task Manager may have it off [V gallery app.rs:446-467]) | only `has-autostart`. Command: `"<exe>" --background` with the tray, `"<exe>"` without. Hint: "Starts in the tray." / "Starts with the window open." When `is_stale()` (the Run value starts another copy of the app, e.g. a debug build): hint "Starts another copy of this app (…path…). Switch off and on to point it here." The app never rewrites a stale value on its own: a dev build would steal the installed app's entry |
| Close button hides to tray | `ToggleRow` | `close_to_tray.set(on)`, saved | only `has-tray`; default off (Q4) |
| About | text | `meta` + `CARGO_PKG_VERSION` | the three GPL lines; "Built with Slint 1.19.1 (GPLv3) and native-ui-kit." |
| Third-party licences… | `Button` → kit `Dialog` (`panel-width` 560, primary "Close", body a `ScrollArea` with `AppState.notices`, monospace) | `nuk::notices::THIRD_PARTY` (WP1: JetBrains Mono OFL 1.1 text, the Nerd Fonts icon-set table, the kit's MIT OR Apache-2.0, Slint's GPLv3 notice, Lucide ISC when used) | satisfies R17 for every app |

Accessibility: every control has its kit `label`; the cards' titles are their group names; the Tab order is the visual order; the banner's action is a Tab stop; the Dialog traps Tab and returns the focus to its opener (PopupWindow [V phase-3 §4.6]).

### 5.4 The theme editor page (`ui/pages/themes.slint`, theme_editor)

```
┌ title bar ───────────────────────────────────────────────────────┐
│ [← Settings]  Themes                                              │  ghost Button + title
│ ThemeEditor { }  (fills the rest: wide layout at ≥ 760 px)        │
└───────────────────────────────────────────────────────────────────┘
```

- The page hides nothing of the window chrome; the editor gets the full content width (960 px by default: the wide layout [V narrow-below 760]).
- **Back** (button, Escape when no popup is open, the title bar's Settings button, `Ctrl+,`, the tray's Settings): `editor.request_close(done)` → the Unsaved dialog when dirty → `done(true)` switches to Settings. The preview ends with the draft (R10).
- Entering opens the selected theme (a built-in opens read-only with Duplicate as the way to edit [V phase-4 §6.3]).

### 5.5 Home page and the example app widget

`ui/pages/home.slint`: a title "{{display_name}}" (from `AppState.display-name`), one `HeroCard`, a primary `Button` "Show a toast" (`AppState.toast-demo()` → `toasts.show("Hello from …")`) and a standard `Button` "Open settings", and the text "Start here: ui/pages/home.slint."

`ui/widgets/hero-card.slint`, imported as `@app/widgets/hero-card.slint` (the DESIGN §4b library pattern):

```slint
import { Theme } from "@nuk/tokens.slint";
import { GlassSurface, Material } from "@nuk/glass.slint";
import { Icon, Icons } from "@nuk/icon.slint";
import { AppTheme } from "@app/app-tokens.slint";
/// An app-owned widget built on kit parts: a glass card with a band in the app's hero colours.
export component HeroCard inherits Rectangle {
    in property <string> title;  in property <string> text;
    GlassSurface { material: Material.regular;  /* band: @linear-gradient(90deg, AppTheme.t.hero-a, AppTheme.t.hero-b), text in AppTheme.t.on-hero */ }
}
```

It reads only `Theme.t.*` that widgets may read and its own `AppTheme.t.*`; it draws no rims, tints or blur itself (the glass rule [V phase-3 §4.3]).

### 5.6 `ui/app.slint` (exports)

```slint
import { Theme } from "@nuk/tokens.slint";
import { TitleBar } from "@nuk/title-bar.slint";
import { KitRoot } from "@nuk/root.slint";
import { Toast } from "@nuk/toast.slint";
import { Button, ButtonKind, ButtonSize } from "@nuk/button.slint";
import { Icons } from "@nuk/icon.slint";
import { AppState } from "state.slint";
import { HomePage } from "pages/home.slint";
import { SettingsPage } from "pages/settings.slint";
// {% if theme_editor %} import { ThemesPage } from "pages/themes.slint"; {% endif %}

export { Theme, KitTokens } from "@nuk/tokens.slint";
export { WindowChrome } from "@nuk/chrome.slint";
export { KitToast } from "@nuk/root.slint";
// {% if theme_editor %}
export { KitThemeEditor } from "@nuk/theme-editor.slint";
export { KitColorText, KitColorParse } from "@nuk/color-field.slint";
// {% endif %}
export { AppTheme, AppTokens } from "app-tokens.slint";
export { AppState } from "state.slint";
// {% if tray %} export { AppTray } from "tray.slint"; {% endif %}

export component AppWindow inherits Window {
    title: AppState.display-name;
    icon: @image-url("assets/app.png");
    no-frame: true;  background: transparent;  resize-border-width: 6px;
    min-width: 480px;  min-height: 360px;  max-width: 16384px;  preferred-width: 960px;  preferred-height: 640px;
    default-font-family: Theme.t.font.family;  default-font-size: Theme.t.font.body;
    KitRoot {
        Rectangle { background: Theme.t.bg; }
        VerticalLayout {
            TitleBar { title: AppState.display-name; icon: @image-url("assets/app.png"); /* the Settings toggle button */ }
            if AppState.page == "home": HomePage { }
            if AppState.page == "settings": SettingsPage { }
            // {% if theme_editor %} if AppState.page == "themes": ThemesPage { } {% endif %}
        }
        Toast { }
    }
}
```

(`max-width: 16384px` avoids the gallery's "window shrinks to the page's maximum" trap [V gallery.slint:86-88].)

---

## 6. Quiet mode and the control channel

### 6.1 Recommendation: yes, in the kit, behind one app feature

Every generated app must be testable the same focus-safe way as the gallery: the owner may be in a fullscreen game while a script runs. Copying the gallery's `quiet.rs` (383 lines) and the generic half of `control.rs` into every app would repeat test infrastructure in every repo. So WP1 moves them into `nuk-shell`, unchanged in behaviour, and the gallery uses the kit copies:

| `nuk-shell` feature | Content (from) | Dependencies |
|---|---|---|
| `quiet` | `nuk_shell::quiet`: `enabled(flag)`, `platform(on, size) -> Platform`, `layout(size)`, `show(&ui, log)`, `install(&chrome)`, `hwnd_value(&Window)`, the placement unit tests (from `gallery/src/quiet.rs`, all of it) | `chrome`, `windows/Win32_Graphics_Gdi`, `Win32_UI_HiDpi`, `Win32_UI_WindowsAndMessaging` (already in `chrome`), `serde_json` (the log callback's payload) |
| `control` | `nuk_shell::control`: `start(opts, log, handler)` (stdin reader thread, numbering, `control-ready` / `control-refused` / `control-eof`, the result line format), `Reply` (answer later from another thread), `capture(hwnd) -> Picture` (PrintWindow `PW_RENDERFULLCONTENT` into a DIB), `Picture::pixel`, `write_png` (from the generic half of `gallery/src/control.rs`) | `quiet`, `windows/Win32_Storage_Xps`, `serde_json`, `png` |

```rust
pub mod control {
    pub type Log = std::rc::Rc<dyn Fn(&str, serde_json::Value)>;
    pub struct Options { pub literal_quiet: bool }            // the kit refuses the channel without it (R15)
    pub enum Answer { Now(serde_json::Value), Later }          // Later: the handler keeps the Reply
    pub struct Reply { /* n, line; Send */ }
    impl Reply { pub fn send(self, r: Result<serde_json::Value, String>); }   // any thread → UI thread → log line
    /// Built-in commands handled before the app's: `shot <path>` and `pixel <x> <y>` of the window whose HWND
    /// `main_hwnd` returns (`quiet::hwnd_value`), and `quit`.
    pub fn start(opts: Options, log: Log, main_hwnd: Box<dyn Fn() -> Option<isize>>,
                 handler: impl Fn(&str, &[&str], Reply) -> Result<Answer, String> + 'static);
    pub struct Picture { pub width: u32, pub height: u32, pub bgra: Vec<u8> }
    pub fn capture(hwnd: isize) -> Result<Picture, String>;
    pub fn write_png(path: &std::path::Path, pic: &Picture) -> Result<(), String>;
}
```

WP1 may adjust these signatures (the gallery's `shot` also writes the compare window); the wire format is fixed: `{"t":…,"ev":"control","n":<n>,"cmd":"<line>","ok":true,"result":{…}}` or `"ok":false,"error":"…"`, byte-compatible with the gallery scripts [V control.rs:226-231].

App side: feature `test-control = ["nuk-shell/control"]`; `src/control.rs` (`#[cfg(feature = "test-control")]`) holds the app's command table:

| Command | Result |
|---|---|
| `ping` | `{ page, theme, visible, tray, quiet, app_id }` |
| `page <home\|settings\|themes>` | as the UI does (themes only with the editor) |
| `theme <id>` | `store.select`; `{ apply_ms, accent }` |
| `themes` | `[{ id, name, mode, status }]` |
| `reload` | `{ ms }` |
| `material <theme\|none\|acrylic\|mica\|mica-alt>` | as the Select; `{ backdrop }` (what `store.resolved()` applies) |
| `settings` | the text of `settings.json` |
| `autostart on\|off\|query` | `{ name, enabled, stale, command }` (autostart) |
| `close-to-tray on\|off` | (tray) |
| `close` | `window.dispatch_event(CloseRequested)` on the main window: what the X does [V phase-2 §9.5] |
| `editor dup <id>` / `editor set <path> <value>` / `editor save` / `editor state` | (theme_editor) the model calls of the gallery's `demo-cmd theme-editor` subset [V demo/theme_editor.rs:177-293] |
| `shot <path>`, `pixel <x> <y>`, `quit` | the kit's built-ins |

Quiet-mode rules the template keeps (R14): no tray unless `--quiet-tray`; activation and tray Show log `bring-to-front-suppressed`; Import and Open-folder are off; `--background` never shows; a window hidden by close-to-tray is never shown again in quiet mode (a second show would activate it).

### 6.2 Cost

Both features are off in a normal build (`default = []`): 0 bytes, no `png`. The gallery measured the channel at about 0.3 MB [V phase-4 WP4 notes].

---

## 7. Where the proof sample lives

- **Generated into `target\template-check\`** inside the kit checkout, which `.gitignore`'s `target/` already ignores [V]; `cargo clean` removes it with everything else. Three variants: `full\` (all services on, editor on, `kit_source = path`), `minimal\` (all services off, editor off, `path`), `git\` (all on, `kit_source = git`, never built).
- `--no-workspace` on every `cargo generate` call, and the generated `[workspace]` table, keep the kit workspace untouched (R18). The kit's `members` list is explicit [V root Cargo.toml], so neither `templates/app` nor the samples ever join `cargo build --workspace`.
- The generated `rust-toolchain.toml` is the nearest one, so rustup uses it, not the kit's [U: rustup picks the closest file; both say 1.100.1 anyway].
- **Shared target dir** `target\template-check\target` for both built variants (`CARGO_TARGET_DIR`), so a rerun is incremental and Slint compiles once per profile and feature set.
- **Lock file:** before the first build the script copies the kit's `Cargo.lock` into each variant, so the samples build with the versions the kit was tested with; Cargo adds the root package and drops what it does not need [U: Cargo keeps compatible locked versions]. The script then compares the `slint`, `wgpu`, `winit` and `windows` versions in the sample's lock with the kit's (S7). A real app in `git` mode resolves fresh; the README says to copy the kit tag's `Cargo.lock` if exact versions matter.
- The owner may generate a sample anywhere else (for example `<workspace>\nuk-sample`); nothing in the template depends on the location.

---

## 8. Startup in minutes (what "minutes" means)

| Step | Expected [U] |
|---|---|
| `cargo install cargo-generate --locked` (once) | 2–4 min |
| `cargo generate … --silent` | < 5 s |
| First `cargo build` (cold, Slint + wgpu + kit) | 3–6 min on this machine |
| `cargo build` in a shared, warm target dir | < 1 min |

WP3 records the real times. The "minutes" claim is the owner's work, not the compiler's: no file needs a hand edit before the first run.

---

## 9. The proof: `templates/scripts/check-template.ps1`

One script, two parts. The static part opens no window and can run any time. The GUI part runs only with `-Gui`, under the focus watcher, holding the machine-wide GUI lock the gallery scripts use (`Local\nuk-gallery-gui-run` [V run-watched.ps1:26]), so it never overlaps a gallery run. Helpers in `templates/scripts/common.ps1` (`Start-App`, `Send-Control`, `Wait-Log`, `Stop-App`), modelled on `gallery/scripts/common.ps1` [V], dot-sourcing `tools/win/common.ps1` for the read-only Win32 helpers (never `W.Input.cs`).

### 9.1 Static part (no window)

| Id | Step | Pass |
|---|---|---|
| S1 | `cargo generate --version` | `0.26.x`; else print the install command and stop |
| S2 | generate `full`, `minimal`, `git` with `--path templates\app --silent --vcs none --no-workspace --destination target\template-check --name <n> --define …` (every placeholder given) [V flags `args.rs`] | exit 0, three folders |
| S3 | `minimal` has no `ui/tray.slint`, `src/tray.rs`, `ui/pages/themes.slint`, no `tray`/`autostart`/`single-instance`/`dialogs` in `Cargo.toml`, no `theme-edit`; `full` has them all | file and string checks |
| S4 | PNGs byte-equal to the template's | SHA-256 |
| S5 | the `slint` pin of each generated `Cargo.toml` equals the kit's `=1.19.1` | string compare |
| S6 | no `{{` or `{%` left in any generated text file | grep empty |
| S7 | copy the kit `Cargo.lock`; after the build: `slint`, `wgpu`, `winit`, `windows` versions equal the kit's | `cargo tree -i` / lock parse |
| S8 | `full`, `minimal`: `RUSTFLAGS=-D warnings cargo build`, `cargo build --features test-control` | exit 0 |
| S9 | `full`, `minimal`: `cargo clippy --all-targets --features test-control -- -D warnings` | exit 0 |
| S10 | `full`, `minimal`: `cargo test` (T1–T5) | all pass |
| S11 | `full`, `minimal`: `cargo build --release`; record the exe size; also `--release --features test-control` for G13 | exit 0; sizes in the notes (expected: full ≈ size-c 29.5 MB + chrome/tray/autostart/toast, minimal ≈ size-a 24.8 MB + chrome/toast [V phase-4 WP4 table]; over full 32 MiB or minimal 27 MiB → explain in the notes, not a failure) |
| S12 | `git`: `cargo metadata --no-deps --format-version 1 --manifest-path target\template-check\git\Cargo.toml` | exit 0 (see 2.3 for the fallback) |
| S13 | timings of S2, the cold and the warm `full` build | recorded |
| S14 | the kit is untouched: `git status --porcelain` shows nothing new outside `target\` | empty |

### 9.2 GUI part (`-Gui`, quiet, under `fg-watch.ps1`)

Every run: `--quiet --control stdin --log <scratch>\<n>.log --app-id nuk-sample-check --themes-dir <scratch>\themes`, started hidden (`New-HiddenProcessInfo` [V gallery common.ps1]), the debug `test-control` build of `full` unless stated. Never UI Automation, never a focus API, never the cursor, never a click on the tray.

| Id | Check | Pass |
|---|---|---|
| G1 | start | `control-ready`; `quiet-shown` with `fg_pid_before == fg_pid_after`; the window found by title, ex-style has `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW` (W.Read) |
| G2 | tray creation: second start with `--quiet-tray` | `tray-shown` with `ok: true`; watcher unchanged. The icon is not clicked (owner check P1) |
| G3 | default theme | `ping` → `builtin:nuk-sample-dark`; `theme` result accent = the `accent` placeholder; DWM attribute 20 (dark mode) = 1 [V gallery check method] |
| G4 | theme switch | `theme builtin:liquid-light` → `applied`, `apply_ms` ≤ 100 (R19), DWM attribute 20 = 0, the page pixel at the title bar's left padding changed; switch back |
| G5 | theme-file drop | copy `gallery\themes-sample\ocean.json` into the themes dir → `list-changed` with `user:ocean` within 2 s and **not** selected (ListOnly); `theme user:ocean` → applied; edit its accent in the file → `applied user:ocean` again within 2 s; copy `broken.json` → listed with `Warnings(3)` |
| G6 | window material | `material none` → `settings` has `"window-material": "none"`, `backdrop` = `None`; `material theme` → back to Mica |
| G7 | autostart (skipped, with a SKIP line, when the value `nuk-sample-check` already exists) | `on` → `HKCU\…\Run\nuk-sample-check` = `"<exe>" --background`; `query` enabled, not stale; `off` → no Run value **and** no `StartupApproved\Run` value (R16); anything the run created and left is removed and reported as a failure |
| G8 | close-to-tray | `close-to-tray on`, `close` → process alive, window not visible (W.Read), log `hidden-to-tray`; `quit` → exit 0. New run: `close-to-tray off`, `close` → the process exits within 3 s |
| G9 | single instance | while a run is up, start a second process with the same `--app-id --page settings` (hidden) → it exits within 3 s with code 0; the first logs `activation` with `--page settings` and `bring-to-front-suppressed`; `ping` page = settings |
| G10 | theme editor | `page settings`, `page themes`, `editor dup builtin:nuk-sample-dark`, `editor set kit.accent #3aa0ff`, `editor save` → `nuk-sample-dark-copy.json` in the themes dir with the one-key minimal JSON [V phase-4 WP4 save flow]; `page settings` → the preview ended (an `applied` of the selection) |
| G11 | pictures | `shot` of home, settings, themes (dark) and settings (Liquid Light, brand light) → `docs\design\phase-5-shots\` (git-ignored, WP3 adds the line) |
| G12 | `minimal` variant | G1, G4, `close` → exits (no tray: the loop ends with the window) |
| G13 | release `test-control` build of `full` | G1, G4, `quit` |
| G14 | watcher | 0 foreground-pid changes, 0 cursor-clip changes over the whole GUI part (exit 2 of the watcher = stop and report, the existing rule) |
| G15 | cleanup | `%APPDATA%\nuk-sample-check` removed, scratch removed, registry values of G7 gone |

Exit codes: 0 all pass, 1 a check failed or threw, 2 the watcher saw a change.

---

## 10. Load only what you use (what each switch costs)

| Off | What disappears |
|---|---|
| `tray` | `nuk-shell/tray` → `slint/system-tray`; `tray.slint`, `tray.rs`, the close-to-tray row; the loop becomes `run_event_loop()` |
| `autostart` | `nuk-shell/autostart` (registry code), the row, the `autostart` command |
| `single_instance` | `nuk-shell/single-instance` (mutex, pipe, three threads) |
| `dialogs` | `nuk-shell/dialogs` → `rfd`; the Import button |
| `theme_editor` | `nuk/theme-edit`; `theme-editor.slint` and `color-field.slint` are not imported (0 bytes even if they were [V phase-4 WP4: a2 = b = a]); about 4.7 MB [V] |
| `test-control` (feature, default off) | quiet mode, the channel, `png` |

Always on: chrome (the look is the point), `theme-files`, `theme-watch` (owner decision), toasts (feedback of the settings actions), the kit widgets the pages use. The minimal variant's size (S11) is the floor of an app that keeps the chrome.

---

## 11. Accessibility and safety notes

- The settings page and the editor page are kit widgets only; their accessible names and roles are the kit's (phase-3 §4.9). Narrator and 125 / 150 % scaling are owner checks (P2, P4).
- The Import button copies a user-chosen file into the app's own folder and never executes it; the store parses it with its caps (256 KiB, 64 files [V phase-2 notes]).
- "Open themes folder" passes the path as one argument to `explorer.exe`, never through a shell [V app.rs:488].
- The test channel can write the Run key and PNG files anywhere: that is why it exists only in a `test-control` build and only with the literal `--quiet` (R15). The template README repeats this.
- The autostart value of a test run is the test app id, never the real `AUTOSTART_NAME` (4.5), so a check never touches the owner's real entry.

---

## 12. Work packages

Waves: **WP1 ∥ WP2**, then **WP3**. WP2 writes the template against the API of sections 4.9 and 6.1; its build checks run once WP1 is merged into its worktree.

### WP1: kit additions (wave 1)

Owns: `crates/nuk-shell/{Cargo.toml,src/lib.rs,src/quiet.rs (new),src/control.rs (new)}`, `crates/nuk/{src/lib.rs,src/notices.rs (new),src/theme/mod.rs,src/theme/edit.rs (only the read-only rule and base view for app built-ins),src/theme/tests.rs,src/theme/edit/tests.rs}`, `gallery/{Cargo.toml,src/main.rs,src/app.rs,src/control.rs,src/measure.rs,src/quiet.rs (deleted)}`, `Cargo.lock`, `docs/design/phase-5-notes-wp1.md`.

1. `nuk_shell::quiet` (feature `quiet`) and `nuk_shell::control` (feature `control`), section 6.1; the gallery uses them (its command table, its `measure` statistics and its `App` stay in the gallery; the gallery's `test-control` feature becomes `["nuk-shell/control"]`).
2. `ThemeStoreConfig::builtin_theme` (section 4.9) with tests: B1 listed after the kit's built-ins, `Origin::Builtin`; B2 select, persist, a new store restores it; B3 the editor opens it read-only and Duplicate writes `extends: builtin:<stem>`; B4 a warning or a bad `extends` → `StoreError::Builtin`; B5 a user theme may extend it; B6 `default_theme` may name it; B7 a clash with a kit stem → error. Stop and report (fallback of 4.9) if the change reaches `resolve` or the compose rules.
3. `nuk::notices::THIRD_PARTY: &str` (the OFL text by `include_str!` of `ui/fonts/OFL.txt`, the Nerd Fonts icon-set table, the kit licence line, the Lucide ISC text when an icon uses it) and a test that it contains the OFL title.

Check:

```
RUSTFLAGS=-D warnings cargo build --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p nuk-shell --no-default-features --features control,renderer-femtovg-wgpu --all-targets -- -D warnings
cargo build -p nuk-shell --no-default-features --features chrome,renderer-femtovg-wgpu    (quiet and control off: unchanged)
cargo test --workspace                                       (+ B1–B7, the moved quiet tests, the notices test)
cargo test -p nuk --features theme-edit
cargo build -p nuk-gallery --features test-control
run-watched.ps1 -Script check-themes.ps1 / check-compare.ps1 / check-autostart.ps1
   → the same PASS lines as before the move, "0 check(s) failed", watcher 0 changes
```

### WP2: the template (wave 1)

Owns: `templates/app/**`, `templates/README.md`, `docs/design/phase-5-notes-wp2.md`.

1. Install cargo-generate 0.26.0 (`cargo install cargo-generate --locked --version 0.26.0`).
2. Write the tree of 4.1, `cargo-generate.toml` and `pre.rhai` (2.4), the files of sections 4 and 5, the tests of 4.12, `templates/README.md` (both modes, the commands of 2.1, the placeholder table).
3. Confirm the [U]s it meets: binary copy (2.2), `run_event_loop()` ending without the tray (4.4), the window icon (4.10), `.liquid` handling with `include`.

Check (after WP1 is in its worktree): S2–S6, S8–S10 of section 9.1 by hand or with a draft of the script; `cargo run` of `full` **with `--quiet`** under `gallery\scripts\fg-watch.ps1` for 10 s (window appears on the quiet monitor, watcher 0 changes). No unquiet run.

### WP3: the proof script, the run, the notes (wave 2)

Owns: `templates/scripts/{check-template.ps1,common.ps1}`, `.gitignore` (one line: `docs/design/phase-5-shots/`), `docs/design/phase-5-notes.md`, `docs/design/phase-5-owner-checks.md`. May fix template bugs it finds in `templates/app/**` (noted in the notes file).

1. Write the script of section 9.
2. Run the static part, then `-Gui`.
3. Write the notes: every result, the sizes, the timings, the lock comparison, the [U] outcomes, and the owner checks:
   - P1 tray by hand: left click shows, the menu has Show, Settings, Quit; Quit removes the icon; close-to-tray both ways.
   - P2 Narrator over Settings and the editor page; Tab order.
   - P3 look: the window, the title bar icon, the taskbar icon, Mica on a light and a dark wallpaper, an inactive window, both brand themes.
   - P4 125 % and 150 % scaling: Settings at 480 px wide, the editor's narrow layout.
   - P5 the `[patch]` route once the remote exists: `git` mode + `.cargo/config.toml` from the example builds against the local kit.
   - P6 autostart in Task Manager: "Start with Windows" on → listed, Enabled; after a reboot the app starts in the tray.
   - P7 a second launch while hidden in the tray brings the window back.
   - P8 Import theme file… (with `dialogs` on): the file dialog is modal; the imported theme shows in the picker.

Check: `check-template.ps1` exit 0; `check-template.ps1 -Gui` exit 0 (watcher 0 changes); `git status` lists only the files WP1–WP3 own.

---

## 13. Phase 5 done check

```
cargo test --workspace                                                 exit 0 (kit unchanged in behaviour; B1–B7 pass)
cargo clippy --workspace --all-targets -- -D warnings                  exit 0
run-watched.ps1 -Script check-themes.ps1                               0 failed, watcher 0 changes (gallery on the kit's quiet/control)
powershell -NoProfile -ExecutionPolicy Bypass -File templates\scripts\check-template.ps1        exit 0
   (S1–S14: three variants generated; full and minimal build with -D warnings, clippy clean, T1–T5 pass, release sizes recorded)
powershell -NoProfile -ExecutionPolicy Bypass -File templates\scripts\check-template.ps1 -Gui   exit 0
   (G1–G15: quiet, tray created, theme switch ≤ 100 ms, file drop listed and live, material persisted,
    autostart on/off with no value left, close-to-tray both ways, second launch forwarded, editor saves, watcher 0 changes)
git status --porcelain                                                 only templates/**, crates/nuk*/**, gallery/** (WP1), .gitignore, docs/design/phase-5-*
```

Plus `phase-5-owner-checks.md` handed to the owner.

---

## 14. Risks

| Risk | Effect | Mitigation |
|---|---|---|
| Liquid eats a `{{`/`{%` that is code | a broken generated file | the `include` list; S6 greps for leftovers; included files avoid `format!("{{")` |
| `[patch]` needs the original git URL on first resolution [U] | the co-development route fails until the remote exists | the proof uses `path` mode; P5 after the remote exists |
| `cargo metadata --no-deps` still touches git [U] | S12 fails offline | fallback in 2.3 |
| A fresh resolve picks newer transitive versions | the sample differs from what the kit tested | S7: the kit lock is copied and compared |
| `builtin_theme` grows into the store's compose rules | WP1 overruns; regressions in the store | the stop rule and fallback of 4.9 (accent as an app token) |
| Moving quiet/control breaks the gallery scripts | Phase 2–4 checks stop working | the wire format is fixed (6.1); WP1 reruns three gallery scripts |
| A tray icon in quiet mode (G2) | an icon appears briefly in the owner's notification area | only with `--quiet-tray`, never clicked; Slint's tray calls `SetForegroundWindow` only when its menu opens [V phase-2 notes]; the watcher proves it |
| cargo-generate's rustfmt step reformats generated Rust | diffs against the template | expected; the template's Rust is rustfmt-clean so the change is whitespace from Liquid only |
| cargo-generate 0.27 changes behaviour | the template stops generating | `cargo_generate_version = ">=0.26.0, <0.27.0"`; the README names the install version |
| A dev build's autostart entry replaces the installed app's | the wrong exe starts at login | the app never rewrites a stale value by itself (5.3); tests use the test app id |

---

## 15. Questions for the owner

**Answered 2026-12-03:** (1) the owner asked the orchestrator to create the GitHub repo with `gh`; URL and first tag (`v0.1.0`) are filled in once the repo exists (publishing details confirmed separately). (2) Yes, add `ThemeStoreConfig::builtin_theme`; the accent recolours kit widgets. (3) Embed the exe icon and version info now. (4) Keep the defaults (close-to-tray off, autostart hidden in tray, dialogs off, theme editor on). (5) Offer a licence choice, GPL-3.0 default, `slint-royalty-free` shows Slint's AboutSlint notice. (6) Apps with their own themes still list Liquid Dark / Liquid Light.

Original questions:

1. **Kit repository URL and first tag.** The template defaults `kit_git` to `https://github.com/OWNER/native-ui-kit` and `kit_tag` to `v0.1.0` (the workspace version is 0.1.0 [V]). What will the URL be, and is `v0.1.0` the tag Phase 5 should name?
2. **App built-in themes (`builtin_theme`) in the kit.** Recommended, so the `accent` placeholder recolours the kit widgets of a generated app (and Better-Mic can ship its brand themes the same way). The alternative is no kit change, with the accent used only by the app's own widgets. Which?
3. **Exe file icon and version info** (Explorer, Task Manager's name, the publisher): it needs a build dependency (`embed-resource` or `winresource`) and the Windows SDK's `rc.exe`. Add it to the template now, or later?
4. **Defaults:** close-to-tray off; autostart starts the app hidden in the tray; dialogs off; the theme editor on (+4.7 MB). Keep these?
5. **Licence choices:** GPL-3.0-or-later (default) and GPL-3.0-only. Should a third choice exist for a closed app (Slint royalty-free: then the About section needs Slint's `AboutSlint` widget or the Slint badge)?
6. **Theme list:** the picker shows the kit's Liquid Dark and Liquid Light next to the app's own two themes. Keep them, or hide the kit's built-ins in apps that ship their own?

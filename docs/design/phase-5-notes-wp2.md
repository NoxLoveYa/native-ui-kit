# Phase 5 WP2 notes: the app template

Status: built December 3, 2026 on `b9be4d9` (uncommitted). Spec: `phase-5-app-template.md` §2, §4, §5, §6.1, §4.9, §10–§12, §15 (owner answers). WP1 (`nuk-shell` features `quiet` and `control`, `ThemeStoreConfig::builtin_theme`, `nuk::notices::THIRD_PARTY`) was **not in the tree** while this was built: the template is written against the §4.9 / §6.1 API, and everything that needs it waits for WP3 (list below).

## Files

`templates/README.md` (both modes, commands, placeholder table, licence choice) and `templates/app/`:

| File | What |
|---|---|
| `cargo-generate.toml`, `pre.rhai` | placeholders, conditionals, `include` list; reserved-name and length check, `year`, `kit_path` default |
| `Cargo.toml.liquid`, `build.rs`, `rust-toolchain.toml`, `.gitignore`, `.cargo/config.toml.example`, `slint-project.json` | manifest (git/path switch, per-service features, `test-control = ["nuk-shell/quiet", "nuk-shell/control"]`), `nuk_build::compile` + winresource, the `[patch]` route, the Slint LSP file |
| `src/main.rs` | `Args`, startup order, `store_config`, `ui` module with the glue macros, tests T1–T5 (+ 3 small ones) |
| `src/app.rs`, `src/settings.rs`, `src/meta.rs`, `src/tray.rs`, `src/control.rs` | `App` and `Log`; `Settings`/`Material`, `free_stem`, the callback wiring; identity constants; tray; the `test-control` command table |
| `ui/app.slint`, `state.slint`, `app-tokens.slint`, `tray.slint` | window, `AppState`, `AppTokens`/`AppTheme`, `AppTray` |
| `ui/pages/{home,settings,themes}.slint`, `ui/widgets/{hero-card,slint-credit}.slint` | pages, the example app widget, the Slint credit (licence switch) |
| `themes/{app,brand}-{dark,light}.json` | app token defaults; the app's two built-in themes |
| `assets/app.ico`, `ui/assets/{app,tray}.png`, `LICENSE`, `README.md` | exe icon (16/24/32/48/64 px, PNG-in-ICO, scaled from the gallery's 64 px `app.png`), window and tray icons (copies of the gallery's), GNU GPL v3 text (gnu.org, verbatim), the generated app's README |

## Placeholders

`project-name` is cargo-generate's. All the others:

| Name | Default | Check |
|---|---|---|
| `display_name` | `My App` | `^[A-Za-z0-9][A-Za-z0-9 ._+&'()-]{0,63}$` |
| `app_id` | `dev.example.my-app` | `^[A-Za-z0-9._-]{1,64}$` |
| `publisher` | `""` | `^[A-Za-z0-9 ._+&'(),-]{0,64}$` |
| `description` (new) | `A native Windows 11 app built on native-ui-kit` | one line, `^[A-Za-z0-9][A-Za-z0-9 ._+&'(),:;!?-]{0,119}$` |
| `version` (new) | `0.1.0` | `^[0-9]+\.[0-9]+\.[0-9]+$` |
| `accent`, `accent_light` | `#2ee6d6`, `#077066` | `^#[0-9a-fA-F]{6}$` |
| `license` | `gpl-3.0` | choices `gpl-3.0`, `slint-royalty-free` |
| `tray`, `autostart`, `single_instance`, `theme_editor` | `true` | bool |
| `dialogs` | `false` | bool |
| `kit_source` | `git` | choices `git`, `path` |
| `kit_git` | `https://github.com/NoxLoveYa/native-ui-kit` | `^https://[^"\s]+$` |
| `kit_tag` | `v0.1.0` | `^v[0-9]+\.[0-9]+\.[0-9]+$` |
| `kit_path` (asked only for `path`) | `<repo>` | `^[^"\\]+$` |

`pre.rhai` also sets `year` (`system::date().year`; it returns a date object, not a string) and `kit_path = ""` when it was not asked.

## Generation (what ran)

`cargo install cargo-generate --locked --version 0.26.0` → 6 min 3 s, `cargo generate --version` = `cargo-generate 0.26.0`.

Four samples in `target\template-check\` (git-ignored), each with `--silent --vcs none --no-workspace --destination target\template-check --name <n>` and a `--define` for every placeholder (the destination folder must exist). The helper that built the command is in the session scratchpad; the shape:

```text
cargo generate --path templates\app --silent --vcs none --no-workspace --destination target\template-check --name full ^
  --define display_name="Template full" --define app_id=dev.example.tpl-full --define publisher="Example Co" ^
  --define description="Sample full of the nuk app template" --define version=0.1.0 --define accent=#2ee6d6 --define accent_light=#077066 ^
  --define license=gpl-3.0 --define tray=true --define autostart=true --define single_instance=true --define dialogs=true ^
  --define theme_editor=true --define kit_source=path --define kit_path=<repo> ^
  --define kit_git=https://github.com/NoxLoveYa/native-ui-kit --define kit_tag=v0.1.0
```

| Variant | Differences | Result |
|---|---|---|
| `full` | all services, `dialogs=true`, editor, `path`, gpl | exit 0, 30 files |
| `minimal` | `tray`, `autostart`, `single_instance`, `dialogs`, `theme_editor` all false, `path` | exit 0, 26 files |
| `rf` | like `full`, `license=slint-royalty-free` | exit 0, no `LICENSE`, no `license` key in `Cargo.toml` |
| `git` | like `full`, `kit_source=git` | exit 0, no `slint-project.json` |

Each prints `Formatting the generated files` (cargo-generate runs rustfmt on the generated Rust) and `Done!`.

## Checks run, and the ones that waited

| Check | Result |
|---|---|
| S2 generate the variants | pass (above) |
| S3 `minimal` has no `ui/tray.slint`, `src/tray.rs`, `ui/pages/themes.slint`, `ui/assets/tray.png`, and no `tray`, `autostart`, `single-instance`, `dialogs`, `theme-edit` in `Cargo.toml`; `full` has all | pass |
| S4 PNG, ICO and `LICENSE` byte-equal to the template (SHA-256) | pass in all four variants (`LICENSE` absent in `rf`, `tray.png` absent in `minimal`, as intended) |
| S5 the `slint` pin of every generated `Cargo.toml` is `=1.19.1` like the kit's | pass |
| S6 no `{{`, `{%`, `{#` left in any generated text file | pass (empty grep) |
| S12 `cargo metadata --no-deps --format-version 1` on `git` | pass: exit 0, `git` dependencies parsed, nothing fetched |
| `cargo check --all-targets` on a **shimmed copy** of `full`, `minimal`, `rf` | pass, no template warning. The shim removes the two `.builtin_theme(...)` lines and `.default_theme(...)`, replaces `nuk::notices::THIRD_PARTY` with a string, and sets `test-control = []`; the copies live in `target\template-check\shim-*`, the template is untouched. It compiled the real Slint (`build.rs` via `nuk-build`), all glue macros, the editor glue, the royalty-free `AboutSlint` path, `Ctrl + ","` as a `KeyBinding` key, and the winresource step with the real `rc.exe` |
| `cargo clippy --all-targets` on the shims of `full` and `minimal` | clean (only the shim's own `unused variable: name`) |
| `cargo test` on the shim of `full`: T3 `settings_round_trip`, T4 `arguments`, `the_control_channel_needs_the_literal_quiet_flag`, `non_unicode_arguments_do_not_panic`, `imported_theme_names_are_free` | 5 passed |
| a missing `rc.exe` (`RC_PATH=C:\nonexistent\rc.exe`) | the build stops: `embedding the exe icon and version info failed: …` followed by how to install the SDK. Not a silent skip |

**Waited for WP1/WP3** (they need `builtin_theme`, `notices`, `nuk-shell/{quiet,control}`):

- the real `cargo build` / `cargo check` of any sample with the unshimmed source, and `cargo build --features test-control` (the `test-control` feature does not even resolve without `nuk-shell/quiet` and `control`: Cargo says so);
- T1 `brand_themes_pass_contrast`, T2 `app_token_files_match_the_struct`, T5 `app_id_is_valid` (all load the app's built-in themes);
- every run: `--quiet`, the control commands, G1–G15, the 10 s quiet run under `fg-watch.ps1` (**no window was started**; nothing GUI ran);
- release build, exe sizes, S7 lock comparison, S14 (kit untouched: `git status` shows only `templates/`, this file and what other sessions edit);
- [U] "`run_event_loop()` ends without the tray" (§4.4): not run; the minimal variant's `run()` ends in `slint::run_event_loop()`.

The kit's `target\` and `Cargo.lock` were not touched (shared target dir `target\template-check\target`, lock files copied into the shims; `cargo update` was not run).

## [U] outcomes

| [U] | Outcome |
|---|---|
| Binary files outside `include` are copied untouched (§2.2) | **Yes**, hashes equal (S4) |
| `.liquid` with `include` | The `.liquid` suffix is stripped, and `include` is matched against the **stripped** name (`"Cargo.toml"` in the list). A file in the list is rendered; any other file is copied as it is. Probe (a scratch copy of the template): `ui/pages/home.slint` with `{{display_name}}` outside `include` stayed `{{display_name}}`; `src/meta.rs` inside it became `Probe`; a `probe.txt.liquid` **not** in `include` lost its suffix and was **not** rendered. So the suffix alone does not render a file: it must be in the list |
| Hidden folder `.cargo/` and `.gitignore` are generated | **Yes** (and `.cargo/config.toml.example` is rendered through `include`) |
| `cargo metadata --no-deps` does not fetch git sources (§2.3) | **Yes**, S12 |
| Window icon `icon: @image-url(...)` on `AppWindow` (§4.10) | **Compiles.** That winit shows it as the taskbar / Alt+Tab icon is for owner check P3 |
| `run_event_loop()` ends when the last window closes (no tray) | **Open**: WP3 run |
| Rhai `variable::is_set`, `variable::set`, `abort`, `system::date().year` | work as used |

## The icon and version info tool: `winresource` 0.1.34

A build-dependency of the generated app only (`[build-dependencies]` of its `Cargo.toml`); the kit has none. Chosen over `embed-resource` because it fills the version-info block from fields (an `.rc` template with Liquid would have been needed otherwise) and finds the SDK itself: `RC_PATH`, else `HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots\KitsRoot10`, newest kit, host-architecture `rc.exe`. It adds `winresource`, `toml` and a few small crates to the **app's** `Cargo.lock` (not the kit's).

- Icon: `assets/app.ico` (new, root of the app; the window and tray use the PNGs). Generated here from `gallery/ui/assets/app.png` by System.Drawing: 5 PNG entries (16, 24, 32, 48, 64 px). The README tells the app author to supply 16/32/48/256.
- Version info, from the placeholders through `[package]` and `[package.metadata.winresource]`: `FileVersion`/`ProductVersion` = `version`; `ProductName` and `FileDescription` = `display_name` (Task Manager shows `FileDescription` as the app name); `Comments` = `description`; `CompanyName` = `publisher`; `LegalCopyright` = `Copyright (C) <year> <publisher>`; `OriginalFilename`/`InternalName` from the project name.
- **`rc.exe` found on this machine:** yes, `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe` (also 10.0.14393 to 10.0.17134 kits; not on `PATH`, winresource finds it through the registry). The build script ran with it in every `cargo check` above.
- Missing SDK: `build.rs` panics with the text "embedding the exe icon and version info failed: … This needs rc.exe from the Windows 10/11 SDK. Install it (…, or `winget install Microsoft.WindowsSDK.10.0.26100`), or set RC_PATH…" (`RC_PATH` is also a rerun trigger). Verified with a bogus `RC_PATH`.
- Not verified: the resulting exe's Details tab and icon in Explorer (needs a built exe: WP3, owner check P3).

## The licence choice

`license` = `gpl-3.0` (default) or `slint-royalty-free`:

| | `gpl-3.0` | `slint-royalty-free` |
|---|---|---|
| `LICENSE` | GNU GPL v3 text | not written (`[conditional.'license != "gpl-3.0"'] ignore`) |
| `Cargo.toml` `license` | `GPL-3.0-or-later` | omitted (`publish = false`; the app author adds a `license` or `license-file`) |
| About card | copyright line, the three GPL lines ("GPL-3.0-or-later. This program comes with ABSOLUTELY NO WARRANTY; …"), "Built with Slint 1.19.1 (GPLv3) and native-ui-kit." | copyright line, no licence line, Slint's `AboutSlint` widget |
| `ui/widgets/slint-credit.slint` | a `Text` | a wrapper of `AboutSlint` that sets `Palette.color-scheme` from the app theme's `bg` (`Theme.t.bg.to-hsv().value < 0.5`), so the logo is visible on Liquid Light even on a dark system |
| README | "If this app is ever not GPL …" | the condition, "do not remove it" |

This replaces the spec's `GPL-3.0-or-later` / `GPL-3.0-only` choice (owner answer 5): there is no `-only` option now.

### `AboutSlint` finding (Slint 1.19.1, read in the local registry)

- `AboutSlint` is exported by `std-widgets.slint` of every style (`i-slint-compiler-1.19.1/widgets/*/std-widgets.slint`, defined in `widgets/common/about-slint.slint`). It imports `ScrollView` and `Palette` from `std-widgets-impl.slint` and draws `MadeWithSlint-logo-{dark,light}.svg` plus "Version 1.19.1 / https://slint.dev/"; a click opens slint.dev.
- **Import cost, measured** (generated `app.rs` of the `rf` vs the `full` sample, both with the same options except the licence): 8 247 467 vs 8 176 395 bytes, **+71 KB of generated Rust (+0.9 %)**. `AboutSlint` ×107 and one `MadeWithSlint` reference appear only in `rf`; no `ScrollView`, no style widget. So it does not pull a widget library; the executable cost was not measured (no release build yet; WP3 records the sizes of `rf` if wanted).
- **Terms** (`i-slint-compiler-1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`, "Slint Royalty-free Desktop, Mobile, and Web Applications License", v2.0, §2 "License Conditions - Attribution"): the Software may be distributed as part of an Application if You do **either** (a) "Display the `AboutSlint` widget in an 'About' screen or dialog that is accessible from the top level menu of the Application. In the absence of such a screen or dialog, display the widget in the 'Splash Screen'", **or** (b) "Display the Slint attribution badge on a public webpage, preferably where the binaries of your Application can be downloaded from". **Finding: a static in-app "Made with Slint" badge is not what the licence asks for.** Its in-app option is the `AboutSlint` widget itself; the badge option is for a public web page. So the template uses the widget, and the README of a royalty-free app says so. If the owner prefers (b), the app would still need the badge on its download page (not in the template's reach).
- Also relevant: §3 forbids distributing an Application "that exposes the APIs, in part or in total, of the Software" (an app on the kit does not re-export Slint's API) and removing licence notices from the source.

## Deviations from the spec

1. **Placeholders added:** `description` and `version` (owner: version info "from the placeholders: product name, publisher, version, description"). `license` choices changed as the owner answered.
2. **`accent-soft` follows the accent** in the brand themes (`<accent>1f` dark, `<accent_light>14` light: the kit's own alpha), where the spec said "accent-soft and on-accent stay the kit's". A teal soft fill under a blue accent looked wrong. `on-accent` stays the kit's; T1 checks every required pair.
3. **`serde` is not a dependency** (settings are read with `serde_json::Value` so a wrong value of one key keeps the others; `serde_json` only). T2 goes through `ThemeStore::app_tokens::<ui::AppTokens>()` (the colour strings of a theme need the store's conversion; a plain `from_str` would not read `"#rrggbb"`).
4. **`nuk::focus_glue!` and `export { KitFocus }`** added (the editor and `Dialog` use `KitFocus`; the gallery has both). `SelectOption` is exported too (`theme_editor_glue!` looks it up at the call site).
5. **Settings page uses two-way bindings** (`value <=> AppState.theme-id`, `checked <=> AppState.autostart`) instead of the spec's mirror wrapper: `Select` and `ToggleRow` document two-way binding as the answer to the binding trap, and Rust re-writes the property on a failure.
6. **Theme editor page is a `Rectangle` with an explicit-size editor**, not a `VerticalLayout` child: a layout child made Slint report a binding loop (`KitRoot.width → … → ThemeEditor.narrow`) at build time. Same sizing as the gallery's page.
7. **Title bar Settings button** toggles Home ↔ Settings (it is a plain `checked` ghost button, not `toggle: true`, which would end its binding). `Ctrl+,` is a `KeyBinding` in `KitRoot` and always opens Settings.
8. **"Open the file in its folder"** of the editor opens the file's folder with Explorer (one argument), not Explorer with the file selected, so it needs no `dialogs` feature and no raw argument.
9. **`--no-activate` is not accepted** (only the literal `--quiet`); `NUK_QUIET=1` works through `nuk_shell::quiet::enabled`.
10. **Startup error box:** with `dialogs` on, `main` shows the native message box and then returns the error; the app has a small `block_on` for it (no event loop exists yet). Without `dialogs` the error is only the exit code, as the spec says.
11. **Tray that cannot be created:** logged (`tray-shown {ok:false}`), the close button then quits, and `--background` shows the window anyway (spec had no case for it).
12. **Control channel arguments:** `Options { literal_quiet }` is `--control stdin && --quiet`. The command table follows §6.1 and the `nuk_shell::control::{start, Options, Answer, Log}` / `nuk_shell::quiet::{enabled, platform, show, install, hwnd_value}` signatures as written there: **WP3 must reconcile them with what WP1 actually ships** (`src/control.rs`, `src/main.rs`, `src/app.rs::show`). `editor` has `dup`, `set`, `save`, `state` only.
13. **Not added:** a `LICENSE` for `slint-royalty-free`; a `Cargo.toml` `license` for it; the theme submenu in the tray.

## For WP3

- Run `cargo build`, `cargo build --features test-control`, `cargo clippy --all-targets --features test-control -- -D warnings` and `cargo test` on unshimmed `full`/`minimal`/`rf`. Expect T1 to be the first place a bad `accent` shows up. Check the two shims' "unused variable `name`" is the only thing the shim added.
- `Cargo.lock`: the samples need `winresource` (+ `toml` and friends) added to the kit's lock; S7's comparison (`slint`, `wgpu`, `winit`, `windows`) should still hold: in the shim runs Cargo reported only `Adding winresource v0.1.34` after copying the kit's lock.
- The `kit_path` default in the placeholder is `<repo>`; the proof passes it explicitly.
- Owner checks to add to `phase-5-owner-checks.md`: the exe icon and Details tab (version info), the taskbar icon from `AppWindow.icon`, `AboutSlint` in a royalty-free sample on both themes, `Ctrl+,`.

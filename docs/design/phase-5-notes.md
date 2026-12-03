# Phase 5 notes: the proof of the app template (WP3)

Status: built and run December 3, 2026 on `3c60b42` (uncommitted: WP3's files and the template fixes below). Spec: `phase-5-app-template.md` §9 (the proof), §12 WP3, §13 (done check), §15. Earlier notes: `phase-5-notes-wp1.md` (the kit's quiet, control, built-in themes, notices), `phase-5-notes-wp2.md` (the template). Owner checklist: `phase-5-owner-checks.md`.

Result: **the Phase 5 done check passes.** `check-template.ps1` exit 0 (S1 to S15, 0 failed), `check-template.ps1 -Gui` exit 0 (G1 to G15, 0 failed, watcher 0 changes), `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, `run-watched.ps1 -Script check-themes.ps1` 23 PASS, "0 check(s) failed", watcher 0 changes.

## What WP3 added

| File | What |
|---|---|
| `templates/scripts/check-template.ps1` | The proof. No argument: S1 to S15, no window. `-Gui`: G1 to G15, quiet, under `gallery\scripts\fg-watch.ps1` and the `Local\nuk-gallery-gui-run` lock. `-OwnerSwitchOk`: a foreground change that no process of the run caused is noted, not exit 2. Exit 0 all passed, 1 a check failed or threw, 2 the watcher saw a change |
| `templates/scripts/common.ps1` | `Start-App`, `Send-Control`, `Wait-Log`, `Stop-App`, `Invoke-Cargo`, `Check`, lock-file reader. Modelled on `gallery/scripts/common.ps1`; dot-sources `tools/win/common.ps1` (reads only: `W.Read.cs`, never `W.Input.cs`) |
| `.gitignore` | one line: `docs/design/phase-5-shots/` |
| `docs/design/phase-5-notes.md`, `docs/design/phase-5-owner-checks.md` | this file; P1 to P8 with result columns |
| `templates/app/**` | four template fixes (below) |

Run it:

```text
powershell -NoProfile -ExecutionPolicy Bypass -File templates\scripts\check-template.ps1          # static, about 10 min warm, 20 min cold
powershell -NoProfile -ExecutionPolicy Bypass -File templates\scripts\check-template.ps1 -Gui     # needs the static part's samples; builds the test-control exes itself (no-op when fresh)
```

Where things go: samples `target\template-check\tpl-full|tpl-minimal|tpl-rf|tpl-git`, shared `CARGO_TARGET_DIR` `target\template-check\target`, release exe copies `target\template-check\bin\`, scratch `%TEMP%\nuk-template-checks\`, pictures `docs\design\phase-5-shots\`. Every build of the proof uses the same `RUSTFLAGS=-D warnings`, so the dependencies compile once per profile. The script leaves the kit's working tree and `Cargo.lock` as it found them (S14 compares `git status --porcelain` and the lock's SHA-256 before and after).

## Template fixes (`templates/app/**`)

| # | Bug | Found by | Fix |
|---|---|---|---|
| 1 | The default dark `hero-b` `#7a5cff` under `on-hero` `#0b0d10` is 4.45:1, under the 4.5:1 the template's own test requires | T1 `brand_themes_pass_contrast` failed in all three built samples ("dark: on-hero on hero-b is 4.45:1, needs 4.5:1"). It is exactly what T1 is for | `hero-b` is `#8a6dff` (5.29:1) in `themes/app-dark.json` and in the `AppTheme` default literal of `ui/app-tokens.slint` (the two must match). Light was already fine (6.0 and 6.7:1) |
| 2 | `cargo build/clippy --features test-control` of an app without the tray (the `minimal` variant) failed under `-D warnings`: `Args::quiet_tray`, `App::close_to_tray` and `App::bring_to_front` have no caller there | S8 and S9 on `tpl-minimal` | `#[allow(dead_code)]` with a comment on those three items (`src/main.rs`, `src/app.rs`). Only the tray and single-instance blocks call them |
| 3 | The control channel had no way to see the whole Settings page: the About card is below the fold of the fixed 960x640 window, and the brief wants it on the pictures | G11 | new `test-control` command `size <w> <h>` (logical px, 360..4000) in `src/control.rs`, listed in its header comment. A test-only addition; a normal build has none of it |
| 4 | (WP2's open item, closed) the template calls the kit's `quiet`/`control` API exactly as WP2 wrote it | S8 | **no change needed**: WP1's shipped API (`Target`/`Targets`, `Picture::pixel` returning `Option<[r,g,b,a]>`, `Log` = `quiet::LogFn`, the four-argument `start`) compiled against the template unchanged in `full`, `minimal` and `rf`, with `-D warnings` and clippy |

Left alone on purpose: spec §6.1's text still shows the pre-WP1 signatures (WP1 listed the differences in `phase-5-notes-wp1.md`; the spec file is not in WP3's list), and `phase-2-skeleton-notes.md` still names `gallery/src/quiet.rs` and `control.rs`.

## Static part: S1 to S15

All pass, exit 0 (last run: warm target dir; the cold run is the one before it, same results).

| Id | Result | Detail |
|---|---|---|
| S1 | pass | `cargo generate --version` prints `cargo generate-generate 0.26.0` (the tool's own odd string; the script matches the version only) |
| S2 | pass | `tpl-full` 30 files, `tpl-minimal` 26, `tpl-rf` 29, `tpl-git` 29. Each generates in 0.2 to 0.35 s (1.1 to 1.6 s for all four) |
| S3 | pass | `tpl-minimal` has none of `ui/tray.slint`, `src/tray.rs`, `ui/pages/themes.slint`, `ui/assets/tray.png` and none of `tray`, `autostart`, `single-instance`, `dialogs`, `theme-edit` in `Cargo.toml`; `tpl-full` has all; `tpl-git` has `git`+`tag` dependencies and no `slint-project.json` |
| S4 | pass | 14 files (`app.png`, `tray.png`, `app.ico`, `LICENSE`) byte-equal (SHA-256) to the template's in all four samples; `tpl-rf` has no `LICENSE` and no `license` key |
| S5 | pass | kit `=1.19.1`; all four samples `=1.19.1` |
| S6 | pass | no `{{`, `{%` or `{#` left in any generated text file of the four samples |
| S7 | pass | with the kit's `Cargo.lock` copied in first: `slint 1.19.1`, `wgpu 30.0.2`, `winit 0.30.13`, `windows 0.62.2` in every built sample, equal to the kit's. Each sample adds only its own package and `winresource` to the lock (Cargo kept the rest, `toml` and friends were already in the kit's lock) |
| S8 | pass | `tpl-full`, `tpl-minimal`, `tpl-rf`: `cargo build` and `cargo build --features test-control`, `RUSTFLAGS=-D warnings` |
| S9 | pass | `cargo clippy --all-targets --features test-control -- -D warnings` on the same three |
| S10 | pass | `cargo test`: `tpl-full` 8 passed, `tpl-minimal` 7 passed (no import test without `dialogs`), `tpl-rf` 8 passed; `tpl-full --features test-control` passes too. T1 to T5 by name, below |
| S11 | pass | release builds and sizes, below |
| S12 | pass | `cargo metadata --no-deps` on `tpl-git`: exit 0, package `tpl-git`, `nuk` source `git+https://github.com/NoxLoveYa/native-ui-kit?tag=v0.1.0`, nothing fetched. The kit repo is empty, so `git` mode is only generated and parsed |
| S13 | recorded | timings below |
| S14 | pass | `git status --porcelain` and the SHA-256 of `Cargo.lock` equal before and after |
| S15 (added) | pass | version info and icon of the release exes, below |

### T1 to T5 (generated tests)

| Id | Test | `tpl-full` | `tpl-minimal` | `tpl-rf` |
|---|---|---|---|---|
| T1 | `brand_themes_pass_contrast` | pass | pass | pass |
| T2 | `app_token_files_match_the_struct` | pass | pass | pass |
| T3 | `settings_round_trip` | pass | pass | pass |
| T4 | `arguments` (+ `the_control_channel_needs_the_literal_quiet_flag`, `non_unicode_arguments_do_not_panic`) | pass | pass | pass |
| T5 | `app_id_is_valid` | pass | pass | pass |
| | `imported_theme_names_are_free` (`dialogs` only) | pass | n/a | pass |

T1 failed first time on the dark hero colour (fix 1): it named the pair and the ratio, as designed.

### Release sizes (S11)

| Exe | Bytes | MiB | Spec expectation | |
|---|---|---|---|---|
| `tpl-full` (all services, editor, GPL) | 31 959 552 | **30.48** | about 29.5 + chrome, tray, autostart, toast; under 32 MiB | in range |
| `tpl-minimal` (no tray, autostart, single instance, dialogs, editor) | 27 316 224 | **26.05** | about 24.8 + chrome, toast; under 27 MiB | in range |
| `tpl-rf` (like full, `slint-royalty-free`) | 32 007 680 | **30.52** | none | |
| `tpl-full` + `test-control` | 32 177 152 | 30.69 | none | the channel is +0.2 MiB |

- **`AboutSlint` costs 48 128 bytes (47 KiB) of executable**: `tpl-rf` minus `tpl-full`, identical options, only the licence differs (and `tpl-full` has a one-line Slint credit `Text` where `tpl-rf` has the widget). That closes the open item of WP2's notes (it measured +71 KB of generated Rust, +0.9 %, not the exe).
- The editor and the services together cost `tpl-full` − `tpl-minimal` = 4.43 MiB.

### Timings (S13)

| Step | Cold (empty `target\template-check\target`; crates.io sources already downloaded) | Warm (same dir, the final run) |
|---|---|---|
| `cargo generate` of one sample | 0.2 to 0.35 s | 0.2 to 0.3 s |
| `cargo build`, `tpl-full` debug | **83.6 s** | 47.1 s (the template changed, so the app crate and the build script rebuilt) |
| `cargo build --features test-control`, `tpl-full` debug | 59 s | 42 s |
| no-op rebuild | 0.5 s | 0.4 s |
| `tpl-minimal` debug / + `test-control` | 49 s / 49 s | 27 s / 23 s |
| `tpl-rf` debug / + `test-control` | 34.5 s / 27.6 s | 19 s / 24.8 s |
| clippy `tpl-full` / `minimal` / `rf` | 61 / 29 / 14 s | 56 / 15 / 20 s |
| `cargo test` `tpl-full` / `minimal` / `rf` | 22 / 11 / 20 s | 30 / 17 / 29 s |
| `cargo build --release`, `tpl-full` / `minimal` / `rf` | 159 / 88 / 81 s | 77 / 39 / 76 s |
| `cargo build --release --features test-control`, `tpl-full` | 130 s | 79 s |

"Minutes" (§8): generate, then `cargo run` is **about 1.5 minutes** to a running debug window on this machine from an empty target dir (the spec expected 3 to 6; the machine is fast, and the kit crates are small next to wgpu). No file needed a hand edit. A first build needs the crates.io downloads on top, which this run did not time.

### The exe's icon and version info (S15)

Read from the release exes with `(Get-Item exe).VersionInfo` and `EnumResourceNames` (as data, nothing runs):

| | `tpl-full` | `tpl-rf` | `tpl-minimal` |
|---|---|---|---|
| ProductName / FileDescription | Template Full | Template RF | Template Minimal |
| CompanyName | Example Co | Example Co | Example Co |
| FileVersion / ProductVersion | 1.2.3 / 1.2.3 (the `version` placeholder) | 0.1.0 / 0.1.0 | 0.1.0 / 0.1.0 |
| LegalCopyright | Copyright (C) 2026 Example Co | same | same |
| OriginalFilename / InternalName | tpl-full.exe / tpl-full | tpl-rf.exe / tpl-rf | tpl-minimal.exe / tpl-minimal |
| Comments | Sample full of the nuk app template | Sample royalty-free of the nuk app template | Sample minimal of the nuk app template |
| Icon resources | `RT_GROUP_ICON` 1, `RT_ICON` 5 | same | same |

`[System.Drawing.Icon]::ExtractAssociatedIcon` of each exe, scaled 8x: `docs\design\phase-5-shots\icon-tpl-full.png` (also `-rf`, `-minimal`): the teal rounded square with the "n" of the kit's app icon, 842 colours, not the generic exe icon. Explorer's own rendering of it and the Details tab are owner check P3.

## GUI part: G1 to G15

Every run is the `test-control` build with `--quiet --control stdin --log <scratch> --app-id nuk-tpl-check --themes-dir <scratch>\themes`, started hidden, under the watcher and the lock; one run at a time. Debug builds except G13.

| Id | Result | Detail |
|---|---|---|
| G1 | pass | `control-ready`; `quiet-shown` with `fg_pid_before == fg_pid_after`; the window found by the `hwnd` of `quiet-shown`, title "Template Full", ex-style `0x8000190` (`WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW` set), not the foreground window. Repeated in every run |
| G2 | pass | `--quiet-tray`: `tray-shown {"ok":true}`, `ping` tray true, watcher unchanged; the icon was not clicked. (An icon showed in the notification area for the length of the run, as the spec said) |
| G3 | pass | default theme `builtin:tpl-full-dark`; `theme` accent `#2ee6d6ff` (the `accent` placeholder, with alpha); DWM attribute 20 = 1; the picker lists `builtin:liquid-dark`, `liquid-light` and the app's two |
| G4 | pass | `theme builtin:liquid-light`: `applied` in **0.55 ms** in the store (1.1 ms from the command; limit 100 ms), DWM attribute 20 = 0, page pixel (20, 300) `#141517` to `#f4f5f6`; back: 0.6 ms, attribute 1 |
| G5 | pass | `ocean.json` dropped: `list-changed` with `user:ocean` in **165 ms**, not selected (`ListOnly`), status `Warnings(1)` (the gallery's file carries `app.stripe-a`, a gallery token this app does not know, so the strict app section warns); `theme user:ocean` applies, accent `#3aa0ff`; the accent edited in the file: `applied user:ocean` again **176 ms** after the save; `broken.json`: `Warnings(3)` listed in 155 ms |
| G6 | pass | `material none`: `settings.json` `"window-material": "none"`, `backdrop` `None`; `material theme`: `Mica` |
| G7 | pass | `autostart on`: `HKCU\...\Run\nuk-tpl-check` = `"...\target\template-check\target\debug\tpl-full.exe" --background`; `query`: enabled, not stale, named by the test id (never the real name); `off`: no Run value and no `StartupApproved\Run` value (R16). Nothing left; the script would have removed and failed on a leftover |
| G8 | pass | `close-to-tray on`, `close`: process alive, Slint `visible` false, Win32 `IsWindowVisible` false; `quit`: exit 0. New run, `close-to-tray off`, `close`: the process exits within 3 s (code 0). The spec's `hidden-to-tray` log line does not exist in the template (the kit's close handler logs nothing); the visibility reads replace it |
| G9 | pass | a second launch (`--quiet --app-id <id> --page settings`, hidden; `--quiet` as a guard so a failed handover could never show an active window) exits in under 3 s with code 0; the first logs `activation` with `--page settings` and `bring-to-front-suppressed {"why":"activation"}`; `ping` page `settings`; the window is not the foreground window |
| G10 | pass | `page themes`; `editor dup builtin:tpl-full-dark` gives `user:template-full-dark-copy` (the stem comes from the display name, not the project name), editable; `editor set kit.accent #3aa0ff`; `editor save`: one new file with `extends: builtin:tpl-full-dark` and a `kit` object of one key `accent: #3aa0ff`; `page settings`: no open draft and an `applied` of the selection (the preview ended). `editor state`'s `preview` stays `true`: it is the editor's toggle, not whether a preview is live |
| G11 | pass | pictures below |
| G12 | pass | `tpl-minimal`: G1, G4 (0.58 ms), `ping` tray false, `close` ends the process with code 0 (so §4.4's [U], that the loop ends with the last window without the tray, is **confirmed**) |
| G13 | pass | release `tpl-full` with `test-control`: G1, G4 (0.17 ms in the store), `quit` exit 0 |
| G14 | pass | the watcher of the final run: 0 foreground-pid changes, 0 window changes, 0 cursor-clip changes, 0 rows with the foreground in a process of the run |
| G15 | pass | `%APPDATA%\nuk-tpl-check` gone, no Run or `StartupApproved` value, no process of the run left |

### Startup

Process start to the `quiet-shown` log line, quiet mode, measured from `Process.Start` in the script (it includes loading the exe, wgpu setup, the store, the first show and its inactive-window placement):

- release `tpl-full` with `test-control`: **1255, 866, 846 ms** (median 866 ms; the first of a series is slower because the file is cold in the cache);
- debug `tpl-full`: 1614 ms in the final run (1072 and 3819 ms in the two earlier runs: the first start of a freshly linked debug exe is the slow one).

### Pictures (G11)

`docs\design\phase-5-shots\` (git-ignored): `{full,rf}-{dark,light}-{home,settings,themes,settings-about}.png`, 16 files, all above 60 KB, plus the three icon pictures. "dark" is the app's own `<name>-dark` theme, "light" its `<name>-light`. `settings-about` is Settings in a 960x1000 window (the `size` command), which shows the About card. Observed:

- `full`: the About card has the copyright line, the three GPL lines, "Built with Slint 1.19.1 (GPLv3) and native-ui-kit." and "Third-party licences…".
- `rf`: the About card has the copyright line and Slint's `AboutSlint` widget (the "#MadeWithSlint" pill, "Version 1.19.1 https://slint.dev/") on both themes, readable on the light one; no GPL lines, no `LICENSE`.
- Home: the hero band in the app's colours (teal to violet), "Show a toast", "Open settings". The editor page shows the built-in theme read-only with "Duplicate it to make your own".
- The `AboutSlint` widget is large (about 240 px tall); an app that cares can wrap it smaller only if the Slint licence's wording allows it (not checked).

### The watcher during the GUI runs

Three GUI runs of the final script (the first two helped fix the script, not the app):

1. A script bug (`$exe` and `$Exe` are the same variable in PowerShell: the G11 loop overwrote the table of executables) failed run A's second half, G7, G12 and G13. Watcher exit 0.
2. Fixed; every G passed but G10's two checks (my own: a one-element array unrolled to a string, and `state.preview` is the toggle). **Watcher exit 2**: four foreground changes, `another app` to `a game` to a window with no title to `another app Premium` to `another app`. The owner changed windows on a machine in use. Checked as the brief says: every `quiet-shown` of that run has `fg_pid_before == fg_pid_after` (6840, 19460, 26508), no process the run started was ever the foreground (0 rows), and the foreground pids in the watcher's rows (5216 a game, 8496 a titleless window, 19460 another app, 26508 another app) are not ours. Noted and continued; the script has `-OwnerSwitchOk` for this case.
3. The final run: watcher exit 0, 0 changes, 0 rows with the foreground in our processes, 0 failed. That is the one in the result line above.

No UI Automation, no focus API, no cursor move, no tray menu, no dialog; the second launch logged `bring-to-front-suppressed` and did not bring anything to the front.

## [U] outcomes closed here

| [U] | Outcome |
|---|---|
| `run_event_loop()` ends when the last window closes (no tray, §4.4) | **Yes**: G12, `tpl-minimal`, `close` exits with code 0 within 3 s |
| `AppWindow.icon` is the window's icon | The title bar icon shows in every picture; the taskbar and Alt+Tab icon is owner check P3 |
| The exe's icon and version info through `winresource` | **Yes** (S15): all placeholders in the Details data, one icon group with five sizes |
| `cargo metadata --no-deps` does not fetch git sources | Yes (S12), restated from WP2 |
| The `[patch]` route (§2.3) | Not testable: the kit remote is empty. Owner check P5 |
| Cargo keeps the kit's locked versions when its `Cargo.lock` is copied in | **Yes** (S7): `slint`, `wgpu`, `winit`, `windows` identical; only the app and `winresource` are new |
| rustup picks the sample's own `rust-toolchain.toml` | Not separated: both say 1.100.1; the builds use 1.100.1 |

## Differences from the spec's script (§9)

- Sample names are `tpl-full`, `tpl-minimal`, `tpl-rf`, `tpl-git` (the project name is the theme stem, `builtin:tpl-full-dark`), not `nuk-sample`; `tpl-rf` and S15 are added (the brief asks for `rf` and for the version info and icon).
- One `RUSTFLAGS=-D warnings` for every build, not only S8, so the dependencies compile once; clippy and tests run under it too.
- `-Gui` builds its own `test-control` exes (debug of the three, release of `tpl-full`); a no-op when the static part just ran. It needs the samples to exist.
- G8's `hidden-to-tray` log line, and G10's "an `applied` of the selection" together with the draft closed, are read as described above.
- `-OwnerSwitchOk` is new (the brief's rule for a watcher exit 2 that the app did not cause). Without it any watcher change is exit 2.

## Left open or for the orchestrator

- Spec §6.1 and `phase-2-skeleton-notes.md` still describe the pre-WP1 module layout (see "Left alone").
- The owner checks (`phase-5-owner-checks.md`): P1 to P8. P5 waits for the remote; the kit repo URL in the template defaults is the empty `NoxLoveYa/native-ui-kit`.
- The `ping` command does not report the accent (G3 reads it from `theme <id>`); if a check ever needs "which accent is on screen now" without selecting, add `accent` to `ping`.
- Stale scratch of WP2 (`target\template-check\full|minimal|rf|git|shim-*`) was deleted; it was git-ignored build output.
- `git status --porcelain` at the end: `.gitignore`, `templates/app/src/{app,control,main}.rs`, `templates/app/themes/app-dark.json`, `templates/app/ui/app-tokens.slint`, `docs/design/phase-5-owner-checks.md`, `templates/scripts/`, and this file. Nothing was committed.

## Done check output (trimmed)

```
cargo test --workspace                                         all ok (nuk 197 passed, nuk-shell 41, gallery 14, ...)
cargo clippy --workspace --all-targets -- -D warnings          Finished, exit 0
run-watched.ps1 -Script check-themes.ps1                       23 PASS, 0 check(s) failed, watcher exit 0 (0 pid changes, 0 clip changes)
check-template.ps1                                             0 check(s) failed, exit 0
check-template.ps1 -Gui                                        0 check(s) failed, exit 0, G14 watcher 0 changes
```

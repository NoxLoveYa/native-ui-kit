# HIG redesign, WP6 (app template): notes

Status: built, 2026-12-04. HEAD at the start was `44baf25`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md` (section 13 owner answers first, then 8.1, 8.2, 9 and 11 WP6) and `docs/design/phase-5-app-template.md`. WP5 (theme editor) ran in the same checkout at the same time; this file is about WP6 only. The work began in an earlier session that stopped when the project moved from D: to E:; that session's uncommitted files were reviewed and kept.

What WP6 delivered: the `cargo-generate` app template on the v2 design (sidebar + toolbar + content, Home on form rows, Settings as three panes, the theme editor as a page inside Settings, the licences Sheet), `last-pane` in `settings.json`, the new test-control commands `pane` and `notices`, Title Case copy, the README "v1 → v2" section, and the proof (`templates/scripts/check-template.ps1`) extended for all of it.

## 1. The layout of a generated app

`templates/app/ui/app.slint` is the wiring of WP4 section 1 (see `phase-hig-notes-wp4.md`), on the template's two pages:

- **Window:** 960 x 640 preferred, minimum 560 x 400, `narrow` below 760 px. Docked `Sidebar` (items Home, and Settings under the "App" header) plus an overlay `Sidebar` as the last child of the stage; the toolbar toggle opens the overlay in a narrow window.
- **Toolbar** (the one root element in the `TitleBar` slot): Home has one `ToolbarGroup` (Show Toast); Settings has the pane picker, `Segmented { toolbar: true; size: ButtonSize.small }`, between two `ToolbarSpacer`s; the editor page has Back, then the title "Themes". The toolbar's page title names the pane on Settings (General, Appearance, About) and is empty on the editor page (the editor draws its own, after Back).
- **Selection:** the editor is a place inside Settings, so the sidebar keeps Settings selected there (`page-wanted`, `nav-current`, `pick()`); Rust may refuse or delay a page change (unsaved draft), then the selection goes back to what shows.
- **Keys:** Ctrl+, opens Settings; Escape leaves the editor page like Back.
- **Pages** are built when they show (`if AppState.page == ...`), so each opens at the top.
- **Licences Sheet:** `Sheet { show-cancel: false; panel-width: 640px }` over the whole stage, driven by `AppState.notices-open` (the About pane sets it; the test channel can too); Done and Escape close it, and `closed` resets the flag. 640 px is wide enough for the 80-column lines of the notices text (at 560 px each line wrapped twice).
- **A build without autostart and without tray has no General pane** (`has-general`): the picker lists Appearance and About, and Settings opens on Appearance.

## 2. Pages

- **Home:** a centred column (`preferred-width` and `max-width` 720 px) in a `ScrollArea { edge-top: true }`: Large Title, a `FormSection` (a `LinkRow` to Settings, a `FormRow` with a Show Toast button) and the app-owned `HeroCard`.
- **Settings panes** (`ui/pages/settings.slint`): one `Pane` (scroll area with the scroll edge, a column of 600 px) and three panes. General: Startup (`ToggleRow` for autostart and close-to-tray, `first: true`, rows hidden by the `has-*` flags of `AppState`). Appearance: Theme (Select, problem row, window material, "Edit Themes…" link row) and Theme Files (open folder, import, reload; the row stacks under 520 px). About: icon, name, version, copyright, licence text, the Slint credit and the "Third-Party Licenses…" button.
- **A centred column asks for its width.** A layout with `alignment: center` gives an item its preferred width, and a column of rows has none: without `preferred-width` the first shots showed the form as a very narrow strip. The column asks for 600 px (720 px on Home) and gives way when the window is narrower (shown at 560 px).
- **The Slint credit** (royalty-free variant) is capped at 280 px and centred; unconstrained, `AboutSlint` fills the column (576 px wide). The condition 2(a) of the licence (display the widget in an About screen reachable from the top level) is kept: About is a pane of Settings, which is a sidebar row. The GPL variant is a centred line of text.
- **The editor toolbar:** Back and the title must have `horizontal-stretch: 0`. By default the Button and the Text each took a share of the free toolbar width, so Back sat in the middle of the bar and the title drifted to the right of it; with stretch 0 the trailing `ToolbarSpacer` takes the free width and Back, "Themes" stay together at the left.

## 3. Rust side

- `settings.json` gets `last-pane` (`general`, `appearance` or `about`); a missing value reads the default (General) and a wrong value (not text, or not one of the three) reads the default and adds a problem line to the parse result; in a build without a General pane `general` shows Appearance instead (`app.rs`). Keys that are not the app's are kept as before. T3 (`settings_round_trip`) covers the new key.
- Test-control commands (only in a `test-control` build): `pane <general|appearance|about>` (refused with the list of panes when unknown, or when the build has no General pane), `notices open|close`; `ping` reports `pane`.
- `known_page` in `src/app.rs` still names the pages; the theme editor page is only compiled with `theme_editor` on.

## 4. The proof (`templates/scripts/check-template.ps1`)

Static S1 to S15, GUI G1 to G17. What changed for v2:

- **G16** (new): `last-pane` is General on a first start, `pane appearance` writes it to `settings.json`, an unknown pane is refused, the second start opens Appearance, and `pane about` is saved without losing the other keys.
- **G17** (new): `notices open` and `notices close` answer.
- **G12** (minimal) also checks that `pane general` is refused.
- **G11** takes 16 pictures per variant (full and rf), in both themes: Home, the three Settings panes, the licences Sheet over About, the editor page, Home at 700 px (docked sidebar hidden) and Appearance at 560 px (the window's minimum). The brief asked for 14; the two at 560 px were added to show the panes at a narrow width.
- **S14** is scoped. It used to compare the whole `git status`; with other agents editing the working tree during a proof (a wave runs packages in parallel) it failed on their edits (the earlier static failure). It now compares what the proof can touch: a content hash of every file under `templates/`, `git status` of `Cargo.toml`, `Cargo.lock` and `templates`, and the lock's hash.
- **`kit_path`:** the proof passes the repo root it runs from (`$Root`, from the script's own folder), never a fixed drive path. The `kit_path` default in `templates/app/cargo-generate.toml` and `templates/README.md` is the repo's current place, `<repo>`.
- **`common.ps1`:** `CARGO_BUILD_WARNINGS=deny` instead of `RUSTFLAGS` (build-fix session, kept), and the samples keep their own `target\template-check\target` (separate workspaces).

## 5. Results (final runs, E:)

- **Static** (`check-template.ps1`): exit 0, 40 PASS, 0 FAIL: S1 to S12 and S15, S14 included. All three built samples build, clippy and test with warnings denied; T1 to T5 pass in each (8 tests in full and rf, 7 in minimal).
- **GUI** (`check-template.ps1 -Gui -OwnerSwitchOk`): exit 0, 73 PASS, 0 FAIL: G1 to G17 and S14. Every `quiet-shown` line has `fg_pid_before == fg_pid_after`, and the watcher csv has 0 rows with the foreground in a process of the run. The watcher still saw 8 foreground changes between the owner's windows (another app, another app, another app), so G14 would exit 2 without `-OwnerSwitchOk`; it was used for that reason only. Two earlier runs without the flag passed everything but G14 for the same reason (owner switches, 0 rows in an app process).
- **No residue:** `%APPDATA%\nuk-tpl-check` removed, no Run or StartupApproved value, no process left (G15).
- **Release exe sizes:** tpl-full 34.66 MiB, tpl-minimal 29.66 MiB, tpl-rf 34.70 MiB (test-control build of full 34.87 MiB). All three are above the 32/27 MiB the proof prints a note for. The size is the Slint renderer, the kit's bundled font and the wgpu stack (see the phase 5 notes); not a failure. I did not measure v1 against v2.
- **Startup** (release exe, process start to quiet-shown): 899, 827, 889 ms; the debug build 1032 ms.

## 6. Pictures

`docs/design/phase-hig-shots/` (git-ignored, they show the owner's desktop backdrop), for `<v>` in `full`, `rf` and `<mode>` in `dark`, `light`:

- `template-<v>-<mode>-home.png`
- `template-<v>-<mode>-settings-general.png`, `-settings-appearance.png`, `-settings-about.png`
- `template-<v>-<mode>-licenses-sheet.png`
- `template-<v>-<mode>-themes.png` (the editor page)
- `template-<v>-<mode>-home-narrow.png` (700 px)
- `template-<v>-<mode>-settings-appearance-narrow.png` (560 px)
- `template-icon-tpl-full.png`, `-tpl-minimal.png`, `-tpl-rf.png` (S15)

What the pictures show at 960 px: the Settings column is 600 px and centred in the 740 px beside the sidebar, Home is 700 px wide (720 is the maximum, 20 px padding each side), the editor toolbar reads Back, then Themes, and the royalty-free About pane has a 280 px Slint badge. At 560 px the column fills the width with 20 px padding and the sidebar is hidden.

## 7. Deviations and open points

- **S14 scoped** (section 4): the check is narrower in what it looks at, stronger in how (a content hash). Reason: parallel packages.
- **16 pictures, not 14** per variant (section 4).
- **`-OwnerSwitchOk` was needed** for the exit 0 of the GUI part (owner switches, nothing of the app in the foreground).
- **The licence notices text** is pre-wrapped at 80 columns by the kit's files, so a few lines still wrap by one word at 640 px. The text is `nuk::notices::THIRD_PARTY` (the kit's crate, set in `src/app.rs`); re-flowing it is a change in the kit, not in the template's pages, so it is left as it is.
- **The first-run narrow strip of the Settings panes** is fixed by `preferred-width` (section 2); the pane picker at 560 px fits (General, Appearance, About) without squeezing the title.
- **tpl-git** is generated and parsed only (the kit has no remote yet), as in phase 5.
- **Files outside `templates/**`** were not touched by WP6. Not run by WP6: the kit's `cargo clippy` / `cargo test` (the done check of WP7).

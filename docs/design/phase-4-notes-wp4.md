# Phase 4 WP4 notes: the theme editor UI, the gallery page, acceptance

Status: built December 3, 2026, on `e6e9a6b` (uncommitted). Spec: `phase-4-themes-editor.md` §6 (UX), §8.4 (Slint contract), §9 (load only what you use), §10 (TE1 to TE10, the scripts, the owner checks), §11 WP4, §12 (done check), §14 (owner answers). Contracts from `phase-4-notes-wp1.md` (with WP1b, WP1c), `phase-4-notes-wp2.md`, `phase-4-notes-wp3.md`.

## What was built

- **`crates/nuk/ui/theme-editor.slint`** (takes over the WP1 stub): the `KitThemeEditor` global and the five `KitEditor*` structs of §8.4 (with the additions below), and `ThemeEditor`. Wide layout (240 px theme list, then header, banner, tabs, filter and rows); narrow layout below `narrow-below` (760 px): the list is a `Select` "Theme" and Duplicate, Rename and Delete are in a "More" `Menu`. Header: name `TextField`, mode `Segmented`, extends `Select`, live preview `Switch`, Undo, Redo, Revert, Save, "Use this theme". One `Banner` (read-only, problems, a change on disk, the last refused edit) with the actions Duplicate, Reload (+ Keep mine), Save again, Delete. Tabs Colours, Glass (a level `Segmented`, the floor line, the note on the Shared values), Layout, Type, Motion, App (hidden when the theme has no app tokens), Check (the label counts the failing pairs), Issues (the label counts the problems). Rows come from the model: a `ColorField` per colour, a `Slider` and a number field per bounded number (the field alone for a free app number), a `Switch`, a `Segmented` per enum (the window material first in the Shared section, labelled "Window material: Off, Acrylic, Mica, Mica Alt": owner request, item d), a `TextField` per string; built-ins show text rows ("accent: #2ee6d6"). Overridden rows: an accent dot, "Overridden; inherited value … from …", a reset icon. Colour rows: a contrast chip (worst pair, icon and number). Check tab: one text element per pair with pass or fail in its label, links to the tokens of a failing pair (`jump`, then the row's control takes the focus). Issues tab. One kit `Dialog` for the Unsaved and Delete questions. Keys: Ctrl+S, Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z (the editor's `KeyBinding`s are found before `KitRoot`'s toast undo; a focused text field keeps its own Ctrl+Z). A hidden polite live region for the announcements.
- **Public functions of the component** (additive, used by the gallery's demo states and the probes): `show-tab(tab, level)`, `show-colour(path)`, `hide-colour()`; `out property narrow`.
- **Tests:** `tests/ui/p-theme-editor.slint` (the probe window), `tests/tests/checks/theme_editor.rs` (TE1 to TE10), one `nuk::glue!` line for the probe in `tests/src/lib.rs` and a `nuk::color_glue!` line in `tests/src/glue_editor.rs`.
- **Gallery:** `gallery/ui/pages/w-theme-editor.slint` (the page: the editor, its demo states, a footer with the app's accent as a pixel to read), `gallery/src/demo/theme_editor.rs` (the one `ThemeEditor` of the app, attached to both windows; `demo-cmd theme-editor …`; store and editor events as demo events), `gallery/scripts/shots-p4-editor.ps1`, `gallery/scripts/check-phase4.ps1`. The Shell page got the window material switch (`gallery/ui/pages/shell.slint`, `ui/state.slint`, `src/shell.rs`, `App::set_material` in `src/app.rs`, and a `material` command of the control channel).
- **Docs:** `phase-4-owner-checks.md`, this file.

## Changes outside the files WP4 owns (the orchestrator must accept them)

1. **The `nuk-tests` standalone build (the known issue).** Cause: the kit's `.slint` files embed SVG icons; the code Slint generates for such an app calls `sp::load_image_from_embedded_data`, which exists only with `i-slint-core`'s `image-decoders`. `slint` has no public feature for it; a renderer (femtovg) or `i-slint-backend-testing` switches it on, and nuk-tests had neither as a normal dependency, so `cargo build -p nuk-tests` alone failed with 33 errors (`cargo test -p nuk-tests` worked: the dev-dependency turns the feature on). Fix: `crates/nuk/Cargo.toml` depends on `i-slint-core` with `image-decoders`, declared in the workspace (`Cargo.toml`: `i-slint-core = { version = "=1.19.1", default-features = false }`). No new package (`Cargo.lock` gains one dependency line under `nuk`). So any app built against the kit compiles alone. Proof: `cargo build -p nuk-tests` and `cargo build -p nuk-gallery`, each on its own, finish (and the throwaway apps of the size measurement build with `nuk` and `slint` only).
2. **Contract additions (§8.4), all additive:**
   - `KitThemeEditor.theme-options: [SelectOption]`, written by `theme_editor_glue!` together with `themes` (the narrow layout's Select takes `[SelectOption]` and Slint cannot map one model to another). Macro change in `edit.rs`.
   - `KitEditorState.fails: int` (required contrast pairs that fail) and `has-app: bool` (the merged app section is not empty). Slint cannot count over a model, so the Check tab's label and the App tab's presence need them. `state_json` in `edit.rs`; the key test of the JSON follows.
   - `ThemeEditor::set_view` (WP3's `view_changed` handler) now publishes the `View` part to every window when the tab, the level or the filter changed. Without it a tab click in the main window left the compare window's tab bar on Colours while its rows were the glass rows. The window that made the change gets its own values back (no change; the callback runs synchronously).
3. **A WP3 bug found by the gallery: a built-in's preview had no app tokens.** Opening a built-in previews it (WP3 deviation 8). A built-in draft has no base to merge over, so its app section was empty and a window whose app struct has required fields (the gallery's `AppTokens`) refused the preview: "cannot apply theme tokens at `.`: missing field `patch-grey`" as the first thing on the page. `Draft::recompute` now takes the store's resolved app section of the built-in (`base_view(id).app`). Test E17 (`a_built_in_previews_with_the_app_defaults`); the App tab of a built-in lists the defaults.
4. **`ThemeEditor` root sizes.** Used as a direct child of a window (no explicit size) the component produced a Slint binding-loop warning ("deprecated and may cause panic at runtime"): its layouts change with `narrow`, which depends on the width. The root now has fixed `min/max-width/height`, `preferred-width/height` and stretch 1 (found with the size-measurement app; the gallery and the probes size it explicitly and never warned).
5. Small edits: `gallery/src/pages.rs` (the page is `Ready`), `gallery/src/app.rs` (`show_page` ends the editor's preview off its page, see below), `gallery/src/control.rs` (`material`), `edit/tests.rs` (E17, the state key list).

## How it works (the parts that are easy to get wrong)

- **Binding trap.** `Slider`, `Switch`, `Select`, `Segmented`, `TextField` and `ColorField` write their own value when the user acts, which ends a one-way binding (WP2's note). Every control sits in a small component (`ColourControl`, `NumberControl`, `FlagControl`, `TextControl`, `ChoiceControl`; `ViewTabs`, `LevelPicker`, `FilterBar`; the header controls in `ThemeEditor` itself) that keeps a private mirror of the model value and re-assigns it from a `changed` handler. Handlers cannot sit beside an element inside an `if` (Slint scoping), which is why the slider has its own small wrapper element and the tabs, the level picker and the filter are components.
- **Rows update in place.** The glue keeps the rows `VecModel` and calls `set_row_data` only where a row differs; a Slint `for` keeps its element for that row. TE7: a focused slider keeps the focus after its own row changes and after a sibling changes, and the model's address is the same.
- **Enums.** A model cannot be mapped in Slint: the Segmented's items are a literal of two, three or four entries indexed into `choices`; the words come from one pure function (`EditorFmt.choice`).
- **Focus requests.** Every row control has `focus-id: "te:<path>"`; `KitFocus.request` after a jump (a 60 ms timer lets the rows arrive), and `te-name` for the name field after Duplicate (a 400 ms flag, text not selected: `TextField` has no select-all call) and for the More menu's Rename.
- **Dialogs.** `state.dialog` drives one `Dialog` (`show()` / `close()` from a `changed` handler); Cancel, Escape and the scrim answer `cancel`, the primary button answers `save` or `delete`, the ghost "Discard changes" button in the body answers `discard`.
- **Probes need a tall window.** The testing backend finds only elements that are on screen, so rows below the ScrollArea's fold are not found; `ThemeEditorProbe` is 2600 px tall. The Tab order (TE6) is checked as the order of the focusable elements in the tree (Slint's Tab order is the tree order): the backend has no focus query. A scripted `Return` on a field needs the field to have the focus first (a default action opens the panel without it, and then Ctrl+S has no focus item to bubble from): TE10 takes the focus with `KitFocus.request("te:kit.accent")`.
- **The live preview and pages.** The preview restyles every window that follows the selection, so `App::show_page` calls `demo::theme_editor::on_page`: leaving the page turns the preview off, coming back restores it. An app embedding the editor does the same with `ThemeEditor::set_preview` (the component cannot see its own destruction).

## Deviations from §6 and §8.4

1. **App tab hidden** by `state.has-app` (§6.4 says "hidden when the merged app section is empty"; the contract had nothing to say it, so the field was added).
2. **Banner actions.** §6.9 gives a broken file "Open the file in its folder" and "Delete"; §7.3 gives an externally deleted file "Save again" and "Close". The Slint contract had no `reveal` or `close` callback, so a broken file offered Delete only, a deleted file Save again. **The reveal gap is closed (J6, decided yes by the owner, see "J6 follow-up" below):** a broken file and a file with problems now have "Open the file in its folder" in the banner. "Close" for a deleted file is still not there (no close callback; not part of J6).
3. **Check tab:** no glass floor report per level (§6.7); the Glass tab shows the floor line of the shown level and the page floor on Shared (`state.floor-text`). The reference text under the Check tab is two fixed sentences by mode, not the material's actual references.
4. **Row layout.** Each row is two lines: label, control, contrast chip, reset on the first; "Inherited from …" or the row's problem on the second, under the control. §6.4 sketches one line with the inherited text at the end. The label column is 208 px (the longest label, `glass.legibility.backdrop`, is 25 characters at 7.8 px).
5. **Check tab rows** are two lines too (the swatches, the label and the badge; the numbers and "needs 4.5:1" under it): five columns do not fit 520 px in a monospace font.
6. **Duplicate focuses the name field but does not select its text** (§6.3).
7. **No Rename item beyond the name field**: Rename in the More menu focuses the name field (the name is renamed there, and the file at Save).
8. **Header** is three rows (name and mode; extends and preview; actions) so that nothing wraps at 520 px; "Unsaved" sits after Save.
9. **Number rows** show the slider without its own value box and the exact field with the unit beside it.
10. **Probes TE1 to TE10** are as §10.2 except TE6 (tree order, see above).

## J6 follow-up: "Open the file in its folder" (owner decision, December 3, 2026, on `3a3192f`)

The gap of deviation 2 is closed. `nuk` cannot depend on `nuk-shell` (the dependency goes the other way), so the kit only **raises an event**; the app opens Explorer.

- **Contract (spec §8.4, §8.5):** `KitThemeEditor.reveal-file()` (callback); `KitEditorState.has-file: bool` (the open theme has a file: a user theme, broken or not) and `banner-file: bool` (the banner is about the file: it cannot be read, or it has problems; not for a notice, a change on disk, a built-in). `EditorActions::reveal_file`, wired by `theme_editor_glue!` to `ThemeEditor::reveal`.
- **Model:** `ThemeEditor::reveal` raises `EditorEvent::Reveal(path)` with the **absolute** path (`std::path::absolute` on the draft's file: a relative `UserDir::Custom` such as `--themes-dir themes` is made absolute, as `reveal_in_explorer` requires); nothing for a built-in or with no theme open. Docs in `edit.rs` (module and event) and spec §8.5.
- **UI (`theme-editor.slint`):** a ghost icon-only folder button (`Icons.folder`, accessible name and tooltip "Open the file in its folder") in the theme list's header row, right of "Themes", `enabled: state.has-file`. (First tried as a third button, then as a text button in its own row: the 240 px column is too narrow, Duplicate and Delete elided, then the label did; the screenshots showed it.) It comes before the list rows in the Tab order; `enabled: state.has-file` (disabled for a built-in, tooltip "Built-in themes have no file"); an entry "Open the file in its folder" in the narrow layout's More menu (disabled without a file); a small button with the folder icon in the banner when `state.banner-file`. All are kit `Button`s / `Menu` entries: Tab stops, Space or Enter presses them, the accessible name is the label.
- **Gallery (`demo/theme_editor.rs`):** on `Reveal(path)` the app calls `nuk_shell::dialogs::reveal_in_explorer(path)`, **except in a quiet run** (every scripted run, and the test channel needs `--quiet`): then it logs `{"ev":"reveal-requested","path":…}` and sets the status line, and Explorer is never started. `demo-cmd theme-editor ui-reveal` presses the action (the component's callback). The editor's demo event `reveal` (value: the path) is unchanged.
- **Tests:** unit `reveal_carries_the_absolute_path_of_the_draft_file` (`edit/tests.rs`: nothing for a built-in or no draft, the absolute path of `ocean.json` for a user theme, the window callback's method does the same, `has-file` / `banner-file` for a clean, a problem and a broken file; E16 still checks the broken one); the key list of the state JSON has the two fields; probe **TE11** (`tests/tests/checks/theme_editor.rs`: the list button is disabled for a built-in and a callback raises nothing; enabled for a user theme, one click, one `Reveal` with the absolute path; the narrow More menu entry raises it; a file with problems and a broken file show the action in their banner, which raises the broken file's path).
- **Scripts:** `shots-p4-editor.ps1` seeds `unreadable.json` (a syntax error) and has a section "open the file in its folder": a built-in logs nothing, `ocean.json` logs `reveal-requested` with its absolute path (and the `reveal:<path>` event), `warnings.json` has `banner_file` and logs its path, `unreadable.json` is not editable, has `banner_file` and logs its path. New pictures `theme-editor-reveal-warnings` and `theme-editor-reveal-broken` (both themes; added to the list of `check-phase4.ps1`). The existing pictures `default` (built-in: disabled button), `user` (enabled), `narrow` and `issues` also show the action.
- **Owner:** J6 is marked decided in `phase-4-owner-checks.md`; the known gap is struck; check E19 (a real Explorer) is new.

## Window material (owner request of 2026-12-03, item d)

- The editor: a `Segmented` "Window material" at the top of the Glass tab's Shared section (the `kit.window-backdrop` choice row, words Off, Acrylic, Mica, Mica Alt). In a draft it previews live (WP3's `follow_theme`), the floor line says what the page alpha is raised to for Acrylic.
- The Shell page: the same four-way switch, an override of every theme's `window-backdrop` (`ThemeStore::set_effective_backdrop`), kept in step by `refresh_all`; the control command `material <id>` presses it.
- **What the quiet pictures show** (inactive windows only; the page pixel at the nav column's padding, dark theme):

| Material | Page pixel | Meaning |
|---|---|---|
| Off | `#090b0e` | `bg` at alpha 1, exactly (a) |
| Acrylic | `#0e1013` | `bg` at alpha 0.93 over the system's fallback for an inactive Acrylic window |
| Mica | `#141517` | `bg` over the Mica fallback `#202020` (F20) |
| Mica Alt | `#141517` | **the same as Mica**: an inactive Mica Alt window shows the same fallback as Mica, not the WinUI `SolidBackgroundFillColorBaseAlt` `#0a0a0a` that WP1c used for `MICA_ALT_*`. Owner check A7 looks at an active window; if Mica Alt does not look darker there either, the constants are wrong |

  The script asserts Off (`#090b0e` ±3), Mica (`#141517` ±3) and that Off and Mica differ; Acrylic and Mica Alt are recorded.
- Pictures: `docs/design/phase-4-shots/theme-editor-material-{none,acrylic,mica,mica-alt}[-compare].png` (the Glass tab in the live preview) and `theme-editor-shell-material-{…}[-compare].png` (the Shell page).

## Pictures

`docs/design/phase-4-shots/theme-editor-<state>.png` (dark main window) and `…-<state>-compare.png` (light), 1100 × 780 (a page of 931 px: the wide layout; `narrow` squeezes the editor to 600 px). States: `default` (Liquid Dark open, read-only), `user`, `glass`, `glass-regular`, `layout`, `type`, `motion`, `app`, `check`, `colour-open`, `dirty`, `unsaved-dialog`, `delete-dialog`, `issues`, `external`, `narrow`, `material-none|acrylic|mica|mica-alt`, `shell-material-none|acrylic|mica|mica-alt`, `saveflow-preview`, and (J6 follow-up) `reveal-warnings`, `reveal-broken`. The folder is git-ignored. The editor's page at 880 × 700 (the default window) is the narrow layout: `theme-editor-default.png` of `shots-p4-themes.ps1` (written first, then overwritten by `shots-p4-editor.ps1` at 1100 × 780).

## Probes TE1 to TE11 (`cargo test -p nuk-tests --test slint`)

All ten of the first run **PASS** (145 `PASS` lines in the whole run, no `FAIL`, no `SKIP`); TE11 (J6 follow-up) passes too. Each runs a real `ThemeStore` on a scratch folder (`UserDir::Custom`, `Persist::None`), the real edit model and the probe window.

| Id | What it proved |
|---|---|
| TE1 | the list is a `list` "Themes"; its rows are `list-item`s ("Liquid Dark, built-in theme, selected"), item index and count, the open row is `item-selected`; a built-in has no ColorField, no Reset, no slider, a disabled name field and Delete, an enabled Duplicate, and its rows are `text` elements "accent: #2ee6d6"; Duplicate through the button opens the editable copy |
| TE2 | a colour row holds an expandable ColorField trigger; a length row a Slider (with step and range) and a number field "radius.control (exact value)"; a bool row a Switch; the window material row a `radio-group` "Window material" with Off, Acrylic, Mica, Mica Alt, and `choices` = none, acrylic, mica, mica-alt reach the model; choosing Acrylic changes it; a string row a text input holding the font family |
| TE3 | no Reset button before an override; after one exactly "Reset accent to the inherited value", its field described as "Overridden; inherited value #2ee6d6 from Liquid Dark", an untouched one as "Inherited from Liquid Dark"; the Reset button works |
| TE4 | Ctrl+S saves, Ctrl+Z undoes, Ctrl+Y and Ctrl+Shift+Z redo; with the focus in the name field Ctrl+Z does **not** reach the editor's undo and Ctrl+S still saves (F15 and its [U]: the editor's `KeyBinding` is gated on `KitFocus.text-editing`, so it does not matter whether the `TextInput` accepts Ctrl+Z) |
| TE5 | with a failing pair the tab label is "Check (N)" and N equals the failing rows, passing and failing rows are `text` elements ending ", pass" / ", fail" with "needs 4.5 to 1", advisory rows end ", advisory", the link "Go to faint" jumps to the Colours tab and `KitFocus` is acknowledged by `te:kit.faint` |
| TE6 | the focusable parts come in the order list, Duplicate, Delete, name, mode, extends, preview, Undo, Redo, Revert, Save, Use this theme, tabs, filter, first row control (tree order, see above) |
| TE7 | a focused slider keeps the focus after its own row changes in place and after a sibling changes; the rows model is the same `VecModel` |
| TE8 | opening another theme while dirty shows the Unsaved dialog (a group "Unsaved changes", text "Save changes to …?"); Cancel keeps the draft, "Discard changes" opens the other theme without saving, Save writes and opens |
| TE9 | at 600 px the layout is narrow: no list, a Select "Theme" showing "Liquid Dark copy", a "More theme actions" button whose menu (a list "Theme actions") has Duplicate, Rename, Delete; widening brings the list back |
| TE10 | on a scratch folder: duplicate, focus the accent field, Enter, Tab to the hex field, type `#3aa0ff` (this window's `Theme.t.accent` changes live, `selected()` does not), Enter, Ctrl+S: the file text equals the expected minimal JSON byte for byte |
| TE11 | (J6 follow-up, not in the first run) "Open the file in its folder": disabled for a built-in and a callback raises nothing; a user theme raises `Reveal` once with the absolute path; the narrow More menu entry raises it; the banners of a file with problems and of a broken file have the button |

Other test changes: E17 in `edit/tests.rs` (above), the JSON key list of the state, `tests/src/glue_editor.rs` (one `color_glue!`).

## Scripts and the scripted result

`gallery/scripts/shots-p4-editor.ps1` (new) and `gallery/scripts/check-phase4.ps1` (new). `check-phase4.ps1` runs `shots-p4-themes.ps1`, `shots-p4-color.ps1`, `shots-p4-editor.ps1`, then `check-phase3.ps1` (shots-wp1..5, the typical page, the perf budget), then checks every expected picture of the three Phase 4 scripts in both themes (176 files: above 10 KB, written by this run), and prints "N check(s) failed".

Final run, `run-watched.ps1 -Script check-phase4.ps1`: **807 `PASS` lines, 0 `FAIL`, "0 check(s) failed"** (every sub-script and every picture).

**Watcher exit 2, and why it is not the gallery.** The watcher counted 0 foreground pid changes, 0 cursor-clip changes and 2 "foreground window changes (same process)": the owner's browser (another app, pid 43596) changed its own window title ('another app' → 'WinUI Desktop' → 'another app', 46 ms apart). Every `quiet-shown` line of every gallery log of the run (21 lines in 11 logs) has `fg_pid_before == fg_pid_after == 43596`: the gallery never took the foreground. Noted, GUI runs not stopped (the rule: stop only when the gallery took focus).

### The save flow (evidence from the run)

| Step | Result |
|---|---|
| `dup builtin:liquid-dark`, `set kit.accent #3aa0ff` | events `previewed:user:liquid-dark-copy`, no `applied` |
| the app's accent chip (`geom te-accent`, `pixel`) in the main window | `#3aa0ff` |
| the same pixel in the compare picture (fixed to Liquid Light) | `#077066`, unchanged |
| `save`, events right after (the write-through) | `list-changed`, `previewed`, `saved` |
| the same events after 1000 ms (the watcher has delivered the same bytes) | **identical: nothing was added** (no echo apply, no list change, no flicker event); exactly one `saved`, zero `applied` |
| the file (`file`) | `{ "$schema": "./schema.json", "schema-version": 1, "name": "Liquid Dark copy", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "accent": "#3aa0ff" } }`, pretty, LF, final newline: **one kit key, `accent`** |
| `undo` after the save | dirty again, 0 overrides (the stacks survive a save) |
| `redo` | clean again, draft hash equal to the saved one |

(§10.3 says "zero `list-changed` after the save's own write-through": the write-through itself reports one `list-changed` and one `previewed` at once; what must be zero is anything after it, and it is.)

Other flows of `shots-p4-editor.ps1`, all passing: the Unsaved dialog (Cancel keeps the draft, Discard opens the other theme and drops the change), the Delete dialog (names the dependant, Cancel keeps the file), a file with three warnings (3 issues), an external edit while dirty (`external-change`) and while clean (`reloaded`), `dup user:ocean` (same overrides, `ocean-copy.json`), a second copy of Liquid Dark (`liquid-dark-copy-2`), delete of a theme (file gone), **rename of the selected theme** (`renamed:user:ocean>user:deep-sea`, `deep-sea.json` exists and `ocean.json` is gone, the dependant's `extends` is `user:deep-sea`, `selected` = `user:deep-sea`, **no `fallback`**), **delete of the selected theme** (`deleted`, no `fallback`, the app moved to Liquid Dark, the dependant is Broken).

### Bench and perf budget

| | Result |
|---|---|
| `bench 100` (a finished edit of the accent: compose, resolve, apply to every window that follows the preview, publish rows, pairs, state, themes, presets), **release** | p50 0.73 ms, **p95 0.79 to 0.81 ms** in five rounds (worst 0.81 ms), max 1.10 ms: **≤ 4 ms: pass** (an earlier run: worst round p95 1.27 ms) |
| the same, debug | p50 2.55 ms, p95 2.73 ms, max 2.98 ms (recorded) |
| Phase 3 perf budget, typical page, p95(glass full) − p95(glass off), **release** | **0.32 ms** (rounds 0.21 to 0.38; p95 full 1.58 ms, off 1.27 ms) ≤ 1.0 ms: **pass**; debug 1.84 ms (information); the toast stayed on screen |

`bench` measures the model's `set(Commit)`; live edits are coalesced to one apply per event-loop turn, so a drag costs no more than this per frame. It does not include the frame's layout and paint (the Phase 3 `perf` command measures those: the editor page is not in that budget).

### Window material (pictures and page pixels)

See "Window material" above. All four materials were pictured through the live preview (Glass tab) and through the Shell page, both themes.

## Executable sizes (release, `opt-level 3`, thin LTO, `strip`; five throwaway apps outside the workspace, one shared target dir, the repo's `Cargo.lock`, `nuk` and `slint` only; none was run)

| Binary | Bytes | MiB | What |
|---|---|---|---|
| `size-a` | 24 773 120 | 23.63 | a window with one kit `Button` (the floor: Slint, femtovg-wgpu, wgpu, nuk, the two bundled font files of WP1b) |
| `size-a2` | 24 773 120 | 23.63 | the same with `nuk/theme-edit` on, nothing of it used |
| `size-b` | 24 773 120 | 23.63 | the same plus `theme-editor.slint` and `color-field.slint` **imported and not instantiated** (feature on) |
| `size-d` | 25 334 784 | 24.16 | one `ColorField` instantiated and wired (`color_glue!`) |
| `size-c` | 29 513 216 | 28.15 | the whole `ThemeEditor` instantiated and wired (`theme_editor_glue!`, `color_glue!`, `ThemeEditor::new`, `attach`) |
| `nuk-gallery` release + `test-control` | 42 623 488 | 40.65 | the whole gallery (26 pages, all demos, the editor) |

- **Unused imports and the unused feature cost 0 bytes** (a2 = b = a, byte for byte): F10 and §9 hold for the editor and ColorField.
- **A ColorField costs +561 664 B** (+2.3 %); **the whole editor +4 740 096 B** (+19.1 %): the edit model, the contrast table, the rows with every control kind, the panels and dialogs, and every widget they pull in. That is more than the 2.2 MB of "every Phase 3 widget": the generated code of the editor's rows and of the ColorField panels dominates. Recorded, not optimised (an app that embeds the editor pays it; one that does not pays nothing).
- The gallery (test-control build) is about 4.2 MB larger than the font-only gallery of WP1b (38 456 832 B, no test-control): the ColorField and editor pages and demos, and the control channel (about 0.3 MB of it, measured in Phase 3).

## Done check (§12), final tree

```
cargo build -p nuk-tests               (alone, fresh target dir)           exit 0
cargo build -p nuk-gallery             (alone, same fresh dir)             exit 0
RUSTFLAGS=-D warnings cargo build --workspace --all-targets                exit 0
cargo clippy --workspace --all-targets -- -D warnings                      exit 0
cargo clippy -p nuk --features theme-edit --all-targets -- -D warnings     exit 0
cargo build -p nuk --no-default-features                                   exit 0
cargo test --workspace                                                     exit 0 (nuk 166 passed, 5 ignored; nuk-shell 35; gallery 20)
cargo test -p nuk --features theme-edit                                    150 passed, 5 ignored (E1-E17, C1-C5, K1)
cargo test -p nuk --features theme-edit,theme-watch                        166 passed (the real-watcher E8 among them)
cargo test -p nuk                                                          98 passed, 5 ignored (feature off)
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"        no output (145 PASS lines; TE1-TE10 PASS)
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   no output
run-watched.ps1 -Script check-phase4.ps1                                   "0 check(s) failed", 807 PASS lines;
   watcher: foreground pid changes 0, cursor clip changes 0, foreground window changes 2 (the owner's another app, same process; see above)
```

(`cargo test -p nuk-gallery --features test-control` also passes: 32 tests, the new `material` command parses.)

## Left open, and for the orchestrator

- **Owner's part:** `phase-4-owner-checks.md` (sections A to I are results, J is six decisions).
- **Spec edits:** §8.4 now has `fails`, `has-app`, `has-file`, `banner-file` and `reveal-file()` (J6 follow-up; §6.2, §6.3, §6.9, §8.2, §8.5 and TE11 of §10.2 edited with it); **not made:** `theme-options` and the `View` rule above in §8.4, and "Close" of §7.3 (needs a close callback); §11 WP3's check line `cargo tree -p nuk -e normal unchanged` now differs by one edge (`nuk` → `i-slint-core`, no new package); the check line `cargo build -p nuk-tests` works as written.
- **Mica Alt reference colours** (above) may be wrong: an inactive Mica Alt window showed the Mica fallback, not `#0a0a0a`.
- **Not run:** a real Narrator, Accessibility Insights, 125 % and 150 % scaling, a real wallpaper behind an active window (the owner's checks); the editor at 880 × 700 in the default gallery window is the narrow layout, pictured by `shots-p4-themes.ps1` (`theme-editor-default.png` before `shots-p4-editor.ps1` overwrites it).
- Open product questions from WP3 (deviations 1, 2, 8) are J1 to J3.

## File list

Changed: `Cargo.toml`, `Cargo.lock`, `crates/nuk/Cargo.toml`, `crates/nuk/src/theme/edit.rs` (state fields, `theme-options`, `set_view`, the built-in's app section, docs), `crates/nuk/src/theme/edit/tests.rs` (E17, key list), `crates/nuk/ui/theme-editor.slint` (the component), `tests/{src/lib.rs,src/glue_editor.rs,ui/p-theme-editor.slint,tests/checks/theme_editor.rs}`, `gallery/{src/app.rs,src/control.rs,src/demo/theme_editor.rs,src/pages.rs,src/shell.rs,ui/state.slint,ui/pages/shell.slint,ui/pages/w-theme-editor.slint}`.

New: `gallery/scripts/shots-p4-editor.ps1`, `gallery/scripts/check-phase4.ps1`, `docs/design/phase-4-owner-checks.md`, this file. Pictures (git-ignored): `docs/design/phase-4-shots/theme-editor-*.png` (50 files).

## Audit fixes (the Phase 4 audit, on `d05265f`)

Fixes of the audit's findings, must-fix first. Every one has a test that fails without it (proved by mutation for items 1, 2 and 4 to 6, below; items 3, 7 and 8 by mutating the `.slint` change and running the probes). Spec edits: §4.6, §7.3, §7.5, §8.1, §8.2 (`ChangedOnDisk`, `add_listener`), §8.3, E9 and E10 of §10.1.

### Must fix

1. **Save overwrote an external edit without asking.** `save_inner` now reads the file and hashes it before it writes (`text_hash` = the store's `UserFile` hash). Not the hash the draft was loaded from or last wrote (and not the text Save would write anyway) gives `EditError::ChangedOnDisk`: nothing is written, `ExternalState::ChangedWhileDirty` is set, the "changed on disk" banner shows (`fail` leaves the error notice out for it, which would hide the banner and its Reload / Keep mine), one `ExternalChange` event. While the state is set `can_save` is false (`save_blocked` says why) and a save is refused. The rename path runs the same check on the old file before anything is written. `keep_mine` now reads the file as it is (not the store's hash, which is older when the watcher is late), so the save after it is a decision about exactly that file. A file that is gone is not a conflict. Tests: `a_save_does_not_overwrite_an_outside_edit_the_watcher_has_not_delivered` (= `audit_b`), `a_save_while_the_file_changed_on_disk_needs_keep_mine` (= `audit_c`), `reload_after_a_refused_save_takes_the_outside_edit`, `a_rename_save_does_not_overwrite_an_outside_edit_either`, `a_file_that_was_deleted_under_the_draft_can_still_be_saved_again`, and E10 (now asserts `can_save` off and the refused save before Keep mine). Mutation (the `changed` test replaced by `false`): 5 tests fail (those four and E10).
2. **A real external edit dropped for good as an "echo".** `drop_echoes` (`mod.rs`): a watcher upsert that carries the **newest** remembered hash (the echo of the last write, dropped by the "same bytes" rule) now clears that stem's ring. The ring also keeps being cleared by any other accepted watcher upsert or removal. No time expiry (the brief's option): the newest echo is what ends it, and without a watcher there is no ring to outlive. Spec §7.3 says so. Tests: E9 and the hook test `stale_echoes_of_the_editors_own_writes_are_dropped` now deliver the newest echo and then the older bytes from outside (the store takes them); `the_ring_is_kept_until_the_newest_echo_has_come` (A stale twice, B, then A is an outside edit). Mutation (the clear removed): E9 and both hook tests fail.

### Should fix

3. **Ctrl+S dropped text that was still being typed.** `TextField` has a new `accept-on-save` property: Ctrl+S, with text typed and not yet accepted (`typed`, set by `edited`, cleared by Enter and by losing the focus), calls `accepted(text)` as Enter does and lets the key go on to the Save command above, which then finds the applied value (and `can-save` true: it is evaluated after the field's handler). On for the theme name, the exact-value number field (slider rows and free app numbers), the text rows and the hex field of the colour panel. The panel is a popup and keys stop at popups (`window.rs`, `StopAtPopups`), so Ctrl+S in the hex field applies the colour and closes the panel (as Enter) but does not save; the next Ctrl+S from the field does. Probes: **AX1** (name; the audit's AX1 ported), **AX2** (a slider row's exact-value field, clicked into; a free app number; a text row), **AX3** (a short hex in the panel; the next Ctrl+S saves). Without the change AX1 to AX3 fail.
4. **A failed rename left an orphan file.** The rename computes every dependant's new text first (an unreadable dependant stops the save before the first byte); then writes `<new>.json`, the dependants and removes `<old>.json`; a failing write (read-only, locked) or the failing delete puts the rewritten dependants back and removes `<new>.json`. The store is told nothing, the draft keeps its name and stays dirty. Tests: `a_failed_rename_leaves_nothing_behind` (two dependants: the first is rewritten, the second is read-only; it also saves again once the lock is gone; `audit_f` is its first half), `a_rename_with_a_dependant_that_another_program_holds_changes_nothing` (a dependant opened with `FILE_SHARE_READ`). Mutation (the undo closure empty): both fail.
5. **The glass floor was not monotone in alpha.** `contrast::glass_floor(tint, backdrop, &[(fg, target)])` (new): one scan for all colours from 255 down, stopping at the first failure, as `page_floor` does; `resolve.rs` uses it. `min_alpha` stays as the first passing alpha of one pair (docs say so). **No built-in value moved** (`the_legibility_floor_raises_or_reports` asserts 195 / 202 / 186 / 196 and the shipped tints, and passes). Docs fixed: `resolve.rs`, `contrast.rs`, spec §4.6. Tests: `the_legibility_floor_is_a_floor_for_every_focus_grey` (every focus grey 0 to 255 in both built-ins, all three levels: the floor and every alpha above pass, one below fails; `audit_g` is the Light `#6e6e6e` to `#757575` part), `glass_floor_is_the_lowest_alpha_from_which_everything_passes` (unit, with a grey that shows the non-monotone case). Mutation (the old highest-of-three rule): fails at "liquid-light grey 0x6d regular: the floor 202 leaves a failing alpha above it".
6. **"Use this theme" and deleting the selected theme switched Live preview off.** `ThemeEditor::select_own` marks the editor's own `store.select` (`ending`), forgets the store's cleared preview slot and pushes the draft again when the switch is on; `use_theme` and the base selection of `delete` use it. Tests: `use_this_theme_selects_the_draft_and_keeps_the_preview_switch` (= `audit_d`; the switch off stays off), `deleting_the_selected_theme_keeps_the_preview_of_the_open_draft` (= `audit_e`), and `a_selection_made_by_somebody_else_still_ends_the_preview`. Mutation (a plain `select`): three tests fail.
7. **Duplicate from the list or the More menu did not focus the name field.** `EditorUi.dup-pending` is shared; the list's button, the More menu and the banner all set it. Probe **AX4** (all three paths, `KitFocus.last-acked` and the real focus). Without the change it fails at the first path, the list's button (the later paths were not reached; the banner path set the flag before and works either way).
8. **`ColorField` with `alpha: false` made a translucent colour opaque.** `seed` always takes the alpha of the value; `alpha: false` only hides the slider and the digits. Probe **CF10**; without the change it fails ("alpha 255: (46, 230, 214, 128) -> (46, 230, 218, 255)").

### Later items

- **`i-slint-core` image-decoders edge moved** from `crates/nuk/Cargo.toml` to `tests/Cargo.toml` (`nuk-tests`, the only crate that has no backend). `cargo build -p nuk-tests` and `cargo build -p nuk-gallery`, each alone, finish. A throwaway app crate under `%TEMP%` (`nuk` with its default renderer, `slint` with `std` and `compat-1-18`, a `Button` with an icon, the repo's `Cargo.lock`, `--offline`) builds without the edge (built, not run): every window backend (winit, with any renderer; the testing backend) switches `image-decoders` on itself, so `nuk` does not need it for an app built with `--no-default-features` plus a renderer either. `Cargo.lock`: the `i-slint-core` line moved from `nuk` to `nuk-tests`; the template spec R8 is corrected.
- **Per-drag work.** The minimal file is built once per `state()` (`can_save` takes the `save_blocked` that `state` already computed); the theme list is not republished by a live edit unless the open theme's "unsaved" mark flips (test `a_drag_republishes_the_theme_list_only_when_the_unsaved_mark_flips`); the issue lookup is one map per `rows()` call, not a scan of the store's diagnostics per row. Not measured separately: `bench 100` of `check-phase4.ps1` is the gate.
- **Listener leak.** `ThemeStore::add_listener` / `remove_listener` (crate-private); the editor removes its listener when it is dropped (test `dropping_the_editor_takes_its_listener_off_the_store`).
- **Stale temp files.** `files::remove_stale_temp_files` (older than 60 s, `*.json.tmp` only) runs in `scan_dir` (first scan and `reload()`); `write_atomic` still cleans its own. Test `a_scan_removes_stale_temp_files_of_any_theme_and_keeps_recent_ones`.
- **Delete order.** The file is removed before the draft closes; when that fails the selection (already moved to the base) is put back, the draft stays open, nothing is announced. Test `a_delete_that_cannot_remove_the_file_changes_nothing` (a file held with `FILE_SHARE_READ`; the old order moved the selection first and closed the draft before the removal).
- **Stale base.** On `ListChanged` the open draft reads its base view again (`refresh_base`); when it changed the rows, the contrast, the preview and every part are republished; a base that broke is kept as it was. Test `an_open_draft_follows_a_base_that_changes_on_disk`.
- **Dead code deleted:** `group_key`, `let DocView { .. } = doc;`, `had_error`, the `_opened` parameter of `install_draft`, `ThemeStore::overlay_of`; the `step` expression simplified. `contrast::check` ignored the quality step: it now judges a theme whose own `glass.quality` is `off` like `none` (opaque page, as the resolver draws it); the ceiling and the system overrides stay unknown to it (the editor passes the real material through `effective_backdrop`). Test `check_judges_the_page_of_a_theme_whose_glass_is_off_as_opaque`.

### Weak checks, strengthened

The probes read where the focus really is: `focused(ui)` in `theme_editor.rs` names the smallest focusable-looking element that contains `WindowInner::focus_item` (a public field of `i-slint-core`; the testing backend has no focus query). Not usable inside a popup (positions there are relative to it).

- **TE1** now presses Tab, Home, End, Up, Down (the ends do not wrap) and the Delete key (nothing on a built-in; the Delete dialog on a user theme, Escape cancels).
- **TE6** presses Tab through the whole header (file button, open row, Duplicate, Delete, name, mode, extends, preview, Undo, Revert, Save, tab bar, filter, Reset group, first row control; Redo and Use this theme are disabled with unsaved changes and are no stops) and Shift+Tab back.
- **TE8** reads the focus after Cancel, Escape, Discard and Save: it is back on the row that had it. After the Delete dialog removed the focused row it was **lost** ("nothing"): a real defect the stronger check found. `ThemeList` now gives the focus to the row that took its place (or the last row) once the dialog has closed and the model changed (an 80 ms timer; the dialog can only give it back to a control that still exists).
- **TE9** presses Rename in the More menu: the name field takes the focus (`last-acked` and the real focus).
- **`check-phase4.ps1` `Run-Script`** takes the larger of the counted `FAIL ` lines and the number of the closing "N check(s) failed". (`check-phase3.ps1` has the same code; not touched, outside the brief.)

### Checks (final tree)

```
RUSTFLAGS=-D warnings cargo build --workspace --all-targets                exit 0
cargo clippy --workspace --all-targets -- -D warnings                      exit 0
cargo clippy -p nuk --features theme-edit --all-targets -- -D warnings     exit 0
cargo build -p nuk --no-default-features; cargo build -p nuk-tests; cargo build -p nuk-gallery   each exit 0
cargo test --workspace                                                     exit 0 (nuk 185 passed, 5 ignored; nuk-shell 35; gallery 20)
cargo test -p nuk --features theme-edit,theme-watch                        185 passed, 5 ignored
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"        no output (151 PASS lines: CF10, AX1 to AX4 are new)
run-watched.ps1 -Script check-phase4.ps1                                   "0 check(s) failed", 819 PASS lines, 0 FAIL;
   release perf budget p95(full) - p95(off) 0.35 ms (<= 1.0 ms)
```

**Watcher exit 2, noted, not stopped.** The watcher counted 14 foreground pid changes (the owner's another app and another app), 0 foreground window changes (same process) and 0 cursor-clip changes. All 21 `quiet-shown` lines of the run's gallery logs have `fg_pid_before == fg_pid_after` (26508 or 9584): the gallery never took the foreground.

**Gaps.** Not measured: the cost of the per-drag changes on their own (the `bench 100` gate passed). No mutation run for the dead-code, listener, temp-file, stale-base and per-drag items (their tests check behaviour, not a before/after).
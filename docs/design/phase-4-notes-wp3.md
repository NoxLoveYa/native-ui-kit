# Phase 4 WP3 notes: the edit model, the store hooks, `theme_editor_glue!`

Status: built December 3, 2026, on `7305bb2` (uncommitted). Spec: `phase-4-themes-editor.md` §6 (behaviour the model supports), §7 (saving), §8.2 and §8.3 (API and hooks), §9, §10.1 (E1–E16), §11 WP3, §14 (owner answers). Contracts from `phase-4-notes-wp1.md`; parsing, caching and caps from `phase-2-skeleton-notes.md`.

## What was built

- **`nuk::theme::edit`** (`src/theme/edit.rs`, feature `theme-edit`, no dependency): the draft and its undo history, `set` / `reset` / `reset_view` / `set_meta`, `rows`, `contrast`, `issues`, `state`, `draft_json`, open / duplicate / rename (at save) / delete / revert, the Unsaved and Delete dialogs, external changes, the live preview, and the pure helpers `slug`, `unique_stem`, `write_theme`, `minimal`. The two traits `EditorTarget` and `EditorActions`, and the macro `theme_editor_glue!` (below).
- **Store hooks** (`src/theme/mod.rs`, always compiled, `#[allow(dead_code)]` without the feature where only the editor reaches them): `ThemeEvent::Previewed` and `#[non_exhaustive]`, the preview slot, `write_through`, echo suppression with the stale-hash ring, the rename-aware selection, `base_view`, `source_hash`, `overlay_of` (plus `doc_of`, `dependants`, `depth_of`, `app_strict`, `preview_diagnostics`, all `pub(crate)`), and the public `set_effective_backdrop` / `effective_backdrop`.
- **`files.rs`**: `write_atomic`, `remove_file`, `count_theme_files`, `theme_file_exists`, `theme_file`, `WriteError` (feature `theme-edit`), and a test helper `override_appdata`.
- **`nuk-shell`**: `Chrome::follow_theme` reacts to `Previewed` as well as `Applied`, reads the caption metrics from what is shown (`Resolved::slint.size`), and tells the store when the platform has no transparency.
- Tests: E1–E16 and 24 more in `src/theme/edit/tests.rs`, 13 store-hook tests in `src/theme/hooks_tests.rs` (they run with the feature off too), one chrome test, one glue test against a real Slint window (`tests/src/glue_editor.rs`).

## Final public API (changes from §8 in **bold**)

`ThemeEditor`: `new`, `attach<T: EditorTarget + ComponentHandle>`, **`attach_with(set, wire)`** (the same without the trait, as `ToastQueue::attach_with`; the editor's own tests use it), `open`, `duplicate`, `delete`, `use_theme`, `set`, `reset`, `reset_view`, `set_meta`, `undo`, `redo`, `save`, `revert`, `keep_mine`, `set_preview`, `request_close`, `close`, `rows`, `contrast`, `issues`, `state`, `draft_json`, **`reveal()`** (raises `EditorEvent::Reveal(file)`; §6.9 names the event, §8.2 had no call that raises it), `on_event`.

Types exactly as §8.2, plus: **`EditError` implements `Display` and `Error`** (the texts of §7 and §7.4: "A theme named Ocean exists.", "The theme folder holds 64 themes, the most this app reads. Delete one first.", "The file is in use by another program. Try again."), **`EditorPart::Presets`** and **`EditorPart::View`** (below), `ThemeDoc`, `ThemeEvent::Previewed { id, elapsed }`.

`EditorTarget` is as in §8.2. `EditorActions` has the 23 methods of the stub, unchanged.

Store: public **`ThemeStore::set_effective_backdrop(Option<WindowBackdrop>)`** and **`effective_backdrop()`**; `pub(crate)` as §8.3 (`base_view`, `source_hash`, `overlay_of`, `set_preview`, `write_through`, `Preview`, `BaseView`) plus `doc_of` (a theme file as the store parsed it), `dependants(id, direct_only)`, `depth_of`, `app_strict`, `preview_diagnostics`.

### The two `EditorPart` additions (the orchestrator should accept them: WP4 needs both)

- **`Presets`**: an array of 12 colours (accent, danger, warn, text, dim, faint, text-on-glass, dim-on-glass, on-accent, on-danger, bg, line-strong of the draft). `KitThemeEditor.presets` is a `[color]` property of the contract and no part carried it.
- **`View`**: `{ "tab", "level", "filter" }`, sent when the editor moves the view itself (`jump`). `tab`, `level` and `filter` are `in-out` properties, and the Check tab's "jump to the row" has to set them. Focusing the row's control is WP4's: it knows the path it passed to `jump`, and the rows have arrived by the time its next change handler runs.

## The glue macro

```rust
mod ui { slint::include_modules!(); nuk::glue!(AppWindow); nuk::theme_editor_glue!(AppWindow); }
let editor = nuk::theme::edit::ThemeEditor::new(&store)?;   // Err(NoUserDir) without UserDir::AppData / Custom
editor.attach(&ui);                                         // every window that shows the editor
```

The macro looks up, **where it is called**: `KitThemeEditor`, `KitEditorTheme`, `KitEditorRow`, `KitEditorPair`, `KitEditorIssue`, `KitEditorState`, `SelectOption`. In the module that holds the generated code they are all there. In another module (as `tests/src/glue_editor.rs`) import them: `use crate::ui::{KitEditorIssue, KitEditorPair, KitEditorRow, KitEditorState, KitEditorTheme, KitThemeEditor, SelectOption, ThemeEditorProbe};`.

It writes the parts (`editor_set`), one per `EditorPart`:

| Part | Slint property | JSON |
|---|---|---|
| `Themes` | `themes` | array of `KitEditorTheme` |
| `Rows` | `rows` | array of `KitEditorRow`, the rows of the current tab only (empty for `check` and `issues`) |
| `Pairs` | `pairs` | array of `KitEditorPair`, all 42, always |
| `Issues` | `issues` | array of `KitEditorIssue` |
| `State` | `state` | one `KitEditorState` |
| `ExtendsOptions` | `extends-options` | array of `SelectOption { value, label, disabled: false, reason: "" }` |
| `Presets` | `presets` | array of colours |
| `View` | `tab`, `level`, `filter` | `{ tab, level, filter }` |

and wires the callbacks (`editor_wire`): `open duplicate delete use-theme set-colour set-number set-flag set-text set-choice reset reset-view set-name set-mode set-extends undo redo save revert keep-mine set-preview jump dialog-answer` straight to the `EditorActions` method of the same name (`set-number` passes `f32` as `f64`), and `view-changed()` reads `tab`, `level` and `filter` from the global and calls `view_changed(tab, level, filter)`.

**In place:** `sync_model` (a thin generic in `nuk::theme::edit::__glue`) deserializes the array into the generated struct (`serde_path_to_error`), downcasts the current model to its `VecModel` (`ModelRc::as_any`) and, when the length is the same, calls `set_row_data` only for rows that differ; another length replaces the model. The test `the_glue_fills_the_models_in_place_and_routes_the_callbacks` shows the same model address before and after `invoke_set_colour`.

**[U] T-R6 closed:** a `[string]` field in a struct that crosses serde (`KitEditorRow.choices`) deserializes at run time: the Glass tab's `kit.window-backdrop` row arrives with `choices` = `none, acrylic, mica, mica-alt`. `[color]` (`presets`) and `SelectOption` work too.

## Contract of the data WP4 reads

All JSON keys are the kebab-case field names of the structs in `theme-editor.slint`; every field is always present.

- **Tabs and levels** (`tab`, `level`): `colours glass layout type motion app check issues`; `shared regular thick lite clear solid`. Colours: 23 rows in the order of §6.4 (Surfaces, Text, Accent and state). Glass/shared has `window-backdrop` first; a level has 21 rows. The editor filters the rows by a case-insensitive substring of the full path (`kit.accent`).
- **Row `kind`** `colour | number | bool | text | choice | read-only`. A row of a read-only draft (a built-in) keeps its real kind and has `editable: false`; `read-only` is for `app` arrays and objects deeper than three segments. `choices` / `choice`: the option ids and the current one (`window-backdrop`: `none, acrylic, mica, mica-alt`, to be labelled Off, Acrylic, Mica, Mica Alt). Number rows: `minimum`, `maximum`, `step`, `unit` (`px`, `ms`, empty); an `app` number has `-1e9`, `1e9` and `step` 0 for a float (free entry) or 1 for an integer.
- **`inherited-text`** is the whole description: "Overridden; inherited value #2ee6d6 from Liquid Dark", "Inherited from Liquid Dark", "from Shared" for a level key, "Value #077066" for a built-in's row. **`contrast-text`** is "4.61:1" (cut to two decimals, so a shown value at or above its target does pass), `contrast-fail` its failure. **`issue`** is the row's problem: a diagnostic of the file, an `app` value the window rejected, or the last refused edit ("0 to 32"); it clears with the next good edit of that row.
- **State**: `banner` / `banner-tone` (`""`, `info`, `warn`, `error`) is the one banner of §6.2, by priority: the last error, the external-change message, built-in read-only, broken, "This file has N problems…". `dialog` is `""`, `unsaved` or `delete` with its `dialog-text`. `external` is `none`, `changed` or `deleted`. `announce` / `announce-seq` feed the live region. `floor-text` is the line above the Glass rows (the tint floor of the shown level, or the page floor on the Shared tab); it is `""` on every other tab. `save-blocked` says why Save is disabled ("" when it is not). `preview` is the switch.
- **Pairs**: `group` `Text | Glass | UI | Advisory`, `typical` / `worst` "4.61:1", `target` "needs 4.5:1" (empty for advisory), `kind` `text | ui | advisory`, `tokens` full row paths (`jump` takes them as they are). The tab label's failure count is `pairs` with `pass == false`.
- **Dialog answers** to `dialog-answer`: `save`, `discard`, `cancel` (Unsaved), `delete`, `cancel` (Delete). `open`, `duplicate` and `delete` callbacks go through the dialogs; the public `ThemeEditor` methods do not ask.
- **Events** (`ThemeEditor::on_event`): `Opened`, `Saved { id, bytes }`, `Duplicated`, `Renamed { from, to }`, `Deleted`, `ExternalChange`, `Reloaded`, `Reveal`. Store events for the gallery's demo reports: `ThemeEvent::Applied` (`applied`), `Previewed` (`previewed`), `ListChanged` (`list-changed`), `Fallback` (`fallback`). The gallery's `match` has a `_ => {}` arm; the editor page's own demo reports are WP4's.
- **Ctrl+Z inside a text field** stays the field's (F15, WP4's probe TE4); the model needs nothing for it.

## Echo suppression, the ring, and what stays loud

Rules (in `ThemeStore::drop_echoes`, before `apply_files`; a rescan (`Replace`, `reload()`) is never filtered):

1. An upsert whose `(path, hash)` equals the store's source for that stem is dropped (path compared case-insensitively: the editor and the watcher spell Windows paths differently).
2. A watcher upsert whose hash is one of the last 4 hashes written through for that stem, but not the newest, is a stale echo: dropped. The watcher reads at flush time, so its last batch carries the newest bytes.
3. A watcher upsert that is accepted came from outside: it forgets that stem's hashes, so an outside edit back to older bytes is not taken for an echo.
4. A removal of a stem the store does not list (the echo of the editor's own delete or rename) is dropped.
5. A batch left empty returns without any event: no `ListChanged`, no compose, no apply.

`write_through` records the hashes first, then takes the files through the same path (`FilesOpts { write_through, rename }`): not a new file for `NewFilePolicy::Select`.

| Behaviour | Test |
|---|---|
| Same bytes: no event, no second compose, `rescan` still reports, a removal echo is silent | `a_delta_with_the_bytes_the_store_has_changes_nothing_and_says_nothing`, `a_rescan_is_never_filtered`, `a_removal_of_a_file_the_store_does_not_list_is_an_echo` (hooks) |
| Two saves, the watcher reports the first then the second: A is applied 0 times, the window is not touched; an outside edit then a return to A's bytes does apply | `stale_echoes_of_the_editors_own_writes_are_dropped` (hooks), `e9_a_stale_echo_is_dropped` |
| Save: new tokens in the store and on the window before `save` returns, then the watcher's batch changes nothing (events, window applies, cache generation) | `e8_save_writes_through_and_the_echo_changes_nothing`; with a real watcher (needs `theme-watch`): `e8_the_echo_of_a_real_watcher_changes_nothing` |
| Saving an unchanged draft writes no bytes (the file's mtime is the same) | in E8 |
| Write-through is not a dropped file | `write_through_takes_the_files_at_once_and_does_not_select_them` (hooks) |

`cargo test -p nuk --features theme-edit` does not compile the watcher (`theme-edit = ["theme-files"]`), so E8 there delivers the batch the way the worker does (`files::load_file(..).prepare()`); the real-watcher variant runs with `--features theme-edit,theme-watch` (165 passed, also the existing `theme_watch` integration test).

## Preview and window material (item (c))

- **Slot:** `Inner.preview`. `apply_all` shows the draft on every window that follows the selection and on every window fixed to the draft's id; other fixed windows keep their theme. `resolved()` is what the followers show. `kit()` and `selected()` are still the selection. A window attached while a draft is previewed starts with the draft.
- **Events:** `switch_to` sends `Previewed { id: draft id }` while a preview is set and the call is not an explicit `select`; ending the preview (`set_preview(None)`) re-applies the selection and sends `Applied`. A system override or a quality ceiling that changes during a preview re-applies the draft (`Previewed`). `select()` ends the preview (explicit) and sends `Applied`; when the select fails the preview is back (`a_failed_selection_keeps_the_preview`).
- **The editor** puts the draft in the slot when a draft is opened and the Preview switch is on (the default), also for a built-in (read-only), per §6.6 ("while a draft is open"). `Live` edits are coalesced by `slint::Timer::single_shot(0)`: five live edits give one apply at the end of the turn (`e11_preview`, with `testing::mock_elapsed_time`); a `Commit` applies at once. Closing, switching off, dropping the editor (`Drop`), or somebody else's `select` end the preview; in the last case the editor sets its switch off and announces it (it does not fight the choice).
- **`Chrome::follow_theme`** now reacts to `Applied` and `Previewed` and reads `Resolved` (backdrop, mode, `slint.size`), so each window's backdrop, dark tint and caption metrics follow what it shows. The end of a preview is an `Applied`, which restores the selection's. Test (`crates/nuk-shell/src/chrome/mod.rs`, `follow_tests`): a duplicate previewed with `acrylic`, then `none`, then Light: the chrome goes Mica → Acrylic → None, dark tint off; Preview off restores Mica and dark; on again and `close()` likewise; `selected()` never moves. A window that is **fixed** to a theme does not follow (its chrome is installed without `follow_theme`, as the gallery's compare window); nothing changes for it.
- `nuk-shell` got `nuk` (feature `theme-edit`) and `tempfile` as **dev**-dependencies for that test (`Cargo.lock`: one `tempfile` line under `nuk-shell`; no new package).

## Chrome fallback (item 2)

`ThemeStore::set_effective_backdrop(Some(m))` is the store-level override. `prepare` replaces `window-backdrop` by `m` in the kit it resolves (selection, preview and fixed windows alike), **before** `resolve_with`, so the existing resolver `none` path composes `bg` at alpha 1 and `Resolved::backdrop` / `Resolved::page.material` report `None`: **no change to `resolve.rs`**. `Chrome::follow_theme` sets `Some(WindowBackdrop::None)` when `Platform::transparent_ok()` is false (the same test `Chrome::effective_backdrop` uses to draw no backdrop), and re-applies once. `None` goes back to each theme's own; the same value again is no change and no event. The editor's contrast readout judges the page for the effective material too (`the_page_is_judged_for_the_material_the_windows_have`).

Tests (`hooks_tests.rs`): `a_window_without_a_backdrop_gets_an_opaque_page` (a Mica theme: bg alpha 0x80 → 255, `resolved().backdrop == None`, `page.material == None`; then an Acrylic theme and Light: 255; back to `None` gives Mica and 0x66 again), `the_effective_backdrop_applies_to_a_preview_too`. The override cannot be exercised through `Chrome` itself in a test: `TRANSPARENT_OK` is private to `nuk::platform` and can only change in `Platform::init`.

## Rename, delete, duplicate (§7.5)

- **Rename** happens at Save, when the name was edited and its slug differs from the file stem (`e12_rename_of_the_selected_theme`): the new file is written, the `extends` of every direct dependant is rewritten in place (only that string literal; the child file in the test keeps its odd spacing and indent), the old file is removed, and one `write_through` batch `{ upserts: new + dependants, removed: [old], rename }` follows. The store moves the selection, the fixed windows, the preview and the configured default theme, and rewrites the persisted selection only when it held the old id. No `Fallback`. Files whose name the user did not edit are not renamed (deviation 1).
- **Delete** selects the base first when the theme is the selection (its `extends`, else the built-in of its mode; persisted), closes its draft, removes the file, then a removal write-through: no `Fallback` (`e13_delete_of_the_selected_theme`). Dependants become Broken.
- **Duplicate** names the copy "X copy", "X copy 2" …, picks a free file stem, refuses at 64 files, never changes the selection, and opens the copy clean.
- **The rename order** (new file, dependants, old file) leaves a second theme, never none, if the process dies in the middle (T-R8). At exactly 64 files the new file is the 65th for a moment and the watcher's soft cap may ignore it until `reload()`; not handled (rare, recorded).

## Deviations from the spec

1. **Rename only when the name was edited.** §7.5 says "when the name's slug differs from the stem". A file that the user dropped in under its own name (`my_theme.json`, name "Ocean") would be renamed by the first save of an unrelated colour, and every `extends: user:my_theme` elsewhere would move with it. The editor renames only when `doc.name` differs from the saved name and the slug differs from the stem (`a_file_with_its_own_name_is_not_renamed_by_a_save`).
2. **Steps:** §6.4 says 0.5 for lengths, 0.01 for floats up to 1. With that, `font.label-tracking` (1.1) and `glass.noise` / `sheen` (0 to 0.08 / 0.2) cannot be set to their own shipped values. Lengths with a maximum of at most 4 step by 0.1; floats with a maximum of at most 0.2 step by 0.001 (3 decimals); the rest as in the spec. Values are rounded to the step's decimals in `set`.
3. **The writer does not round.** §7.1 says floats are rounded to the control's step at write time; `set` rounds when the value comes in, and the writer prints the overlay's value as it is (shortest text), so a file value that the user did not touch is not changed by a save.
4. **`set_meta(Name)` refuses a taken name** instead of accepting it and blocking Save. `save_blocked` still reports a name that became taken afterwards (another theme appeared with it).
5. **`ThemeEditor::use_theme` with no open draft** returns `SelectError::Unknown(user:)`.
6. **`ExtendsOptions`** also leaves out broken themes and anything that would make the chain deeper than four.
7. **`can_save`** is `editable && not blocked && (dirty || the file had problems || deleted on disk)`: a clean draft has nothing to save, a file with warnings does (§6.9, E16).
8. **Opening a built-in previews it** (§6.6: "while a draft is open"). With Preview on, clicking Liquid Light in the list restyles the app; the switch is the way out. Say so to the owner if that surprises them: it is one `if` in `flush_preview` to preview only editable drafts.

## Checks (final tree)

| Command | Result |
|---|---|
| `cargo test -p nuk --features theme-edit` | **149 passed**, 5 ignored (helpers); E1–E16 listed below |
| `cargo test -p nuk --features theme-edit,theme-watch` | 165 passed (adds the real-watcher E8 and the watch tests); `tests/theme_watch.rs` passes |
| `cargo test -p nuk` (feature off) | 98 passed, 5 ignored (13 hook tests among them) |
| `cargo test -p nuk-shell --all-features` | 35 passed, 1 ignored (the chrome follow test among them) |
| `cargo test -p nuk-tests` | the glue test passes; the `slint` harness: every id PASS, `TE1` SKIP (WP4's stub), `CF1` is WP2's |
| `cargo tree -p nuk -e normal` | `serde`, `serde_json`, `serde_path_to_error`, `slint`: no new dependency (`crates/nuk/Cargo.toml` untouched) |
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`; `-p nuk --features theme-edit`; `-p nuk` (feature off); `cargo build -p nuk --no-default-features` | clean |

Test ids: E1 `e1_slug`, E2 `e2_unique_stem`, E3 `e3_write_theme`, E4 `e4_minimal`, E5 `e5_atomic_write`, E6 `e6_duplicate`, E7 `e7_undo_redo`, E8 `e8_save_writes_through_and_the_echo_changes_nothing` (+ `e8_the_echo_of_a_real_watcher_changes_nothing`), E9 `e9_a_stale_echo_is_dropped`, E10 `e10_external_changes`, E11 `e11_preview`, E12 `e12_rename_of_the_selected_theme`, E13 `e13_delete_of_the_selected_theme`, E14 `e14_app_section`, E15 `e15_rows_cover_every_leaf_once` + `e15_provenance_in_a_three_deep_chain`, E16 `e16_a_file_with_warnings_and_a_broken_file`.

**`cargo build -p nuk-tests` alone** (without `--tests`) fails with 33 errors `cannot find function load_image_from_embedded_data in module sp` in the generated `probe.rs` (the kit's icons need a Slint feature that only the dev-dependency `i-slint-backend-testing` switches on). It compiles with `cargo test -p nuk-tests --no-run`, and that is what builds the macro call. Not run at `7305bb2` (an attempt to build a clean copy failed on the archive step), but neither `nuk-tests/Cargo.toml` nor any Slint feature was touched here, so it is almost certainly older than WP3. The orchestrator's check line `cargo build -p nuk-tests` should read `cargo test -p nuk-tests --no-run`.

No GUI run was made (none was asked).

## File list

Changed: `crates/nuk/src/theme/{mod.rs,files.rs}`, `crates/nuk/tests/theme_watch.rs` (a `_ =>` arm), `crates/nuk-shell/src/chrome/mod.rs`, `crates/nuk-shell/Cargo.toml`, `Cargo.lock`, `gallery/src/app.rs` (the `_ => {}` arm), `tests/src/glue_editor.rs`.

Replaced: `crates/nuk/src/theme/edit.rs` (the stub).

New: `crates/nuk/src/theme/edit/tests.rs`, `crates/nuk/src/theme/hooks_tests.rs`, this file.

## Left open

- The `EditorPart::Presets` / `View` additions and the `reveal()` method (above) are for the orchestrator to accept.
- Deviations 1, 2 and 8 are product choices the owner may want to change.
- A save does not refresh the extends chain of other open windows' drafts (one editor, one draft: nothing to refresh).
- Not run: a GUI session; the editor has no Slint component yet (WP4).

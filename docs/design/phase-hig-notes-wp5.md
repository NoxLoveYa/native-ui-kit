# HIG redesign, WP5 (theme editor v2): notes

Status: built, 2026-12-04. HEAD at the start was `44baf25`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md` (sections 6.10, 7, 11 WP5) with the owner answers of its section 13. The editor contract (`phase-4-themes-editor.md` sections 6 and 8.4) is unchanged: `KitThemeEditor`, its structs and `nuk::theme_editor_glue!` are as before.

A first session built the layout and was stopped when the project moved from D: to E:. This session reviewed its uncommitted work, kept it, and added what was missing (the Live Preview toggle, the TE12 proof, the script runs and two script fixes).

## 1. What the editor looks like now (`crates/nuk/ui/theme-editor.slint`)

- Left: the theme list as a sidebar (lite glass, trailing hairline, the open theme as a selection fill, an accent check on the theme the app uses, a lock on built-ins, a warning icon for a problem, a dot for unsaved changes). A header with the file action, Duplicate and Delete under the list. Below `narrow-below` (760 px) the list is a `Select` and the list actions a More menu.
- Right, in a header that does not shrink: the toolbar row (Undo and Redo in a lite-glass group, Revert, Save as the one prominent button, the Unsaved mark, the **Live Preview toggle button**, Use This Theme), the Theme section (a `FormSection`: name and mode, extends), one banner, the pane picker (a `Segmented` in a toolbar capsule; a `Select` when narrow), the glass level picker (Glass pane), the filter and Reset Group.
- The rows of a pane are `FormRow`s in inset sections, one section per heading. `SectionPiece` draws one row's share of a section (title above the first row, rounded corners on the first and last): Slint cannot build a section around "the rows with this heading" from a flat model.
- The Type pane starts with the specimen (`TypeSpecimen`, check TE12): the ten text styles drawn with `Theme.t`, so they follow the open theme's sizes while the preview is on (the preview restyles the window with the draft). With the preview off the section footer says to turn it on.
- Check and Issues panes are inset sections too (`PairRow`, `IssueRow`).

## 2. Live Preview is a toggle button (owner answer, section 13)

`PreviewToggle`: a `Button` (`toggle: true`, small, the `live` icon, text "Preview", accessible name "Live preview", the old description as tooltip/description) in the toolbar row, replacing the `Switch`. `checked` shows on and off (accent fill and glyph, and the accessible checked state). It calls `KitThemeEditor.set-preview(self.checked)` in `clicked`. Behaviour and Rust side are unchanged.

Binding trap, again: a toggle Button writes its own `checked`, which ends a one-way binding. A `changed` handler copies `KitThemeEditor.state.preview` back into the button, so a preview that the model turns off (somebody else's selection) or on (a script, an undo of that) shows. TE12 proves both directions.

Narrow: the toggle and Use This Theme move to a second toolbar line.

## 3. Checks (`tests/ui/p-theme-editor.slint`, `tests/tests/checks/theme_editor.rs`)

TE1 to TE12 and AX1 to AX4 pass; 210 `PASS`, 0 `FAIL`, 0 `SKIP` in the standard sequence.

Assertions changed by the v2 layout (all queries and ordering, no behaviour):

| Check | Change |
|---|---|
| panes (TE5 among them) | the pane picker is a `Segmented`, so its parts are `RadioButton`s in a `RadioGroup` "Token groups" (the pane label with the failing count, "Check (n)", is found there); labels are Title Case ("Use This Theme", "Reset Group", ...) |
| TE6 | new tab order: list, Duplicate, Delete, toolbar (Undo, Revert, Save, Live preview, Use This Theme), name, mode, extends, panes, filter, first row control. The Live preview stop is `Button: Live preview` (was `Switch: Live preview`; changed in this session) |
| TE8 | the Unsaved dialog query uses its title |
| TE11 | kept as it was (reveal) |
| TE12 | new: the Type specimen; this session added the toggle button's checked state, its click and the model-to-button direction |

The probe window is 4200 px tall so that a whole pane is laid out and queryable.

Mutation proof (TE12): in `SpecimenLine` the line `style: root.style;` was replaced by `style: TextStyle.body;`. Result: `FAIL TE12 ... heights [17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0]` and nothing else failed. Restored; the sequence passes again.

## 4. Pictures and scripts

- `gallery/scripts/shots-hig-wp5.ps1` (new): wide (1100x780), 940x700 and 640x640 windows, every state, both themes, into `docs/design/phase-hig-shots/theme-editor-*.png` (with `-compare.png`; 940 and 640 have their own prefix). Run through `run-watched.ps1`: 176 PASS, `0 check(s) failed`.
- `gallery/scripts/shots-p4-editor.ps1` (the Phase 4 flows) run on the v2 editor with `NUK_SHOTS_DIR=docs\design\phase-hig-shots\p4-editor` (so `phase-4-shots` is untouched): 159 PASS, `0 check(s) failed`: save flow with no echo and no flicker, undo/redo after the save, duplicate, rename, delete, reveal (user theme, broken, built-in), external edit, the material cycle, the bench (release p95 1.30 ms worst of five rounds, budget 4 ms). No pixel or position assertion needed a change in this session: the page pixel (1094, 100) was moved by the first session (the gallery's sidebar is 220 px wide; the old (164, 300) is sidebar glass), and the accent chip is read through `geom te-accent`.
- The release bench of `shots-p4-editor.ps1` is built by `Build-TestGallery $Root -Release` (normal `target\release`, exe copied to `target\gui-test\nuk-gallery-release.exe`); the private `--target-dir target\gui-test` build is gone. The header comment is fixed. `shots-hig-wp5.ps1`'s "Build first" comment says `cargo kit-gui`.
- Not looked at by eye in this session: the pictures were checked by the scripts (size, written by the run, the specimen picture changes with an edit and changes back with the preview off). The owner's visual check of the toggle is open.

## 5. Script fixes

- **`check-themes.ps1`**: the "accent is ..." checks read pixel (9, 102) of the tokens page, which was the accent bar of the old nav column; HIG WP1 changed the page and the gallery layout, so it read `#1d1e20` and printed two `FAIL` lines. The `Swatch` part now has `report-as` (empty by default; it puts a `RectReporter` on the chip) and the tokens page reports the accent chip as `token-accent`; the script reads the centre of `geom token-accent` with `pixel`, so it follows the layout. Result: both accent checks pass, `0 check(s) failed`.
- **`run-watched.ps1`** exited 0 when a script printed `FAIL` lines and did not throw (check-themes did exactly that). It now keeps the script's output (still shown, in order) and exits with at least the larger of the `FAIL` lines and the number of the closing "N check(s) failed" line, and prints `run-watched: N failed check(s) in <script>`. A count of 1 or 2 looks like the older codes (1 threw, 2 watcher change): the printed line says which. Proof with two dummy scripts: two `FAIL` lines gave exit 2 with the line; a closing "4 check(s) failed" alone gave exit 4.
- **`check-phase3.ps1`**: its loop over `shots-wp1..5` counted only `FAIL` lines. It now also takes the script's closing number (as `check-phase4.ps1`'s `Run-Script` already did). `check-phase4.ps1` needed no change.
- After the fixes `check-themes.ps1` and `check-compare.ps1` run through `run-watched.ps1`: exit 0, 0 `FAIL`, watcher 0 (23 and 11 `PASS`).

## 6. Findings

- **`FormSection` and `FormRow` do not grow when their rows stack or wrap under a shrinking parent.** A narrow editor stacks the label above the control; the section's height stays the one of the unstacked layout, so the content is cut. Workaround in the editor: the header's minimum height equals its preferred height (`min-height: header.preferred-height`), so the layout never shrinks the header toward a smaller minimum. A fix in `form.slint` (a minimum height that follows the stacked/wrapped content) is a kit change and is not part of this package.
- The rows below the header are taller than any window, so Slint would shrink the header toward its minimum to make room; `EditorBody` has `vertical-stretch: 1` and scrolls.
- Watcher exit 2 in the two long GUI runs: the foreground changes were between the owner's other windows (another app, another app, another project's preview window), none of them the gallery. The gallery's `quiet-shown` lines show `fg_pid_after` equal to the foreground before (or already moved to Terminal 263 ms before the gallery's window was shown, in the `shots-hig-wp5.ps1` main log). Cursor clip changes: 0. The gallery did not take focus.

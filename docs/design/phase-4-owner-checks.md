# Phase 4 owner checks

Status: December 3, 2026 (written by WP4). Spec: `phase-4-themes-editor.md` section 10.4, plus the owner items of every package (`phase-4-notes-wp1.md` with WP1b and WP1c, `phase-4-notes-wp2.md`, `phase-4-notes-wp3.md`, `phase-4-notes-wp4.md`). What the scripts cannot do is yours: real keyboard into an active window, real pointer feel, real wallpapers behind an active window, screen readers, Windows settings and display scaling. The scripted part passed in `check-phase4.ps1` (every picture in both themes, the save flow with no echo apply, undo and redo, duplicate, rename, delete, the window material cycle, the bench, the Phase 3 perf budget); this file is the rest.

How to fill it in: type **P** (pass), **F** (fail) or **N** (not applicable) in a Result column and put what you saw in Notes. A fail names the page and what happened; the orchestrator files it with the owning package. Part J asks for decisions, not results.

## Before you start

1. A normal (not quiet) run on a scratch theme folder, so nothing of yours is touched and nothing is persisted:
   `cargo run -p nuk-gallery -- --themes-dir $env:TEMP\nuk-owner-themes --page theme-editor`
   Parts that need a real persisted selection (E5) run `cargo run -p nuk-gallery` without `--themes-dir`; it writes to `%APPDATA%\dev.nuk.gallery`, delete that folder afterwards if you want it clean.
2. The window must be at least 930 px wide for the wide layout (the page is 168 px narrower than the window; below 760 px the editor shows its narrow layout).
3. The pictures to compare with: `docs\design\phase-4-shots\<page>-<state>.png` (Liquid Dark) and `<page>-<state>-compare.png` (Liquid Light). The editor's are `theme-editor-<state>.png`; the font pass is in `phase-4-shots\font\`, the Phase 3 pictures before this phase in `phase-4-shots\before\`.
4. Tools: **Accessibility Insights for Windows** (FastPass), **Narrator** (Win+Ctrl+Enter), a contrast tool (TPGi Colour Contrast Analyser), Notepad.
5. Known gaps (do **not** count them as failures): the five of Phase 3 section 7.2 (**A1** no `menu` role, **A2** no `dialog` role, **A3** no `status`/`alert` role, **A6** text values instead of RangeValue, **A7** no Focus action on switch and radio-button roles), and the one of this phase: **the Check tab does not show the glass floor per level** (the Glass tab does). (The second gap, the missing "Open the file in its folder" action, is closed: J6 below; check E19.)

## A. The final themes (WP1; spec 10.4 item 1)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| A1 | Every Phase 3 page and the Typical screen in **Liquid Dark** over a **dark** wallpaper and a **light** wallpaper, window active and inactive (click another window) | text readable everywhere; the darker `dim` and `faint` (hints, placeholders, unchecked Segmented labels) read; nothing washes out | | |
| A2 | The same in **Liquid Light** | Segmented track and thumb, Cards and the docked Drawer have a visible edge (the 1 px hairline); the deep teal accent `#077066` carries text, focus rings and slider fills; primary buttons have white text | | |
| A3 | TextField, Select and Slider borders and the ScrollArea thumb in both themes | the 3:1 borders and thumbs show up without hovering (the thumb shows while scrolling); not too heavy (owner questions 1 and 2, answered yes: say so if you change your mind) | | |
| A4 | The **danger** and **warn** colours in Liquid Light (error text, Banner, Card warning summary) | readable on the page and on cards | | |
| A5 | Page tint: the Mica wallpaper tint shows through Liquid Dark (bg 0.50) and Liquid Light (bg 0.40) | the window looks like Windows 11, not a flat grey sheet; if too see-through or too opaque, tune `bg` in the editor and tell the orchestrator the value | | |
| A6 | Window material from the **editor's Glass tab** (section I) and the **Shell page** switch, over a wallpaper, window active | each of Off, Acrylic, Mica, Mica Alt looks as its name says; Acrylic is almost opaque with the built-ins (the page floor, 93 to 95 %): is that acceptable? | | |
| A7 | **Mica Alt** over a wallpaper, active and inactive | the scripted picture of an inactive window shows the same page colour for Mica and Mica Alt (`#141517`, the fallback of DWM); in an active window Mica Alt must look like Mica Alt (darker, more tint). If it does not, `MICA_ALT_*` in `contrast.rs` are wrong (WP1c chose them from WinUI values) | | |
| A8 | **Mica reference colours** (risk T-R1): a wallpaper that is very dark and one that is very light, active window, Liquid Dark and Liquid Light | text and borders stay readable; if the page is lighter than `#2c2c2c` or darker than `#1c1c1c` (dark theme) or outside `#e5e5e5` to `#fbfbfb` (light), tell the orchestrator the real values | | |
| A9 | The `clear` glass level is denser now (tints 186 and 196 instead of 31 and 36; WP1c). Nothing draws `Material.clear` yet, so nothing should change | no visible change on any page | | |
| A10 | **Quality `off`** (Glass page, `glass off`, or Windows: Settings, Accessibility, Visual effects, Transparency effects off) | Cards, the Segmented track and the docked Drawer keep a 1 px edge in `off` (WP1 deviation 6: the hairline follows `rim.outer`, not the material); looks like a flat card, acceptable? | | |

## B. Font (WP1b)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| B1 | Every page at 100 %, then 125 % and 150 % | JetBrains Mono everywhere; no text cut in the middle of a word except where an ellipsis is designed (Select trigger, Card summary, Menu detail, Toast after 3 lines) | | |
| B2 | The 10 px caption text (meter ticks, `P4` badges, state labels) | small but legible; if not, name the page (the type scale was kept) | | |
| B3 | Startup of the gallery | no visible delay from the 5 MB of font files (measured: no change) | | |

## C. Small widget fixes (WP1c)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| C1 | **ToggleRow** page, shrink the window height until the page scrolls | rows never overlap; a row is never smaller than its text | | |
| C2 | **Button** page, hover a button until its tooltip shows, then click another page in the nav | the bubble goes within about a second and does not stay over the next page | | |

## D. ColorField (WP2; spec 10.4 items 3, 4, 6 and 8 for the panel)

Page `ColorField`, and the accent row of the editor.

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| D1 | Tab to the trigger, Enter, Tab around the panel: hex field, Was, Now, saturation area, hue, alpha, presets | every part shows a focus ring (inside the panel the ring is inset); order as listed; Escape closes and the trigger has the focus | | |
| D2 | Saturation/brightness area with the arrow keys (Shift for 10 %), hue and alpha with arrows, PageUp/PageDown, Home/End | steps as in the spec; the colour follows live | | |
| D3 | Drag in the saturation area and on the hue slider with the pointer, window active | follows the pointer without stutter; the marker is readable on dark and light colours | | |
| D4 | Hover and press on a preset chip, Was and Now | a visible hover and pressed look (a quiet window cannot show them, so no picture exists) | | |
| D5 | Type `#ff8800`, then `f80`, then `zz` in the hex field | the full form is live; the short form on Enter; `zz` shows "Use #rrggbb" and changes nothing | | |
| D6 | 125 % and 150 % scaling: the marker, the sliders, the presets | rings not clipped; the 24 px chips still tell apart | | |

## E. Editor by keyboard and pointer (spec 10.4 items 3, 6 and 7)

Page `Theme editor`, wide layout.

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| E1 | **By keyboard only**: Tab to the theme list, Up/Down, Enter on Liquid Dark; Tab to **Duplicate**, Enter | the copy "Liquid Dark copy" opens, the name field has the focus | | |
| E2 | Type a new name, Enter; Tab to Extends and Mode and change them | the list shows the name; mode changes the preview; the file is renamed at Save (E5) | | |
| E3 | Colours tab, the `accent` row: Enter on its field, type a hex; again by the saturation area and the hue slider with arrows | the whole app (title bar chips, Save button, focus rings) takes the accent while you edit; "Overridden" and a reset icon appear | | |
| E4 | Layout tab: a length by its slider (arrows, PageUp) and by typing in the number field (Enter; try a value out of range) | the slider and the field follow each other; an out-of-range value shows "0 to 32" and sets nothing | | |
| E5 | Reset a row (the icon), **Ctrl+Z**, **Ctrl+Y**, **Ctrl+S**, then **Use this theme** (run without `--themes-dir` for this one) | each does what it says; after a restart the saved theme is the selected one; the file in `%APPDATA%\dev.nuk.gallery\themes` holds only your overrides | | |
| E6 | Ctrl+Z inside the name field or a number field | undoes the typing of the field, not the editor's last edit | | |
| E7 | **Delete** (button, or the Delete key on the list), read the dialog, Delete | the file is gone for good (no Recycle Bin: decision 7); if another theme extends it, the dialog named it | | |
| E8 | Open another theme with unsaved changes | the Unsaved dialog: Save, Cancel, Discard changes; each does what it says | | |
| E9 | **Pointer feel**: drag the saturation area and the hue slider and the Slider rows, live preview on | no stutter (the release bench says 0.7 ms per edit); the preview follows the pointer | | |
| E10 | **Notepad**: open the file of the open draft (`%TEMP%\nuk-owner-themes\<name>.json`), change `accent`, save it. First with a clean draft, then with an unsaved edit in the editor | clean: the draft reloads by itself (a polite announcement "changed on disk and reloaded"); dirty: the banner "changed on disk" with Reload and Keep mine; Keep mine then Save overwrites the file | | |
| E11 | Delete the open file in Explorer | the banner "was deleted on disk" with **Save again** | | |
| E12 | A file with problems (copy `gallery\themes-sample\broken.json` into the folder) | listed as "3 warnings"; opened: the banner "This file has 3 problems. Saving rewrites it without them" (with an **Open the file in its folder** button), the Issues tab lists them | | |
| E13 | A file with a JSON syntax error | listed as Broken; opened: read-only, the error text, a Delete action and an **Open the file in its folder** button; Save refuses | | |
| E14 | Turn **Preview** off and on | off: the app goes back to the selected theme at once; on: the draft shows again | | |
| E15 | Leave the page and come back (nav) | the preview stops on other pages and comes back with the page | | |
| E16 | **Narrow layout**: shrink the window below 930 px | the list becomes a Select "Theme", Duplicate, Rename, Delete and Open the file in its folder are in the "..." menu; rows put the name above the control | | |
| E17 | The **Check tab** with a failing pair (set `faint` to something dark) | the tab label shows the count; Fail rows have an icon and the word; a "Go to ..." link jumps to the row and its control has the focus | | |
| E18 | The **Glass tab**: window material at the top of Shared, a floor line on Regular and Thick | Off, Acrylic, Mica, Mica Alt change the window live; the floor line says what the page or the tint is raised to | | |
| E19 | **Open the file in its folder** (J6): open a user theme and press the folder icon button in the list's header, right of "Themes" (also: the "..." menu when narrow; the button in the banner of a file with problems or a broken one), by mouse and by Tab and Space or Enter. Open a built-in | Explorer opens with the theme's `.json` selected (a normal run, not quiet); the button has the name "Open the file in its folder" for a screen reader; for a built-in it is disabled and its tooltip says "Built-in themes have no file" | | |

## F. Contrast spot check (spec 10.4 item 2)

Measure with the contrast tool (picker on the real pixels over a Mica wallpaper, window **inactive** so Mica is its fallback), against the **Check** tab of the editor (typical value). Within 0.2.

| # | Pair | Liquid Dark (Check tab) | Result | Liquid Light (Check tab) | Result |
|---|---|---|---|---|---|
| F1 | T3 faint on the page | 5.66 | | 5.40 | |
| F2 | T11 accent on the page | 11.66 | | 5.47 | |
| F3 | T13 danger on the page | 6.09 | | 5.32 | |
| F4 | U4 line-strong on the page | 3.34 | | 3.20 | |

## G. Narrator (spec 10.4 item 4)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| G1 | The theme list rows | "Ocean, user theme, 2 warnings, selected", position and count | | |
| G2 | A ColorField trigger and its panel parts | "accent: #2ee6d6", expandable; the panel is a group "accent"; hex, Was, Now, saturation and brightness with a value, hue, alpha, presets | | |
| G3 | An inherited and an overridden row | "Inherited from Liquid Dark" and "Overridden; inherited value #2ee6d6 from Liquid Dark" | | |
| G4 | The Check tab rows | one phrase each: "faint on the page: hints and placeholders: typical 5.66 to 1, worst 5.34 to 1, needs 4.5 to 1, pass" | | |
| G5 | The announcements: Save, Reset, Undo, Duplicate | "Saved Ocean", "Reset accent", "Undo: accent", "Duplicated as Ocean copy" (a hidden polite live region; Phase 3 gap A3 applies) | | |
| G6 | A built-in's rows | read as text ("accent: #2ee6d6") in the reading mode, although they are not Tab stops | | |

## H. Accessibility Insights and scaling (spec 10.4 items 5 and 8)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| H1 | **FastPass** on the `theme-editor` and `color-field` pages, Dark and Light | 0 failures except the known gaps above | | |
| H2 | 125 % and 150 % scaling on the editor | rings not clipped; sliders, the picker marker and the 28 px controls usable; the narrow layout still switches at 760 px | | |

## I. Window material in the live preview (owner request of 2026-12-03)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| I1 | Editor, Glass tab, Shared: the segmented control "Window material: Off, Acrylic, Mica, Mica Alt", with a draft open and Preview on | the app window changes at once; the compare window keeps its own theme | | |
| I2 | Shell page: the same switch | overrides the material of the whole app; the editor's draft still previews on top of it | | |
| I3 | Acrylic: the floor line "Page alpha 0.50 is raised to 0.93 so text stays readable over Acrylic (enforce)" | shown; the page text is readable over any wallpaper | | |

## J. Decisions for you (no result: answer in Notes)

| # | Question | Notes |
|---|---|---|
| J1 | **Opening a built-in previews it** (WP3 deviation 8, spec 6.6): with Preview on, clicking Liquid Light in the list restyles the app. The switch is the way out. Keep, or preview only editable drafts (one `if` in `flush_preview`)? | |
| J2 | **A save renames only when the name was edited** (WP3 deviation 1): a file you dropped in as `my_theme.json` with the name "Ocean" keeps its file name on a colour change. Keep? | |
| J3 | **Slider steps** (WP3 deviation 2): lengths up to 4 step by 0.1, floats up to 0.2 by 0.001, so shipped values can be set. Keep? | |
| J4 | **Window material switch on the Shell page** overrides every theme for the app (`set_effective_backdrop`); the editor's switch edits the theme. Keep both? | |
| J5 | **Unsaved dialog layout**: Save and Cancel, with "Discard changes" as a ghost button in the body (spec 6.10). Keep? | |
| J6 | **"Open the file in its folder"** is missing (see Known gaps). Add a `reveal()` callback to the Slint contract? | **Decided: yes** (owner, December 3, 2026). Done: `KitThemeEditor.reveal-file()`; a folder icon button in the list's header, an entry of the More menu, a button in the broken-file and problems banners; the model raises `EditorEvent::Reveal(absolute path)` and the app calls `nuk_shell::dialogs::reveal_in_explorer` (spec 8.5). Check E19. |

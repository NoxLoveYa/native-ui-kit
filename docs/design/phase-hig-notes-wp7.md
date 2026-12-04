# HIG redesign, WP7 (integration and acceptance): notes

Status: built, 2026-12-04. HEAD at the start was `4a1e641`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md` (section 13, the owner answers, first; 8.3 the gallery page list; 10.3 the checks that carry over; 11 WP7 and the done check). Earlier notes: `phase-hig-notes-wp1.md` to `wp6.md`.

What WP7 delivered: the gallery's **Typical screen** and **Settings** pages (the mockup's screens built from kit widgets), `gallery/scripts/check-hig.ps1` (the HIG acceptance script), `gallery/scripts/shots-hig-wp7.ps1` (their pictures), the seven known issues of WP1 to WP6 fixed, a review of every v2 picture against `hig-mockup.html` with its fixes, the executable sizes (`gallery/scripts/measure-exe-sizes.ps1`), `phase-hig-owner-checks.md`, and the done check.

## 1. The seven known issues

| # | Issue | Fix | Check |
|---|---|---|---|
| 1 | `KitText` leaked its text as an accessible label even with `accessible-role: none` | `type.slint`: `accessible-label` is the text only while the role is `text`; with another role (decorative text) it is empty unless the instance sets a label. Slint accepts `root.accessible-role == AccessibleRole.text` in the binding. The workaround of WP2 (`find_switch`, a label **and** role query) is gone from `switch.rs`: TR1, TR2 and TR4 use the plain `find`, and TR2 now also asserts that the hint and the label are not nodes of their own. WP5's `by role and label` helper in `theme_editor.rs` stays (it tells a button from a group box of the same name, not a KitText from its control). | New **TY3** (`type_style.rs`, probe `p-type.slint`: a plain KitText is a text node named by its text, a `none` one is not listed, a `none` one with an `accessible-label` is listed by that). **Mutation proof:** with the old binding TY3 fails ("a role-none KitText is listed by its text") and so do TR1, TR2 and TR4 (they no longer have the workaround). |
| 2 | The gallery bar cropped the Dark / Light switch and the Compare button at 560 px | `gallery.slint`: below 760 px (the sidebar is hidden) Compare is an icon-only button (`label: "Compare"` stays the accessible name); both controls sit in a box of their own width (they had taken a share of the free toolbar width, so Compare was a wide bar at every size; the `fixed:` chip likewise). | New objective check **(e)** of `check-hig.ps1`: at 500 px (the window's minimum) and 560 px the switch is inside the bar and left of Compare, Compare ends before the three caption buttons and is at most 40 px wide (the boxes report their rectangles: `geom bar-theme-switch`, `geom bar-compare`). Pictures: `typical-narrow.png`, `settings-narrow.png`, `typical-menu-narrow.png` and the `-narrow` set. |
| 3 | `KitTooltip.popups` leaked when a page was destroyed with a popup, dialog or sheet open; no tooltip showed again | `tooltip.slint`: a popup heartbeat as the tooltip's own (`popup-beat`, `popup-seen`, `popup-missed`, `popup-ping()`). Every open Popover (so Menu, Select, MenuButton), Dialog and Sheet has a 50 ms Timer, running while it is open, that pings; it dies with the popup. `TooltipLayer` has a 100 ms Timer, running only while `popups > 0`, that sets the count back to 0 after two checks with no ping (200 to 300 ms after the last popup went). Nothing runs at rest. | New **TT12** (`tooltip.rs`, probe `p-tooltip.slint`: a holder that opens a Popover, a Dialog or a Sheet and is then destroyed by an `if`): the count is 1 while it is open (and stays 1 for 5 s), 0 within 350 ms of the page going, and the next control's tooltip shows. **Mutation proof:** without the reset TT12 fails ("Popover: the count is 1 after the page with the open popup was destroyed"). |
| 4 | `FormSection` and `FormRow` did not grow when their rows stack or wrap under a shrinking parent | `form.slint`: a FormRow's `min-height` and `preferred-height` are what its content needs at its width (`needed`: the wrapped label and description, the stacked control, at least `form-row`); the section's box and the section itself report the minimum of their rows (`rows.min-height`, `stack.min-height`). The theme editor's workaround (`min-height: header.preferred-height` on the header) is dropped. | New **FS4** (`form.rs`, probe `FormShrinkProbe`: a 260 x 110 window around a form that needs about 190 px): each row keeps the height it asks for (86 and 64 px), the rows do not overlap, the section's minimum is at least what it needs. **Mutation proof:** with the bare minimum FS4 fails ("the wrapped row is 40 px, it needs 86"). TE1 to TE12 stay green without the workaround; `theme-editor-narrow.png` shows the narrow editor with its header whole. |
| 5 | `check-phase3.ps1` and `check-phase4.ps1` might hold stale pixel positions | Run through `run-watched.ps1`: both pass (0 failed). Every fixed position that depended on the layout is a `geom` read now: `check-phase3.ps1` (the "dark window is dark, light window is light" pixel was `(162, 300)` in the gallery's page list: it is a pixel 20 px inside the right edge of the sidebar header, from `geom gallery-sidebar`), `shots-p4-themes.ps1` (the page pixel `(164, 300)` is the bottom-left margin of `geom gallery-page`) and `shots-p4-editor.ps1` (the page pixel `(1094, 100)`: 6 px inside the right edge, 52 px under the top of `geom gallery-page`; the same pixel at 1100 px). The gallery reports `gallery-sidebar` and `gallery-page`. The Typical page's states changed (see 2), so the typical lists of `check-phase3.ps1`, `check-phase4.ps1` and `shots-p4-themes.ps1` follow (`drawer` and the Settings popover are out, `settings` is in; the checks of the live demo use the new `pane` command and the Add Filter menu's events). `check-phase4.ps1` writes where `NUK_SHOTS_DIR` points (as the scripts it runs do), so a run of it need not overwrite `phase-4-shots`. | `check-phase4.ps1` through `run-watched.ps1`: every script 0 failed; perf in section 6. |
| 6 | `shots-hig-wp1.ps1` still named the checkbox page `stub-checkbox` | The picture is `checkbox-default`; the check that a page refuses a command it does not have says so without the word "stub". The two old `stub-checkbox*.png` are deleted. | `shots-hig-wp1.ps1` 0 failed. |
| 7 | Toast timer: the spec wanted `max(6000, ...)`, the code is 4000 + 40 ms per character | Kept. The spec's two lines (section 4.2 Toast row, section 7.1 Toast row) say so now. | none (a text change; TO1 and TO2 still pin the formula). |

## 2. The Typical screen and Settings pages

Both pages are an **app inside the page**: a real kit `Sidebar` (docked, with its header: the app's icon and name over the sidebar's lite glass), a 48 px bar (the `panel-left` toggle, the pane's title, the app's toolbar) and under the bar a `ScrollArea` with `edge-top`. Parts in `gallery/ui/parts/app-frame.slint` (`AppSidebarHeader`, `AppBar`, `CheckRow`). The gallery's own sidebar and bar are the window chrome, so there are no fake caption buttons (the v1 page had a TitleBar with a swallowed click). Below 640 px of page width the in-page sidebar is hidden for good (no overlay: the gallery's own overlay shows that).

**Typical** (`pages/typical.slint`, `demo/typical.rs`): Chain, Devices, Log, and Settings under "App"; the bar has the title, a Live status (only with 580 px of bar), a latency Segmented (`toolbar`, small, equal widths with 480 px of bar, natural widths below), a `ToolbarGroup` (Preview toggle, Add Filter with its Menu: heading, items with detail and shortcut, a disabled item, a badge) and Stop. The Chain pane is the mockup's: an Input `FormSection` (two pop-up buttons), the warning Banner, a Filters header with its count, the reorderable disclosure Cards (kept as glass: Q3), a Levels section with Meters and their scale. The Toast with Undo and the remove Dialog float over it. Demo states: `default` (scrolled 14 px as in the mockup, the menu and the toast), `calm`, `select`, `menu`, `dialog`, `devices`, `settings`. Commands: `rows | move | remove | add | collapse | expand | toast | undo | pane <chain|devices|log|settings>`; events `opened:add-filter`, `opened:remove-dialog`, `pane:<id>`, and the chain's. The v1 Settings popover, the preset Select, the Advanced Drawer and the tabs are gone from the page (Settings is a pane; the Drawer has its own page).

**Settings** (`pages/settings.slint`, `demo/settings.rs`): Home and Settings (App); the bar's toolbar is the pane picker (`Segmented`, toolbar, small, General and Appearance, always showing the active pane; the bar's title is the pane's name). General: Startup (two `ToggleRow`s and a `RadioGroup` row), Tray Menu (a `CheckRow` parent in the mixed state with two indented children that drive it). Appearance: Theme (three pop-up buttons and a `LinkRow`, footer), Theme Files (bordered buttons, a ghost button). A short Home pane (Large Title, a form with a `LinkRow`). Demo states: `default` (Appearance), `general`, `select` (the Theme pop-up open), `scrolled`, `home`; commands `pane <general|appearance>` and `page <home|settings>`; events `pane`, `page`, `theme`, `material`, `glass`, `toggled`, `chosen`, `checked`. The template has a third pane, About; the gallery page shows the two panes of the mockup.

Deviations from the spec's 8.3 (decisions the brief left to me): the gallery pages show an in-page sidebar instead of using the gallery's (a page cannot put its own toolbar into the gallery bar); the Typical page's Drawer, Settings popover and preset Select are dropped (the mockup has none; the Drawer and Popover have their own pages); the Settings page has no About pane and no licences Sheet (the Sheet has its page, and the template has both). The `ReorderList` of the Typical page grows with its rows inside the page's `ScrollArea` (`interactive: false`, so a drag on a grip does not pan the page), so its edge auto-scroll while dragging does not scroll the page: the ReorderList page keeps that case. `Status::Planned` in `pages.rs` is `#[allow(dead_code)]` now that no page is planned; `demo/stubs.rs` and `pages/stubs.slint` are deleted.

The gallery follows the Windows text size now (`nuk_shell::appearance::follow_text_scale` in `main.rs`, feature `system-appearance` on `nuk-shell` in `gallery/Cargo.toml`): owner check 5 needs an app that does, and no app in the repo did (the template does not; that is WP6's and a one-line follow-up, see section 5).

## 3. The review of the pictures against the mockup

Every page of 8.3 has a picture of the run in both themes (`check-hig.ps1` step 4: 34 pages). I looked at the Typical, Settings, Button, Switch, Checkbox, Slider, Segmented, Select, Menu, Dialog, Sheet, Toast, Tabs, TitleBar, Drawer, Card, Type, Glass, ToggleRow and theme editor pictures and the template's Home and Settings, dark and light, against the mockup's CSS values (sizes 20 / 24 / 28 / 34 / 44, radii 5 / 6 / 7, 10 for groups, 12 for menus, 16 for alerts, the 48 px bar, 220 px sidebar, row 40, type ramp, switch 32 x 18 and 40 x 24, checkbox 14).

**Gaps fixed here (kit or gallery code):**

| Gap | Where | Fix |
|---|---|---|
| In Light, a standard Button, a danger Button and the Select trigger had **no visible edge on a white section**: lite glass is white on white, so a form row showed bare text ("Open Folder", "Liquid Dark ⌃⌄"). The objective check (d) measured a step of 0 LSB. This is the spec's own risk H-R5 (A5: `fill` on a section is 1.02:1; the mockup draws `fill-edge`) | `button.slint`, `select.slint` | A 1 px `separator` hairline on standard and danger buttons and on the pop-up trigger (10 % black in Light, a faint line in Dark). (d) now measures a 26 LSB step. |
| The gallery bar's Compare button and the `fixed:` chip stretched across the toolbar | `gallery.slint` | A box of their own width (also known issue 2). |
| The Button page's xl row (6 x 112 px) was wider than a 940 px window, so the page was cropped on the right | `w-button.slint` | The xl row says "Save" in 84 px cells. |
| The Type page's "semibold, a section header" was cut | `w-type.slint` | "semibold, section header". |
| A checkbox row of a form drew its box at the top of its 40 px row | `app-frame.slint` (`CheckRow`) | Centred. |
| The Typical bar was 47 px too wide for a 940 px gallery window | `typical.slint` | The status goes below 580 px of bar, the segmented control takes natural widths below 480 px. |

**Gaps that remain (recorded, with the reason):**

1. **Glass in the content layer.** Buttons, Cards, Segmented tracks and pop-up triggers are lite glass (owner answer Q3), not the mockup's flat `fill`; in Dark they are a little lighter and more glassy than the mockup, and in Light they carry the hairline above and not the mockup's `fill` body.
2. **Borderless button labels.** The mockup draws `.btn.borderless` ("Learn More", "Show Problems", "Undo") in the accent; the spec (7.1: a ghost button's label is `text`) and Q6 (accent on fills and indicators only) make them monochrome. The Toast's Undo is the one accent link. The Settings page's "Show Problems" is `text`.
3. **Filters as one section.** The mockup draws the filters as disclosure rows in one grouped section with hairlines; the kit's Card is one glass card per filter (Q3), and the ReorderList puts a grip before each card.
4. **No popover arrow** (owner answer Q8 after spike S1): the mockup's section 4 still draws one.
5. **Narrow pages.** Below 640 px the in-page sidebar of the two pages is hidden for good (the template and the gallery have the overlay).
6. **The mockup's bar has the caption buttons**; the pages inside the gallery do not (the gallery's own are above them).
7. **The Theme editor page** (gallery, WP5's page file) shows an "App accent" swatch in a line at the bottom of the window: it is the token the `check-themes.ps1` and `shots-p4-editor.ps1` checks read (`token-accent`, `te-accent`), against HIG's "nothing important at the bottom of a window".
8. **The Glass page's flag tiles** ("elevated", "no shadow", "unlit", "selected", "bottom", "trailing", "leading") are truncated at an 880 px window.
9. **Tooltip text** is Footnote (10 px), as the spec says; owner check 10c.

## 4. The objective checks of 10.3 (`check-hig.ps1`)

(b) scroll edge: on the Settings page (940 x 420, so the pane overflows), unscrolled: the 24 rows under the bar are one colour (drift 0); scrolled by 40 px: the first row is the page colour (within 1 LSB of 20,21,23 dark and 244,245,247 light) and the band spans 13 LSB (dark) and 10 LSB (light) to the content. (d) light hairline: a 26 LSB step across the edge of a standard button on a light section. (a) "no rim on content" and (c) "arrow seam" are dropped: Q3 keeps the glass of cards and buttons in the content layer, and Q8 took the arrow out. New (e): the gallery bar at 500 and 560 px (section 1, issue 2). The glass import rule (`check-glass-imports.ps1`) does not exist (Q3).

## 5. For the owner and the orchestrator

- **`phase-hig-owner-checks.md`** is the merged checklist, in the order of the brief, with a result column.
- **The template does not follow the Windows text size** (`nuk_shell::appearance::follow_text_scale` is called by the gallery only); an app made from the template ignores Settings > Accessibility > Text size. One line in `templates/app/src/main.rs` and the `system-appearance` feature of `nuk-shell` in `Cargo.toml.liquid` (WP6's files, not touched).
- **Watcher exit 2.** `check-hig.ps1`, `check-phase4.ps1` and the earlier runs exited 2 from `run-watched.ps1`: the foreground moved between the owner's own windows (Better Cam, another app, another app, the tray overflow window). In every run the `quiet-shown` lines (50 of the last `check-hig.ps1`) have `fg_pid_before == fg_pid_after`, so the gallery did not take the focus; the checks themselves print `0 check(s) failed`. One `quiet-shown` line of an earlier `shots-hig-wp4.ps1` run has a different pid after the show: it is the owner switching to Better Cam (not a gallery pid) in the same 50 ms.
- **Gallery pictures are git-ignored** (`docs/design/phase-hig-shots/`); the old `stub-checkbox*.png` are deleted.

## 6. Results (the done check, final tree)

One incident to be honest about: a mutation proof (section 1: the three fixes put back by hand, the harness run, then the files restored from copies) left cargo with the old file times, so two runs after it (`cargo kit-test` and a `check-hig.ps1`) used the mutated build. I touched the three files, and **every number below is from the clean re-run of the whole done check**.

```text
$env:CARGO_BUILD_WARNINGS="deny"; cargo kit-lint                     exit 0
cargo kit-test                                                       exit 0; every `test result: ok` (nuk 205, nuk-shell 43, gallery 15, ...);
                                                                     harness: 213 PASS, 0 FAIL, 0 SKIP  (TY3, FS4, TT12, TR1, TR2, TR4 PASS)
cargo check -p nuk-gallery; cargo check -p nuk-tests                 exit 0, exit 0
cargo test -p nuk --features theme-edit,theme-watch                  205 passed
cargo test -p nuk-shell --all-features                               51 passed, 1 ignored
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"     no output
run-watched.ps1 -Script check-hig.ps1                                0 check(s) failed (wp1 49, wp2 170, wp3 195, wp4 104, wp5 176, wp7 96 PASS;
                                                                     (b) 6, (d) 1, (e) 6 PASS; every one of the 34 pages has its pictures)
run-watched.ps1 -Script check-phase4.ps1                             every script and check-phase3.ps1: 0 failed
templates\scripts\check-template.ps1 (static; builds the samples)    exit 0, 0 check(s) failed
```

`run-watched.ps1` exited 2 for both GUI scripts (the watcher saw the foreground change): the owner was in a fullscreen game (a game) and moved between it, another app, another app, Task Manager, the tray overflow window and **Windows Search**. No gallery window took the focus: of 52 `quiet-shown` lines of the runs, 50 have `fg_pid_before == fg_pid_after`; the other two (`shots-hig-wp5-640.log`, `check-hig-perf.log`) show the foreground going from the game to pid 10200, titled "Search" (Windows Search), 26 ms before the gallery's window was shown (the watcher logged the same change at the same moment): the owner's own action, not a gallery window. The cursor clip changes (38, then 17) are the game's. Noted, continued.

**Perf** (`perf 300`, `glass full` against `glass off`, interleaved, 5 rounds after a warm-up, release gallery with the test channel, the Typical screen in its `default` state: the Add Filter menu and the toast, 2 blurred surfaces):

| Run | p95 full | p95 off | delta (mean of 5) | rounds |
|---|---|---|---|---|
| `check-hig.ps1`, quiet machine (first run) | 2.74 ms | 2.32 ms | **0.42 ms** | 0.30 to 0.55 |
| `check-hig.ps1`, quiet machine (after the button hairline) | 2.88 ms | 2.51 ms | **0.36 ms** | 0.15 to 0.60 |
| `check-hig.ps1`, final, with the game running | 3.27 ms | 2.60 ms | **0.67 ms** | 0.27 to 1.40 |
| `check-phase4.ps1` > `check-phase3.ps1`, final, with the game running | 4.27 ms | 3.31 ms | **0.96 ms** | 0.45 to 2.04 |
| `check-phase4.ps1` > `check-phase3.ps1`, before the final (quiet) | 2.60 ms | 2.26 ms | **0.34 ms** | 0.28 to 0.39 |

The pass is the mean of the rounds, `<= 1.0 ms`: it holds in every run. The two runs with the game on the same GPU are noisy (the worst single rounds are 1.40 and 2.04 ms, and the 0.96 is close to the line): the quiet runs are 0.34 to 0.42 ms, against 0.29 to 0.34 ms for the v1 typical page of Phase 3 and 4, so the v2 screen (lite sidebar, toolbar groups, cards, glass buttons, menu, toast) costs about the same as v1.

**Executable sizes** (release, `opt-level 3`, thin LTO, `strip`; `gallery/scripts/measure-exe-sizes.ps1`):

| Binary | Bytes | MiB | Before |
|---|---|---|---|
| One-Button app (a `Window`, `KitRoot` and one `Button`; `nuk` + `slint`; outside the workspace) | **26 638 848** | 25.40 | 24 048 640 B (22.93 MiB, Phase 4 WP1b, no SemiBold): **+2 590 208 B (+10.8 %)**. The SemiBold face is 2 574 704 B of it; the other 15 504 B are the v2 Button, tooltip layer and tokens. |
| Release gallery + `test-control` | 53 671 424 | 51.19 | 42 623 488 B (40.65 MiB, Phase 4 WP4): +11 047 936 B (+25.9 %): SemiBold, seven new widget families, nine new pages, the v2 pages and demos, the text-size service |
| `tpl-full` (template sample, the WP6 proof) | 36 338 688 | 34.66 | rebuilt with the final kit by `check-template.ps1`: 36 386 816 B (34.70 MiB) |
| `tpl-minimal` | 31 103 488 | 29.66 | rebuilt: 31 136 256 B (29.69 MiB) |
| `tpl-rf` | 36 382 208 | 34.70 | rebuilt: 36 430 336 B (34.74 MiB) |
| `tpl-full` + `test-control` | | | rebuilt: 36 608 512 B (34.91 MiB) |

The growth of the one-Button app is the font and nothing else (as in WP1b: the font is embedded raw). The template samples are above the 32 and 27 MiB the proof prints a note for, as in WP6 (Slint, the renderer, the fonts, the wgpu stack); not a failure.

## 7. Pictures and files

Pictures (`docs/design/phase-hig-shots/`, git-ignored): the Typical screen `typical-{calm,default,menu,select,dialog,devices,settings}` (940 x 700), `typical-{default,calm}-wide` (1100 x 760), `typical-short` (940 x 420), `typical-narrow` and `typical-menu-narrow` (560 x 640); Settings `settings-{default,general,select,home}` (940 x 700), `settings-{default,general}-wide`, `settings-scrolled` (940 x 420), `settings-narrow` and `settings-general-narrow` (560 x 640); each with its `-compare.png` (Liquid Light). The Phase 4 regression pictures of this run are in `docs/design/phase-hig-shots/p4/`.

New: `gallery/ui/pages/settings.slint`, `gallery/ui/parts/app-frame.slint`, `gallery/src/demo/settings.rs`, `gallery/scripts/{check-hig,shots-hig-wp7,measure-exe-sizes}.ps1`, `docs/design/phase-hig-owner-checks.md`, this file. Deleted: `gallery/ui/pages/stubs.slint`, `gallery/src/demo/stubs.rs`.

Changed: `crates/nuk/ui/{type,form,tooltip,popup,dialog,sheet,button,select,theme-editor}.slint`; `tests/ui/{p-type,p-form,p-tooltip,probe}.slint`, `tests/tests/checks/{type_style,form,tooltip,switch}.rs`; `gallery/ui/{gallery.slint,pages/typical.slint,pages/w-button.slint,pages/w-type.slint}`, `gallery/src/{pages.rs,main.rs,demo/mod.rs,demo/typical.rs}`, `gallery/Cargo.toml`; `gallery/scripts/{check-phase3,check-phase4,shots-hig-wp1,shots-p4-themes,shots-p4-editor}.ps1`; `docs/design/phase-hig-redesign.md` (the toast timer lines), `docs/dev/build-and-check.md`.

Deferred, not done: the template's text-size follow (section 5); the owner checks (`phase-hig-owner-checks.md`).

## 8. Audit fixes

Status: built, 2026-12-04, on `117b5f1`, nothing committed. The HIG redesign audit gave one must-fix item, nine should-fix items and a list of later items. Each has a regression test; the must-fix item and items 1 to 3 also have a mutation proof (the fix put back by hand with `cargo test --workspace --no-fail-fast` on the same build world, then the files written back from text, so cargo sees the new times: the incident of section 6 did not repeat; the restored files were compared by hash).

**Must fix: the overlay Sidebar traps Tab again** (`sidebar.slint`). `entry` takes `Key.Tab` and `Key.Backtab` while `overlay && open`: the focus goes to the Tab-stop row again (`focus-target = stop-index`, `focus-seq += 1`) and the key is accepted, so the focus never reaches the page behind the scrim and Escape keeps working. Check **SB8** (`title_bar.rs`, probe `p-title-bar.slint`): with the overlay open on the current row ("Log"), Tab, Tab, Shift+Tab, Shift+Tab keep the focus on that row, the overlay stays open, nothing behind it (Settings, After, the docked list) has the focus, nothing is selected, and Escape still closes it. **Mutation proof:** with the trap off SB8 fails ("Tab: the focus left the overlay's row (overlay false row -1, Settings false, After false)").

| # | Fix | Check and proof |
|---|---|---|
| 1 | **The v1 note is not a problem.** `Severity::as_str` (`"error"`, `"warning"`, `"info"`) is the one mapping; `edit.rs` (`issues_json`), `gallery/src/app.rs` (the diagnostics rows) and `gallery/src/control.rs` (`diag`) use it. In the editor the banner counts only the non-info issues; a file whose only issue is the v1 note gets an info banner "This file uses schema-version 1 names; saving rewrites it as version 2." (`can-save` stays true: `can_save` reads `load_issues`, not the banner), a file with the note and a real problem says "1 problem" (the note is not counted). The issue list of the editor draws an info row with the `info` icon in `label-secondary`; the gallery's Themes page draws it as a neutral badge. The gallery footer's diagnostics count leaves the info out. | `a_v1_file_opens_under_v2_names_and_saves_as_v2` is stronger (the theme is `ThemeStatus::Ok`, the issue list is exactly `["info"]`, `banner-tone` is `info` with the new text and no "problem", `can-save` true, not dirty); new `the_problem_banner_does_not_count_the_v1_note` (warn, "1 problem", severities `info` and `warning`, `Severity::as_str`). **Mutation proof:** with the old mapping and `len()` both tests fail ("the v1 note is the only issue and it is an info: [{... \"severity\":\"warning\"}]"). |
| 2 | **Form text for screen readers.** `FormSection` has `accessible-description: root.footer`. A `FormRow` needs no new property: a named row's `description` can be read by its control (`row := FormRow { description: "..."; Select { description: row.description; } }`), so the text is written once; `Button` and `Select` got a `description` property (the accessible description; `Button` falls back to `tooltip`, as `Switch` and `Slider` already do), and `form.slint` documents the pattern. Every gallery and template FormRow around a Select or a Button passes it on (`settings.slint` x4, `typical.slint` x2, `w-form.slint` x3 with the two Switches; the template's `settings.slint` x3 and `home.slint`). The `TextField` of `w-sheet.slint` is not a Select or a Button: not changed. | **FS5** (`form.rs`, probe `FormDescribeProbe`): the section named "Devices" is described by its footer; the Select, the Button and the Switch carry their row's description; a section without a footer and a button without a description have none. **Mutation proof:** without the footer description FS5 fails ("\"Devices\": description Some(\"\")"); the Select and Button lines were reverted in the same run (FS5 stops at its first failure, so they were not proved on their own). |
| 3 | **Focus goes back to the toggle.** `TitleBar` has `toggle-focus-id` (the toggle Button's `focus-id`); the overlay Sidebar of the template (`"app-sidebar-toggle"`) and of the gallery (`"gallery-sidebar-toggle"`) names it in `opener-focus-id`. The gallery's Typical and Settings pages have an in-page docked sidebar and no overlay: nothing to wire. | **SB9**: narrow, a click on the toggle opens the overlay with the focus in it, Escape closes it, and Enter then presses the toggle (`toggles` 2, the overlay opens again: the focus is on the toggle, not on Settings or nowhere). `check-template.ps1` has a static twin (S3: the template's `toggle-focus-id` equals its `opener-focus-id`). **Mutation proof:** without the toggle's `focus-id` SB9 fails ("Enter after Escape did not press the toggle: toggles 1 open false"). |
| 4 | **The template follows the Windows text size.** `Cargo.toml.liquid` has `system-appearance` on `nuk-shell` (git and path variants) and `main.rs` calls `let _scale = nuk_shell::appearance::follow_text_scale(&store);` after `chrome.follow_theme`, held until `run` ends. This closes the deferred item of section 5. | `check-template.ps1` S3 (all four samples have the feature and the call in a binding: a bare `_` would drop the guard at once); the sample builds (S8 to S11) and the `-Gui` run pass. |
| 5 | **`ToastLink` default action gated** on `root.enabled`. | **TO7** extended (it exists; the brief said "add"): a node a screen reader still holds runs the undo once while the toast has one and does nothing after the next toast cleared it. Mutation (bonus): fails ("the default action of a disabled Undo ran the undo (2 runs, expected 1)"). |
| 6 | **`LinkRow` space-down cancelled on focus loss** (as `Button`), and `pressed` is an `out` property. | **LR1** (`form.rs`, probe `LinkPressProbe`): Space down, Tab to a button, Space up: no activation and no pressed look; a plain Space press still works. Mutation (bonus): fails ("the row still looks pressed after the focus left it"). |
| 7 | **`MenuButton` has the 1 px `separator` hairline** of `Button` and the Select trigger. | `check-hig.ps1` (d) now measures three controls in Liquid Light: "Open Folder" (26 LSB), the Theme pop-up button of the Settings page (26 LSB, new `geom settings-theme-select`) and the View pull-down button of the Menu page (25 LSB, new `geom menu-pulldown`). Not mutated (the picture check needs the GUI). |
| 8 | **The busy mark stands still with animations off.** | **BA4** (`banner.rs`, `BannerProbe` is a `glue!` probe now, `Banner.busy-rotation` is the new `out` property): ten distinct 36 degree steps in a second, an info banner never turns, all zero with `SystemOverrides.animations = false`, turning again with them on. Mutation (bonus): fails ("the busy mark turns with the system's animations off: [108, 144, ...]"). |
| 9 | **A failed build shows its error.** `build-test-gallery.ps1` uses `--message-format=json-render-diagnostics` (the artifact stream stays on stdout for the exe path, the diagnostics are text on stderr); its comment and `build-and-check.md` say so. | Gallery unit test `the_build_script_renders_the_compiler_diagnostics` reads the script (both cargo lines). |

**Later items.**

- **Continuous redraws.** The Spinner (`SpinnerTicks`) and the busy mark no longer read `animation-tick()`. Both step from a 100 ms `Timer` that runs only while they turn: the Spinner's head steps 0..7 (as before: one tick per 100 ms), the busy mark turns in ten steps of 36 degrees a second (before: continuously). The Spinner's timer also stops with its own `visible: false`; one hidden by an ancestor's `visible` cannot know it (Slint has no effective visibility): set `running: false` there (the doc comment says so). **SP1** now also checks the head holds while the spinner is hidden and turns when shown again; new **SP2** reads `meter.slint` and `banner.slint` as text and fails when `SpinnerTicks`, `Spinner` or `banner.slint` mention `animation-tick` or lose their 100 ms timer (the property a clock read would feed is not observable from the test backend). The indeterminate bar's `Sweep` still reads the clock, by design (not in the brief).
- **Schema.** The 14 colour aliases, the four `font.*` aliases, `radius.pill` and `font.label-tracking` are `deprecated: true` properties of `kit` in `schema.json` (with the type and range of their v2 target, a description that names it; `label-tracking` is 0 to 4 as in v1), so a v1 file validates in an editor. `schema_leaves` skips them (`schema_matches_leaves` stays green) and the new `the_schema_lists_the_v1_names_as_deprecated` ties them to `V1_RENAMES` and the two removed keys, type and range included. The copy `files.rs` writes into the theme folder is the same constant: it follows.
- **Family imports.** `SegmentItem` is in the new shared file `ui/segment-item.slint`; `segmented.slint` imports and re-exports it (every `import { Segmented, SegmentItem } from "@nuk/segmented.slint"` keeps working) and `checkbox.slint` imports the shared file, not `segmented.slint`. `switch.slint` keeps importing `form.slint` (`ToggleRow` is a `FormRow`): the spec (7.2) now lists the shared files, with `form` and `segment-item`. P0 imports the new file.
- **`nuk-shell` text-size guard.** `TextScaleWatch::drop` clears the thread-local `FOLLOWED` store; `follow_text_scale` also clears it when the subscription fails; test `dropping_the_guard_lets_go_of_the_store`. One store at a time (documented).
- **Chrome default `titlebar_h`** is 48 (the `size.titlebar` token); test `the_default_caption_metrics_are_the_kit_tokens` compares the defaults with the token values of the built-in theme.
- **Stale comments:** `checkbox.slint` (two), `drawer.slint` (the `GlassEdges.leading` centring bug is fixed; the docked glass edge is unlit by choice), `run-watched.ps1` and `build-and-check.md` (the mutex is `Local\`: per logon session).
- **Dead code deleted:** `tests/tests/checks/stubs.rs` (ST0), `tests/ui/p-stubs.slint`, the `StubsProbe` export and the registry lines (`checks/mod.rs`, `slint.rs`), `Status::Planned` in `gallery/src/pages.rs` (the enum keeps its one variant: the 35 rows name it), the `allow(dead_code)` on `chord`.
- **Weak checks.** New **TB5**: TB3 and TB4 again at 500 px, the docked sidebar open, a long app name and page title (the TB4 body is `toggle_and_caption`, shared; the probe has `app-title` and `page-name`); the toggle must also lie left of the caption buttons. `check-hig.ps1`: the freshness check needs the `-compare` twin to be written by the run too; (b) unscrolled also needs content under the uniform rows (the 90-row profile steps by at least 4 LSB: 28 LSB dark, 18 light), so an empty page fails.
- **Upgrade note.** `docs/upgrade-notes.md` (it exists now) says that a v1 key in an app built-in theme that declares `schema-version: 2` is a warning and `ThemeStore::new` fails on it; test `a_v1_key_in_a_v2_app_built_in_theme_fails_the_store` pins it.

**Decisions the brief left open:** no new `FormRow` property (the named-row pattern is enough, and `Button` and `Select` got `description`); `Severity::as_str` is a public method (one mapping for the editor, the gallery and the test channel); the busy mark turns in 100 ms steps (the brief asked for the timer); SP2 is a source guard.

**Results (final tree):**

```text
$env:CARGO_BUILD_WARNINGS="deny"; cargo kit-lint                     exit 0
cargo kit-test                                                       exit 0; harness 219 PASS, 0 FAIL, 0 SKIP (SB8, SB9, TB5, FS5, LR1, TO7, BA4, SP1, SP2 PASS);
                                                                     nuk 208, nuk-shell 45 (as run by the workspace), gallery 16, every `test result: ok`
cargo test -p nuk --features theme-edit,theme-watch                  208 passed
cargo test -p nuk-shell --all-features                               53 passed, 1 ignored
cargo check -p nuk-gallery; cargo check -p nuk-tests                 exit 0, exit 0
run-watched.ps1 -Script check-hig.ps1                                0 check(s) failed (every script 0; (b) 8 PASS, (d) 3 PASS, (e) 6 PASS; perf delta 0.24 ms; 34 pages fresh with their -compare twins)
templates\scripts\check-template.ps1                                 exit 0, 0 check(s) failed (the two new S3 checks PASS)
templates\scripts\check-template.ps1 -Gui                            exit 0, 0 check(s) failed (G14: 0 foreground-pid changes)
```

`run-watched.ps1` exited 2 for `check-hig.ps1`: the watcher saw six foreground changes in the first seconds between the owner's own windows (another app, another app and a "another app" window, none of them a gallery process). Of the 32 `quiet-shown` lines of the run, every one has `fg_pid_before == fg_pid_after`: the gallery did not take the focus. Noted, continued. The `-Gui` template run did not need `-OwnerSwitchOk`.

## 9. System appearance: transparency and animation effects follow Windows (before v0.1)

The owner decided that Settings > Personalization > Colors > **Transparency effects** and Settings > Accessibility > Visual effects > **Animation effects** must change a running nuk app without any code in the app. Until now the app had to read them itself and call `ThemeStore::set_system_overrides`; only the text size was followed.

**API** (`nuk-shell`, feature `system-appearance`, `src/appearance.rs`):

- `follow_system_appearance(&ThemeStore) -> Option<AppearanceWatch>`: text size, transparency and animations, now and on every change. The gallery (`gallery/src/main.rs`) and the template (`templates/app/src/main.rs`, `let _appearance = ...`) call it.
- `follow_text_scale(&ThemeStore) -> Option<AppearanceWatch>` stays, as a thin wrapper that follows the text size only (an internal `Follow` set selects the fields). Its guard type changed from `TextScaleWatch` to `AppearanceWatch`; `TextScaleWatch` is now only the guard of the low-level `watch_text_scale` (it no longer touches the store; before, dropping it cleared the followed store, which was wrong for a bare watch).
- New: `Appearance { text_scale_percent, transparency, animations }` (`#[non_exhaustive]`, `Default` = 100 / on / on, `to_overrides()`), `current_appearance()`.

**Windows APIs and change detection.** `UISettings.TextScaleFactor` + `TextScaleFactorChanged`, `UISettings.AdvancedEffectsEnabled` + `AdvancedEffectsEnabledChanged`, `UISettings.AnimationsEnabled` + `AnimationsEnabledChanged`. All six names exist in `windows` 0.62.2 (`UI_ViewManagement/mod.rs`: `IUISettings2`, `IUISettings4`, `IUISettings6`; features `UI_ViewManagement` and `Foundation`, no new feature). The brief's doubt about an animations event: **there is one** (`AnimationsEnabledChanged`, `IUISettings6`, Windows 11), so no `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`, no `WM_SETTINGCHANGE` listener and no polling. Events arrive on WinRT threads and carry no value: each one only calls a `Send + Sync` notifier, which hops to Slint's event loop (`invoke_from_event_loop`) and there reads all three settings again, then calls `set_system_overrides` only when the result differs from the store's current overrides (so an event without a change re-applies nothing, and high contrast, which nobody feeds yet, is kept). Re-reading all three on every event means a change that raised a different event than expected is still caught. The starting values are read at the call. A missing event (an older Windows without `AnimationsEnabledChanged`) leaves that one setting at its value from the call; `None` only when `UISettings` is unavailable or no event could be subscribed.

**Effect.** Nothing new in the resolver: `transparency: false` is the existing `off` path (every glass level solid, `window-backdrop` `none`, opaque page) and the `Applied` event the store announces reaches `Chrome::follow_theme`, which drops the window material; `animations: false` is the existing zero `motion.*` and `motion.spring` false.

**The store is not kept.** The thread-local `FOLLOWED` (UI thread) holds the store, the source and the followed set; the handler holds none of them. `AppearanceWatch::drop` clears it and the subscription (three `Remove...Changed` calls) goes with the guard; a notification already on its way finds nothing and does nothing. The refresh clones its handles out of the cell before applying, so a listener that drops the guard during the `Applied` event cannot hit a `RefCell` double borrow (the old code held the borrow across the apply).

**Tests** (`appearance.rs`, headless; the fake source never touches the machine's settings):

| Test | What it proves |
|---|---|
| `windows_values_map_to_overrides` | each Windows value goes to its own override field; the other fields (high contrast, and the fields a call does not follow) are kept; the default maps to `SystemOverrides::default()`. |
| `a_change_of_the_settings_re_applies_the_theme` | fake source: values read at the call (glass `off`, backdrop `none`, motion 0, no spring); a transparency change brings back `Full` and the theme's material; an animations change brings back the motion; the text size sets `font.scale`; an event without a change announces no `Applied`; counts the `Applied` events (1, 2, still 2, 3). |
| `the_text_scale_call_follows_only_the_text_size`, `a_change_keeps_the_other_overrides` | the wrapper and the other-overrides rule. |
| `dropping_the_guard_lets_go_of_the_store` | `FOLLOWED` empty after the drop, the fake's subscription dropped, and a late event changes nothing. |
| `a_source_that_cannot_be_watched_gives_no_guard` | no guard and no store held; the value read at the call stays applied. |
| `windows_settings_are_readable_and_subscribable` | on this machine the three getters succeed (no fallback), `current_appearance()` equals them, and all three events can be subscribed to and removed. Reads only. |
| `the_windows_call_holds_and_releases_the_store`, `s4_text_scale_is_readable_and_subscribable` | the real calls (`follow_system_appearance`, `follow_text_scale`, `watch_text_scale`). |

Not tested (and not possible without changing the owner's Windows settings, which was ruled out): that Windows really raises the three events on a toggle. The subscription is proved, the delivery is owner check 11 (`phase-hig-owner-checks.md`).

**Other files:** `check-template.ps1` S3 now asks for `let _appearance = nuk_shell::appearance::follow_system_appearance(&store);` in every sample; docs `shell.md` (section renamed System appearance, anchor `#system-appearance-system-appearance`, links updated), `theming.md`, `widgets/type-and-motion.md`, `upgrade-notes.md`, README (features table, System settings), `templates/app/README.md`, `gallery/Cargo.toml` and `nuk-shell/Cargo.toml` comments.

**Results:**

```text
$env:CARGO_BUILD_WARNINGS="deny"; cargo kit-lint                     exit 0
cargo kit-test                                                       exit 0; harness 219 PASS, 0 FAIL, 0 SKIP; nuk-shell 52 (was 45), every `test result: ok`
cargo test -p nuk-shell --all-features                               60 passed, 1 ignored
cargo test -p nuk --features theme-edit,theme-watch                  208 passed
cargo check -p nuk-gallery; cargo check -p nuk-tests                 exit 0, exit 0
templates\scripts\check-template.ps1                                 exit 0, 0 check(s) failed (S3 appearance check PASS)
run-watched.ps1 -Script check-hig.ps1                                0 check(s) failed in every script; watcher exit 2
```

The watcher exit 2 is the known one: 36 foreground changes, all between the owner's another app window and an unrelated "another app" process. All 32 `quiet-shown` lines of the run have `fg_pid_before == fg_pid_after`: the gallery did not take the focus. Noted, continued.

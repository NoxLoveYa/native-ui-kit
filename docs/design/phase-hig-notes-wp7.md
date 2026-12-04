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

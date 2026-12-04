# HIG redesign, WP1 (foundation): notes

Status: built, 2026-12-03 to 2026-12-04. HEAD at the start was `d6d3274`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md`, with the owner answers of its section 13 (they override sections 5 to 11).

What WP1 delivered: the six spikes, tokens v2 (HIG role names, the v1 compatibility layer, the new leaves and values, contrast pairs), `type.slint`, `motion.slint`, `form.slint`, Button v2, eleven Lucide icons and the icon audit, the scroll edge, the SemiBold face, `nuk-shell` `system-appearance` (text size), the stubs and the gallery scaffolding for wave 2.

## 1. Spike outcomes

| # | Question | Outcome | Proof |
|---|---|---|---|
| S1 | Popover arrow seam | **Fails the bar. Owner decision 2026-12-04: no popover arrow (Q8 option b; recorded in spec section 13).** No arrow code or token is left in WP1's files, and WP3 builds none. A `Path` cannot blur, so the arrow is filled with the tint over a flat colour. Best variant (C: overlaps the panel by 4 px, fill follows the sheen of the panel's top): over the grey patch 3 LSB (dark) and 2 (light), over a replica of an app screen 12 (dark) and 10 (light), over the stripe board 25 and 40. Variant A (arrow on the edge) 8 to 48, B (overlap) 2 to 39. The bar was 6 LSB over the grey and app-replica backdrops. A seam below the bar exists only over a uniform backdrop. | Measured with a throwaway board on the gallery glass page and two scripts (a vertical line of pixels through the arrow's centre, the largest 1 px step at the arrow-panel junction, both themes, three backdrops). After the decision the board, its demo states, the scripts and the pictures were deleted, so the numbers here are the record. Finding on the way: `Color.mix(other, factor)` takes `factor` as the weight of the colour it is called on (1 gives that colour), not of `other`. |
| S2 | Conditional easing | **Works (F4 holds), so `motion.spring` stays.** An `easing` is a property type and a conditional between two easings compiles and drives a real animation: `Motion.spatial: Theme.t.motion.spring ? Motion.spring : Motion.standard`. | Check `MO1`: with the spring the box overshoots (peak above 101, below 112 on a 0 to 100 move), without it never passes 100.001 and is monotone; both end on 100. |
| S3 | TitleBar hit-testing with a sidebar header and toolbar groups | **Works, nothing to change.** `WM_NCHITTEST` (sent from a script to the quiet window, a query only) answers `HTMAXBUTTON` over the maximize button only, `x in [W-2cw, W-cw)`, rows up to the last of the 48 px bar (row 47 in, row 48 out), and `HTCLIENT` everywhere else in the bar (header, toolbar, gaps, minimize, close) and under the bar. In Slint a double click in a gap reaches the drag area, a click on a toolbar button does not. The snap flyout (hover) goes on the owner checklist. | `gallery/scripts/spike-s3-hittest.ps1` (14 checks), check `SK3` (testing backend, a title bar with a header, a gap and a lite-glass toolbar group). |
| S4 | Windows text-scale factor | **Confirmed.** `Windows.UI.ViewManagement.UISettings.TextScaleFactor() -> f64` and `TextScaleFactorChanged` / `RemoveTextScaleFactorChanged` exist in `windows` 0.62.2 (features `UI_ViewManagement`, `Foundation`). The range is 1.0 to 2.25 (Windows' slider, 100 % to 225 %); on this machine it reads 100 %. The event arrives on a WinRT thread, so `follow_text_scale` hops to Slint's event loop. | `nuk-shell/src/appearance.rs`, test `s4_text_scale_is_readable_and_subscribable` (reads, subscribes, unsubscribes). |
| S5 | `checkbox` role read by Narrator | **Role verified on the testing backend; Narrator is an owner check** (it needs the focus). `accessible-role: checkbox` with `accessible-checkable` and `accessible-checked` reaches the tree. | Check `SK5`. |
| S6 | Scroll edge over two wallpapers | **Band visible: no, in the quiet run; bounded at 8 LSB in the worst case.** The first row of the fade equals the page colour (`glass.page`) exactly (0 to 1 LSB measured), and an unscrolled page has no band. A quiet window is inactive, so Mica falls back to its solid typical colour. An active window over a tinted wallpaper shows the Mica fill of that wallpaper: bg over the darkest and lightest reference colours differs from the typical one by -2 / +6 LSB (dark) and -8 / +5 (light), computed. Two real wallpapers were not shot: the owner's desktop is not changed by a test (owner check). | `gallery/scripts/spike-s6-edge.ps1`, pictures `s6-form-{default,scrolled}-liquid-{dark,light}.png`, check `SX1`. |

## 2. Token rename (Q12) and the v1 compatibility layer

Schema version 2. `LEAVES` (the single source of truth), `KitTokens`, `SlintKit`, `tokens.slint`, both themes and `schema.json` use the v2 names. A theme file without `schema-version`, or with 1, is read through `V1_RENAMES` and `V1_REMOVED` (`crates/nuk/src/theme/parse.rs`, `migrate_v1`).

### 2.1 The rename map (v1 leaf to v2 leaf)

HIG roles of section 6.2; every v1 leaf not listed here kept its name.

| v1 | v2 | v1 | v2 |
|---|---|---|---|
| `bg` | `window-background` | `danger` | `system-red` |
| `surface` | `grouped-background` | `on-danger` | `on-system-red` |
| `field` | `text-background` | `warn` | `system-orange` |
| `line` | `separator` | `focus` | `focus-indicator` |
| `line-strong` | `border` | `font.caption` | `font.footnote` |
| `text` | `label` | `font.small` | `font.subheadline` |
| `dim` | `label-secondary` | `font.title` | `font.title3` |
| `faint` | `label-tertiary` | `font.display` | `font.title1` |
| `text-on-glass` | `label-on-glass` | | |
| `dim-on-glass` | `label-secondary-on-glass` | | |

Removed: `radius.pill` (converted: `true` becomes `radius.capsule-from: 0`, `false` becomes `999`) and `font.label-tracking` (dropped). Unchanged v1 names: `accent`, `accent-soft`, `on-accent`, `fill-hover`, `fill-pressed`, `track`, `thumb`, `scrollbar-thumb(-hover)`, `focus-ring.*`, `window-backdrop`, `radius.{control,surface,inner}`, `space.*`, `size.{control,control-small,row,titlebar,caption-button,icon,icon-small}`, `font.{family,body,weight-regular,weight-medium,weight-semibold}`, `motion.{fast,normal,slow}` and every `glass.*` leaf.

New leaves (21; the spec says 22 and lists 21): `fill`, `selected-content-background` (spec: `selection`), `knob`, `system-green` (spec: `success`); `radius.{group,sheet,capsule-from}`; `size.{control-mini,control-large,control-xl,form-row,sidebar,icon-large}`; `font.{callout,title2,large-title,weight-bold,leading,leading-loose}`; `motion.spring`; `glass.scroll-edge`. The render form adds two values that are not theme keys: `font.scale` (the system text size, 1.0 to 2.0) and `glass.page` (the opaque page colour the scroll edge fades from).

New names are the HIG role vocabulary where section 6.2 gives one; where it does not (`fill`, `knob`) they are the spec's.

### 2.2 Rules of the layer

- A v2 key wins over its v1 alias, whatever the order in the file; the alias is dropped with a warning (`` `text` is ignored: its schema-version 2 name `label` is set ``).
- In a file that declares `schema-version: 2`, every v1 key is accepted with its own deprecation warning (`kit.text`: "a schema-version 1 key: use `label`").
- In a v1 file (or one without the key) the mapping is the file format: **one note per file**, `Severity::Info` (a new variant; `Severity` is now `#[non_exhaustive]`), path `schema-version`, "N keys read under the schema-version 2 names (bg -> window-background, ...); saving in the theme editor writes schema-version 2". Only when some key was really mapped: a v1 file that uses only unchanged names loads silently. A note does not count in `ThemeStatus` (the theme stays `Ok`).
- `ThemeStoreConfig::builtin_theme` accepts a v1 file (the note is not kept; a warning still refuses it), so app themes written for v1 keep loading.
- The editor parses through the same pipeline, so it shows v2 names and its save writes `schema-version: 2` with v2 keys (test `a_v1_file_opens_under_v2_names_and_saves_as_v2`).

### 2.3 Tests of the mapping

- `v1_leaves_map_to_exactly_one_v2_leaf_or_are_removed` (parity): a frozen copy of the 104 v1 leaf patterns (`V1_LEAVES`, from `parse.rs` at `d6d3274`); every one maps to a v2 leaf or is in `V1_REMOVED`; no two map to the same leaf; no renamed v1 name is a v2 leaf; every v2 leaf is reached from v1 or is one of the 21 new ones (123 patterns in all).
- C6 `a_schema_version_1_theme_loads_through_the_mapping`: values arrive under the v2 names, `pill` gives 0 or 999, `label-tracking` is dropped, one note and `ThemeStatus::Ok`; with and without the `schema-version` key; a file of unchanged names is silent.
- `a_v1_key_in_a_v2_file_is_a_deprecation_warning_and_the_v2_key_wins`.
- `an_app_built_in_theme_in_the_v1_format_still_loads` (plus the existing `b1_app_built_ins_are_listed_after_the_kit_s`, whose fixture has always used the v1 `focus` key): loads without a warning; the same file with a typo is still refused; the v2 spelling gives the same theme.
- `schema_matches_leaves`, `tokens_slint_literal_is_current` (regenerate with `cargo test -p nuk -- --ignored write_tokens_slint_default`), P1 (the literal equals the resolved Liquid Dark) and `the_json_has_every_field_of_the_slint_structs` cover the rest.

### 2.4 Values (section 6.2 to 6.7, applied)

Colours retuned: Dark `grouped-background` `#ffffff0d`, Light `#ffffffcc`; new Dark/Light `fill` `#ffffff1f`/`#ffffffe6`, `selected-content-background` `#ffffff1a`/`#0000001a`, `system-green` `#4cd97b`/`#1b7a3e`, `knob` `#f5f7fa`/`#ffffff`. Radius 7 / 6 / 10 / 12 / 16, `capsule-from` 34. Sizes 20 / 24 / 28 / 34 / 44, row 28, form-row 40, titlebar 48, sidebar 220, icon-large 20. `space.xxl` 24. Type 10 / 11 / 12 / 13 / 15 / 17 / 22 / 26, weights 400 / 500 / 600 / 700, leading 0.93 and 1.0. Motion 120 / 200 / 300 ms, `spring` true. `glass.scroll-edge` 24. Glass levels are unchanged (Q3: the glass tuning stays; nothing lowers a tint).

The text size: `SystemOverrides` gained `text_scale_percent` (100 to 225, default 100) and is `#[non_exhaustive]` (M7); the resolver sets `font.scale = clamp(percent / 100, 1, 2)`. The theme's sizes are **not** scaled (chrome keeps them); content text multiplies by `font.scale` through `KitText`. `ThemeStore::system_overrides()` is new (read, change one field, store the whole value). `animations: false` now also sets `motion.spring` to false.

## 3. Contrast results (C3)

C3 (`builtins_meet_contrast_floors`) asserts 57 pairs (49 required, 8 advisory) in both themes within 0.01. The new pairs match the spec's computed numbers exactly (T21 9.57 / 8.86 and 17.96, T22 10.64 / 9.87 and 13.49 / 12.86, T23 8.84 / 8.20 and 5.29 / 5.21, T24, T25, T26, U14 to U18, A5, A6); T1 to T20, G1 to G5, U1 to U5, U8, U10 to U13 and A1 to A4 are the v1 numbers unchanged.

| Id | Pair | Dark typical / worst | Light typical / worst |
|---|---|---|---|
| T21 | `label` on `fill` over `grouped-background` | 9.57 / 8.86 | 17.96 / 17.96 |
| T22 | `label` on the selection over lite | 10.64 / 9.87 | 13.49 / 12.86 |
| T23 | `system-green` on a section | 8.84 / 8.20 | 5.29 / 5.21 |
| T24 | `label` on a section | 13.97 / 12.96 | 17.66 / 17.37 |
| T25 | `label-secondary` on a section | 6.24 / 5.79 | 7.74 / 7.61 |
| T26 | `label-tertiary` on a section | 4.99 / 4.63 | 5.80 / 5.70 |
| U6 | `border` on the page (off switch, checkbox; was a dim knob) | 3.34 / 3.34 | 3.20 / 3.16 |
| U7 | `accent` on the page (switch track on, checkbox fill) | 11.66 / 11.00 | 5.47 / 5.09 |
| **U9** | `border` ring on the page (slider thumb, switch knob outline) | 3.34 / 3.34 | 3.20 / 3.16 |
| U14 | `accent` icon on the selection over lite | 7.84 / 7.27 | 4.48 / 4.27 |
| U15 | `accent` on a section | 10.29 / 9.54 | 5.87 / 5.77 |
| U16 | `border` on a section | 3.29 / 3.24 | 3.22 / 3.21 |
| U17 | `focus-indicator` on a section | 10.29 / 9.54 | 5.87 / 5.77 |
| U18 | `on-accent` on `accent` | 12.12 / 12.12 | 5.97 / 5.97 |
| A5 | `fill` on a section | 1.46 / 1.45 | 1.02 / 1.01 |
| A6 | `selected-content-background` on lite | 1.36 / 1.35 | 1.25 / 1.25 |
| A7 | `knob` on `track` (advisory, new) | 12.10 / 11.12 | **1.44 / 1.37** |
| A8 | `border` ring on `track` (advisory, new) | 3.07 / 2.98 | 3.03 / 2.99 |

**Finding on the spec's U9.** The spec re-pointed U9 to `knob` on `track` and said every pair passes. In Liquid Light that pair is 1.44:1 (a white knob on a pale track), so it cannot be a required pair. WP1 made U9 the 1 px `border` ring of the knob against the page (the thumb is taller than its track), which passes at 3.16 to 3.34, and kept the raw knob-on-track ratio as the advisory A7 and the ring over the track as A8 (2.98 to 3.07: it sits on the line, a thumb that overlaps its track should keep a ring and a soft shadow). The slider and switch of WP2 must draw that ring. Pair labels and token paths use the v2 names (`kit.label`, `kit.window-background`, ...). The page floors for Acrylic and Mica Alt are computed over every required page pair, including the new ones, and still pass with the same floors (Light: Acrylic 243, Mica Alt 183; the tests `the_acrylic_page_floor_is_the_lowest_passing_alpha` and `the_mica_alt_page_floor_is_the_lowest_passing_alpha` are unchanged).

U6 and U7 were re-pointed as "the v2 switch pairs on the page": U15 and U16 are the same pairs on a section, so the page versions keep the ids U6 and U7.

## 4. Type, motion, form, scroll edge, Button, icons

- `type.slint`: `enum TextStyle`, `global TypeStyle` (size and weight as functions) and `KitText` (`style`, `emphasized`, `paragraph`, `chrome`). Weights: Headline bold; Large Title, Title 1 and 2 regular or bold; Title 3, Body, Callout, Subheadline, Footnote regular or semibold; Caption regular or medium (500, which has no face and gets Regular). `line-height-factor` is `font.leading` (0.93) or `font.leading-loose` (1.0) with `paragraph`. Size = style size x `font.scale`, except with `chrome: true`. Kit widgets read the plain `Theme.t.font.*` sizes, so they never scale; WP2 to WP4 use `KitText` only for content text. Checks `TY1`, `TY2`.
- `motion.slint`: `global Motion` with `standard` `cubic-bezier(0.2, 0, 0, 1)`, `spring` `cubic-bezier(0.3, 1.25, 0.5, 1)`, `exit` `cubic-bezier(0.3, 0, 1, 1)` and `spatial` (the spring when the theme has `motion.spring`). Check `MO1`. WP2 to WP4 use `Motion.spatial` for the knob, thumb, sheet and popover moves.
- `form.slint`: `FormSection` (rounded `grouped-background`, clipped, title above and footer below in Footnote; role `groupbox` named by the title), `FormRow` (`label`, `description`, `icon`, `first`, `stacked`; `out separator`; min height 40 and grows with wrapped text; the control trails or, stacked, sits under the label) and `LinkRow` (role `button`, one Tab stop, Enter, Space, click and `activate()`; value and `chevron-right` trailing). Checks `FS1` to `FS3`.
- Scroll edge: `GlassScrollEdge` in `glass.slint` (the only file that reads `Theme.t.glass`), `ScrollEdge` in `scroll.slint` (inherits it), `ScrollArea.edge-top`, `edge-shown`, `edge-height`. A band `glass.scroll-edge` tall from `glass.page` to transparent while scrolled; a 1 px `separator` line when `glass.scroll-edge` is 0 and always on Acrylic (the resolver sets the height to 0 there). `GlassEdges` gained `leading` and `trailing` (one-edge-only surfaces for a sidebar and a docked inspector). Check `SX1` (the spec calls it `SE1`, which is Select's id).
- Button v2: sizes `mini`, `small`, `normal`, `large`, `xl` (20 / 24 / 28 / 34 / 44; `ButtonSize` keeps the v1 order and appends), shape by height through `Theme.radius-for(h)` (rounded rectangle scaled from `radius.control` up to the regular size, a capsule from `radius.capsule-from`), kinds `standard`, `primary`, `ghost`, `danger` (red label), `danger-prominent` (red fill, `on-system-red` label), padding 10 / 12 / 12 / 16 / 20, press scale 0.98 over `motion.fast`, `global ButtonMetrics` (height, padding, font size, icon size, shared with the other controls), new `out radius` / `corner-radius`. **The standard body stays lite glass (owner answer Q3 overrides section 7.1's flat `fill` body).** Checks `B6`, `B7`.
- Icons: eleven Lucide icons (ISC): `panel-left`, `chevron-right`, `chevrons-up-down`, `circle-check`, `circle-x`, `house`, `settings`, `palette`, `power`, `arrow-left`, `minus`, converted from Lucide's 24 grid and stroke 2 to the kit's 16 grid and stroke 1.5 (every coordinate x 2/3, circles and rectangles as path data, one path each, marker and SPDX comments; `icons/NOTICE.md` describes it); `Icons` has the 11 new properties (51 glyphs in all).
- Icon optical audit (`python -I tools/icons/audit.py`, 51 files): every bounding box is centred within 0.55 px except `gamepad` (0.92 px low) and `monitor` (0.75 px low), both the owner's glyphs, left as they are; `play` is 0.75 px right on purpose (its triangle carries its optical padding, its centre of ink is 1.1 px left); `eyedropper` (0.55 px) is a diagonal by design. The 13 icons the script flags by centre of ink (`dock`, `down`, `up`, `undo`, `play`, `trash`, `power`, `palette`, `folder`, `monitor`, `reset-alt`, `eyedropper`, `gamepad`) are asymmetric glyphs whose ink is meant to sit off the geometric centre; nothing was moved.
- `focus.slint` is unchanged: the 2 px ring and the inset ring are what section 6.9 keeps.

## 5. The SemiBold face (Q10)

`JetBrainsMonoNerdFont-SemiBold.ttf` is in `crates/nuk/ui/fonts/`, from the Nerd Fonts release `v3.5.1`, standard variant, like the other two. The zip (133 975 870 bytes) went into a new empty folder under `%TEMP%`, its SHA-256 `fab782a66f7d3019da64f6572db9fc5d3a4bcb19f9fa13e2d8a62e3693d6396e` matched the digest the font README records, and only the entry `JetBrainsMonoNerdFont-SemiBold.ttf` was read out of it, by exact name, into a second empty folder. SHA-256 of the file (also in `fonts/README.md`): `d987f2994fa3000512ea6442e4b3fa8c96e0724262e2c5c9646f1ee02cae675e`, 2 574 704 bytes. `usWeightClass` 600, typographic family `JetBrainsMono Nerd Font` (ID 16), style `SemiBold` (ID 17).

- Embedded in `tokens.slint` like the others; the unit test `bundled_font_family_matches_the_font_files` now covers the three faces (family, style, `usWeightClass` 400 / 600 / 700, the import lines).
- **Proof that 600 resolves to SemiBold:** `docs/design/phase-hig-shots/type-default.png` (and `-compare`): on the Type page the lines "Regular 400", "SemiBold 600" and "Bold 700" have three visibly different stem weights, and "Medium 500" looks like Regular (no medium face). The page headers and the "Body bold" row use 600.
- **Exe-size delta:** +2 576 384 bytes (+2.46 MiB) on the debug gallery executable (84 015 104 with, 81 438 720 without the import line): the 2 574 704 bytes of the font plus about 1.7 KB of generated code. The font is embedded raw, so a release build grows by the same amount. A release build was not repeated twice for this note.
- `NOTICE.md`, `fonts/README.md` and the runtime third-party notice text (`notices.rs`) name all three files.

## 6. Contracts of the stubs (for WP2, WP3, WP4)

Each stub has the final exported names and the property surface of section 7.2, no behaviour, a doc comment with the contract, a page slot and a `SKIP` check:

| File | Exports | Built by | Check ids now |
|---|---|---|---|
| `ui/checkbox.slint` | `enum CheckState {off,on,mixed}`, `Checkbox`, `RadioGroup` (imports `SegmentItem` from `segmented.slint`) | WP2 | `CB1`, `RA1` print `SKIP`; WP2 owns `CB1-CB4`, `RA1-RA3` |
| `ui/search-field.slint` | `SearchField` | WP2 | `SR1` prints `SKIP` |
| `ui/sheet.slint` | `Sheet` (`show()`, `close()`, four callbacks) | WP3 | `SH1` prints `SKIP` |
| `ui/sidebar.slint` | `struct SidebarItem`, `Sidebar` | WP4 | `SB1` prints `SKIP` |

`ST0` (probe `StubsProbe`) proves the five compile and instantiate; WP2 to WP4 replace it with their own probes. Gallery: the page list is grouped (Foundations, Controls, Overlays, Structure, Patterns) with a `section` field in `PageRow`; the pages `checkbox`, `radio`, `search-field`, `sheet`, `sidebar`, `tooltip` and `settings` are `StubPage` slots (`gallery/ui/pages/stubs.slint`) that show "Built by WPn", marked `Planned("WPn")` in `gallery/src/pages.rs`; their demo commands answer an error through `demo/stubs.rs`. A package that builds a page adds its page file and demo module, replaces the `StubPage` line in `gallery.slint` and the `Planned` status, and removes the arm of `demo::command`. The gallery's own page list (`NavSection` + `NavItem`) stands in for the kit `Sidebar` until WP4 swaps it in.

What the stubs and helpers give the packages: `Theme.radius-for(height)`, `ButtonMetrics`, `ButtonSize` for TextField and MenuButton, `KitText`, `Motion`, `FormSection/FormRow/LinkRow`, `ScrollArea.edge-top`, `GlassEdges.leading/trailing`, the v2 tokens, the new icons (`Icons.chevron-right`, `chevrons-up-down`, `circle-x`, `circle-check`, `minus`, `panel-left`, `arrow-left`, `house`, `settings`, `palette`, `power`). The kit widgets other than Button were only renamed (their look is unchanged); two removals are visible: uppercase labels in Menu and Card lost their tracking (the `to-uppercase` text stays until WP3 and WP4 restyle them), and the segmented, tabs, reorder and color-field shapes now come from `Theme.radius-for` (a capsule from 34 px, a rounded rectangle below).

## 7. Deviations

1. **S1 outcome** (above): no popover arrow, by owner decision. The spike board, its glass-page demo states, `spike-s1-*.ps1` and the S1 pictures were removed; the `GlassEdges.leading/trailing` additions stay (they serve the sidebar and inspector, not an arrow). Spec section 7.1's Popover `arrow` / `edge` properties are not built.
2. **U9** re-pointed to the knob ring on the page (the spec's `knob` on `track` fails in Light); new advisory A7, A8.
3. **Check id `SX1`** instead of `SE1` (Select owns `SE1`); extra ids `MO1`, `ST0`, `SK3`, `SK5`, `SB1`, `CB1`, `RA1`, `SR1`, `SH1` (the last five are `SKIP`).
4. **Button standard stays glass** (Q3), so `fill` is defined, retuned, paired (T21, A5) and in the editor, but no WP1 widget draws it; WP2 to WP4 use it where the spec says (bordered controls in sections).
5. **Compare** in the gallery title bar is a toggle Button next to the Dark / Light Segmented, not a third segment (Compare is a mode, a Segmented chooses one of its values). The gallery's status line moved from a bar at the bottom of the window to a Footnote line on the Themes page.
6. `check-glass-imports.ps1` and the G-layer rule are not created (Q3). The grep rule (`Theme.t.glass` only in `glass.slint`) holds: 0 hits.
7. The spec's `KitText` `emphasized` for Footnote and Caption uses semibold and medium (HIG's emphasized weights); Section headers use Footnote emphasized (semibold, since the face exists) rather than Bold.
8. 21 new leaves, not 22.
9. S6: two real wallpapers were not shot (owner check); a quiet window is inactive, so the picture shows the Mica fallback, and the active-window difference is computed (section 1).
10. S5 needs the owner (Narrator); S3's snap flyout also.
11. The editor's `kit_view` groups: the Colours tab has 27 rows (14 Surfaces, 5 Text, 8 Accent and state) and `step_for` gives floats up to 2.0 a step of 0.01 (the `leading` rows). The editor's Type specimen row and the Layout / Motion rows for the new leaves are WP5's (the rows exist already, from `LEAVES`).
12. The icon files keep Lucide's geometry (scaled), not a hand redraw.

## 8. Assertions that pinned v1 values or names, updated

- `tests/tests/slint.rs` P2: `t.radius.pill` became `t.radius.capsule_from == 34` (and the v2 values `weight_bold`, `motion.spring`, `font.scale`).
- `title_bar.rs` TB3: bar height 44 became 48.
- `color_field.rs` `at()`: the popup offset 50 became 46 (the trigger is `size.control-small`, 24 px now, 28 before).
- `theme_editor.rs` TE2 (the `radius.pill` switch row became the `motion.spring` row on the Motion tab), TE3 and TE4 and TE5 and TE6 and AX1 (`danger` / `faint` / `bg` rows, labels and saved-file keys became `system-red` / `label-tertiary` / `window-background`; the saved file says `schema-version: 2`).
- `glass.rs` G1: `t.field`, `t.on_danger`, `t.dim`, `t.faint`, `t.line_strong` became their v2 names (compile rename); `SystemOverrides` literal became a mutated default (it is `#[non_exhaustive]`).
- `tests/src/glue_editor.rs`: 42 pairs became 57, 23 colour rows 27, first row `kit.window-background`.
- `crates/nuk` unit tests: the CONTRAST_TABLE (re-generated; U6, U7, U9 re-pointed, 15 pairs added), `final_values_of_phase_4` (the v2 values added), the required-pair count 38 became 49, `schema_version_newer_is_error` (3 is the newer version now), `slint_value_shape` (the render form has `scroll-edge`, `page`, `font.scale`; 184 leaves, 75 outside glass), the editor fixtures (`danger` and `warn` keys became `system-red`, `system-orange`; `radius.pill` and `focus` in the written-file test became `radius.capsule-from`, `focus-indicator`; `"schema-version": 1` in every expected file text became 2), `bundled_font_family_matches_the_font_files` (three faces).
- `gallery/scripts/check-phase3.ps1`: the nav-column pixel (80, 300) became (162, 300) (x = 80 now lands on the text of a page-list row).
- `gallery/scripts/shots-p4-editor.ps1`: `schema-version` 1 became 2 in the fixtures and the expected file, `set kit.faint / danger / warn` became the v2 keys; `shots-p4-themes.ps1`: `.kit.bg` became `.kit."window-background"`.
- `crates/nuk-shell/examples/chrome.rs`: inline Slint token names (6 uses).

## 9. Files

New: `crates/nuk/ui/{type,motion,form,sidebar,checkbox,search-field,sheet}.slint`, eleven `ui/icons/*.svg`, `ui/fonts/JetBrainsMonoNerdFont-SemiBold.ttf`, `crates/nuk-shell/src/appearance.rs`, `tests/ui/p-{motion,type,form,scroll,stubs,spikes}.slint`, `tests/tests/checks/{motion,type_style,form,scroll,stubs,spikes}.rs`, `gallery/ui/pages/{w-type,w-form,stubs}.slint`, `gallery/ui/parts/nav-section.slint`, `gallery/src/demo/{typography,form,stubs}.rs`, `gallery/scripts/{shots-hig-wp1,spike-s3-hittest,spike-s6-edge}.ps1`, `tools/icons/audit.py`, this file.

Changed: `crates/nuk` (`src/theme/{tokens,parse,resolve,contrast,mod,edit,tests,edit/tests,hooks_tests}.rs`, `src/notices.rs`, `themes/*.json`, `ui/{tokens,glass,scroll,button,icon,segmented,tabs,reorder,color-field,menu,card}.slint` and the token renames in every other kit `.slint`), `crates/nuk-shell` (`Cargo.toml`: feature `system-appearance`; `lib.rs`; `examples/chrome.rs`), `tests/` (probes, checks, `src/lib.rs`), `gallery/` (the pages, `gallery.slint`, `state.slint`, `pages.rs`, `demo/mod.rs`, `demo/glass.rs`, `scripts/common.ps1` for `$ShotsHig`, `check-phase3.ps1`, `shots-p4-*.ps1`), `templates/app/ui/**` (token renames only, 20 uses; the template's v1 theme JSON files are untouched and load through the mapping), `NOTICE.md`, `ui/fonts/README.md`, `ui/icons/NOTICE.md`.

## 9b. Final check results (after the arrow removal)

Build with `-D warnings`, clippy `-D warnings` and `cargo test --workspace`: clean. `nuk-tests --test slint`: 163 PASS, 0 FAIL, 5 SKIP (the stub families). `nuk` with `theme-edit,theme-watch`: 205 tests; `nuk-shell --all-features`: 51. `check-phase3.ps1`: 364 PASS, 0 failed. Full `check-phase4.ps1`: 819 PASS, 0 failed (no `shot` timeout this time, so the 8 s timeout of the embedded phase3 script was left as it is; it had timed out twice earlier under load, once in a full run and once in `shots-hig-wp1.ps1`, and passed on rerun). Template static part (`check-template.ps1`): 40 PASS, 0 failed, S14 included. The focus watcher exited 2 on the phase4 run because the owner switched windows (another app and another app); across 21 `quiet-shown` events the foreground never changed during a show, so the gallery did not take focus.

## 10. Owner checks added

1. Narrator on a `checkbox` role (S5), once WP2 builds the Checkbox: "Mute, check box, not checked".
2. The snap-layouts flyout over the maximize button with the v2 title bar (S3).
3. The scroll-edge fade over two real wallpapers, one light and one dark, in an active window (S6): is a step visible where the fade meets the bar (bounded by -8 / +6 LSB)?
4. The text size slider (Windows > Accessibility > Text size) at 150 % and 200 % with an app that calls `nuk_shell::appearance::follow_text_scale`: content grows, the sidebar, toolbar and tabs do not.
5. SemiBold in the headings: does 600 read as intended next to 700 on a real screen?

# Phase 3 WP1 notes: foundation

Status: December 3, 2026. Spec: `phase-3-widgets.md` (section 11 "WP1"). This file records what WP1 built, what it found, the numbers of section 4.3, and what the wave-2 packages (WP2 to WP5) must know. Test machine: Windows 11 Insider build 10.0.26300, Ryzen 7 9800X3D, RTX 5080, femtovg-wgpu on DX12, scale 100 % only (125 % and 150 % are the owner's manual check).

Owner answers applied (section 14): all six as recommended. Question 6 did not trigger: the outside shadow costs about 0 ms per surface and the corner notches leave no step above 5 LSB, so **regular surfaces keep their shadow** (see "Section 4.3 table").

## Step 1: the two [U] blockers

Spike: a throwaway probe (deleted after the run) with a `PopupWindow` holding `@children` and a `FocusScope` holding a `KeyBinding` and ordinary children, on Slint's testing backend.

| Blocker | Outcome |
|---|---|
| `@children` inside a `PopupWindow` (S12) | **Works.** It compiles, the children exist while the popup is open (found by accessible label) and not before. The real Popover (PO7) renders them; the shots show them. **One trap, found later:** an animated `opacity` or `y` on the *root* of a component whose `@children` sit below it silently breaks the placement of the children (they land beside the component's own tree, outside the ScrollArea). The animation must be on a wrapper element inside (`PopupPanel` does it). Nested `@children` forwarding Popover to PopupPanel to ScrollArea to the app's content works otherwise. No fallback needed. |
| `FocusScope` with a `KeyBinding` and other children (4.5) | **Works.** `KitRoot inherits FocusScope` holds a `KeyBinding` and `@children`. Ctrl+Z reaches the binding when the scope itself has the focus **and when a descendant has it** (the key bubbles up); `enabled: false` stops it. No fallback needed (`KitRoot` stays a `FocusScope`). |

## Other [U] and spec facts settled

| Item | Outcome |
|---|---|
| S25: an unused `Icons` property is not embedded | **Confirmed** (I1): the test binary holds `nuk-icon:check` and `nuk-icon:chevron` (used) and none of eyedropper, camera, sliders, gamepad, trash. The `Icons` global stays; no fallback of 4.7. |
| Tooltip with a plain string | `Tooltip { text: root.tooltip; }` does **not compile**: "Cannot convert string to styled-text. Wrap the expression in `@markdown("\{...}")`". Not wired in WP1: whether an empty tooltip text shows an empty bubble cannot be tested without a pointer. `Button.tooltip` is the accessible description only. A later package can add `Tooltip { text: @markdown("\{root.tooltip}"); }` after a manual hover check. |
| `accessible-role` must be a constant expression | So `Icon` cannot switch its role on `label` (deviation 3 below). |
| `viewport-y` / `viewport-height` of `Flickable` | Deprecated in 1.19.1 (warning); `ScrollArea` uses `content-y` / `content-height`. |
| Slint 1.19 has a builtin `element.ensure-visible(ScrollBehavior)` | `ScrollArea.ensure-visible(y, h)` **shadowed** it (a compiler warning printed by every build script that compiled the kit: `'ensure-visible' shadows the builtin function`). *Audit follow-up: renamed `ScrollArea.reveal(y, h)` (the gallery's card page is the only caller; Select, Menu and ReorderList never used it), spec 4.8 corrected, the warning is gone.* Wave 2 may also call the builtin on a row (`row.ensure-visible(ScrollBehavior.instant)`), which scrolls the enclosing `Flickable`. |
| A `Window` with `width` / `height` bindings cannot be resized | A probe that resizes the window (PO5) uses `preferred-width/height`. Same for any app window that wants a resize test. |
| Element positions inside a popup | `ElementHandle::absolute_position()` of an element in a popup is **relative to the popup**, not the window. `Popover` therefore exposes `panel-x/-y/-width/-height` (the placement it asks for, in the anchor's coordinates) and PO4 reads those. Slint clamps the popup into the window afterwards. |
| Reading an element that was inlined into a popup via `@children` from outside | A compile error ("inlined into a PopupWindow via @children"). A probe carries the state out with an element that lives in the popup and writes to the probe's own properties (`Echo` in `tests/ui/p-popover.slint`). Wave 2 (Select, Menu, Dialog) will meet the same rule. |
| `Button`, `height` and `min-height` | "Cannot specify both 'height' and 'min-height'": `Button` sets `height` only. |

## What was built (files)

Kit (`crates/nuk`):

- `themes/{liquid-dark,liquid-light,schema}.json`, `src/theme/{tokens,parse,resolve,mod,tests}.rs`: the S-D tuning (dark `rim.mid` `#ffffff1f`; light dark rim `#1b2b4a38` / `1f` / `00`, `specular.intensity` 0.8; per-level specular intensities as level overrides, no schema change), the tokens `track`, `field`, `on-danger` (placeholders [P], same values as 4.2), the quality ladder in the resolver (`resolve_with`, `effective_quality`), `ThemeStore::set_glass_quality`, the effect of `SystemOverrides` (`transparency: false` is `off`, `animations: false` zeroes `motion.*`, `high_contrast` stored only), `Resolved.quality`. `ui/tokens.slint` default literal regenerated.
- `ui/glass.slint` v1, `ui/glass/noise.png` (generated: `cargo test -p nuk -- --ignored write_noise_tile`, seeded, zero-mean, test `noise_tile_is_zero_mean_and_matches_the_generator`).
- `ui/focus.slint` (`FocusRing`, `Focusable`, `KitFocus`), `ui/root.slint` (`KitWindow`, `KitToast`, `KitRoot`), `src/focus.rs` (`FocusReturn`, `FocusTarget`, `focus_glue!`).
- `ui/icon.slint` (`Icons`, `Icon`), `ui/icons/*.svg` (40 files) and `icons/NOTICE.md`.
- `ui/scroll.slint` (`ScrollArea`), `ui/popup.slint` (`Popover`, `PopoverAlign`, `PopupPanel`), `ui/button.slint` (`Button`, `ButtonSkin`, `ButtonKind`, `ButtonSize`).
- Stubs: `ui/{switch,slider,meter,text-field,segmented,select,menu,dialog,drawer,toast,banner,card,tabs,reorder}.slint`, `src/toast.rs` (with the real `toast_glue!` and `duration_for`), `src/reorder.rs`.

Tests (`tests/`): `ui/probe.slint` (imports every kit file, exports every probe), own probes `p-{glass,focus,icon,button,popover}.slint`, stub probes `p-<family>.slint` (15), `tests/slint.rs` (the registry), `tests/checks/{mod,glass,focus,icon,button,popover,title_bar}.rs` and stub `checks/<family>.rs` (14). `src/lib.rs` calls `nuk::focus_glue!(FocusProbe)` and `nuk::toast_glue!(ProbeWindow)`.

Gallery: `ui/gallery.slint` (KitRoot, ScrollArea nav, 24 page lines, 20 `Demo<X>` exports, `KitFocus` and `KitToast` exported), `ui/state.slint` (`demo`, `demo-event`, `report-rect`, `perf-tick`), `src/pages.rs` (the 24-row registry), `src/app.rs`, `src/control.rs`, `src/measure.rs` (new, `test-control` only: `stats`, `profile`, `perf`), `src/main.rs`, `src/demo/{mod,icon,button,popover,glass}.rs` and stub `src/demo/<page>.rs` (17), `ui/pages/glass.slint`, `ui/pages/w-{icon,button,popover}.slint`, stub `ui/pages/w-<id>.slint` (17) and `ui/pages/typical.slint`, `ui/parts/reporter.slint`, `scripts/{common,shots-wp1,check-glass}.ps1`. `ui/pages/placeholder.slint` is deleted. `.gitignore` has `docs/design/phase-3-shots/`.

## Section 4.3 table (measured: `gallery\scripts\check-glass.ps1`, quiet, under `fg-watch`: 0 foreground, 0 window, 0 cursor-clip changes)

Scale 1.0. Both themes use the board of `demo glass measure` (a white, a grey and a stripe column, each with a tile; every tile reports its rectangle).

| Check | Pass | Liquid Dark | Liquid Light |
|---|---|---|---|
| Shadow-through gone: interior of a regular elevated tile over white equals alpha x tint + (1 - alpha) x white, +-3 LSB | max difference <= 3 | mean (70.8, 75.8, 82.7), expected (70.1, 74.7, 81.8): **max 1.03** (S-D measured +17 before) | mean (247.1, 248.1, 251.1), expected (247.8, 249.4, 251.8): **max 1.30** (S-D +9 before) |
| Shadow still there: 12 px below the bottom edge vs 60 px below | >= 10 (dark) / >= 5 (light) LSB darker | 216 vs 255: **39 LSB** | 239.5 vs 255: **15.5 LSB** |
| No light corner wedge: along the outward 45 degree line, no sample brighter than both neighbours by > 6 LSB | <= 6 | **0.0** | **0.86** |
| (added) corner notches vs the strips beside them: largest step between the notch pixel and the strip beside / below it | <= 6 | **5** | **2** |
| Rim gradient across the left edge over grey (mean of a tall strip per column): >= 3 monotonic samples, no step > 60 % of the total, total 6 to 40 LSB | all | 8 monotonic, share 0.48, total **29.2** (S-D 19 to 22) | 8 monotonic, share 0.43, total **10.3** (S-D 13 to 16) |
| Blur first: stripe variance under a regular tile against a tile with the same tint and no blur | drop >= 90 % | variance 5.5 vs 306: **98.2 %** | 1.6 vs 73.7: **97.8 %** |
| (info) Laplacian variance of the same regions | spec expected 94 % | 44 vs 255: 82.7 % | 25 vs 63: 59.7 % |
| Cost: per surface, `perf` (glass full vs off, interleaved 3 times, 300 frames each, Liquid Dark) | regular elevated <= 0.15 ms, lit lite <= 0.03 ms | regular x 6: p50 2.12 ms full, 2.02 off: **0.02 ms**; lit lite x 20: **0.01 ms** | |
| Cost: slope against the number of surfaces, 30 against 6 regular elevated | <= 0.15 ms | p50 2.11 ms with 30, 2.12 ms with 6: **0.00 ms** | |
| Cost: the outside shadow alone (regular x 6 with the shadow minus the same without) | <= 0.05 ms | **0.00 ms** (0.02 against 0.02) | |

Notes on the table:

- **The Laplacian line is not a pass criterion.** The spec asks for the "stripe variance" to drop by 90 %; that is the pixel variance (98 %). The noise tile sets a floor under the variance of the Laplacian (about 20 x sigma squared), which is why that metric drops less (83 % dark, 60 % light, where the stripes under the light tint are fainter). Report it, do not tune against it.
- **What `perf` measures.** The time from the rendering notifier's `BeforeRendering` to `AfterRendering` of one forced frame: the item tree walk and femtovg's drawing and flush calls on the UI thread, caches warm. The GPU is not in it (S-D: about 0.035 ms per regular surface of GPU time). The per-surface numbers are at or below the noise of the run (the p50 is 2.1 ms with 6 or 30 surfaces), so read them as "no measurable UI-thread cost per surface"; the budgets are met by a wide margin. `glass off` also removes the window backdrop (`Resolved.backdrop = None`): on the icon page (40 glyphs, 10 ms a frame in a debug build) it changed the frame time by 1.9 ms with no glass at all, so an A/B on a page with few surfaces carries about 0.1 ms of that. Debug build.
- **The decision of owner question 6:** no drop; every `elevated` regular surface (Popover, Menu, Select list, Toast) keeps its outside shadow, thick surfaces use the plain shadow (the shadow-through is <= 5 LSB there).
- **Corner notches.** The first build filled the four notches (inside the box, outside the rounded corner) with 30 % of the shadow colour. The zoom showed a lighter wedge at the bottom corners because the shadow falls down (offset-y 8): the notch alpha now follows the vertical offset (a logistic stand-in for the Gaussian step, `notch-gain` 0.4) and is split into a top and a bottom path. Pictures: `docs\design\phase-3-shots\zoom-glass-corner-bl-{dark,light}.png`, `zoom-glass-rim-left-dark.png`.

## Pictures

`docs\design\phase-3-shots\` (git-ignored): `<page>-<state>.png` (Liquid Dark) and `<page>-<state>-compare.png` (Liquid Light) for `glass` (default, measure, perf-regular-6, perf-lite-20), `icon` (default), `button` (default), `popover` (default, open-start, open-end, open-flip), plus the three zoom crops. Made by `shots-wp1.ps1` (`--compare --size 880,700`).

## Check output

`cargo test -p nuk-tests --test slint`: P0 P1 P2 P3 P4 P5 G1 G2 G3 F1 F2 F3 I1 I2 B1 B2 B3 B4 B5 PO1 to PO7 all PASS; the other families print `SKIP` (SW, SL, ME, TF, SG, SE, MN, DI, DR, TO, CA, BA, TA, RL), never `FAIL`. Unit tests: `nuk` (resolver ladder, overrides, S-D values, new tokens, on-danger contrast, noise tile, `FocusReturn`, `duration_for`), `nuk-gallery` (control parser, `measure`, pages, demo dispatch). Build with `RUSTFLAGS=-D warnings`, clippy `-D warnings` (also with `--features test-control`), and `cargo test --workspace` pass.

## Deviations from the spec (each is the smallest change that keeps the contracts)

1. **`KitFocus.last-acked` is `in-out`, not `out`.** `focus_glue!` clears it before every request so that `FocusReturn` can tell a fresh answer from an old one. The `FocusTarget` trait is as specified. `KitFocus` also has `public function ack(id)` (the widgets call it; Slint does not let a component write another's `out` property).
2. **`Button`:** the spec example `toggle: true; checked: pop.open;` breaks: with `toggle` the button assigns `checked`, which ends a one-way binding. Use `toggle: false; checked: pop.open; clicked => pop.toggle()` for an anchor whose state the app owns, or `checked <=> state` for a real toggle. Added: `out focus-visible`, `public function click()` (clicks from code; the demos use it).
3. **`Icon` is a `Rectangle` with a `source` property, not an `Image`:** `accessible-role` must be constant, so the icon holds a decorative image or a labelled one (`if label == ""` / `!= ""`). API (`source`, `size`, `tint`, `label`) as specified.
4. **`Focusable.focus-by-pointer()` (new).** A widget with a `TouchArea` calls it from `pointer-event` on a left press: the TouchArea takes the press, so the `FocusScope` never sees the click (and when it does see it, it takes the press away from the TouchArea). It sets the focus without `focus-visible`.
5. **`FocusRing` fills its parent** (`width/height: 100%`) and draws the ring in an inner element; a root that read `parent` is not allowed. Put it as the last child of the shape it surrounds.
6. **`ScrollArea`** has no `max-height` property (it is a builtin layout property on every element; set it on the instance), and adds `content-padding`, `content-spacing`, `content-height` (the content's preferred height, padding included: a popup sizes itself with it), `scroll-y`, `overflows`. Its preferred height is the content's.
7. **`Popover`** adds `out panel-x, panel-y, panel-width, panel-height`. `PopupPanel` has `content-height-changed(length)`.
8. **Extra icon `camera-alt`** (WE-Grab's camera differs from Better-Cam's; the first source keeps `camera`): the set is 38 + `reset-alt` + `camera-alt` = 40 files.
9. **`glass.slint` maps `auto` and `clear` to `regular`** (4.3 says so; the resolver table of 4.2 says the same for `full`): `Theme.t.glass.clear` keeps the theme's own values, so a later lens backend finds them.
10. **Tooltips are not drawn** (see the [U] table). *Resolved by the review follow-up (R4, see `phase-3-notes-wp6.md`): `tooltip.slint`, an in-window layer in `KitRoot`; Button, Switch, Slider and Select's disabled-option reason draw their tooltip.*
11. **Title bar:** `title-bar.slint` is WP5's and unchanged. It still uses `GlassSurface { lite; elevated: false }` with the new default `lit: true`, so it now has the rim and specular all round until WP5 switches it to `edges: bottom`.
12. **Tokens page** of the gallery (`pages/tokens.slint`, Phase 2) does not list `track`, `field`, `on-danger`: not in WP1's file list.
13. **Status of `SKIP` lines:** `SKIP SW ( WP2)`, the reason text keeps a leading space from `"SKIP: WP2"`; harmless.

## What wave 2 must know (contracts and slots)

Shared API of WP1 (all in `crates/nuk/ui/`, imported as `@nuk/<file>.slint`):

- **`glass.slint`:** `GlassSurface { material, radius, elevated, tone, lit, raised, selected, edges }`, `GlassScrim`, enums `Material`, `GlassTone`, `GlassEdges`. Put content in or over it and draw only fills on top. Only this file may read `Theme.t.glass.*` (the grep of the check).
- **`focus.slint`:** `FocusRing { show, shape-radius, inset }` (last child of the shape), `Focusable` (a `FocusScope`: `focus-id`, `out focus-visible`, `focus-by-pointer()`; the accessible properties go on it; do **not** set `focus-gained` / `focus-lost` on an instance: a handler on the instance takes the place of the one inside `Focusable` that computes `focus-visible` (not tried, Slint's rule for one handler per callback); use `changed has-focus` instead, as `Button` does), `KitFocus` (`request(id)`, `ack(id)`, `text-editing`, `acked`).
- **`root.slint`:** `KitRoot` (put the window content in it), `KitWindow.width/height`, `KitToast` (WP4 owns the meaning). The app's main `.slint` file exports `KitFocus` and `KitToast` and calls `nuk::focus_glue!` and `nuk::toast_glue!` (the gallery already does both).
- **`icon.slint`:** `Icons.<name>` (40), `Icon { source, size, tint, label }`. **`scroll.slint`:** `ScrollArea` (above). **`popup.slint`:** `Popover` (4.5), `PopupPanel`. **`button.slint`:** `Button`, `ButtonSkin`, `ButtonKind`, `ButtonSize`.
- Rust: `nuk::focus::{FocusReturn, FocusTarget}`, `nuk::toast::*` (WP4 replaces the stub, keeps `toast_glue!`), `nuk::reorder::move_in` (WP5), `ThemeStore::set_glass_quality`.

Traps found (will bite a widget author):

- An animated `opacity` / `y` on the root of a component with `@children` below it breaks the children (use a wrapper).
- `accessible-role` must be constant; `Tooltip` needs `@markdown`; `viewport-*` are `content-*`; `height` excludes `min-height` / `max-height`; elements inlined via `@children` into a popup cannot be read from outside the popup.
- *Fixed:* `ScrollArea.ensure-visible` printed a shadow warning; it is now `reveal` (deviation above).

Stub and registration slots (WP1 created them all; each package edits only its own):

| Package | Kit files | Probes and checks | Gallery |
|---|---|---|---|
| WP2 | `ui/{switch,slider,meter,text-field,segmented}.slint` | `tests/ui/p-{switch,slider,meter,text-field,segmented}.slint` (components `SwitchProbe`, `SliderProbe`, `MeterProbe`, `TextFieldProbe`, `SegmentedProbe`), `tests/tests/checks/{switch,slider,meter,text_field,segmented}.rs` | `ui/pages/w-{switch,toggle-row,slider,meter,text-field,segmented}.slint` (`<X>Page`, `Demo<X>`), `src/demo/{switch,toggle_row,slider,meter,text_field,segmented}.rs` (`wire`, `command`), `scripts/shots-wp2.ps1` |
| WP3 | `ui/{select,menu,dialog,drawer}.slint` | `p-{select,menu,dialog,drawer}.slint`, `checks/{select,menu,dialog,drawer}.rs` | `w-{select,menu,dialog,drawer}.slint`, `demo/{select,menu,dialog,drawer}.rs`, `scripts/shots-wp3.ps1` |
| WP4 | `src/toast.rs` (stub: types, trait, `duration_for`, `toast_glue!` are final), `ui/{toast,banner,card}.slint` | `p-{toast,banner,card}.slint`, `checks/{toast,banner,card}.rs` | `w-{toast,card,banner}.slint`, `demo/{toast,card,banner}.rs`, `scripts/shots-wp4.ps1` |
| WP5 | `src/reorder.rs` (stub), `ui/{tabs,reorder}.slint`, `ui/title-bar.slint` | `p-{tabs,reorder,title-bar}.slint`, `checks/{tabs,reorder,title_bar}.rs` (`title_bar.rs` holds P4 unchanged) | `w-{tabs,reorder-list,title-bar}.slint`, `demo/{tabs,reorder_list,title_bar}.rs`, `scripts/shots-wp5.ps1` |
| WP6 | | | `ui/pages/typical.slint` (`TypicalPage`, `DemoTypical`), `demo/typical.rs`, `scripts/check-phase3.ps1` |

Already registered, so nobody edits them: `gallery/src/pages.rs` (24 rows), `gallery/ui/gallery.slint` (import, `if Gallery.page == "<id>"` line and `export { Demo<X> }` per page), `gallery/src/demo/mod.rs` (dispatch), `tests/ui/probe.slint` (one import per kit file, one export per probe), `tests/tests/slint.rs` (the registry), `tests/tests/checks/mod.rs` (helpers `key`, `chord`, `type_text`, `click_at`, `settle`, `advance`, `find`, `find_role`, `centre`, `color`, `ensure`).

How a package fills its slot: replace the stub file, keep the exported names; stub checks return `Err("SKIP: ...")`, replace `checks()`; a demo reports with `app.demo_event(page, name, value)` (or `Gallery.demo-event(...)` from Slint) and answers `demo-cmd <page> <args>` in `command`. A demo that has a popup opens it from a `changed` handler of `Gallery.demo`, **and** from a `Timer` at the page's creation (a page created by `demo <page> <state>` sees the state at `init`, where no `changed` fires, and the popup needs the page's size): see `ui/pages/w-popover.slint`. Pictures: `gallery\scripts\shots-wp1.ps1` is the template (`run-watched.ps1 -Script shots-wpN.ps1`).

Gallery control channel (8.4), all in `src/control.rs` and `src/measure.rs`: `demo <page> <state>`, `demo-cmd <page> <args...>` (split on whitespace), `events [clear]`, `glass full|reduced|off`, `geom <name>` (pages report with `RectReporter`, `ui/parts/reporter.slint`), `stats x y w h`, `profile x0 y0 x1 y1 n`, `perf <frames>`, and `ping` now also has `scale`. Build with `cargo build -p nuk-gallery --features test-control` **last**; a plain workspace build overwrites the exe without the channel.

## Re-running

```powershell
cargo build -p nuk-gallery --features test-control
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp1.ps1     # pictures, exit 0
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-glass.ps1   # the 4.3 table
cargo test -p nuk-tests --test slint
```

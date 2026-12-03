# Phase 4 WP1 notes: final themes, contrast, floor, scaffolding

Status: built December 3, 2026, on `3017019` (uncommitted). Spec: `phase-4-themes-editor.md` §0–§4, §5, §8, §9, §10, §11 WP1.

## What was built

- **Final values** of §4.3 in `crates/nuk/themes/liquid-{dark,light}.json` (every changed token, plus the `levels.lite.rim.outer` override in both). `schema.json` needed no change (it holds no colour values; `thumb` was already in it).
- **`nuk::theme::contrast`** (`src/theme/contrast.rs`, always compiled, no dependency): `relative_luminance`, `ratio`, `over`, `min_alpha`, `MICA_DARK`, `MICA_LIGHT`, `MICA_ALT_DARK`, `MICA_ALT_LIGHT`, `ACRYLIC_WORST_DARK`, `ACRYLIC_WORST_LIGHT`, `PairKind`, `PairResult`, `PageLegibility`, `page_floor(&KitTokens, Mode, WindowBackdrop)`, `check(&KitTokens, Mode)` (same signature as §8.1; it judges the theme's own `window-backdrop`). The 42 pairs of §4.1 (T1–T20, G1–G5, U1–U13, A1–A4) are one `const PAIRS` table of small `L` layer enums; `check` and the test list the same pairs.
- **Legibility floor** in `resolve_with`, before the quality ladder; `Resolved.legibility: Vec<LevelLegibility>`. **Page floor** by window material (section below); `Resolved.page: PageLegibility`.
- **`tokens.slint`**: the `Theme.t` literal sits between `// BEGIN GENERATED` and `// END GENERATED`; test `tokens_slint_literal_is_current` (C4), helper `cargo test -p nuk -- --ignored write_tokens_slint_default`. `print_tokens_slint_default` is gone.
- **Hairline**: `glass.slint` layer 5 is drawn when the level's `rim.outer` has alpha (`root.lv.rim.outer.alpha > 0`), not by material.
- **Five on-glass text fixes** (menu: detail, heading, badge text; select: selected label, empty text), at the current line numbers (`menu.slint:69, 83, 261`; `select.slint:149, 307`; the spec's numbers were a few lines off).
- **Scaffolding** for WP2, WP3, WP4 (section "Stubs" below).
- **Feature `theme-edit = ["theme-files"]`**, no dependency (`cargo tree -p nuk -e normal` unchanged).

## Check results

| Check | Result |
|---|---|
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`, and `-p nuk --features theme-edit` | clean |
| `cargo build -p nuk --no-default-features` | builds |
| `cargo test -p nuk` (feature off) | 80 passed, 4 ignored (helpers: `write_tokens_slint_default`, `print_contrast_table`, `print_page_floors`, `print_floor_timing`) |
| `cargo test -p nuk --features theme-edit` | 97 passed |
| `cargo test --workspace` | all ok |
| `cargo test -p nuk-tests --test slint` | **124 PASS, 0 FAIL, 2 SKIP** (CF1, TE1: the stubs). 124 = every Phase 3 id, unchanged count. P0 P1 P2 P3 P4 P5 G1 G2 G3 all PASS |
| `grep "Theme\.t\.glass"` in `ui/*.slint` except `glass.slint` | no hits |
| `shots-p4-themes.ps1` via `run-watched.ps1` | **0 check(s) failed** (run twice: before and after the window-material work; watcher exit 2, see below) |
| `check-phase3.ps1` via `run-watched.ps1` | **0 check(s) failed** (run twice); shots-wp1..5 pass; perf delta (release) **0.16 ms** in the first run and **0.45 ms** in the last (budget 1.0; Phase 3 audit: 0.27; the owner was switching windows during the last run) (watcher exit 2, see below) |

Unit tests C1–C5 (all in `crates/nuk/src/theme/tests.rs`): `contrast_arithmetic` (C1), `the_legibility_floor_raises_or_reports` (C2), `builtins_meet_contrast_floors` (C3), `tokens_slint_literal_is_current` (C4), `final_values_of_phase_4` (C5). C3 is extended for the window material by `builtins_meet_contrast_floors_for_every_material`. Also `contrast_pairs_name_real_tokens`, the window-material tests (below), and the existing `schema_matches_leaves` / `builtins_complete_and_clean` pass.

**C3 result: the spec's table is right.** All 38 required pairs pass in both themes and every typical and worst number equals the §4.4 table within 0.01 (the test holds the table). No value of the spec failed its own check; no value was changed. The measured table is in "Final colours" below.

**Watcher exit 2 in all four GUI runs is the owner switching windows**, not the gallery: the foreground went between another app, another app, another app, another app, another app and another app. Every `quiet-shown` line of every gallery log has `fg_pid_before == fg_pid_after`; none of the gallery's hwnds ever appears in the watcher's foreground column; no cursor-clip row was set. The GUI runs were not stopped.

## Window material per theme (owner request of 2026-12-03, items (a) and (b))

Every theme picks `window-backdrop` = `none | acrylic | mica | mica-alt` (the existing enum and the ids already in `schema.json`; test `window_backdrop_ids_are_stable` pins both). The resolver now looks at the **effective** material (`Resolved.backdrop`: the glass quality `off` has no backdrop, so it is `none` too) and reports it in the new `Resolved.page: PageLegibility { material, bg_alpha, floor_alpha, raised, reachable }` (`alpha()` is what `bg` is drawn with).

| Material | Page rule | Reference colours under the page |
|---|---|---|
| `none` (Off) | **(a)** `bg` is composed at alpha 1 (same rgb), always, whatever `glass.legibility.mode` says. The theme's own value is untouched; only the render form changes | none: the page is opaque |
| `acrylic` | **(b)** the page floor: the lowest `bg` alpha from which every required page pair (the `T` pairs and the `U` pairs on the page of `contrast::check`) passes, over the worst-case backdrop. `enforce` raises `bg` to it, `warn` only reports it (`Resolved.page`), like the glass floor. A floor that cannot be reached (a pair that fails even on an opaque page) gives alpha 255 and `reachable: false` | one worst case: **white** behind a dark window (`ACRYLIC_WORST_DARK`), **black** behind a light one (`ACRYLIC_WORST_LIGHT`) |
| `mica` | no floor | `MICA_DARK` / `MICA_LIGHT`: `#202020` `#1c1c1c` `#2c2c2c` / `#f3f3f3` `#e5e5e5` `#fbfbfb` |
| `mica-alt` | no floor (WP1: **WP1c adds one, like Acrylic's**) | `MICA_ALT_DARK` / `MICA_ALT_LIGHT`: the Mica set with Mica Alt's own base as the darkest bound (`#0a0a0a` / `#dadada`, WinUI values from memory) [U] (WP1: **WP1c verified the two bases and changed the bounds**) |

**The Acrylic backdrop I chose, and why.** White (dark themes) and black (light themes): a blur never makes the desktop brighter than its brightest pixel, the same worst case as `glass.legibility.backdrop`. I did not use DWM's acrylic luminosity layer as a tighter bound: how the system backdrop (`DWMSBT_TRANSIENTWINDOW`) mixes tint and luminosity is not something I can check without a machine, so a tighter bound would be a guess [U]. The two constants are one line each in `contrast.rs`, and the floor recomputes from them.

**Resulting `bg` alpha under Acrylic** (`cargo test -p nuk -- --ignored print_page_floors --nocapture`):

| Theme | Own `bg` (Mica) | Acrylic floor | `bg` drawn under Acrylic | Tightest pair there |
|---|---|---|---|---|
| Liquid Dark | `#090b0e80` (0.50) | alpha **237** (0.929) | `#090b0eed` | T19 faint on a hovered row 4.52:1 (needs 4.5) |
| Liquid Light | `#f6f8fb66` (0.40) | alpha **243** (0.953) | `#f6f8fbf3` | T12 accent on accent-soft 4.52:1 (needs 4.5) |

Consequence for the owner: with a white or black worst case the page has to be about 93 to 95 % opaque, so Acrylic shows little of the desktop with the built-ins. That is the price of guaranteeing text on any desktop; a tighter backdrop bound (the DWM luminosity layer, once measured) or `glass.legibility.mode: warn` in a theme that wants a see-through Acrylic would lower it. At alpha 236 (dark) and 242 (light) a required pair fails, so these are the minima (tested).

Tests (all in `tests.rs`): `builtins_meet_contrast_floors_for_every_material` (C3 for `none`, `acrylic`, `mica`, both themes: every required pair passes; `mica` still matches the §4.4 table), `the_acrylic_page_floor_is_the_lowest_passing_alpha` (237 / 243 pass, one less fails), `backdrop_none_makes_the_page_opaque` (a) (dark and light, `warn` does not matter, an opaque `bg` is not "raised", Mica and Mica Alt untouched, glass `off` and transparency off make the page opaque, `reduced` keeps it see-through), `backdrop_acrylic_raises_bg_to_the_page_floor` (b) (enforce raises, warn reports and `check` fails pairs, a theme above the floor is left alone, an unreachable floor gives an opaque page, glass `off` is no Acrylic), `window_backdrop_ids_are_stable`.

Findings to hand over:

- **Mica Alt, Light:** with the guessed Mica Alt base `#dadada`, T12 and T19 fail (4.32:1) at the built-in Light's own `bg` alpha. Mica Alt is not one of the three materials of C3, so nothing asserts it and no floor applies to it. If the owner wants Mica Alt covered, it is one more arm in `page_floor` (a floor over `MICA_ALT_*`), but the references are [U]. **(Done in WP1c, below.)**
- **`nuk-shell`'s `Chrome` falls back to no backdrop when `Platform::transparent_ok()` is false** (`chrome/mod.rs:210`), a case the resolver does not see: a `bg` with alpha < 1 would sit on an undefined window. Not touched (not my files); `Resolved` could take that flag as another system override.
- The editor contract: `TokenRow.options` for `kit.window-backdrop` has the ids `none`, `acrylic`, `mica`, `mica-alt`, to be shown in that order ("Off · Acrylic · Mica · Mica Alt"); the stub documents it. The editor's Check tab reads `contrast::check` (judged for the draft's own material) and the floors from `Resolved.legibility` and `Resolved.page`. Items (c) (preview switches the backdrop) and (d) (the editor's Segmented) are WP3's and WP4's; nothing in the contracts blocks them. `contrast::check` is cheap for Mica and `none`; for Acrylic it recomputes the floor (about 0.016 ms release, 0.17 ms debug per call, measured).

## F20: the page pixel in quiet mode

`pixel` at (164, 300) logical (the nav column's right padding, nothing drawn there), main window:

| Theme | Pixel | `bg` over Mica fallback (`#202020` / `#f3f3f3`) | Difference |
|---|---|---|---|
| Liquid Dark | `#141517` | `#141517` | 0 |
| Liquid Light | `#f4f5f6` | `#f4f5f6` | 0 |

So an inactive window shows exactly the WinUI base fills, F20 holds, and `MICA_DARK[0]` / `MICA_LIGHT[0]` stay as in §4.1 (no re-run of C3 needed). The darkest/lightest references remain a margin [U].

## The Segmented fix, reconciled (step 1)

What had landed (commit `37a31b5`): colour token `thumb` (file form, render form, `LEAVES`, schema, both themes), `segmented.slint` draws a `track` fill and a `thumb` fill with a 1 px `dim` outline, and the test `segmented_thumb_outline_reads_on_the_track`.

Reconciled:

- **Values:** dark `thumb` `#ffffff29` → **`#ffffff14`**; light `#ffffffe6` unchanged. Measured with the new dark `bg`, `track` and `dim` (`#98a2b0`), `dim` outline on the thumb fill: `#ffffff14` gives 4.02 / 3.94 / 3.60:1 over Mica `#1c1c1c` / `#202020` / `#2c2c2c`; the old `#ffffff29` gives 3.08 / 3.02 / **2.80**:1 (fails 3:1; §4.5 quotes 2.94, same conclusion, different arithmetic).
- **Test:** the flat stand-in pages (`#1b1f25`, `#f4f6f9`) are replaced by the three `MICA_*` backdrops of each mode, through `contrast::over` / `contrast::ratio`. It now asserts, per mode and per Mica: outline on track ≥ 3, outline on thumb ≥ 3 (new: U11), thumb against track ≥ 1.15, track against page ≥ 1.15. The test's private `over` and `contrast` helpers are gone.
- `new_colour_tokens_are_in_both_themes` and `on_danger_reads_on_the_danger_fill` follow the new values. In the second, the line `contrast(on_accent, danger) < 4.5` ("on-accent would not do on the light danger fill") is **removed**: Light `on-accent` is now white, the same as `on-danger`, so the premise is gone.
- `segmented.slint` itself needed no change.

## Before / after pictures of the typical page

- Before (Phase 3 pictures of `3017019`, copied before this work changed them): `docs/design/phase-4-shots/before/typical-default.png` (dark), `.../before/typical-default-compare.png` (light). The whole Phase 3 set is in `docs/design/phase-4-shots/before/`.
- After: `docs/design/phase-4-shots/typical-default.png` (dark), `docs/design/phase-4-shots/typical-default-compare.png` (light); all seven typical states and every Phase 3 page state in `docs/design/phase-4-shots/<page>-<state>[-compare].png` (git-ignored, like the earlier picture folders; `.gitignore` has a new line).
- Dark looks the same at a glance (the changes are small: brighter `dim`/`faint`, 3:1 borders, page tint 0.50). Light shows the deeper teal accent with white text on the primary button, the card and Segmented hairlines, and the darker danger.

## The floor

- `min_alpha`: dark regular floor 195 (0.765), light 202 (0.792): the same minima as liquid-glass §4.1; `dim-on-glass` is the binding colour in both. The shipped tints are above their floors (dark 199 / 217, light 204 / 224), so **the built-ins resolve unchanged** (asserted).
- Timing (`cargo test -p nuk -- --ignored print_floor_timing --nocapture`, 2000 repeats):

| Build | Floor of one level (3 scans) | Both levels | Whole `resolve()` of the dark theme (floor included) |
|---|---|---|---|
| debug | 0.033 ms | 0.066 ms | 0.063 ms |
| release | 0.0016 ms | 0.0033 ms | 0.0044 ms |

Under the 0.1 ms of §4.6 even in debug. The store's `apply` in the gallery footer reads 0.5 to 0.6 ms before and after.

## The lite hairline, measured

`profile` across the left edge, one sample per physical pixel; "step" = largest channel difference between the ring (1 or 2 px outside the edge) and the page 4 px out. Samples are out → in, 8 px each side of the edge:

| Surface | Theme | Step | Samples (out → in) |
|---|---|---|---|
| Segmented track | Light | **29** | `#f4f5f6` … `#f4f5f6` `#d7d8d9` `#c8c9cd` `#b8b9bb` `#515866` `#f3f4f5` `#fcfcfc` … |
| Segmented track | Dark | 0 | `#141517` … `#141517` `#4f4f51` `#464749` `#96a0ad` `#616364` … |
| Card (Output) | Light | **30** | `#f4f5f6` … `#d6d7d8` `#e6e8eb` `#eeeff1` `#f4f4f5` `#f6f6f7` `#f8f8f9` … |
| Card (Output) | Dark | 0 | `#141517` … `#373839` `#2a2b2d` `#232426` `#1f2022` `#1d1e20` … |

Light: the hairline `#d6d7d8` against the page `#f4f5f6` is the ≥ 12 LSB step of §4.5 (spec computed `#d6d7d8`, exactly). Dark: no step outside the edge (the dark rim gradient is inside the edge, unchanged). The Segmented's dark `#96a0ad` is the `dim` outline of the thumb, as designed.

To measure the two edges, two Phase 3 gallery pages got a reporter (additive, no look change): `w-segmented.slint` (a `RectReporter` child of the "rest" `SegmentedSkin`: `geom segmented-track`) and `w-card.slint` (`geom card-output`, by the page's own properties, because a Card's children are its body).

## Final colours as shipped

Both files, `kit.*` colours; ratios from `contrast::check` (typical / worst over the three Mica backdrops; glass pairs over the legibility backdrop).

| Token | Liquid Dark | Liquid Light |
|---|---|---|
| `bg` | `#090b0e80` | `#f6f8fb66` |
| `surface` | `#ffffff09` | `#ffffff59` |
| `line` | `#ffffff12` | `#0000001a` |
| `line-strong` | `#ffffff5c` | `#00000070` |
| `text` / `dim` / `faint` | `#eceff3` / `#98a2b0` / `#86909f` | `#14171c` / `#4a5260` / `#5c6572` |
| `text-on-glass` / `dim-on-glass` | `#eef1f5` / `#b8c0cc` | `#14171c` / `#4a5260` |
| `accent` / `accent-soft` / `on-accent` | `#2ee6d6` / `#2ee6d61f` / `#041311` | `#077066` / `#07706614` / `#ffffff` |
| `danger` / `on-danger` | `#ff5c6c` / `#1a0306` | `#c0293a` / `#ffffff` |
| `warn` / `focus` | `#ffb84d` / `#2ee6d6` | `#945300` / `#077066` |
| `fill-hover` / `fill-pressed` | `#ffffff0f` / `#ffffff17` | `#0000000a` / `#00000014` |
| `scrollbar-thumb` / `-hover` | `#ffffff5c` / `#ffffff8c` | `#00000070` / `#00000099` |
| `track` / `field` / `thumb` | `#ffffff1f` / `#00000038` / `#ffffff14` | `#0000001f` / `#ffffffb3` / `#ffffffe6` |
| `glass.levels.lite.rim.outer` | `#00000000` | `#0000001f` |

Contrast (typical / worst), required pairs only; targets 4.5 (T, G) and 3.0 (U, G5):

| Id | Pair | Dark | Light |
|---|---|---|---|
| T1 | text / page | 15.84 / 14.94 | 16.46 / 15.32 |
| T2 | dim / page | 7.07 / 6.67 | 7.21 / 6.72 |
| T3 | faint / page | 5.66 / 5.34 | 5.40 / 5.03 |
| T4 | text / lite | 14.46 / 13.47 | 16.92 / 16.20 |
| T5 | dim / lite | 6.46 / 6.01 | 7.42 / 7.10 |
| T6 | faint / lite | 5.17 / 4.81 | 5.56 / 5.32 |
| T7 | text / field | 16.48 / 15.84 | 17.51 / 17.18 |
| T8 | faint / field | 5.89 / 5.66 | 5.75 / 5.64 |
| T9 | dim / track | 5.03 / 4.62 | 5.46 / 5.10 |
| T10 | accent / thumb | 6.50 / 5.94 | 5.77 / 5.72 |
| T11 | accent / page | 11.66 / 11.00 | 5.47 / 5.09 |
| T12 | accent / accent-soft | 9.14 / 8.44 | 4.91 / 4.57 |
| T13 | danger / page | 6.09 / 5.74 | 5.32 / 4.95 |
| T14 | warn / lite | 9.70 / 9.04 | 5.66 / 5.42 |
| T15 | on-accent / accent fill | 10.04 / 9.95 | 4.95 / 4.88 |
| T16 | on-danger / danger fill | 5.58 / 5.58 | 5.07 / 5.03 |
| T17 | text / fill-hover | 13.64 / 12.79 | 15.05 / 14.11 |
| T18 | dim / fill-hover | 6.09 / 5.71 | 6.60 / 6.18 |
| T19 | faint / fill-hover | 4.87 / 4.57 | 4.94 / 4.63 |
| T20 | text / fill-pressed | 12.46 / 11.47 | 13.85 / 12.83 |
| G1 | text-on-glass / regular | 7.76 | 10.52 |
| G2 | dim-on-glass / regular | 4.79 | 4.61 |
| G3 | text-on-glass / thick | 10.10 | 12.82 |
| G4 | dim-on-glass / thick | 6.24 | 5.62 |
| G5 | accent / regular | 5.61 | 3.49 |
| U1 | focus / page | 11.66 / 11.00 | 5.47 / 5.09 |
| U2 | focus / lite | 10.65 / 9.92 | 5.62 / 5.38 |
| U3 | focus / regular | 5.61 | 3.49 |
| U4 | line-strong / page | 3.34 / 3.34 | 3.20 / 3.16 |
| U5 | line-strong / field | 3.32 / 3.32 | 3.24 / 3.22 |
| U6 | dim / track | 5.03 / 4.62 | 5.46 / 5.10 |
| U7 | accent / accent-soft | 9.14 / 8.44 | 4.91 / 4.57 |
| U8 | accent / track | 8.29 / 7.62 | 4.14 / 3.86 |
| U9 | text-on-glass / track | 11.46 / 10.53 | 12.46 / 11.63 |
| U10 | dim / track | 5.03 / 4.62 | 5.46 / 5.10 |
| U11 | dim / thumb | 3.94 / 3.60 | 7.61 / 7.54 |
| U12 | scrollbar-thumb / page | 3.34 / 3.34 | 3.20 / 3.16 |
| U13 | scrollbar-thumb-hover / page | 6.11 / 5.98 | 5.59 / 5.47 |

Advisory (A1–A4): line 1.21 / 1.20 and 1.26 / 1.25; track 1.41 and 1.32; thumb/track 1.27 and 1.39 / 1.34; lite hairline 1.00 (none) and 1.32 / 1.31. Reprint any time: `cargo test -p nuk -- --ignored print_contrast_table --nocapture`.

## Deviations from the spec (and notes)

1. **`clear` is exempt from the floor. (Superseded by WP1c, below: the owner answered that `clear` gets the floor; `Resolved.legibility` now has three entries and the built-in `clear` tints are 186 / 196. What follows is the WP1 text.)** §4.6 step 1 lists `regular`, `thick`, `clear`, and also says the built-ins are not changed. Both cannot hold: the built-in `clear` tints are α 31 (dark) and 36 (light), so a floor on them would raise both to about 195 / 202. liquid-glass §4.1 says `clear` (the lens material) needs its own dim pill, and no widget reads `glass.clear` (`Material.clear` draws as `regular` in Phase 3). So `Resolved.legibility` has two entries, `regular` then `thick`; test C2 asserts `clear` is unchanged. If the owner wants `clear` floored, it is one more entry in `resolve_with`; the built-in `clear` tints would then change.
2. **`LevelLegibility.tint_alpha` is the theme's own alpha** (before the floor), `floor_alpha` the floor, `raised` = enforce and below the floor. The resolved tint is in `Resolved.slint`. The report is computed whatever the quality step is.
3. **`contrast::check` uses the theme's own glass tints**, not the floored ones, so the Check tab can say "tint 0.70 is raised to 0.77" from `Resolved.legibility` and show G1–G4 for what the theme asks. For the built-ins they are equal. The page, on the other hand, is judged with `bg` as the page floor leaves it (opaque for `none`, raised for `acrylic` under `enforce`), so the readout matches what is drawn.
4. **`mod.rs`: `pub mod contrast;`** (the spec text says `mod contrast; pub use contrast::…`): the module has to be public for the `nuk::theme::contrast::{check, ratio, …}` path of §8.1. `PairKind`, `PairResult` and `LevelLegibility` are also re-exported from `nuk::theme`.
5. **`PairResult.tokens` holds full row paths** (`kit.faint`, `kit.glass.levels.regular.tint`, foreground first) so the editor's `jump(path)` can use them as they are; the test checks every one is a leaf of the table.
6. **Quality `off` and lite surfaces:** under `off` every level becomes the solid one, and the solid level keeps its `rim.outer` (`#00000059` dark). With the hairline now following the token and not the material, lite surfaces (cards, Segmented, docked drawer) draw that hairline in `off` and in `transparency off`, where they drew none before. It gives the flat fills an edge, like the other levels. In `full` and `reduced`, dark is unchanged (lite keeps its own `#00000000`). Not a regression for a themed app; flagging it.
7. **Light `levels.lite.rim.outer: #0000001f` equals the inherited `glass.rim.outer`**; the override is written anyway (the spec asks for it, C5 asserts it, and it keeps the intent in data).
8. **The two stub pages carry the nav badge `P4`** (`Status::Planned("P4")`); WP2 and WP4 flip them to `Ready`.
9. **Phase 3 files touched beyond the five lines:** `w-segmented.slint` and `w-card.slint` (reporters, above), `files/tests.rs` and `tests.rs` (the light accent's red channel `0x0f` → `0x07`, 5 asserts), `tests/tests/slint.rs` (the light accent colour, 4 asserts), `.gitignore` (`docs/design/phase-4-shots/`).
10. `edit.rs` and `color.rs` start with `#![allow(missing_docs)]` (stubs; the owners document the items). The doc comments of the contract are in.
11. Docs not edited (the orchestrator's list, §15): `phase-2-skeleton.md:1275` still names the removed `print_tokens_slint_default`; it is now `write_tokens_slint_default`.
12. [U] closed: **T-R6** (serde fields in model structs): `KitEditorRow` (`choices: [string]`), `KitEditorPair` (`tokens: [string]`) with `@rust-attr(derive(Deserialize))`, and `in property <[SelectOption]>` / `<[color]>` in the global all compile in the probe and in the gallery. Not yet exercised at run time: `ModelRc<T>: Deserialize` exists in `i-slint-core-1.19.1/model.rs:934` (feature `serde`, on in `nuk`), so JSON arrays should deserialize; WP4's probe TE2 reads them.

## Stubs: the contract WP2, WP3 and WP4 build on

Nothing in the stubs is to be renamed; a change goes through the orchestrator.

**`crates/nuk/src/color.rs` (WP2 takes it over).** `parse_hex(&str, bool) -> Option<slint::Color>`, `to_hex(Color, bool) -> String`, `from_obs_abgr(u32) -> Color`, `to_obs_abgr(Color) -> u32` (bodies are placeholders: `None`, `""`, transparent, `0`), `trait ColorTarget { fn wire_color(&self); }`, and `#[macro_export] macro_rules! color_glue { ($ui:path) => … }`, which is **complete**: it implements `ColorTarget` and wires `KitColorText.on_parse` to `parse_hex`, with `KitColorText` and `KitColorParse` looked up where the macro is called. `pub mod color;` is in `lib.rs`. WP1 compiled `use crate::ui::{ColorFieldProbe, KitColorParse, KitColorText}; nuk::color_glue!(ColorFieldProbe);` in `tests/src/glue_color.rs` and then emptied the file (the lines are in its comment).

**`crates/nuk/ui/color-field.slint` (WP2 takes it over).** Exactly §5: `export struct KitColorParse { ok: bool, value: color }`, `export global KitColorText { pure callback parse(string, bool) -> KitColorParse; }`, `ColorSwatch` (`value`, `size: 16px`), `ColorFieldSkin` (`value alpha hovered pressed focus-visible enabled open`), `ColorField` (`in-out value`, `alpha: true`, `label`, `description`, `presets: [color]`, `enabled: true`, `focus-id`, `out open`, `out has-focus`, `edited(color)`, `committed(color)`, `public function show()`, `close()`). The stub `ColorField` is an empty rectangle with those names; the stub imports only `tokens.slint`.

**`crates/nuk/src/theme/edit.rs` (WP3 takes it over; WP3 also edits `mod.rs` after WP1's lines, `files.rs`, `edit/tests.rs`).** Feature `theme-edit` gates `#[cfg(feature = "theme-edit")] pub mod edit;` in `theme/mod.rs` (WP1's only lines there, plus `pub mod contrast;`). The stub has every type, field list, variant and signature of §8.2: `ThemeEditor` (`Clone`, `Rc<RefCell<EditorInner>>`, `_inner` field), `EditValue`, `EditPhase`, `MetaEdit`, `View`, `GlassView`, `TokenRow`, `RowKind`, `EditorState`, `ExternalState`, `EditorEvent`, `EditError`, `ThemeDoc`, the helpers `slug`, `unique_stem`, `write_theme`, `minimal`, and `EditorTarget`, `EditorPart` (Themes, Rows, Pairs, Issues, State, ExtendsOptions), `EditorActions` (the 23 methods of §8.2). Bodies are empty (`new` → `Err(NoUserDir)`, `request_close` calls `done(true)`, no `unimplemented!`). `#[macro_export] macro_rules! theme_editor_glue { ($ui:path) => … }` is a **stub**: it implements `EditorTarget` for the type with empty `editor_set` / `editor_wire`, naming no Slint global; WP3 fills it. WP1 compiled `use crate::ui::{KitThemeEditor, ThemeEditorProbe}; nuk::theme_editor_glue!(ThemeEditorProbe);` and then emptied `tests/src/glue_editor.rs` (the lines are in its comment).

**`crates/nuk/ui/theme-editor.slint` (WP4 takes it over; the macro of WP3 depends on it).** Exactly §8.4: `KitEditorTheme`, `KitEditorRow`, `KitEditorPair`, `KitEditorIssue`, `KitEditorState` (each with `@rust-attr(derive(nuk::__private::serde::Deserialize))` and `serde(crate = "nuk::__private::serde", rename_all = "kebab-case")`, **no** `deny_unknown_fields` and no `default`, so the JSON keys are the kebab-case field names and every field must be present), `export global KitThemeEditor` with the 7 `in` properties (`themes rows pairs issues state extends-options presets`), 3 `in-out` (`tab: "colours"`, `level: "shared"`, `filter`) and the 24 callbacks, and `export component ThemeEditor` with `narrow-below: 760px` (an empty rectangle).

**Tests crate.** `tests/Cargo.toml`: `nuk` with `theme-edit`. `tests/ui/probe.slint` imports `ColorField` and `ThemeEditor` and exports `KitColorText, KitColorParse, KitThemeEditor, ColorFieldProbe, ThemeEditorProbe`. `tests/ui/p-color-field.slint` (a `ColorField` labelled "Accent" with counters `edits`, `commits`; WP2) and `p-theme-editor.slint` (a `ThemeEditor`, 880 × 640; WP4). `tests/tests/checks/{color_field,theme_editor}.rs` return one SKIP entry each (`CF1`, `TE1`); they are registered in `checks/mod.rs` and `slint.rs` after `reorder`. `tests/src/lib.rs` has `mod glue_color; mod glue_editor;`; both files are empty (comments only): WP2 and WP3 write their one macro call each.

**Gallery.** `gallery/Cargo.toml`: `nuk` with `theme-edit`. `pages.rs`: 26 rows (`color-field` "ColorField", `theme-editor` "Theme editor", before `typical`), count test 26. `gallery.slint`: imports, `if Gallery.page == …` lines, `export { DemoColorField }`, `export { DemoThemeEditor }`, `export { KitThemeEditor }`, `export { KitColorText, KitColorParse }`. `demo/mod.rs`: modules, `wire`, dispatch for both. Stubs: `src/demo/{color_field,theme_editor}.rs` (`wire` empty, `command` returns an error text), `ui/pages/w-color-field.slint` (`DemoColorField { set-value, set-seq }`, page with a header "Not built yet"), `ui/pages/w-theme-editor.slint` (`DemoThemeEditor { command, command-seq }`). `ui/pages/tokens.slint` lists `track`, `field`, `on-danger`, `thumb`. The `ThemeEvent` `_ => {}` arm in `gallery/src/app.rs` is WP3's, not made here.

## File list

Changed: `.gitignore`; `crates/nuk/Cargo.toml`, `src/lib.rs`, `src/theme/{mod.rs,resolve.rs,tests.rs,files/tests.rs}`, `themes/{liquid-dark,liquid-light}.json`, `ui/{tokens,glass,menu,select}.slint`; `tests/Cargo.toml`, `src/lib.rs`, `tests/slint.rs`, `tests/checks/{mod,glass}.rs`, `ui/probe.slint`; `gallery/Cargo.toml`, `src/pages.rs`, `src/demo/mod.rs`, `ui/gallery.slint`, `ui/pages/{tokens,w-segmented,w-card}.slint`.

New: `crates/nuk/src/color.rs`, `src/theme/contrast.rs`, `src/theme/edit.rs`, `ui/color-field.slint`, `ui/theme-editor.slint`; `tests/src/{glue_color,glue_editor}.rs`, `tests/tests/checks/{color_field,theme_editor}.rs`, `tests/ui/{p-color-field,p-theme-editor}.slint`; `gallery/src/demo/{color_field,theme_editor}.rs`, `gallery/ui/pages/{w-color-field,w-theme-editor}.slint`, `gallery/scripts/shots-p4-themes.ps1`; this file.

## Not done / left open

- The owner's visual checks (§10.4 item 1) over real wallpapers, active and inactive; the pictures here show the inactive fallback only.
- The darkest / lightest Mica references (`#1c1c1c`, `#2c2c2c`, `#e5e5e5`, `#fbfbfb`) stay [U]; only the typical ones are confirmed by the pixel.
- `clear` floor (deviation 1) and the `off` hairline (deviation 6) are for the orchestrator or owner to accept.

---

# WP1b: bundled font (JetBrainsMono Nerd Font)

Status: built December 3, 2026, on `742076b` (uncommitted). Owner request in `phase-4-themes-editor.md` §14: the kit ships JetBrains Mono Nerd Font Regular + Bold and uses it as the main UI font everywhere in both Liquid themes. It overrides DESIGN §3a rule 4 ("the kit embeds no font"; DESIGN.md is not in this repo) and the same line of `phase-3-widgets.md` (the table at line 32, "no embedded font").

## The font

| | |
|---|---|
| Source | Nerd Fonts release asset `JetBrainsMono.zip`, tag **v3.5.1** (`https://github.com/ryanoasis/nerd-fonts/releases/download/v3.5.1/JetBrainsMono.zip`, 133 975 870 bytes, SHA-256 `fab782a66f7d3019da64f6572db9fc5d3a4bcb19f9fa13e2d8a62e3693d6396e`, equal to the digest GitHub shows for the asset). Downloaded into a new folder under `%TEMP%`; only the two TTFs and `OFL.txt` were read from the archive (no script was run); the folder was deleted afterwards |
| Files | `crates/nuk/ui/fonts/JetBrainsMonoNerdFont-Regular.ttf` (2 571 596 bytes, SHA-256 `1c680e8cde9fcf8b88a5605ce8d1fb94dd3fb15841f7ca7bf4c55664855e5611`) and `JetBrainsMonoNerdFont-Bold.ttf` (2 575 364 bytes, `e490660ad75e0b152c93b1604c2ea1a4ea675f1b8a3fe0d005b1998568f99f1f`). The standard variant, not `NerdFontMono` or `NerdFontPropo`: the kit draws its icons as SVG and uses the font for text only, so how the other variants size the icon glyphs does not matter; the letters render as JetBrains Mono. No other variant was tried or needed |
| Licence | SIL OFL 1.1: the archive's own `OFL.txt` (copyright 2020 The JetBrains Mono Project Authors; no Reserved Font Name), SHA-256 `30f0c136e3c88e422d0791acd97238870f9054a9729bc34cf2ff0d4ed8cac4ad`, next to the fonts. `fonts/README.md` carries the source, tag, hashes, the OFL note and the table of Nerd Fonts icon-set licences (Codicons and Font Awesome are CC BY 4.0, the others MIT, Apache 2.0 or OFL). A new root `NOTICE.md` lists the font next to the icon notices (`ui/icons/NOTICE.md`, the Lucide notice) |
| Family name | **`JetBrainsMono Nerd Font`**. The name table lists it under name ID 16 together with the short `JetBrainsMono NF`, which is also name ID 1 (same for both faces). The long name is `font.family` in both themes and in the default literal of `tokens.slint`; the gallery pictures show Slint resolves it (JetBrains Mono glyphs, equal advances) |
| Weights | `usWeightClass` 400 (Regular) and 700 (Bold). `weight-regular` 400 and `weight-medium` 500 take Regular; `weight-semibold` 600 takes Bold (the nearest face). In the pictures: Button labels (500) regular; page, card and dialog titles, the selected Segmented segment and the selected Select option (600) bold. A monospace face has one advance, so bold text is not wider |

## How it is embedded (Slint 1.19.1)

- `tokens.slint` starts with `import "fonts/JetBrainsMonoNerdFont-Regular.ttf";` and the Bold line. `tokens.slint` is the one file every kit widget imports, so every app that compiles against the kit embeds and registers the font with no extra step.
- Mechanism (compiler source): `i-slint-compiler-1.19.1/passes/collect_custom_fonts.rs` collects the `import "….ttf"` fonts of every document the build loads and adds a `RegisterCustomFontByMemory` call to the init code of each exported root component; the file data is embedded. Nothing to configure in `nuk-build`.
- **An app still sets the family on its window:** `default-font-family: Theme.t.font.family;` and `default-font-size: Theme.t.font.body;` on its `Window` (the Phase 2 pattern; the gallery and the `chrome` example already do; the `root.slint` header example now shows both lines). Embedding registers the font; the window property makes `Text` use it, and it follows the theme's `font.family`, so a user theme may name another family. Putting `font-family` on every kit `Text` would also cover an app that forgets the property, but it is some 60 edits and a second source of truth; not done.

## Tokens

`font.family`: `Segoe UI Variable Text` → `JetBrainsMono Nerd Font` in `themes/liquid-dark.json`, `themes/liquid-light.json` and the generated literal of `ui/tokens.slint`. The literal was edited to the same string rather than rewritten by the helper; `tokens_slint_literal_is_current` (C4) and P1 pass, so `write_tokens_slint_default` produces the same text. There is no separate mono-family token. `schema.json` has no default for the family (no change).

## Test

Slint's testing backend (`i-slint-backend-testing-1.19.1`) measures text with its own fixed test font and offers no query of the resolved family, so a probe cannot see it. The unit test **`bundled_font_family_matches_the_font_files`** (`crates/nuk/src/theme/tests.rs`, with a small `name` / `OS/2` table reader, no dependency) checks instead: name ID 16 of both TTFs lists `JetBrainsMono Nerd Font`; the style names are `Regular` and `Bold`; both faces share one legacy family; `usWeightClass` is 400 and 700; both themes' `font.family` equals the name; `tokens.slint` imports both files and its default literal names the family; the weights are 400 / 500 / 600. The run-time proof is the pictures.

## Layout pass

Every page in both themes, at 880 × 700 and again at 880 × 1500 (to see below the fold). Most widgets size from their text (Button, Segmented, Tabs, Card header, Banner, Dialog, Toast, TextField, Tooltip, Select list rows, the Slider and Meter value boxes) and needed nothing. What broke, and what was done:

| Where | Defect with the wider text | Fix |
|---|---|---|
| `crates/nuk/ui/meter.slint` | label column 28 px: "Flat" ended as "Fl…"; value column 52 px held 6 characters, not "-1.5 dB" | `label-width` 36 px and `value-width` 56 px on `Meter` and `MeterScale` (same grid; header comment updated). An app that sets the widths is unchanged |
| `crates/nuk/ui/menu.slint` | the list panel was fixed at 260 px: the detail line of an item with a badge ended in "…" | new `in property <length> min-panel-width: 320px` on `Menu` (it was a literal 260) |
| `crates/nuk/ui/drawer.slint` | the icon-only close Button stretched to about 200 px in the header (focus ring and hit area). **It did so in the Phase 3 pictures too**; the font did not cause it | `width: self.preferred-width` on `close-btn` |
| `gallery/ui/pages/glass.slint` | the five material cards and the seven flag tiles took unequal widths from the layout ("regu…", "no shad…", "Aa 01…"; also before the font) | `horizontal-stretch: 1; preferred-width; min-width: 0` on `MaterialCard` and `FlagTile`: equal widths |
| `gallery/ui/pages/w-select.slint` | the state-matrix cell is 104 px (six cells fill the page): "Standard" became "Standa…" | the cells' text is "Normal" (6 characters; 7 fit) |
| `gallery/ui/pages/w-menu.slint` | the Live anchor box was 120 px: "Add fil…" | box = `anchor.preferred-width` |
| `gallery/ui/pages/w-title-bar.slint`, `typical.slint` | the title-bar action boxes (92, 72, 104 px) and the toolbar boxes (Segmented 210, Collapse all 112, Add filter 116) were fixed: "Setti…", "Add fil…", and "Previewing" would have been cut | each box is the preferred width of the control in it (`preview`, `run`, `anchor` / `settings-btn`, `latency-seg`, `fold-btn`, `add-btn`). The typical toolbar still fits 880 px (right edge 859 of 864) |

Not changed, and why:

- **Type scale kept** (caption 10, small 11, body 13, title 15, display 20; weights; `label-tracking` 1.1). JetBrains Mono is wider (0.6 em per glyph: body text is about 25 % wider than Segoe UI Variable) with a taller line box. At 10 px the caption text (meter ticks, `P4` badges, state labels) is small but legible and nothing clips at any step. No size is clearly wrong, so none changed.
- **Toast** keeps the 3-line clamp: a long message wraps to three lines and ends in "…" (`toast-toast-long`). Card header and summary, Banner (a long error wraps to three lines), Dialog, Tooltip, TextField, Tabs and Segmented fit unchanged. Segmented's hidden sizer measures the Bold run, which in a monospace face equals the Regular run (no jump on select).
- **R5 (value boxes):** Slider and Meter value boxes still measure nines (`value-box-width`). With a monospace face every digit has the same advance, so the box is exact and the "digits differ by a pixel" gap of R5 is closed for the built-in themes (a user theme with a proportional family keeps the old behaviour). No code change.
- Elision stays the designed behaviour where text is longer than its box (Select trigger, Card summary max 240 px, Menu detail, Toast clamp).

Found and not fixed (not the font's; already in the Phase 3 pictures):

- ToggleRow page, "Live" rows: the rows overlap in a 700 px high window (a hint line meets the next row). Fine in the 1500 px picture.
- The Button page's tooltip state leaves its bubble up after a page change, so every later picture of the script carried "Rescan audio devices" at the nav. Worked around in `shots-p4-themes.ps1`: the `button tooltip` step runs last.

## Scripts

`gallery/scripts/shots-p4-themes.ps1`: env `NUK_SHOTS_DIR` (output folder; default as before), `NUK_SHOTS_SIZE` (window size; default `880,700`), `NUK_SHOTS_ONLY` (regex of page ids; default all); a new `shell` step (the Phase 2 Shell page had no picture); the `button tooltip` step moved last. 61 steps × 2 themes = 122 pictures.

## Size and startup (release; `strip = true`, `lto = "thin"`)

| | Before (`742076b`) | After | Delta |
|---|---|---|---|
| Gallery `nuk-gallery.exe` | 33 314 816 B | 38 456 832 B | **+5 142 016 B (+15.4 %)** |
| Minimal app (a `Window`, `KitRoot` and one `Button`; `nuk` + `slint`; built outside the workspace, not committed) | 18 900 480 B | 24 048 640 B | **+5 148 160 B (+27.2 %)** |
| The two TTFs | | 5 146 960 B | the whole growth is the font files |

The executable carries the two full Nerd Font files (about 2.5 MB each, most of it icon glyphs). A Latin subset would be a small fraction of that; it would no longer be the release files, so it was not done (owner decision: bundle the Nerd Font).

Startup: the gallery's `--log` stamps every line with Unix ms. Measured: process launch (just before `Process.Start`) to the `shown` line (window created, first layout done, `show()` called; not the GPU's first present, which the log does not stamp), `--quiet`, the two release exes, one discarded warm-up, 11 runs each, interleaved A B A B, through `run-watched.ps1` (watcher exit 0):

| | min | median | max |
|---|---|---|---|
| Before | 182 ms | **192 ms** | 230 ms |
| After | 182 ms | **191 ms** | 201 ms |

No measurable change at that point: registering the two fonts costs less than the run-to-run spread. The first draw of each glyph comes after `shown` and is not in these numbers.

## Checks (final tree)

| Check | Result |
|---|---|
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`, and `-p nuk --features theme-edit` | clean |
| `cargo test --workspace` | all ok (`nuk`: 113 passed, 4 ignored) |
| `cargo test -p nuk --features theme-edit` | 98 passed (97 + the font test) |
| `cargo test -p nuk-tests --test slint` | 124 PASS, 0 FAIL, 2 SKIP (CF1, TE1 stubs) |
| C4 `tokens_slint_literal_is_current`, P1 | green |
| `check-phase3.ps1` via `run-watched.ps1` | **0 check(s) failed**; perf delta (release) **0.46 ms** (budget 1.0) |
| `shots-p4-themes.ps1` via `run-watched.ps1` | **0 check(s) failed** (122 pictures, F20 page pixel, lite hairline) |

(The comment in the font test was reworded after the last test run; no code changed.)

**Watcher exit 2 in the GUI runs** (check-phase3, the shot runs) is the owner switching windows or the owner's game changing the cursor clip, not the gallery: every gallery log's `quiet-shown` has `fg_pid_before == fg_pid_after` (26148 / 26148 for the last shots run), the changed foreground pids are the owner's other apps, and the gallery sets no cursor clip. The startup run exited 0. No GUI run was stopped.

## Pictures

`docs/design/phase-4-shots/font/<page>-<state>[-compare].png`: every page and state of `shots-p4-themes.ps1`, dark main window and light compare window, 880 × 700, 122 files (git-ignored like the other picture folders). `docs/design/phase-4-shots/font-tall/`: the same at 880 × 1500, for the part of each page below the fold (taken before the last script change, so the Button tooltip bubble still shows on some). The WP1 pictures (`phase-4-shots/*.png`) are the "before".

## File list

Changed: `crates/nuk/ui/{tokens,meter,menu,drawer,root}.slint`, `crates/nuk/themes/{liquid-dark,liquid-light}.json`, `crates/nuk/src/theme/tests.rs`; `gallery/ui/pages/{glass,w-select,w-menu,w-title-bar,typical}.slint`, `gallery/scripts/shots-p4-themes.ps1`; this file.

New: `crates/nuk/ui/fonts/{JetBrainsMonoNerdFont-Regular.ttf,JetBrainsMonoNerdFont-Bold.ttf,OFL.txt,README.md}`, `NOTICE.md`.

For the orchestrator: `phase-3-widgets.md` (line 32) still says the kit embeds no font (§14 of the Phase 4 spec records the override; the older spec was not edited). WP2, WP3 and WP4 pictures should be taken with this font; the `ColorField` and the theme editor are not built yet, so nothing of theirs was checked here.

---

# WP1c: `clear` floor, Mica Alt page floor, ToggleRow overlap, tooltip after a page change

Status: built December 3, 2026, on `7305bb2` (uncommitted). Owner answers in `phase-4-themes-editor.md` §14 ("after WP1"): Acrylic keeps its enforced floor (unchanged); `clear` gets the legibility floor; Mica Alt gets a page floor like Acrylic's, asserted by C3.

## 1. The `clear` floor

- `resolve_with` floors `clear` like `regular` and `thick` (same three foregrounds: `text-on-glass` 4.5, `dim-on-glass` 4.5, `focus` 3.0, over `glass.legibility.backdrop`). `Resolved.legibility` has **three** entries: `regular`, `thick`, `clear` (WP1 deviation 1 is superseded).
- The floor depends on the tint's rgb, so `clear` has its own minimum (its tints are `#0a0d12` in Dark and white in Light, not the `regular` colours). Measured with `cargo test -p nuk -- --ignored print_glass_floors --nocapture` (new helper):

| Theme | `clear` tint before | Floor | **`clear` tint now** |
|---|---|---|---|
| Liquid Dark | `#0a0d121f` (α 31) | 186 (0.729) | **`#0a0d12ba`** (α 186) |
| Liquid Light | `#ffffff24` (α 36) | 196 (0.769) | **`#ffffffc4`** (α 196) |

  Both files hold the floor value exactly, so `enforce` does not move them at runtime (`raised: false`). `regular` and `thick` are unchanged (dark 199 / 217, light 204 / 224; floors 195 / 202).
- `tokens.slint` regenerated with `write_tokens_slint_default` (only the dark `clear` tint line changed); C4 and P1 pass.
- Look: `Material.clear` still draws as `regular` in Phase 3, so no widget changes. The lens tint is now nearly as dense as `regular`; a later lens backend that wants a thinner `clear` has to use `glass.legibility.mode: warn` or its own dim pill, as liquid-glass §4.1 says for text.
- C2 (`the_legibility_floor_raises_or_reports`): a hazy `clear` tint (`#0a0d1220`) is raised to 186 under `enforce` (rgb unchanged, `reduced` still lifts it to 235), only reported under `warn`; the built-ins resolve `regular` / `thick` / `clear` to `c7 d9 ba` and `cc e0 c4` with `raised: false`; the report lists the three levels in order; the floors are 195 / 186 and 202 / 196.

## 2. Mica Alt page floor

**References.**

| | Dark | Light | Source |
|---|---|---|---|
| Typical (what an inactive window shows) | `#0a0a0a` | `#dadada` | **Verified.** WinUI `SolidBackgroundFillColorBaseAlt`: `Common_themeresources_any.xaml` in microsoft/microsoft-ui-xaml (`controls/dev/CommonStyles/`), Dark `#0A0A0A`, Light `#DADADA` (the Base values there are `#202020` / `#F3F3F3`, the ones `MICA_*` already use). learn.microsoft.com "Mica material" (`hub/apps/design/style/mica.md`) says Mica Alt falls back to `SolidBackgroundFillColorBaseAlt` when the window is inactive, transparency is off, Battery Saver is on, or on low-end hardware |
| The bound that sets the floor | lightest `#2c2c2c` | darkest `#cccccc` | **[U], chosen.** Microsoft publishes no tint / luminosity values for the active Mica Alt (`MicaController` is closed source; the docs only say "stronger tinting of the user's desktop background colour"). Dark: Mica's own lightest bound (Mica Alt is the darker variant, so this is conservative). Light: the base less 14, the margin Mica's set has below its typical (`#f3` to `#e5`) |
| The easy end | darkest `#060606` | lightest `#fbfbfb` | [U]: the base less Mica's −4 margin; Mica's lightest |

`MICA_ALT_DARK = [#0a, #06, #2c]`, `MICA_ALT_LIGHT = [#da, #cc, #fb]` (typical, darkest, lightest; WP1 had `[#20, #0a, #2c]` and `[#f3, #da, #fb]`: the typical entry is now the verified fill, so the "typical" column of the readout is what an inactive window really shows). They are two lines in `contrast.rs`; the floor recomputes from them.

**Rule.** `page_floor` handles `mica-alt` in the same arm as `acrylic`: the lowest `bg` alpha from which every required page pair passes over every reference colour of the material (and at every higher alpha); `enforce` raises `bg` to it, `warn` only reports it (`Resolved.page`); an unreachable floor gives 255 and `reachable: false`. `Mica` has no floor. Glass `off` has no backdrop, so it stays `none` (opaque) as before.

**Result** (`print_page_floors`):

| Theme | Own `bg` | Mica Alt floor | `bg` drawn under Mica Alt | Tightest pair there (typical / worst) |
|---|---|---|---|---|
| Liquid Dark | `#090b0e80` (0.50) | α 121 (0.475) | **`#090b0e80`** (unchanged: the theme is above its floor) | T19 5.46 / 4.57 |
| Liquid Light | `#f6f8fb66` (0.40) | α 183 (0.718) | **`#f6f8fbb7`** (α 183, raised) | T12 4.69 / 4.52 |

Acrylic is unchanged: 237 (`#090b0eed`) and 243 (`#f6f8fbf3`). In WP1 the Light theme under the guessed Mica Alt failed T12 and T19 (4.32) at its own alpha; now it is raised to 183 and passes.

**Tests.** `builtins_meet_contrast_floors_for_every_material` (C3) now loops `MATERIALS`: `none`, `acrylic`, `mica`, `mica-alt`, both themes, every required pair passes (the Mica run still matches the §4.4 table). New `the_mica_alt_page_floor_is_the_lowest_passing_alpha` (121 / 183 pass, one less fails; the verified typical fills; resolver `enforce` gives `#f6f8fbb7`, `warn` reports and keeps `0x66`; dark is not raised; glass `off` makes the page opaque). `backdrop_none_makes_the_page_opaque` follows (Mica Alt's dark floor is 121, not 0). Doc comments of `contrast.rs` / `resolve.rs` updated.

## 3. ToggleRow overlap (a widget bug)

Cause: `ToggleRow` had `min-height: Theme.t.size.row` (32 px) and `preferred-height: lay.preferred-height` (55 px with the Phase 4 font). A layout that is squeezed (the page's `Flickable` in a window shorter than the page) takes a row down to its `min-height`, and the hint line then runs into the next row. Reproduced first, in a probe: with a 120 px window the rows were 32 px high and needed 55 (`FAIL TR3 … a 32 of 55, b 32 of 55`).

Fix in `crates/nuk/ui/switch.slint`: `min-height: max(Theme.t.size.row, lay.min-height)`, so a row is never smaller than its content. The page (`w-toggle-row.slint`) was not at fault and is unchanged. Probe `ToggleRowSqueezeProbe` (`tests/ui/p-switch.slint`, a `Flickable` of three rows in a 120 px window) and check **TR3** (`tests/tests/checks/switch.rs`): each row's height is at least its preferred height and the rows do not overlap. PASS after the fix.

## 4. Tooltip stays up after a page change

Cause: Slint runs no code when an element is destroyed (no destructor, `changed` does not fire), so the `TooltipSource` of a Button that an `if` removes never told `KitTooltip` to hide; the layer kept `open == true`.

Fix (`crates/nuk/ui/tooltip.slint`; `root.slint` needed no change): a heartbeat.
- `KitTooltip` gets `beat`, `seen`, `missed` and `ping(owner)`; `present` bumps `beat` and clears `missed`.
- `TooltipSource` has a 100 ms `Timer` that runs only while it is presented and live and pings.
- `TooltipLayer` has a 300 ms `Timer` that runs only while the bubble is up: if `beat` moved since the last check it records it; after two checks without a ping it calls `hide-all()`. So a bubble whose control was destroyed goes within 600 to 900 ms.
- A stable control keeps its bubble for as long as it likes (checked for 30 s and 10 s of stepped mock time). The two timers cost nothing when no bubble is up.
- Limit: an anchor that is only hidden in place (an ancestor with `visible: false`) still pings; it is handled by its own `hovered` / `focus-visible` going false, as before. Only destruction is new.

Probe: `TooltipProbe` got `gone-present` and a `Vanish` Button inside `if root.gone-present`. Check **TT9** (`tests/tests/checks/tooltip.rs`): hover, bubble up and stays 30 s, `gone-present = false`, bubble hidden within 900 ms and stays hidden, and the next control's tooltip still shows and stays. It steps mock time in 50 ms steps (one `advance` fires each timer once). Verified it can fail: with the layer timer disabled TT9 fails ("the bubble stayed after its control was destroyed"). TT1 to TT8 unchanged and passing.

The `button tooltip` step of `shots-p4-themes.ps1` still runs last; it need not any more, and was not changed.

## 5. Checks (WP1c, tree with WP2 and WP3 work in it)

| Check | Result |
|---|---|
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`, and `-p nuk --features theme-edit` | clean (it failed for some minutes on WP3's unfinished files, never on WP1c's) |
| `cargo test --workspace` | all ok (`nuk` lib: 165 passed, 5 ignored) |
| `cargo test -p nuk --features theme-edit` | 149 passed |
| `cargo test -p nuk-tests --test slint` | no `FAIL` line; 135 ids run (TR3 and TT9 new; TE1 is still WP4's SKIP) |
| C2, C3 (incl. `mica-alt`), C4, P1 | green |
| `shots-p4-themes.ps1` via `run-watched.ps1` | **0 check(s) failed** (122 pictures, F20 page pixel, lite hairline) |

Watcher exit 2: the foreground changed twice between the owner's other apps (another app, another app, another app). The gallery's `quiet-shown` lines have `fg_pid_before == fg_pid_after` (26508), no gallery hwnd was ever foreground, no cursor-clip change. Noted, not stopped.

## 6. File list

Changed: `crates/nuk/src/theme/{contrast,resolve,tests}.rs`, `crates/nuk/themes/{liquid-dark,liquid-light}.json`, `crates/nuk/ui/{tokens,switch,tooltip}.slint`, `tests/ui/{p-switch,p-tooltip,probe}.slint`, `tests/tests/checks/{switch,tooltip}.rs`; this file. New helper test `print_glass_floors` (ignored).

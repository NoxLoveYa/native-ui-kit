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
| `mica-alt` | no floor | `MICA_ALT_DARK` / `MICA_ALT_LIGHT`: the Mica set with Mica Alt's own base as the darkest bound (`#0a0a0a` / `#dadada`, WinUI values from memory) [U] |

**The Acrylic backdrop I chose, and why.** White (dark themes) and black (light themes): a blur never makes the desktop brighter than its brightest pixel, the same worst case as `glass.legibility.backdrop`. I did not use DWM's acrylic luminosity layer as a tighter bound: how the system backdrop (`DWMSBT_TRANSIENTWINDOW`) mixes tint and luminosity is not something I can check without a machine, so a tighter bound would be a guess [U]. The two constants are one line each in `contrast.rs`, and the floor recomputes from them.

**Resulting `bg` alpha under Acrylic** (`cargo test -p nuk -- --ignored print_page_floors --nocapture`):

| Theme | Own `bg` (Mica) | Acrylic floor | `bg` drawn under Acrylic | Tightest pair there |
|---|---|---|---|---|
| Liquid Dark | `#090b0e80` (0.50) | alpha **237** (0.929) | `#090b0eed` | T19 faint on a hovered row 4.52:1 (needs 4.5) |
| Liquid Light | `#f6f8fb66` (0.40) | alpha **243** (0.953) | `#f6f8fbf3` | T12 accent on accent-soft 4.52:1 (needs 4.5) |

Consequence for the owner: with a white or black worst case the page has to be about 93 to 95 % opaque, so Acrylic shows little of the desktop with the built-ins. That is the price of guaranteeing text on any desktop; a tighter backdrop bound (the DWM luminosity layer, once measured) or `glass.legibility.mode: warn` in a theme that wants a see-through Acrylic would lower it. At alpha 236 (dark) and 242 (light) a required pair fails, so these are the minima (tested).

Tests (all in `tests.rs`): `builtins_meet_contrast_floors_for_every_material` (C3 for `none`, `acrylic`, `mica`, both themes: every required pair passes; `mica` still matches the §4.4 table), `the_acrylic_page_floor_is_the_lowest_passing_alpha` (237 / 243 pass, one less fails), `backdrop_none_makes_the_page_opaque` (a) (dark and light, `warn` does not matter, an opaque `bg` is not "raised", Mica and Mica Alt untouched, glass `off` and transparency off make the page opaque, `reduced` keeps it see-through), `backdrop_acrylic_raises_bg_to_the_page_floor` (b) (enforce raises, warn reports and `check` fails pairs, a theme above the floor is left alone, an unreachable floor gives an opaque page, glass `off` is no Acrylic), `window_backdrop_ids_are_stable`.

Findings to hand over:

- **Mica Alt, Light:** with the guessed Mica Alt base `#dadada`, T12 and T19 fail (4.32:1) at the built-in Light's own `bg` alpha. Mica Alt is not one of the three materials of C3, so nothing asserts it and no floor applies to it. If the owner wants Mica Alt covered, it is one more arm in `page_floor` (a floor over `MICA_ALT_*`), but the references are [U].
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

1. **`clear` is exempt from the floor.** §4.6 step 1 lists `regular`, `thick`, `clear`, and also says the built-ins are not changed. Both cannot hold: the built-in `clear` tints are α 31 (dark) and 36 (light), so a floor on them would raise both to about 195 / 202. liquid-glass §4.1 says `clear` (the lens material) needs its own dim pill, and no widget reads `glass.clear` (`Material.clear` draws as `regular` in Phase 3). So `Resolved.legibility` has two entries, `regular` then `thick`; test C2 asserts `clear` is unchanged. If the owner wants `clear` floored, it is one more entry in `resolve_with`; the built-in `clear` tints would then change.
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

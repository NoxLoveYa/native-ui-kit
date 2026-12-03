# Phase 4: final themes and the theme editor (build spec)

Status: design, December 3, 2026. Nothing here is built. A dev builds Phase 4 from this file, in the work packages of section 11.

Inputs:

- `docs\design\phase-2-skeleton.md` (§4 tokens, merge rules, schema; §5 `ThemeStore`; §12 package style) and `phase-2-skeleton-notes.md` (WP2: parsing on the worker, caching by hash, the 50-warning cap, the soft 64-file cap, the test-channel rule).
- `docs\design\liquid-glass.md` (owner decisions at the top; §2 glass per element; §3 tokens; §4.1 contrast floor; §4.3 quality ladder).
- `docs\design\phase-3-widgets.md` (§4–§5 widgets, §8 gallery slots, §9 tests, §11 package style) and `phase-3-notes-wp1.md` … `wp6.md`.
- `<workspace>\native-ui-kit-design\DESIGN.md` §1b (ColorField from Better-Cam), §3a (load only what you use, thin generics), §4c.
- Code at `b6a31bb` plus the uncommitted Segmented fix in the working tree (section 4.5): `crates/nuk/src/theme/*.rs`, `crates/nuk/themes/*.json`, `crates/nuk/ui/*.slint`, `gallery/` (`src/pages.rs`, `src/control.rs`, `src/demo/`, `scripts/run-watched.ps1`, `scripts/check-phase3.ps1`), `tests/`.
- Reference CSS (read only): `<workspace>\Better-Mic\src\styles.css`, `<workspace>\WE-Grab\src\styles.css`, `<workspace>\scuf-switch-bridge\app\src\styles.css` (+ `components\PadDiagram.css`), `<workspace>\Virtual-Camera-But-Better\src\styles.css`, and Better-Cam `src\components\ColorField.tsx`.
- Slint 1.19.1 sources in `%USERPROFILE%\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\` (`i-slint-compiler-1.19.1`, `i-slint-core-1.19.1`).

Claim marks, as in Phases 2 and 3:

- **[V]**: checked on 2026-12-03 in the named local source or file (paths relative to the crate or repo folder).
- **[U]**: unverified. The work package that first depends on it confirms it and records the outcome in its notes file.
- **computed**: WCAG 2.x arithmetic from stated inputs (method in 4.1). The numbers in this file were computed with a throwaway script; WP1 re-derives them in Rust (test C3), and that test is the authority.

---

## 0. Decisions applied (not reopened)

| Decision | Effect here |
|---|---|
| Liquid Dark (default) and Liquid Light only; no Neon | Two built-ins are finalised; no third theme. |
| Users drop theme files into `%APPDATA%\<app-id>\themes\`; live switch works (`ThemeStore`, `theme-files`, `theme-watch`) | The editor writes into that same folder and reuses the store's pipeline; nothing about discovery changes. |
| Placeholder colours shipped in v0.1 are tuned in Phase 4 with the editor's contrast readout (Phase 2 Q1, Phase 3 Q5) | Section 4 gives final values for every [P] token, with the math. |
| Glass stays readable over any backdrop (liquid-glass owner decision 2) | The legibility floor of liquid-glass §4.1 is built now (Phase 3 left it for Phase 4, `resolve.rs:1-6` [V]). |
| femtovg-wgpu only, Slint `=1.19.1`, Windows 11 only | No renderer-specific branches. |
| Test scripts use `--control stdin` in `--quiet` mode under `fg-watch` / `run-watched.ps1`; never UI Automation, never a focus API | All gallery checks of section 10 go through `demo` / `demo-cmd` / `shot`. |
| Thin generics (DESIGN §3a rule 2); `ThemeStore` is not generic | The edit API is non-generic; only `attach` is a thin generic. |

---

## 1. Recommendation (key decisions)

1. **Final themes** keep the four apps' palette (`#eceff3` text, `#2ee6d6` teal, `#ff5c6c` / `#ffb84d`, the `rgb(9, 11, 14)` page) and change only what fails WCAG: dark `dim` and `faint` get brighter, Light's accent becomes a deep teal `#077066` with white text on it, Light's danger, warn and faint get darker, and `line-strong` and the scrollbar thumbs reach 3:1 (the WinUI "control strong stroke" level). Every required text pair passes 4.5:1 and every required UI pair 3:1, over three reference Mica backdrops per mode (section 4).
2. **The legibility floor goes into the resolver** (`enforce` raises a blurred level's tint alpha until `text-on-glass` and `dim-on-glass` reach 4.5:1 and `focus` 3:1 over `glass.legibility.backdrop`; `warn` only reports). The shipped tints already meet it, so nothing moves for the built-ins. Two kit widgets that still put `faint` or `accent` text on glass switch to the on-glass tokens (menu, select: 5 lines).
3. **Lite surfaces in Light** get a 1 px hairline through a per-level `rim.outer` override (data, no API change); dark keeps none. Together with the Segmented `track` / `thumb` fix already in the working tree, the track, thumb, cards and docked drawer read in Light.
4. **`tokens.slint` stays a checked-in file**, its default literal fenced by `BEGIN/END GENERATED` markers; a new `nuk` unit test compares the fenced text with the literal generated from `liquid-dark.json`, a helper rewrites it, and the existing P1 probe keeps the Slint-side proof.
5. **ColorField** is a new kit family (`ui/color-field.slint`): a swatch button that opens a Popover with a saturation/brightness area, hue and alpha sliders, a hex field, presets and a "was / now" pair. Slint strings cannot be sliced (section 3, F8), so hex *entry* goes through a small Rust global (`KitColorText`, `nuk::color_glue!`); everything else is pure Slint.
6. **The theme editor** is a kit component (`ui/theme-editor.slint`, `ThemeEditor`) driven by a non-generic Rust model (`nuk::theme::edit::ThemeEditor`, feature `theme-edit`), wired with `nuk::theme_editor_glue!` in the same way as `toast_glue!`. It lists themes (built-ins read-only, **Duplicate** to edit), edits tokens by group with a control per kind, previews live in every window that follows the selection, shows inherited vs overridden values with per-row reset, shows a contrast readout, edits the app section, renames, deletes, undoes, and saves with Ctrl+S.
7. **Saving writes minimal JSON** (only the overrides against `extends`, in the canonical order of the leaf table, pretty, LF, atomic temp-and-rename) and **writes through** into the store at once; the watcher's echo of the same bytes is then a no-op (hash match), so no reload, no flicker, no loop.
8. **Load only what you use:** one Cargo feature (`theme-edit`, no new dependency) for the edit model; ColorField and the editor are `.slint` files that cost nothing unless imported (measured in Phase 3: unused imports add 0 bytes). The contrast math and the hex helpers are tiny and always compiled.
9. **Four work packages in three waves:** WP1 themes + contrast + floor + scaffolding → (WP2 ColorField ∥ WP3 edit model) → WP4 editor UI, gallery page, acceptance.

---

## 2. Requirements and constraints found

| # | Requirement | Source |
|---|---|---|
| R1 | Default themes derive from the four apps' CSS variables, adapted to liquid glass. | Brief |
| R2 | Every [P] placeholder gets a final value with its contrast math: WCAG AA 4.5:1 for text, 3:1 for non-text UI. | Brief; Phase 2 Q1; Phase 3 Q5 |
| R3 | Segmented and other `lite` surfaces are visible in Light. | Brief; Phase 3 review gap R1 (`phase-3-notes-wp6.md`) |
| R4 | `tokens.slint`'s default literal and the P1 parity test stay in sync. | Brief; Phase 2 §6.3 |
| R5 | A kit theme editor that apps embed in their settings page, plus a gallery page. | Brief |
| R6 | Built-ins read-only; Duplicate makes an editable user theme; rename; delete. | Brief |
| R7 | Token groups (colours, glass, radius, spacing, type, motion) with a control per kind; a ColorField. | Brief; DESIGN §1b |
| R8 | Live preview; contrast readout with pass/fail; `extends` shown (inherited vs overridden, reset); app tokens; validation with the existing diagnostics; undo; Ctrl+S. | Brief |
| R9 | Keyboard and screen reader for all of it (the Phase 3 rules: focus ring, focus-visible, accessible role and name on the focus item). | Brief; Phase 3 R1, §4.9 |
| R10 | Save: minimal JSON, stable key order, pretty, atomic; no reload loop or flicker with `theme-watch`; name collisions, file-name rules, the 256 KiB / 64-file caps; the persisted selection. | Brief |
| R11 | The edit API is non-generic (DESIGN §3a). | Brief |
| R12 | The editor and ColorField cost nothing for apps that do not import them. | Brief; DESIGN §3a, §3b |
| R13 | Theme files are untrusted (Phase 2 Q4); the editor never writes outside the user theme folder. | Phase 2 §4.5 |
| R14 | No foreground, window or cursor-clip change during any scripted run. | Phase 2 notes |
| R15 | Builds pass with `-D warnings`, clippy, `cargo test --workspace`. | Phase 3 R8 |
| C1 | Slint 1.19.1 has no loops in code and no string slicing; repeated rows come from models built in Rust. | `phase-3-notes-wp2.md` "Slint gaps"; F8 |
| C2 | Rust reaches a Slint component only through globals of the window (the app exports them); generated types live in the app crate, so the kit wires them with a macro. | Phase 3 `toast_glue!`, `focus_glue!` |
| C3 | Replacing a model re-creates its rows (a focused control inside dies); edits must update rows in place. | Section 3, F18 |

---

## 3. Facts this spec depends on

| # | Fact | Mark |
|---|---|---|
| F1 | A user theme is parsed into a sanitized overlay (`parse_header`: unknown keys dropped, wrong values dropped, numbers clamped, colours canonical `#rrggbbaa`) and composed over its base (`compose`), cached by text hash and base generation. | [V] `crates/nuk/src/theme/parse.rs:326-363, 480-559, 586-611`; `mod.rs:550-558, 656-683` |
| F2 | `apply_user_files` always emits `ListChanged`, and re-applies only when the selected (or a fixed) theme's `Loaded` tokens changed. A batch with the same text as before costs no parse and no merge (hash and cache hit). | [V] `mod.rs:1210-1256` |
| F3 | Deleting the selected theme's file makes the store fall back to the default theme and send `Fallback`. | [V] `mod.rs:1223-1250` |
| F4 | The watcher only looks at `*.json` (any case) except `schema.json`; a `*.json.tmp` file is not a theme path. | [V] `files.rs:70-74`; `watch.rs:301` |
| F5 | The persisted selection is written with temp file + `std::fs::rename` (replaces the target on Windows). | [V] `files.rs:215-233` |
| F6 | Caps: 256 KiB per file, 64 `*.json` per folder (soft while watching), 50 warnings per theme. | [V] `files.rs:16-18`; `parse.rs:25`; Phase 2 notes |
| F7 | `hsv(h, s, v[, a])` (also `Colors.hsv`) exists; hue may be an angle or degrees. `color.to-hsv()` returns `{hue, saturation, value, alpha}` floats. | [V] `i-slint-compiler-1.19.1/lookup.rs:1193-1196, 1210, 1411`; `builtin_macros.rs` `hsv_macro`; `typeregister.rs:266-274` |
| F8 | Slint string functions are only `is-float`, `to-float`, `is-empty`, `character-count`, `to-lowercase`, `to-uppercase`, `starts-with`, `ends-with`, `replace-all`: no substring or character access, so hex text cannot be parsed in Slint. | [V] `lookup.rs:1356-1364` |
| F9 | `color.red/green/blue/alpha` are ints 0–255, so a colour can be formatted as hex in Slint with an indexed `["0", …, "f"]` array. | [V] `typeregister.rs:256-264`; array indexing is plain Slint |
| F10 | Importing a kit file that is not instantiated adds 0 bytes to the exe. | [V] measured, `phase-3-notes-wp6.md` "Executable sizes" |
| F11 | `ThemeEvent` is not `#[non_exhaustive]`; the gallery matches its three variants. | [V] `mod.rs:192-210`; `gallery/src/app.rs:560-580` |
| F12 | The resolver applies the quality ladder but no legibility floor. | [V] `resolve.rs:1-6, 126-130` |
| F13 | On glass, kit widgets already use `text-on-glass` / `dim-on-glass`, except `menu.slint:69` and `:257` (`faint`), `menu.slint:83` (`accent` badge text), `select.slint:149` (`accent` selected label) and `select.slint:303` (`faint` empty text). | [V] grep of `crates/nuk/ui/{menu,select,toast,dialog,drawer,popup}.slint` |
| F14 | `GlassSurface` draws its 1 px outer hairline on every lit level except `lite`. | [V] `glass.slint:244-254` |
| F15 | Slint's `TextInput` keeps its own undo/redo stack, so Ctrl+Z inside a text field is the field's. | [V] `i-slint-core-1.19.1/items/text.rs:1086-1148`; that it accepts the key event (so it does not bubble): [U], probe TE4 |
| F16 | `KeyBinding` inside a `FocusScope` fires for keys that bubble to that scope; keys bubble from the focused item upward and stop at popups. | [V] Phase 3 §3 S6, S14; `phase-3-notes-wp1.md` step 1 |
| F17 | Generated Slint structs derive `PartialEq`, `Clone`, `Debug`; `@rust-attr(derive(Deserialize))` works on exported structs. | [V] Phase 2 §4.3 notes (`generator/rust.rs:890`, `parser/document.rs:56-82`) |
| F18 | `Model::as_any` lets the glue downcast a `ModelRc` to its `VecModel` and call `set_row_data`, so rows update in place. | [V] `i-slint-core-1.19.1/model.rs:153, 316, 489-492` |
| F19 | `serde_json` in this workspace has no `preserve_order` (so `Map` is sorted); an app's dependency graph may turn it on by feature unification. The writer must not depend on `Map` order. | [V] `Cargo.lock` (serde_json 1.0.154 has no `indexmap` dependency) |
| F20 | In quiet mode the gallery windows are never active, so Mica shows its inactive fallback (a flat colour). | [U] WP1 reads the page pixel (`pixel`) and records it |

---

## 4. Default themes

### 4.1 How contrast is computed

- **Formula:** WCAG 2.x relative luminance of 8-bit sRGB, `(L1 + 0.05) / (L2 + 0.05)`. A translucent token is first composited source-over on what is under it, per channel in 8-bit sRGB, rounded (`over(top, under)`), as liquid-glass §4.1 assumes.
- **The page** = `bg` over the window's Mica. Mica varies with the wallpaper, so every page pair is computed over three **reference Mica colours** and the table shows the typical value and the worst of the three:

  | Mode | Typical | Darkest | Lightest | Page with the final `bg` (typical / range) |
  |---|---|---|---|---|
  | Dark | `#202020` | `#1c1c1c` | `#2c2c2c` | `#141517` (`#121315` … `#1a1b1d`) |
  | Light | `#f3f3f3` | `#e5e5e5` | `#fbfbfb` | `#f4f5f6` (`#ecedee` … `#f9fafb`) |

  `#202020` / `#f3f3f3` are the WinUI base fills that Mica falls back to when the window is inactive [U, F20]; the darkest/lightest are a margin for tinted wallpapers [U]. They are constants in `nuk::theme::contrast` (`MICA_DARK`, `MICA_LIGHT`), shown in the editor's readout.
- **Glass pairs** use the worst case of liquid-glass §4.1: the level tint over `glass.legibility.backdrop` (white for dark themes, black for light), because a blur never makes the backdrop brighter than its brightest pixel.
- **Required pairs** (the editor's readout, test C3). "Text" = 4.5:1 (13 px body text is not large text); "UI" = 3:1 (WCAG 1.4.11: state indicators and the boundaries a user needs to find a control); "Advisory" = shown, never fails.

  | Id | Pair (foreground / background) | Where it occurs | Kind |
  |---|---|---|---|
  | T1–T3 | `text`, `dim`, `faint` / page | labels, secondary text, hints and placeholders | Text |
  | T4–T6 | `text`, `dim`, `faint` / `lite` tint over page | cards, buttons, docked drawer | Text |
  | T7, T8 | `text`, `faint` / `field` over page | text-field value, placeholder | Text |
  | T9 | `dim` / `track` over page | unchecked Segmented labels | Text |
  | T10 | `accent` / `thumb` over track | checked Segmented label | Text |
  | T11 | `accent` / page | accent text (Undo, links, checked labels) | Text |
  | T12 | `accent` / `accent-soft` over page | checked button, selected nav row | Text |
  | T13 | `danger` / page | error messages | Text |
  | T14 | `warn` / `lite` | Card warn summary | Text |
  | T15 | `on-accent` / `accent` α 0.9 over page | primary button | Text |
  | T16 | `on-danger` / `danger` α 0.9 over page | danger button | Text |
  | T17–T19 | `text`, `dim`, `faint` / `fill-hover` over page | hovered rows | Text |
  | T20 | `text` / `fill-pressed` over page | pressed rows | Text |
  | G1, G2 | `text-on-glass`, `dim-on-glass` / `regular` over backdrop | popover, menu, select list, toast | Text |
  | G3, G4 | `text-on-glass`, `dim-on-glass` / `thick` over backdrop | dialog, overlay drawer | Text |
  | G5 | `accent` / `regular` over backdrop | check marks, icons on glass | UI |
  | U1, U2 | `focus` / page, `lite` | focus ring (outside) | UI |
  | U3 | `focus` / `regular` over backdrop | inset rings in popups | UI |
  | U4, U5 | `line-strong` over page / page; over `field` / `field` | text-field and select border, slider thumb ring | UI |
  | U6 | `dim` / `track` | switch knob, off | UI |
  | U7 | `accent` / `accent-soft` | switch knob, on | UI |
  | U8 | `accent` / `track` | slider and meter fill | UI |
  | U9 | `text-on-glass` / `track` | slider thumb | UI |
  | U10, U11 | `dim` / `track`; `dim` / `thumb` | Segmented thumb outline | UI |
  | U12, U13 | `scrollbar-thumb`, `-hover` over page / page | ScrollArea thumb | UI |
  | A1–A4 | `line`, `track`, `thumb` over track, lite hairline / page | dividers, tracks, the thumb fill, the Light lite hairline | Advisory |

  `lite` = `glass.levels.lite.tint`; `regular` / `thick` = their tints; "α 0.9" is `GlassSurface`'s `tone` fill (`glass.slint:55-56` [V]).

### 4.2 The apps' CSS variables → kit tokens

All four apps are dark only (`color-scheme: dark`). Light is derived by the rules in 4.3. "BM" Better-Mic, "WG" WE-Grab, "SC" esp32-procon-bridge (`scuf-switch-bridge`), "BC" Better-Cam (`Virtual-Camera-But-Better`).

| CSS variable | BM | WG | SC | BC | Kit token (Liquid Dark) | Final dark value | Note |
|---|---|---|---|---|---|---|---|
| `--bg` | `rgba(9,11,14,.88)` | same | `rgba(9,11,14,.92)` | `.92` | `bg` | `#090b0e80` | Same rgb; α 0.50, because Mica (not the apps' acrylic) is meant to show through |
| `--surface` | `transparent` | same | – (`--p1 .035`) | `transparent` | `surface` | `#ffffff09` | SC `--p1` |
| `--p2` | – | – | `rgba(255,255,255,.06)` | – | `fill-hover` | `#ffffff0f` | unchanged |
| `--p3` | – | – | `rgba(255,255,255,.09)` | – | `fill-pressed` | `#ffffff17` | was [P] `#ffffff1a` |
| `--pop` | `rgba(16,20,26,.6)` | same | `.72` | `.6` | `glass.levels.regular.tint` | `#121821c7` | unchanged (S-D tuned; α ≥ floor 0.765) |
| `--drawer` | – | – | `rgba(17,21,27,.965)` | – | `glass.levels.thick.tint` / `solid.tint` | `#121821d9` / `#161b22ff` | unchanged |
| `--blur` | `blur(18px) saturate(1.35)` | same | same | same | `glass.levels.regular.blur` | 8 | unchanged; `saturate` has no Slint equivalent (liquid-glass §3.4) |
| `--line` | `rgba(255,255,255,.07)` | same | same | same | `line` | `#ffffff12` | was [P] `#ffffff14` |
| `--line-strong` | `.14` | `.14` | `.13` | `.14` | `line-strong` | `#ffffff5c` | raised to 3:1 (U4); owner question 1 |
| `--text` | `#eceff3` | same | same | same | `text` | `#eceff3` | |
| `--dim` | `#8a94a3` | same | `#8f99a8` | `#8a94a3` | `dim` | `#98a2b0` | brighter: 4.5:1 on the track (T9; the apps' value gives 3.66 worst); owner question 3 |
| `--faint` | `#636e7e` | same | `#7a8596` | `#7f8a9a` | `faint` | `#86909f` | the apps already moved this up (SC, BC); 4.5:1 on hover (T19) |
| `--accent` | `#2ee6d6` | same | same | same | `accent`, `focus` | `#2ee6d6` | |
| `--accent-soft` | `rgba(46,230,214,.12)` | same | `.13` | `.12` | `accent-soft` | `#2ee6d61f` | |
| `--glow`, `--glow-soft` | teal glows | same | same | same | – | – | Neon only, dropped (owner); `glass.glow` stays 0 |
| `--danger` | `#ff5c6c` | same | same | same | `danger` | `#ff5c6c` | |
| `--warn` | `#ffb84d` | same | same | same | `warn` | `#ffb84d` | |
| `--violet` | – | – | `#9b8cff` | – | app token (SC `app.violet`) | | app section |
| `--r` | `4px` | `4px` | `8px` | `4px` | `radius.control` | 10 | owner decision (capsules, 14 px corners) |
| `--rc` | – | – | `14px` | – | `radius.surface` | 14 | |
| `--titlebar` | `44px` | `44px` | `40px` | `44px` | `size.titlebar` | 44 | SC keeps 40 by its own theme file or a `TitleBar` height in app code |
| `--drawer-w` | – | – | `460px` | – | `Drawer.panel-width` default | 460 | a component property, not a token |
| `--nav`, `--insp` | – | – | – | `clamp(...)` | – | | BC layout, app code |
| `--green`, `--amber`, `--red` (+ `-dim`), `--z1`, `--z2` (`.meters`) | yes | – | – | yes | app tokens `meter-green` … (Phase 2 §5.4); zones are `Meter.warn-at` / `danger-at` | | app section |
| `--pa-*` (`PadDiagram.css`) | – | – | 6 colours + `80ms` | – | SC app tokens (`pad-accent` …) | | app section |
| scrollbar thumb `rgba(255,255,255,.12)` / hover `.22` | – | yes | yes | yes | `scrollbar-thumb` / `-hover` | `#ffffff5c` / `#ffffff8c` | raised to 3:1; owner question 2 |
| `.switch` off `#222a33` / `#232b35`; range track `rgba(255,255,255,.12)` | yes | – | yes | – | `track` | `#ffffff1f` | composite over the page ≈ `#2c2d2f`, close to the apps' `#222a33` |
| `input` background `rgba(0,0,0,.22)` | – | – | yes | – | `field` | `#00000038` | was [P] `#0000004d` |
| `button.primary { color: #041311 }` | yes | – | – | – | `on-accent` | `#041311` | |

### 4.3 Final values

Every colour token, both themes. **Bold** = changed from the shipped v0.1 file. "[P]" = it was a placeholder. `thumb` comes from the uncommitted Segmented fix (4.5).

| Token | Liquid Dark v0.1 → final | Liquid Light v0.1 → final | Why |
|---|---|---|---|
| `bg` [P] | `#0b0e1266` → **`#090b0e80`** | `#f6f8fb73` → **`#f6f8fb66`** | Dark: the apps' rgb at α 0.50. Light: α 0.40, so Mica's grey stays visible and white surfaces stand out |
| `surface` [P] | `#ffffff08` → **`#ffffff09`** | `#ffffff59` (final) | SC `--p1`; Light unchanged |
| `line` [P] | `#ffffff14` → **`#ffffff12`** | `#0000001a` (final) | apps' `--line`; decorative (A1) |
| `line-strong` | `#ffffff24` → **`#ffffff5c`** | `#0000002e` [P] → **`#00000070`** | 3:1 (U4, U5), as WinUI's ControlStrongStroke (`#ffffff8b` / `#00000072`) [U]; owner question 1 |
| `text` | `#eceff3` | `#14171c` | |
| `dim` | `#8a94a3` → **`#98a2b0`** | `#4a5260` | Dark: T9 (labels on the track) |
| `faint` | `#636e7e` → **`#86909f`** | `#6b7482` → **`#5c6572`** | 4.5:1 on page, lite, field and hover |
| `text-on-glass` | `#eef1f5` | `#14171c` | |
| `dim-on-glass` | `#b8c0cc` | `#4a5260` | |
| `accent` | `#2ee6d6` | `#0fa89b` → **`#077066`** | Light: the brand teal is 1.4:1 on a light page; `#077066` passes T11, T12, U8 and takes white text (T15); owner question 4 |
| `accent-soft` | `#2ee6d61f` | `#0fa89b1f` → **`#07706614`** | Light α 8 % keeps T12 ≥ 4.5 |
| `on-accent` | `#041311` | `#041311` → **`#ffffff`** | white on the deep teal |
| `danger` | `#ff5c6c` | `#d32f3f` [P] → **`#c0293a`** | T13, T16 |
| `warn` | `#ffb84d` | `#a85f00` [P] → **`#945300`** | T14 |
| `focus` | `#2ee6d6` | `#0b7f75` [P] → **`#077066`** | = accent, as in dark |
| `fill-hover` | `#ffffff0f` | `#0000000a` [P] (final) | |
| `fill-pressed` [P] | `#ffffff1a` → **`#ffffff17`** | `#00000014` (final) | SC `--p3` |
| `scrollbar-thumb` | `#ffffff1f` → **`#ffffff5c`** | `#00000026` [P] → **`#00000070`** | U12; owner question 2 |
| `scrollbar-thumb-hover` | `#ffffff38` → **`#ffffff8c`** | `#00000040` [P] → **`#00000099`** | U13 |
| `track` [P] | `#ffffff1f` (final) | `#0000001f` (final) | U6, U8 pass; the track itself is advisory (A2) |
| `field` [P] | `#0000004d` → **`#00000038`** | `#ffffffb3` (final) | SC's input fill |
| `on-danger` [P] | `#1a0306` (final) | `#ffffff` (final) | T16 |
| `thumb` (new, 4.5) | `#ffffff29` → **`#ffffff14`** | `#ffffffe6` (final) | Dark: a lighter thumb drops the outline below 3:1 (U11) |
| `glass.levels.lite.rim.outer` (new override) | **`#00000000`** | **`#0000001f`** | 4.5: the Light lite hairline; dark stays without one |

Unchanged and final: every non-colour token (radius, space, size, font, motion, focus-ring), `window-backdrop: mica`, `glass.quality: full`, `glass.legibility` (`#ffffff` / `#000000`, `enforce`), `glass.noise`, the rim, specular, lens, shadow, glow, scrim and the five level tints, blurs and sheens of both files (Phase 3 S-D tuning).

### 4.4 Contrast results (computed)

Final values; worst of the three Mica backdrops; glass over its legibility backdrop. Every required pair passes.

| Id | Pair | Dark typ / worst | Light typ / worst | Target |
|---|---|---|---|---|
| T1 | text / page | 15.84 / 14.94 | 16.46 / 15.32 | 4.5 |
| T2 | dim / page | 7.07 / 6.67 | 7.21 / 6.72 | 4.5 |
| T3 | faint / page | 5.66 / 5.34 | 5.40 / 5.03 | 4.5 |
| T4 | text / lite | 14.46 / 13.47 | 16.92 / 16.20 | 4.5 |
| T5 | dim / lite | 6.46 / 6.01 | 7.42 / 7.10 | 4.5 |
| T6 | faint / lite | 5.17 / 4.81 | 5.56 / 5.32 | 4.5 |
| T7 | text / field | 16.48 / 15.84 | 17.51 / 17.18 | 4.5 |
| T8 | faint / field | 5.89 / 5.66 | 5.75 / 5.64 | 4.5 |
| T9 | dim / track | 5.03 / 4.62 | 5.46 / 5.10 | 4.5 |
| T10 | accent / thumb | 6.50 / 5.94 | 5.77 / 5.72 | 4.5 |
| T11 | accent / page | 11.66 / 11.00 | 5.47 / 5.09 | 4.5 |
| T12 | accent / accent-soft | 9.14 / 8.44 | 4.91 / 4.57 | 4.5 |
| T13 | danger / page | 6.09 / 5.74 | 5.32 / 4.95 | 4.5 |
| T14 | warn / lite | 9.70 / 9.04 | 5.66 / 5.42 | 4.5 |
| T15 | on-accent / accent fill | 10.04 / 9.95 | 4.95 / 4.88 | 4.5 |
| T16 | on-danger / danger fill | 5.58 / 5.58 | 5.07 / 5.03 | 4.5 |
| T17 | text / fill-hover | 13.64 / 12.79 | 15.05 / 14.11 | 4.5 |
| T18 | dim / fill-hover | 6.09 / 5.71 | 6.60 / 6.18 | 4.5 |
| T19 | faint / fill-hover | 4.87 / 4.57 | 4.94 / 4.63 | 4.5 |
| T20 | text / fill-pressed | 12.46 / 11.47 | 13.85 / 12.83 | 4.5 |
| G1 | text-on-glass / regular | 7.76 | 10.52 | 4.5 |
| G2 | dim-on-glass / regular | 4.79 | 4.61 | 4.5 |
| G3 | text-on-glass / thick | 10.10 | 12.82 | 4.5 |
| G4 | dim-on-glass / thick | 6.24 | 5.62 | 4.5 |
| G5 | accent / regular | 5.61 | 3.49 | 3.0 |
| U1 | focus / page | 11.66 / 11.00 | 5.47 / 5.09 | 3.0 |
| U2 | focus / lite | 10.65 / 9.92 | 5.62 / 5.38 | 3.0 |
| U3 | focus / regular | 5.61 | 3.49 | 3.0 |
| U4 | line-strong / page | 3.34 / 3.34 | 3.20 / 3.16 | 3.0 |
| U5 | line-strong / field | 3.32 / 3.32 | 3.24 / 3.22 | 3.0 |
| U6 | dim knob / track | 5.03 / 4.62 | 5.46 / 5.10 | 3.0 |
| U7 | accent knob / accent-soft | 9.14 / 8.44 | 4.91 / 4.57 | 3.0 |
| U8 | accent fill / track | 8.29 / 7.62 | 4.14 / 3.86 | 3.0 |
| U9 | slider thumb / track | 11.46 / 10.53 | 12.46 / 11.63 | 3.0 |
| U10 | dim outline / track | 5.03 / 4.62 | 5.46 / 5.10 | 3.0 |
| U11 | dim outline / thumb | 3.94 / 3.60 | 7.61 / 7.54 | 3.0 |
| U12 | scrollbar-thumb / page | 3.34 / 3.34 | 3.20 / 3.16 | 3.0 |
| U13 | scrollbar-thumb-hover / page | 6.11 / 5.98 | 5.59 / 5.47 | 3.0 |
| A1 | line / page | 1.21 / 1.20 | 1.26 / 1.25 | – |
| A2 | track / page | 1.41 / 1.41 | 1.32 / 1.31 | – |
| A3 | thumb / track | 1.27 / 1.27 | 1.39 / 1.34 | – |
| A4 | lite hairline / page | 1.00 (none) | 1.32 / 1.31 | – |

What the shipped v0.1 values gave (typical / worst), for the record:

| Pair | Dark v0.1 | Light v0.1 |
|---|---|---|
| faint / page (T3) | 3.41 / 3.15 **fail** | 4.33 / 4.07 **fail** |
| faint / lite (T6) | 3.08 / 2.82 **fail** | 4.45 / 4.29 **fail** |
| dim / track (T9) | 4.01 / 3.66 **fail** | 5.47 / 5.15 |
| accent / page (T11) | 11.24 / 10.41 | 2.71 / 2.55 **fail** |
| accent / accent-soft (T12) | 8.66 / 7.94 | 2.41 / 2.27 **fail** |
| danger / page (T13) | 5.87 / 5.43 | 4.53 / 4.26 **fail** |
| on-danger / danger fill (T16) | 5.58 | 4.41 / 4.36 **fail** |
| warn / lite (T14) | 9.27 / 8.47 | 4.60 / 4.43 **fail** |
| accent fill / track (U8) | 7.85 / 7.16 | 2.06 / 1.94 **fail** |
| line-strong / page (U4) | 1.53 **fail** | 1.52 **fail** |
| scrollbar-thumb / page (U12) | 1.43 **fail** | 1.41 **fail** |
| dim outline / thumb (U11, with the fix's `#ffffff29`) | 2.43 / 2.22 **fail** | 7.61 / 7.55 |
| `dim` on regular glass over white (a widget using `dim` on glass) | 2.87 **fail** | 4.61 |

### 4.5 Lite surfaces in Light (R3)

**State of the in-progress fix (working tree, uncommitted at the time of writing):** a new colour token `thumb` (file form, render form, `LEAVES`, schema, both themes: dark `#ffffff29`, light `#ffffffe6`); `segmented.slint` draws a `track` fill over the lite track and a `thumb` fill with a 1 px `dim` outline over the lite thumb; a test `segmented_thumb_outline_reads_on_the_track` asserts 3:1 for the outline over a fixed stand-in page (`#1b1f25` / `#f4f6f9`). This spec builds on that: `thumb` is treated as an existing token. With this spec's darker dark page and brighter `dim`, the dark thumb must become `#ffffff14` (U11 3.60 worst; `#ffffff29` gives 2.94). WP1 reconciles whatever lands (values, and that test's stand-in page, which becomes the `MICA_*` set of 4.1).

**The rest of the lite surfaces (cards, docked drawer, lit buttons, the Segmented track's edge):** a white tint on a near-white page cannot be seen (`#ffffff59` over the light page: 1.03:1, computed), and the S-D light rim adds only about 10 LSB at the edge (`phase-3-notes-wp1.md`, rim gradient 10.3 LSB). So Light gets the hairline that the other lit levels already draw:

- `glass.slint` layer 5 changes its condition from `material != Material.lite` to "the level's `rim.outer` alpha > 0" (one line; rule 8.3 of Phase 2 holds: the interface is unchanged, the token decides).
- Dark: `glass.levels.lite.rim.outer: #00000000` (a level override, already allowed by the schema), so dark looks exactly as today.
- Light: `glass.levels.lite.rim.outer: #0000001f` → a hairline at 1.32:1 against the page (A4), the Fluent "card stroke" look. Buttons at rest stay unlit (no surface, no hairline): a text button needs no boundary under WCAG 1.4.11; the owner checks the look.
- Objective check (WP1, quiet gallery): `profile` across the left edge of the light Segmented track and of a light Card shows a step of ≥ 12 LSB at the hairline (≈ `#d6d7d8` against `#f4f5f6`, computed), and none for dark (the dark rim gradient of Phase 3 stays 6–40 LSB).

### 4.6 The legibility floor (resolver)

`resolve_with` (WP1) applies the floor **before** the quality ladder:

1. For each blurred level (`regular`, `thick`, `clear`): `floor = glass_floor(tint, backdrop, [(text-on-glass, 4.5), (dim-on-glass, 4.5), (focus, 3.0)])`: **one** scan for the three colours together, from α = 255 down with the 8-bit `over` of 4.1, stopping at the first α at which any of them fails; the floor is the last α that passed (`None` → 255 and "cannot reach", when even an opaque tint fails). So `floor` is the lowest α **from which every higher α passes**. (Phase 4 audit: the first draft took the highest of three `min_alpha` values, the *first* α at which each colour passes. The ratio of a colour over a tint is not monotone in the tint's alpha - a mid-grey `focus` over a black backdrop passes at a low α, fails higher, and passes again near opaque - so that "lowest passing alpha" could raise a tint onto a failing α, e.g. a light theme with `focus` `#6e6e6e` to `#757575`. `min_alpha` stays in the API as the first passing α of one pair, not as a floor. Test `the_legibility_floor_is_a_floor_for_every_focus_grey`. The page floor, 4.3, always scanned from the top.)
2. `mode: enforce` → `tint.a = max(tint.a, floor)`. `mode: warn` → unchanged.
3. `Resolved` gains `pub legibility: Vec<LevelLegibility>` with `{ level: &'static str, tint_alpha: u8, floor_alpha: u8, raised: bool, reachable: bool }` (additive; only the kit builds `Resolved`).

The built-ins are not changed by it: dark floor α 195 (0.765) vs tints 199 / 217; light floor α 202 (0.792) vs 204 / 224 (computed; the same minima as liquid-glass §4.1; the single scan gives the same values, asserted). Cost: three levels × one scan of at most 256 steps × three colours (`over` + luminance with a 256-entry linearisation table), under 0.1 ms per apply [U, measured in WP1 with the existing `apply` timing].

**What the floor does not cover:** app content inside a Popover in `dim` or `faint` (the floor is computed for the on-glass tokens). Those pass over the app's own page (dark `dim` on regular over the page 9.6:1, computed) but not over the white worst case (dark `dim` would need α 0.86, `faint` 0.93). The theming guide tells apps to use `text-on-glass` / `dim-on-glass` inside popovers; owner question 8.

### 4.7 Widget fixes on glass (F13)

| File:line (at `b6a31bb`) | Now | Change |
|---|---|---|
| `menu.slint:69` | detail text `faint` | `dim-on-glass` |
| `menu.slint:257` | heading `faint` | `dim-on-glass` |
| `menu.slint:83` | badge text `accent` on `accent-soft` | `text-on-glass` (the pill stays `accent-soft`); light accent on glass is 3.49:1, under 4.5 |
| `select.slint:149` | selected option label `accent` | `text-on-glass`, weight semibold; the check icon (`select.slint:143`, `accent`, G5 3:1) marks the selection |
| `select.slint:303` | empty-list text `faint` | `dim-on-glass` |

These five lines are in Phase 3 files that other sessions may be editing; WP1 makes them through the orchestrator.

### 4.8 `tokens.slint` and P1

The `Theme.t` default literal must equal the resolved `liquid-dark.json` (P1, `tests/tests/slint.rs:51-52` [V]). Today a dev runs the ignored helper `print_tokens_slint_default` (`crates/nuk/src/theme/tests.rs:1140-1181` [V]) and pastes by hand, and only the Slint-compiling probe notices drift. Phase 4 (WP1):

- **Markers.** The literal in `tokens.slint` sits between `// BEGIN GENERATED: Theme.t default (cargo test -p nuk -- --ignored write_tokens_slint_default)` and `// END GENERATED`.
- **Test `tokens_slint_literal_is_current`** (`nuk`, always on): `include_str!("../../ui/tokens.slint")`, takes the text between the markers, and compares it (whitespace-normalised) with the literal generated from the resolved `liquid-dark` (the helper's printer, moved into a `#[cfg(test)]` function). On failure it prints the command that fixes it. It runs in `cargo test -p nuk`, without compiling any `.slint`.
- **Helper `write_tokens_slint_default`** (ignored test) rewrites the fenced block in place.
- **P1 stays** as the end-to-end proof (Slint's parse of the literal equals what `glue!` applies).
- The generator walks `serde_json::to_value(&SlintKit)`; in the kit workspace `Map` is sorted (F19), so the printed order is stable. Apps never run kit tests.
- The floor is applied by `resolve`, so the literal is the floored value; for the built-ins floor and file are equal (4.6).

Every change of a built-in value is then: edit the JSON → run the helper → `cargo test -p nuk` and P1 pass. WP1's check runs both.

---

## 5. ColorField (`ui/color-field.slint`, `nuk::color`)

Reference: Better-Cam `ColorField.tsx` [V read]: a swatch button showing the colour and its hex (and alpha %), a popover with a hex box (live on a full `#rrggbb`, the short form on Enter or blur), the system picker, 12 presets and an alpha slider; Enter or Space opens, Escape closes and returns focus. The kit has no system picker in Slint, so the picker is drawn.

```slint
// color-field.slint
export struct KitColorParse { ok: bool, value: color }
/// Hex text → colour. Set by `nuk::color_glue!` (Slint cannot slice strings, F8). Unset: every parse fails.
export global KitColorText { pure callback parse(string /* text */, bool /* allow alpha */) -> KitColorParse; }

export component ColorSwatch inherits Rectangle {          // a colour chip with a checkerboard under alpha
    in property <color> value;  in property <length> size: 16px;
}
export component ColorFieldSkin inherits Rectangle {       // the trigger's look, for the gallery's state matrix
    in property <color> value;  in property <bool> alpha;  in property <bool> hovered, pressed, focus-visible, enabled, open;
}
export component ColorField inherits Rectangle {
    in-out property <color> value;
    in property <bool> alpha: true;                         // show and edit alpha
    in property <string> label;                             // accessible name, e.g. "Accent"
    in property <string> description;                       // e.g. "Overridden; inherited #2ee6d6"
    in property <[color]> presets: [ /* the 12 of ColorField.tsx */ ];
    in property <bool> enabled: true;
    in property <string> focus-id;
    out property <bool> open;  out property <bool> has-focus;
    callback edited(color);                                 // every change while the panel is open (live)
    callback committed(color);                              // a finished change: pointer up, a key step, Enter, a preset, close
    public function show();  public function close();
}
```

| Aspect | Contract |
|---|---|
| Trigger | `ColorFieldSkin`: height `size.control-small` (28), capsule when `radius.pill`, `field` fill + 1 px `line-strong`, a 16 px `ColorSwatch`, the hex text (`#rrggbb`, or `#rrggbbaa` with `alpha` and α < 255) in `font.small`; hover `faint` border; open `accent` border (as Select) |
| Panel | `Popover { align: start; label: label; }`, width 248, regular glass, content top to bottom: SV area 216 × 140; hue slider; alpha slider (with `alpha`); hex `TextField` + "Was" / "Now" swatches; preset grid (2 rows × 6, 20 px swatches, gap 6). Padding `space.m` |
| SV area | Three stacked rectangles: `hsv(h, 1, 1)`, a white → transparent horizontal gradient, a transparent → black vertical gradient (F7). A 12 px marker ring (2 px white + 1 px `#000000a0` outline, so it reads on any colour). Pointer: press and drag set saturation and brightness, `edited` on every move, `committed` on release. A `Focusable`, role `slider`, label `@tr("Saturation and brightness")`, `accessible-value` "saturation 80 %, brightness 60 %", increment/decrement change brightness by 1 % |
| Hue, alpha | A private `GradientSlider` in the same file (the kit Slider has no track brush): a 12 px track with a 7-stop hue gradient, or a checkerboard plus transparent → opaque gradient; a 14 px thumb; role `slider`, labels "Hue" / "Alpha", `accessible-value` "172 degrees" / "60 %", min/max/step |
| Keys | Trigger: Enter/Space open (the Popover takes focus; first Tab lands in the hex field). SV: arrows ±1 % (Shift ±10 %), Left/Right saturation, Up/Down brightness, Home/End brightness 0/100 %, each key = one `committed`. Hue/alpha: arrows ±1 (Shift ±10), PageUp/PageDown ±10 %, Home/End. Hex field: typing a full `#rrggbb` (or `#rrggbbaa`) applies live (BC rule); Enter parses any accepted form, commits and closes; Escape closes (Popover, S4 of Phase 3), focus back on the trigger |
| Hex | Parse: `KitColorText.parse(text, alpha)` (Rust `nuk::color::parse_hex`: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, optional `#`, trimmed, case-insensitive; alpha forms only when `alpha`). A failed parse shows the TextField `error` "Use #rrggbb" (or "Use #rrggbb or #rrggbbaa"). Format: pure Slint (F9) |
| Was / Now | "Was" is the value at open; a click (or Enter on it) restores it and commits. Both are buttons with labels "Was #…" / "Now #…" |
| Presets | `Button`-like swatches, label = hex, `accessible-role: button`; click → value, `committed`. The theme editor passes the draft's own colour tokens as presets |
| State | HSV kept in private properties while open (so hue survives grey and black), seeded from `value.to-hsv()` at open; `value = hsv(h, s, v, a)` on every edit |
| A11y | trigger: role `button`, label `label + ": " + hex` (+ ", alpha 60 %"), description, `expandable: true`, `expanded: open`; panel: groupbox `label` |
| Disabled | Phase 3 convention (opacity 0.45, not focusable) |
| Imports | `tokens`, `focus`, `popup`, `text-field` (a family import, recorded as the second exception to Phase 3 rule 4.1, after ToggleRow/Switch), `icon` |
| Out of scope | A screen eyedropper (needs screen capture; Better-Cam's picks from its own video), the OBS `0xAABBGGRR` int (Rust helpers below), the Windows `ChooseColor` dialog |

```rust
// crates/nuk/src/color.rs (always compiled; no dependency; a few hundred bytes when used, 0 when not)
pub fn parse_hex(text: &str, allow_alpha: bool) -> Option<slint::Color>;
pub fn to_hex(c: slint::Color, with_alpha: bool) -> String;                 // lowercase; "#rrggbb" when alpha is 255 or !with_alpha
pub fn from_obs_abgr(v: u32) -> slint::Color;  pub fn to_obs_abgr(c: slint::Color) -> u32;   // Better-Cam
pub trait ColorTarget { fn wire_color(&self); }
/// In the module of the generated code; the main .slint file exports `KitColorText` and `KitColorParse`.
#[macro_export] macro_rules! color_glue { ($ui:path) => { impl $crate::color::ColorTarget for $ui { fn wire_color(&self) {
    /* global::<KitColorText>(self).on_parse(|t, a| match parse_hex(&t, a) { Some(c) => KitColorParse { ok: true, value: c }, None => default }) */ } } }; }
```

The app calls `ui.wire_color()` once per window. Without it the trigger, picker, presets and hex display all work; only typed hex is refused.

---

## 6. Theme editor UX

### 6.1 Where it lives

- **Kit component** `ThemeEditor` in `crates/nuk/ui/theme-editor.slint`. It fills the area it is given (an app's settings page, a Drawer body, a dialog-sized panel). Rust: `nuk::theme::edit::ThemeEditor` (feature `theme-edit`), one per window type, attached like `ToastQueue`.
- **App wiring** (5 lines):

  ```slint
  // app main .slint
  export { KitThemeEditor } from "@nuk/theme-editor.slint";
  export { KitColorText, KitColorParse } from "@nuk/color-field.slint";
  // in the settings page:  ThemeEditor { }
  ```
  ```rust
  mod ui { slint::include_modules!(); nuk::glue!(AppWindow); nuk::color_glue!(AppWindow); nuk::theme_editor_glue!(AppWindow); }
  let editor = nuk::theme::edit::ThemeEditor::new(&store)?;   // needs UserDir::AppData or Custom
  editor.attach(&ui);  ui.wire_color();
  ```
- **Gallery page** `theme-editor` ("Theme editor") and `color-field` ("ColorField"), section 10.3.
- The editor is a composite screen: it imports Button, Select, Menu, TextField, Slider, Switch, Segmented, Tabs, Dialog, Banner, ScrollArea, Icon and ColorField. That is fine for "load only what you use": an app that does not import `theme-editor.slint` compiles none of it (F10).

### 6.2 Layout

Wide (component width ≥ `narrow-below`, default 760 px):

```
+--------------------------+----------------------------------------------------------------------+
| Themes                   | Name [Ocean copy__________]  Mode (Dark|Light)  Extends [Liquid Dark v] |
|  Liquid Dark     (lock)  | (*) Unsaved   [Undo] [Redo]  [Revert]  [Save]   [Use this theme]     |
|  Liquid Light    (lock)  | [banner: read-only / N problems / file changed on disk]               |
|  Ocean      2 warnings   | Colours | Glass | Layout | Type | Motion | App | Check (2) | Issues   |
|> Ocean copy  (*)         | [search: Filter tokens...]                         [Reset group]      |
|                          | Accent and state                                                      |
|                          |  accent        [# #3aa0ff  ]  (*) overridden  5.1:1 pass   [reset]   |
|                          |  accent-soft   [# #2ee6d61f]  inherited from Liquid Dark              |
| [Duplicate] [Delete]     |  ...                                                       (scrolls)  |
+--------------------------+----------------------------------------------------------------------+
```

- Left column 240 px: the theme list (a `list`, rows like the gallery's Themes page: name, a lock icon for built-ins, a status badge "2 warnings" / "Broken", a dot for the draft with unsaved changes, `accent-soft` on the open theme, a check mark on the selected theme). Under it: Duplicate (primary when a built-in is open) and Delete (danger, disabled for built-ins). In the list's header, right of "Themes": a ghost folder icon button "Open the file in its folder" (disabled for built-ins, 6.9; it is an icon because the words do not fit the column next to the two buttons).
- Right: header (name `TextField`, mode `Segmented`, extends `Select`), the action row, an optional `Banner`, `Tabs`, a filter `TextField` with the search icon, and the rows in a `ScrollArea`.
- Narrow (< 760 px): the list becomes a `Select` "Theme" at the top; Duplicate, Rename, Delete and "Open the file in its folder" move into a "More" `Menu`; rows wrap (name above the control).

### 6.3 Theme list and actions

| Action | Rule |
|---|---|
| Open | Click or Enter on a row opens that theme in the editor (a draft). It does not change the app's selection. With unsaved changes, the Unsaved dialog (6.10) asks first |
| Built-ins | Read-only: rows show values as text and swatches (no controls), a `Banner` (info) says "Built-in themes cannot be changed. Duplicate it to make your own." with the action **Duplicate**. The Check tab works |
| Duplicate | Built-in X → a new file `{ name: "X copy", mode, extends: "builtin:x" }` with no overrides (it keeps following kit updates). User theme Y → a copy of Y's file (same `extends`, same overrides), name "Y copy". The new theme opens; the name field gets the focus with its text selected |
| Rename | Edit the name field; on Enter or blur, the name is validated (7.4) and applied as an undoable edit; the file is renamed when saved (7.5) |
| Delete | User themes only. A `Dialog` ("Delete Ocean?", text lists the themes that extend it, which will break; primary "Delete", danger). See 7.5 |
| Use this theme | `store.select(draft id)` (persisted as usual). Disabled while the draft is unsaved or broken, with a description saying why |

### 6.4 Token groups and controls

Rows are built in Rust from `LEAVES` (one source of truth with the parser and the schema test). Labels are the JSON key paths without `kit.` (`glass.levels.regular.tint` shows as "tint" under the Regular level).

| Tab | Rows (headings) |
|---|---|
| Colours | Surfaces: `bg`, `surface`, `field`, `track`, `thumb`, `line`, `line-strong`, `fill-hover`, `fill-pressed`, `scrollbar-thumb`, `scrollbar-thumb-hover`. Text: `text`, `dim`, `faint`, `text-on-glass`, `dim-on-glass`. Accent and state: `accent`, `accent-soft`, `on-accent`, `danger`, `on-danger`, `warn`, `focus` |
| Glass | A `Segmented` level picker: **Shared** (`window-backdrop`, `glass.quality`, `glass.legibility.*`, `glass.noise`, `glass.scrim`, `glass.rim.*`, `glass.specular.*`, `glass.shadow.*`, `glass.glow.*`, `glass.lens.*` with the note "used by nuk-glass, no effect yet") and **Regular / Thick / Lite / Clear / Solid** (`blur`, `tint`, `sheen`, then `rim.*`, `specular.*`, `shadow.*`, `glow.*` of that level, inherited from Shared unless overridden). The floor line of each blurred level shows above its rows: "Tint alpha 0.70 is raised to 0.77 to keep text readable (enforce)" or the `warn` equivalent |
| Layout | `radius.*`, `space.*`, `size.*`, `focus-ring.*` |
| Type | `font.*` |
| Motion | `motion.*` |
| App | the app section (6.8); hidden when the merged app section is empty |
| Check | the contrast readout (6.7) |
| Issues | diagnostics (6.9); the tab label carries the count |

Controls per `Kind` (`parse.rs:89-100` [V]):

| Kind | Control | Value written |
|---|---|---|
| `Colour` | `ColorField` (`alpha: true`); presets = the draft's colour tokens | `#rrggbb` or `#rrggbbaa` |
| `Length(min, max)`, `Float(min, max)` | `Slider` (min, max; step 0.5 for lengths, 0.01 for floats ≤ 1, 1 otherwise; `unit` "px" / ""; `value-text` with the step's decimals) + a 72 px `TextField` (`input-type: decimal`) for exact entry; Enter applies; out of range → the field's `error` "0 to 32" and nothing is set | rounded to the step's decimals |
| `Int(100, 900)` (weights) | `Slider` step 100 | integer |
| `Duration(max)` | `Slider` 0…max, step 10, unit "ms" + the number field | integer ms |
| `Bool` | `Switch` | `true` / `false` |
| `Str(max)` | `TextField` (`font.family`: max 64; empty → error) | string |
| `Enum(options)` | `Segmented` (≤ 4 options: `glass.quality`, `legibility.mode`, `window-backdrop`) | option |

Every row also has: the overridden marker, the reset button (6.5), an inline contrast chip for colour tokens that take part in a required pair (the worst pair of that token: "4.6:1", with a pass/fail icon and the words in its accessible description), and the row's diagnostic (warning icon + text) when it has one.

Filter: the search field filters the current tab's rows by key path (case-insensitive substring), in Rust.

### 6.5 Inherited vs overridden; reset

- A row is **overridden** when the draft's overlay holds its path. It shows an `accent` dot and the text "Overridden" (not colour alone), and a ghost icon button "Reset" (`Icons.reset`, label "Reset accent to the inherited value #2ee6d6").
- An **inherited** row shows "from Liquid Dark" (the nearest theme in the `extends` chain whose file sets the path, else the root built-in), or "from Shared" for a level key that comes from `glass.<group>` (normalize, `parse.rs:415-430` [V]). The control shows the inherited value.
- Setting a value equal to the inherited value is a reset (the override is removed): the overlay stays minimal (7.1).
- **Reset group** (button above the rows) removes every override of the current tab (or glass level) in one undo step.
- Changing **Extends** keeps the overrides; rows re-read their inherited values; overrides that now equal the new inherited value are dropped at the next save (7.1) and marked "same as inherited" until then.
- Accessible: the control's description says "Overridden; inherited value #2ee6d6 from Liquid Dark" or "Inherited from Liquid Dark".

### 6.6 Live preview

- While a draft is open and **Preview** is on (a `Switch` in the action row, on by default), every window that follows the selection shows the draft. Windows fixed to a theme (`attach_fixed`, the gallery's compare window) keep their theme, except one fixed to the draft's own id.
- It goes through a store **preview slot** (8.3): the selection, the persisted file and `selected()` do not change; `ThemeEvent::Previewed { id, elapsed }` is sent instead of `Applied`, so an app that persists on `Applied` never persists a draft.
- Live edits (dragging a slider, the SV area, typing hex) are coalesced: at most one compose + apply per event-loop turn (`slint::Timer::single_shot(0)`). Budget: compose + resolve + apply ≤ 4 ms p95 (Phase 2 measured 0.57–0.8 ms for apply; WP4 measures with `bench`).
- Preview ends (the selected theme comes back) when the editor closes a draft, opens another one without preview, turns Preview off, or is dropped.
- Safety: the editor restyles itself too. Ctrl+Z works whatever the colours, and the Check tab counts failing pairs in its label, so "text on page 1.2:1" is visible as "Check (5)" even when the text itself is not.

### 6.7 Contrast readout (Check tab)

- One row per pair of 4.1 (`contrast::check`), grouped Text / Glass / UI / Advisory: foreground swatch, background swatch (the typical composite), the label ("faint on fill-hover: hovered rows"), "typical 4.9:1, worst 4.6:1", the target ("needs 4.5:1"), and a badge **Pass** / **Fail** (`BannerTone`-like colours plus the word and an icon; never colour alone). Advisory rows show the ratio without a badge.
- The reference backdrops are shown at the top: "Page: bg over Mica #202020 (range #1c1c1c … #2c2c2c)". Glass rows say "over white (glass.legibility.backdrop), the worst case".
- The floor report (4.6) per blurred level.
- A failing pair lists its tokens as links: Enter jumps to the token's row on its tab (the row's control takes focus via `KitFocus`).
- Accessible: each row is one `text` element with label "faint on hovered rows: 4.6 to 1, needs 4.5 to 1, pass".

### 6.8 App tokens

- Rows come from the **merged app value of the base** (the app's registered defaults + the chain, `Built.base.app`, `mod.rs:674` [V]) plus the draft's own app overlay. Paths flatten objects up to depth 3 (`app.meter.green`).
- Control by the JSON type of the inherited value: a string that parses as a colour → `ColorField` (the app section rule of Phase 2 §5.4); number → number `TextField` (no range is known); bool → `Switch`; other string → `TextField`; arrays and deeper objects → read-only text "Edit this value in the file".
- A value of another type than the inherited one is refused at the control (the store's `overlay_app` would drop it with a warning, `parse.rs:378-411` [V]). The store's `check_app` warnings (types the app's Slint struct rejects) show on the row after the preview apply.
- No "add key": the app defines its keys. When the app registered no defaults, the tab shows only keys the theme already has.

### 6.9 Validation

- **On open:** the file's diagnostics (`store.diagnostics(id)`) show in the Issues tab and per row; a `Banner` (warn) says "This file has 3 problems. Saving rewrites it without them: unknown keys are removed and values are clamped." (F1: the draft is the sanitized overlay, so that is what a save writes.)
- **While editing:** controls cannot produce bad values (ranges, kinds), so the draft's own issues are only: name (empty, > 64 chars, taken), extends (none possible from the Select: it lists only themes that would not form a cycle and are not broken), the 256 KiB cap, and app-section type warnings. Each blocks Save with its message, except app warnings (the store falls back per key, as today).
- **Broken files** (JSON syntax, newer schema): they open read-only with the store's error ("invalid JSON: line 4 column 9") and two actions: "Open the file in its folder" (a button in the banner; the app decides how, 8.5) and "Delete" (the banner's action). The editor never rewrites a file it could not parse. A file with problems (the warn banner) has the same "Open the file in its folder" button, so the user can fix it by hand.
- **Open the file in its folder** (owner decision J6): a ghost folder icon button in the theme list's header (accessible name and tooltip "Open the file in its folder"; disabled for a built-in, "Built-in themes have no file"), an entry of the More menu when narrow, and the banner button above. It calls `KitThemeEditor.reveal-file()`; the model raises `EditorEvent::Reveal(absolute path)`; the app shows the file (8.5).

### 6.10 Undo, redo, save shortcut

- Ctrl+Z undo, Ctrl+Y and Ctrl+Shift+Z redo, Ctrl+S save: `KeyBinding`s in the editor's root `FocusScope` (F16). While a text field has the focus, Ctrl+Z and Ctrl+Y are the field's (F15); Ctrl+S still saves (the field does not use it [U], TE4). The editor's Ctrl+Z is found before `KitRoot`'s toast Undo because it is deeper in the tree.
- Undo covers token edits, resets, reset-group, name, mode and extends. Not file operations (duplicate, rename on disk, delete); `Revert` reloads the file and clears both stacks.
- Granularity: a pointer gesture is one step (live edits, then the `committed` value); key steps on the same path within 600 ms merge into one step; a typed value is one step. Limit 200 steps.
- Save keeps the stacks (an undo after a save makes the draft dirty again).
- **Unsaved dialog:** opening another theme, `request_close()`, or Duplicate while dirty shows a kit `Dialog` "Save changes to Ocean?" with primary "Save", Cancel, and a ghost "Discard changes" button in the body.

### 6.11 Keyboard and accessibility

| Part | Focus and keys | Role, name, state |
|---|---|---|
| Theme list | one Tab stop (the open row); Up/Down move, Home/End, Enter opens; Delete key → the Delete dialog for a user theme | `list` "Themes"; rows `list-item`, label "Ocean, user theme, 2 warnings, selected", `item-selected` = open, `item-index` / `item-count` |
| Duplicate, Delete, Revert, Save, Undo, Redo, Use this theme | kit `Button`s, Tab stops | descriptions with the shortcut ("Save (Ctrl+S)"); disabled ones say why |
| Name | `TextField`, label "Theme name", error text as description | |
| Mode, Extends | `Segmented` "Mode"; `Select` "Extends" | |
| Preview | `Switch` "Live preview" | |
| Tabs | kit `Tabs` "Token groups" (roving, arrows) | `tab-list` / `tab` |
| Filter | `TextField` "Filter tokens", `clear-on-escape` | |
| Rows | each row's control is a Tab stop, then its Reset button (only when overridden) | the control's label is the token path ("accent"); description = inherited/overridden text + the contrast summary + the row's diagnostic |
| Read-only rows (built-ins) | not Tab stops; the row is a `text` element "accent: #2ee6d6" so a screen reader's reading mode finds them | |
| Check tab | rows are text; failing rows' token links are Buttons | 6.7 |
| Unsaved and Delete dialogs | kit `Dialog` (trap, Escape, focus return) | |
| Announcements | "Saved Ocean", "Reset accent", "Undo: accent", "Duplicated as Ocean copy" through a hidden `text` with `accessible-live-region: polite` (gap A3 of Phase 3 applies) | |

Focus rings, focus-visible and disabled follow Phase 3 §4.4 and §4.9. Strings are `@tr`.

### 6.12 States the gallery shoots

`default` (Liquid Dark open, read-only), `user` (a user theme with two overrides), `glass` (Glass tab, Regular, floor line), `layout`, `type`, `motion`, `app`, `check` (with one failing pair), `colour-open` (the ColorField panel on `accent`), `dirty` (unsaved, Undo enabled), `issues` (a file with warnings: banner and Issues tab), `unsaved-dialog`, `delete-dialog`, `external` (file changed on disk while dirty: banner), `narrow` (width 600).

---

## 7. Saving

### 7.1 Minimal JSON

- The draft holds a **sparse overlay**: `kit` paths and `app` paths that the user set, plus `name`, `mode`, `extends`. It is never the merged theme, so the file holds only overrides by construction.
- Before writing, every override is compared with its inherited value (the base's merged kit, normalized, without that override); an equal one is dropped. Level keys compare against the normalized level (so `levels.thick.rim.inner` equal to `glass.rim.inner` is dropped).
- **Format** (`edit::write_theme`, a hand-written writer; it does not rely on `Map` order, F19):
  - top-level keys in this order: `$schema` (`"./schema.json"`), `schema-version` (1), `name`, `mode`, `extends` (always written, as a full id `builtin:liquid-dark` / `user:ocean`), `kit` (omitted when empty), `app` (omitted when empty);
  - `kit` keys in the order of `LEAVES` (colours first, then radius, space, size, font, motion, focus-ring, window-backdrop, glass with levels in the order regular, thick, lite, clear, solid); `app` keys sorted by byte order;
  - 2-space indent, one key per line, objects nested, `": "` separator, LF line ends, a final newline, UTF-8 without BOM;
  - colours lowercase `#rrggbb`, or `#rrggbbaa` when alpha < 255; integers without a fraction; floats rounded to the control's step (at most 3 decimals) and printed shortest (`0.05`, `1.5`).
- Example (a duplicate of Liquid Dark with three overrides):

  ```json
  {
    "$schema": "./schema.json",
    "schema-version": 1,
    "name": "Ocean",
    "mode": "dark",
    "extends": "builtin:liquid-dark",
    "kit": {
      "accent": "#3aa0ff",
      "focus": "#3aa0ff",
      "glass": {
        "levels": {
          "regular": {
            "tint": "#0d1a2acc"
          }
        }
      }
    },
    "app": {
      "stripe-a": "#203040"
    }
  }
  ```
- Writing the same draft twice gives the same bytes (test E3), so saving an unchanged draft changes nothing on disk (the editor skips the write when the bytes equal the file's).

### 7.2 Atomic write

1. Format; refuse if > 256 KiB (`EditError::TooBig`, F6).
2. Write `<stem>.json.tmp` in the theme folder (not a theme path, F4), flush, close.
3. `std::fs::rename` over `<stem>.json` (replaces, as `write_persisted_at`, F5). A sharing violation (the file open in another program with a lock) is retried once after 100 ms; then the temp file is removed and the error shown ("The file is in use by another program. Try again.").
4. A stale `<stem>.json.tmp` from a crash is removed before step 2.

The editor writes only inside `store.user_dir()`, only `<stem>.json` names it built (7.4); `stem` never contains a path separator.

### 7.3 Interplay with `theme-watch`

| Concern | Design |
|---|---|
| No wait, no flicker on Save | **Write-through:** right after the rename the editor hands the store the exact text it wrote (`UserFile::new(stem, Some(path), Ok(text))`, a `Delta` upsert). The store re-composes now and, if the theme is selected or previewed, applies once. |
| No reload loop | **Echo suppression** in `apply_user_files` (8.3): an upsert whose `(path, hash)` equals the store's current source is dropped; a batch left empty (no upserts, no removals) returns **without any event**. The watcher's batch for the editor's own write arrives 150 ms later with the same bytes (F2), so it changes nothing and emits nothing. |
| Stale echo (two saves in 150 ms) | The store keeps the last 4 hashes it was given by write-through per stem (the *ring*); a watcher upsert whose hash is one of those but not the newest is dropped as stale. The watcher reads at flush time, so its last batch carries the newest bytes. **The ring is cleared** (for that stem) when a watcher upsert **carries the newest remembered hash** (the echo of the last write: after it nothing older can follow from the watcher), and when any other watcher upsert or a removal for the stem is accepted. Older bytes that arrive after that are somebody else's write (Notepad's undo, `git checkout`, a sync tool) and are taken: a ring that outlived the newest echo dropped them for good (audit; tests E9 and `the_ring_is_kept_until_the_newest_echo_has_come`). |
| The editor never writes because of an event | The editor only writes on Save, Duplicate, Rename, Delete. It reacts to `ListChanged` by refreshing the list and, for the open draft, comparing hashes (next row), and by reading the base of the open draft again when a theme in its `extends` chain changed. |
| External change of the open file | The store's source hash for the stem ≠ the hash the editor loaded or saved. Draft clean → reload it silently (announce "Ocean was changed on disk and reloaded"). Draft dirty → a `Banner` (warn) "Ocean changed on disk." with actions "Reload" (discard my changes) and "Keep mine" (the next Save overwrites). External deletion → banner "Ocean was deleted on disk." with "Save again" / "Close". |
| **Save never overwrites a file it has not seen** | The watcher may be late, or `theme-watch` off. Before it writes, Save reads the file and hashes it: when the hash is not the one the draft was loaded from or last wrote (and the text is not what Save would write anyway), nothing is written, `EditError::ChangedOnDisk` is returned and the same state as above is set (`ExternalState::ChangedWhileDirty`, the "changed on disk" banner, one `ExternalChange` event). While it is set, `can_save` is false (`save_blocked` says why) and a save is refused, until the user picks **Keep mine** (which reads the file as it is now, so the next Save is a decision about exactly that file) or **Reload**. The rename path checks the old file the same way, before anything is written. A file that is gone is not a conflict: Save recreates it. (audit; tests `a_save_does_not_overwrite_an_outside_edit_the_watcher_has_not_delivered`, E10) |
| Without `theme-watch` | Write-through alone keeps the store right; external changes are not seen until `reload()`. |
| Preview vs a store re-apply | The preview slot is part of `apply_all`, so a watcher re-apply of the selected theme while previewing applies the preview again (no flash back). |

### 7.4 Names and file names

| Rule | Value |
|---|---|
| Display name | 1–64 characters (`parse.rs:506-516` [V]); trimmed; unique among all listed themes, case-insensitive, built-ins included ("A theme named Ocean exists"). The store itself still lists duplicates that users drop in. |
| Stem from name (`edit::slug`) | Lowercase; ASCII letters and digits kept; every other run of characters → one `-`; trimmed of `-`; at most 48 characters; empty → `theme`. Reserved: `schema` and the Windows device names `con`, `prn`, `aux`, `nul`, `com1`–`com9`, `lpt1`–`lpt9` get `-theme` appended. |
| Collision (`edit::unique_stem`) | If `<stem>.json` exists (any case) or the store knows `user:<stem>`: `<stem>-2`, `-3`, … `-99`; then `EditError::NameTaken`. |
| Ids | `user:<stem>` (lowercased by `ThemeId::user`, `mod.rs:67-70` [V]). A user file never shadows a built-in (separate namespace). |
| 64-file cap | Duplicate counts the folder's theme files (`files::is_theme_path`) and refuses at 64: "The theme folder holds 64 themes, the most this app reads. Delete one first." (The watcher would otherwise ignore the 65th silently, F6.) |
| 256 KiB cap | 7.2 step 1. |

### 7.5 Duplicate, rename, delete, and the persisted selection

All three are **one store batch** each (`write_through` with an optional rename pair), so the store never sees a half state.

- **Duplicate:** write the new file (7.2), write-through an upsert. Never changes the selection.
- **Rename** (at Save, when the name's slug differs from the stem): read every dependant and compute its new text first (a file that cannot be read stops the save before the first byte is written); then write `<new>.json`; rewrite `extends` in every user theme that names `user:<old>` (each atomic; those files are minimal already, so only that key changes); delete `<old>.json`. **All or nothing on disk:** when a write or the delete fails (a read-only or locked file), the dependants already rewritten are put back, `<new>.json` is removed, nothing is handed to the store, the draft keeps its name and stays dirty, and the error is shown (no orphan file, the store and the draft agree with the folder; audit). On success, one batch `{ upserts: new + dependants, removed: [old], rename: (user:old, user:new) }`. The store then, before its "selected theme gone" check: if `selected == user:old` → `selected = user:new` and the persisted file is rewritten (only if it held `user:old`); fixed windows wanting `user:old` now want `user:new`. No `Fallback` is sent. Undo does not reverse a rename on disk (the name edit itself is undoable before saving).
- **Delete:** if the theme is selected, first `select(extends)` (the base; persisted), then delete the file, then close the draft and write-through a removal. No `Fallback` event. When the file cannot be removed (another program holds it), nothing has changed for the user: the selection is put back (`select` of the theme again), the draft stays open, the error is shown (audit). Themes extending it become Broken (the dialog said so). Built-ins: refused.
- **The editor's own selections** (`select(extends)` of a Delete, "Use this theme") are not somebody else's: the `Applied` they cause does not turn Live preview off. The store clears its preview slot for an explicit selection, and the editor pushes the draft again when the switch is on (audit).
- **Persisted selection:** unchanged mechanism (`%APPDATA%\<app-id>\nuk\theme.json`, written on explicit `select` only, `files.rs:215-233` [V]). Preview never writes it; "Use this theme" does (it is `select`).

---

## 8. Rust API

### 8.1 `nuk::theme::contrast` (always compiled; WP1)

```rust
pub fn relative_luminance(c: Rgba) -> f32;                       // alpha ignored
pub fn ratio(a: Rgba, b: Rgba) -> f32;                           // of two opaque colours, ≥ 1
pub fn over(top: Rgba, under: Rgba) -> Rgba;                     // 8-bit source-over, rounded, opaque result
pub fn min_alpha(tint: Rgba, backdrop: Rgba, fg: Rgba, target: f32) -> Option<u8>;   // the FIRST α that passes one pair: not a floor (4.6)
pub fn glass_floor(tint: Rgba, backdrop: Rgba, fg: &[(Rgba, f32)]) -> Option<u8>;      // the floor of 4.6: lowest α from which every higher α passes all
pub const MICA_DARK: [Rgba; 3];  pub const MICA_LIGHT: [Rgba; 3];   // typical first (4.1)
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum PairKind { Text, Ui, Advisory }
#[derive(Clone, Debug, PartialEq)]
pub struct PairResult {
    pub id: &'static str, pub label: &'static str, pub tokens: &'static [&'static str],   // the kit paths involved
    pub kind: PairKind, pub target: f32,
    pub fg: Rgba, pub bg: Rgba,                                   // typical composites, for swatches
    pub typical: f32, pub worst: f32, pub pass: bool,
}
pub fn check(kit: &KitTokens, mode: Mode) -> Vec<PairResult>;   // the table of 4.1, in its order; the theme at its own `glass.quality` (`off` has no backdrop: judged as `none`)
```

The pair table is data (`const PAIRS: &[PairSpec]` with small `Fg` / `Bg` enums: token, token over page, token over track, fill at α 0.9, level tint over the backdrop), so the editor, test C3 and the docs list the same pairs.

### 8.2 `nuk::theme::edit` (feature `theme-edit`; WP3)

```rust
pub struct ThemeEditor { /* Rc<RefCell<EditorInner>>; UI thread only, !Send; Clone = another handle */ }

#[derive(Clone, Debug, PartialEq)] pub enum EditValue { Colour(Rgba), Number(f64), Bool(bool), Text(String), Json(serde_json::Value) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum EditPhase { Live, Commit }
#[derive(Clone, Debug, PartialEq)] pub enum MetaEdit { Name(String), Mode(Mode), Extends(ThemeId) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum View { Colours, Glass(GlassView), Layout, Type, Motion, App }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum GlassView { Shared, Regular, Thick, Lite, Clear, Solid }

#[derive(Clone, Debug, PartialEq)]
pub struct TokenRow {
    pub path: String, pub label: String, pub heading: String,  // "kit.accent", "accent", "Accent and state"
    pub kind: RowKind, pub value: EditValue,                   // effective value of the draft
    pub min: f64, pub max: f64, pub step: f64, pub unit: &'static str, pub options: Vec<String>,
    pub overridden: bool, pub inherited: EditValue, pub inherited_from: String,
    pub editable: bool, pub issue: Option<String>, pub contrast: Option<(f32, bool)>,
}
pub enum RowKind { Colour, Number, Bool, Text, Choice, ReadOnly }

#[derive(Clone, Debug, PartialEq)]
pub struct EditorState {
    pub open: Option<ThemeId>, pub name: String, pub mode: Mode, pub extends: Option<ThemeId>,
    pub editable: bool, pub dirty: bool, pub can_undo: bool, pub can_redo: bool, pub can_save: bool,
    pub save_blocked: Option<String>, pub preview: bool, pub external: ExternalState, pub overrides: usize,
}
pub enum ExternalState { None, ChangedWhileDirty, Deleted }
pub enum EditorEvent { Opened(ThemeId), Saved { id: ThemeId, bytes: usize }, Duplicated(ThemeId), Renamed { from: ThemeId, to: ThemeId },
                       Deleted(ThemeId), ExternalChange(ThemeId), Reloaded(ThemeId),
                       Reveal(PathBuf) /* the ABSOLUTE path of the open user theme's file; see 8.5 */ }
pub enum EditError { NoUserDir, ReadOnly, Unknown(ThemeId), Broken(ThemeId), NotATheme(String /* path */), BadValue { path: String, message: String },
                     NameInvalid(String), NameTaken(String), FolderFull, TooBig(usize), Io(String), Busy,
                     ChangedOnDisk /* the file is not the one the draft was loaded from: Keep mine or Reload first (7.3) */ }

impl ThemeEditor {
    pub fn new(store: &ThemeStore) -> Result<ThemeEditor, EditError>;        // NoUserDir without UserDir::AppData/Custom
    /// Thin generic: boxes a weak handle; several windows may be attached (the gallery's compare window).
    pub fn attach<T: EditorTarget + slint::ComponentHandle + 'static>(&self, ui: &T);
    pub fn open(&self, id: &ThemeId) -> Result<(), EditError>;
    pub fn duplicate(&self, id: &ThemeId) -> Result<ThemeId, EditError>;    // writes, opens the copy
    pub fn delete(&self, id: &ThemeId) -> Result<(), EditError>;
    pub fn use_theme(&self) -> Result<(), SelectError>;
    pub fn set(&self, path: &str, value: EditValue, phase: EditPhase) -> Result<(), EditError>;   // "kit.accent", "app.stripe-a"
    pub fn reset(&self, path: &str) -> Result<(), EditError>;
    pub fn reset_view(&self, view: View);
    pub fn set_meta(&self, m: MetaEdit) -> Result<(), EditError>;
    pub fn undo(&self) -> bool;  pub fn redo(&self) -> bool;
    pub fn save(&self) -> Result<(), EditError>;                            // includes the rename of 7.5
    pub fn revert(&self) -> Result<(), EditError>;
    pub fn keep_mine(&self);                                                // answer to ChangedWhileDirty
    pub fn set_preview(&self, on: bool);
    pub fn request_close(&self, done: impl FnOnce(bool /* closed */) + 'static);   // shows the Unsaved dialog when dirty
    pub fn close(&self);                                                    // ends the preview, drops the draft (no question)
    pub fn rows(&self, view: View, filter: &str) -> Vec<TokenRow>;
    pub fn contrast(&self) -> Vec<contrast::PairResult>;
    pub fn issues(&self) -> Vec<Diagnostic>;
    pub fn state(&self) -> EditorState;
    pub fn draft_json(&self) -> Option<String>;                              // exactly what save writes
    pub fn on_event(&self, f: impl FnMut(&EditorEvent) + 'static);
    pub fn reveal(&self);                                                   // raises EditorEvent::Reveal(absolute file path); nothing for a built-in (8.5)
}

// Pure helpers (unit-tested without a store):
pub fn slug(name: &str) -> String;
pub fn unique_stem(dir: &Path, slug: &str, known: &dyn Fn(&str) -> bool) -> Result<String, EditError>;
pub fn write_theme(doc: &ThemeDoc) -> String;                   // 7.1
pub fn minimal(overlay: &Map<String, Value>, base_merged: &Value) -> Map<String, Value>;
pub struct ThemeDoc { pub name: String, pub mode: Mode, pub extends: ThemeId, pub kit: Map<String, Value>, pub app: Map<String, Value> }

/// Implemented by `theme_editor_glue!` for the window type.
pub trait EditorTarget {
    fn editor_set(&self, part: EditorPart, v: &serde_json::Value);   // Themes, Rows, Pairs, Issues: arrays; State: object
    fn editor_wire(&self, a: std::rc::Rc<dyn EditorActions>);
}
pub enum EditorPart { Themes, Rows, Pairs, Issues, State, ExtendsOptions }
pub trait EditorActions {                                            // one method per KitThemeEditor callback (8.4)
    fn open(&self, id: &str); fn duplicate(&self, id: &str); fn delete(&self, id: &str); fn use_theme(&self);
    fn set_colour(&self, path: &str, c: slint::Color, commit: bool); fn set_number(&self, path: &str, v: f64, commit: bool);
    fn set_flag(&self, path: &str, v: bool); fn set_text(&self, path: &str, v: &str); fn set_choice(&self, path: &str, v: &str);
    fn reset(&self, path: &str); fn reset_view(&self); fn set_name(&self, v: &str); fn set_mode(&self, dark: bool); fn set_extends(&self, id: &str);
    fn undo(&self); fn redo(&self); fn save(&self); fn revert(&self); fn keep_mine(&self); fn set_preview(&self, on: bool);
    fn view_changed(&self, tab: &str, level: &str, filter: &str); fn jump(&self, path: &str);
    fn dialog_answer(&self, answer: &str /* "save" | "discard" | "cancel" | "delete" */);
    fn reveal_file(&self);                                                // "Open the file in its folder" (8.5)
}
```

- Rows travel as JSON values and are deserialized into the generated `KitEditorRow` (`@rust-attr(derive(Deserialize))`, F17) by the macro. The macro keeps one `VecModel` per list and updates it **in place** (`as_any` downcast, `set_row_data` only where `!=`, F18); it replaces the model only when the length changes (another tab, level or filter). So a focused control survives an edit (C3; probe TE7).
- Internals: the draft is `Draft { id, file, loaded_hash, doc: ThemeDoc, base: BaseView }`; the effective kit = `normalize(merge(base.kit_merged, doc.kit))` via `parse::compose` with a `Header` built from the draft (no text parse); inherited values and `inherited_from` come from the chain's sanitized overlays, which the store already holds (`Source.parsed`).

### 8.3 Store hooks (`theme/mod.rs`; WP3)

```rust
// public, additive
#[non_exhaustive] pub enum ThemeEvent { ListChanged, Applied { .. }, Fallback { .. },
    /// A draft is shown instead of the selection (theme editor preview). Not a selection: never persist on it.
    Previewed { id: ThemeId, elapsed: Duration } }

// crate-private, used by edit.rs
pub(crate) struct BaseView { pub kit_merged: Value, pub app: Value, pub depth: usize, pub root: String, pub chain: Vec<(ThemeId, String /* name */)> }
impl ThemeStore {
    pub(crate) fn base_view(&self, id: &ThemeId) -> Result<BaseView, String>;
    pub(crate) fn source_hash(&self, stem: &str) -> Option<u64>;
    pub(crate) fn add_listener(&self, f: impl FnMut(&ThemeEvent) + 'static) -> Listener;  // `on_changed`, taken off again with `remove_listener` (the editor's drop)
    pub(crate) fn remove_listener(&self, l: &Listener);
    pub(crate) fn set_preview(&self, p: Option<Preview>) -> Result<(), ApplyError>;   // applies at once; None re-applies the selection
    pub(crate) fn write_through(&self, upserts: Vec<UserFile>, removed: Vec<String>, rename: Option<(ThemeId, ThemeId)>);
}
pub(crate) struct Preview { pub id: ThemeId, pub kit: KitTokens, pub app: Value, pub mode: Mode, pub root: String }
```

- `apply_all` uses `preview` (when set) for windows that follow the selection and for windows fixed to `preview.id`; `resolved()` reports what was applied; `switch_to` sends `Previewed` instead of `Applied` while a preview is set and the call is not an explicit `select`.
- `select()` during a preview: commits the selection as today and clears the preview. The editor's own selections ("Use this theme", the base selected by Delete) mark themselves (`ending`), so the editor does not take the `Applied` for somebody else's selection, and push the draft again when Live preview is on.
- Echo suppression and the stale-hash ring (7.3) live in `apply_user_files`; `write_through` records the hash and calls the same path.
- The gallery's `match` on `ThemeEvent` gets a `_ => {}` arm (WP3 edits that one line of `gallery/src/app.rs`).

### 8.4 Slint contract (`theme-editor.slint`, written as a stub by WP1, built by WP4)

```slint
export struct KitEditorTheme { id: string, name: string, builtin: bool, status: string, broken: bool, open: bool, selected: bool, dirty: bool }
export struct KitEditorRow {
    path: string, label: string, heading: string, kind: string /* colour | number | bool | text | choice | read-only */,
    colour: color, number: float, flag: bool, text: string, choices: [string], choice: string,
    minimum: float, maximum: float, step: float, unit: string,
    overridden: bool, inherited-text: string, editable: bool, issue: string, contrast-text: string, contrast-fail: bool,
}
export struct KitEditorPair { id: string, group: string, label: string, fg: color, bg: color, typical: string, worst: string, target: string, kind: string, pass: bool, tokens: [string] }
export struct KitEditorIssue { severity: string, path: string, message: string }
export struct KitEditorState { open: string, name: string, dark: bool, extends: string, editable: bool, dirty: bool, can-undo: bool, can-redo: bool,
                               can-save: bool, save-blocked: string, preview: bool, external: string, overrides: int, banner: string, banner-tone: string,
                               dialog: string /* "" | "unsaved" | "delete" */, dialog-text: string, announce: string, announce-seq: int, floor-text: string,
                               fails: int, has-app: bool,                      // added by WP4 (Slint cannot count a model)
                               has-file: bool, banner-file: bool }             // added for J6: the open theme has a file; the banner is about it
export global KitThemeEditor {
    in property <[KitEditorTheme]> themes;  in property <[KitEditorRow]> rows;  in property <[KitEditorPair]> pairs;
    in property <[KitEditorIssue]> issues;  in property <KitEditorState> state;  in property <[SelectOption]> extends-options;
    in property <[color]> presets;
    in-out property <string> tab: "colours";  in-out property <string> level: "shared";  in-out property <string> filter;
    callback open(string); callback duplicate(string); callback delete(string); callback use-theme();
    callback set-colour(string, color, bool); callback set-number(string, float, bool); callback set-flag(string, bool);
    callback set-text(string, string); callback set-choice(string, string); callback reset(string); callback reset-view();
    callback set-name(string); callback set-mode(bool); callback set-extends(string);
    callback undo(); callback redo(); callback save(); callback revert(); callback keep-mine(); callback set-preview(bool);
    callback view-changed(); callback jump(string); callback dialog-answer(string);
    callback reveal-file();                                                   // "Open the file in its folder" (J6, 8.5)
}
export component ThemeEditor inherits Rectangle { in property <length> narrow-below: 760px; }
```

`[string]` and `[color]` fields inside a struct used in a model deserialize through serde as arrays [U, WP1 stub compiles them; WP4 probe TE2 reads them]. `SelectOption` comes from `select.slint` (an import of the composite).

### 8.5 Open the file in its folder (owner decision J6)

`nuk` must not depend on `nuk-shell` (the dependency goes the other way), so the editor never opens Explorer. The Slint component calls `KitThemeEditor.reveal-file()`, the glue calls `EditorActions::reveal_file`, and the edit model (`ThemeEditor::reveal`) raises `EditorEvent::Reveal(path)` with the **absolute** path of the open theme's file (a relative `UserDir::Custom` folder is made absolute with `std::path::absolute`; the file need not exist). A theme without a file (a built-in, or nothing open) raises nothing; the UI also disables the action (`state.has-file`). Broken files and files with problems have a file and raise it.

The app shows the file; on Windows:

```rust
editor.on_event(|ev| {
    if let nuk::theme::edit::EditorEvent::Reveal(path) = ev {
        let _ = nuk_shell::dialogs::reveal_in_explorer(path);   // absolute paths only, no `"` in the path
    }
});
```

The gallery does this in `gallery/src/demo/theme_editor.rs`, except in a quiet or test-control run: Explorer takes the foreground, so it logs `reveal-requested` (field `path`) and sets the status line instead. `demo-cmd theme-editor ui-reveal` presses the action; `shots-p4-editor.ps1` asserts the log line (the absolute path of the file; none for a built-in).

---

## 9. Load only what you use

| Part | Cost for an app that does not use it | How |
|---|---|---|
| `ui/color-field.slint`, `ui/theme-editor.slint` | 0 bytes when not imported, also when imported and not instantiated | F10 (measured in Phase 3) |
| `nuk::theme::edit` | not compiled | feature `theme-edit = ["theme-files"]` in `crates/nuk/Cargo.toml`, off by default; no new dependency |
| `theme_editor_glue!` | nothing (a macro) | expands only where called; it names `KitThemeEditor`, which exists only if the app imports the file |
| `nuk::color`, `color_glue!` | the functions are dropped by the linker when unused (release: thin LTO, `codegen-units = 1`, `/OPT:REF`) | always compiled; a few small functions, no dependency |
| `nuk::theme::contrast` | needed by the resolver's floor | always compiled; about 200 lines |
| Store hooks (preview slot, echo suppression, write-through, rename) | a few branches in `apply_user_files` / `apply_all` | always compiled (echo suppression helps any editor that saves unchanged bytes); `write_through` is `pub(crate)` and only reached from `edit` |

**A feature, not a crate:** the edit model needs the store's private parts (sanitized overlays, the compose step, the preview slot, write-through); a separate crate would make them public API. The feature keeps them `pub(crate)` and costs nothing when off (DESIGN §3a rule 1: features for light toggles, crates for heavy dependencies; this adds no dependency).

WP4 measures, as Phase 3 WP6 did: release exe of a one-Button app (`size-a`) vs the same app with `nuk/theme-edit` on and `theme-editor.slint` imported but not instantiated (expected: equal bytes), vs instantiated (recorded).

---

## 10. Tests

### 10.1 Rust unit tests (headless, `cargo test -p nuk`, `--features theme-edit` where marked)

| Id | Owner | Proves |
|---|---|---|
| C1 | WP1 | `ratio(#fff, #000) = 21`; `#777777` on white 4.48; `over` rounding; `min_alpha` gives dark 195 and light 202 for the shipped regular tints (liquid-glass §4.1) |
| C2 | WP1 | Floor: a theme with `levels.regular.tint` α 0.5 and `enforce` resolves to α ≥ the floor and `legibility[0].raised`; with `warn` it stays 0.5 and reports; the built-ins resolve unchanged |
| C3 | WP1 | `builtins_meet_contrast_floors`: `contrast::check` on both built-ins: every Text and UI pair passes, and the numbers equal the 4.4 table within 0.01 (locks the proposal) |
| C4 | WP1 | `tokens_slint_literal_is_current` (4.8) |
| C5 | WP1 | The final values of 4.3 are in both files (one assert per changed token), `glass.levels.lite.rim.outer` per theme; the existing `schema_matches_leaves` and `builtins_complete_and_clean` still pass |
| K1 | WP2 | `parse_hex`: the 4 forms, `#` optional, case, whitespace, alpha forms refused without `allow_alpha`, `#12`, `red`, `#gggggg` refused; `to_hex` round trip; OBS ABGR round trip |
| E1 | WP3 | `slug`: spaces, punctuation, unicode → `-`, trim, 48-char cap, empty → `theme`, `con` → `con-theme`, `schema` → `schema-theme` |
| E2 | WP3 | `unique_stem`: an existing `ocean.json` (any case) → `ocean-2`; a known store id; `-99` exhausted → `NameTaken` |
| E3 | WP3 | `write_theme`: key order (top level, `LEAVES` order, sorted `app`), 2-space pretty, LF, final newline, `#rrggbb` vs `#rrggbbaa`, numbers; `parse_header(write_theme(doc))` gives the same overlay with zero issues; writing twice gives identical bytes |
| E4 | WP3 | `minimal`: an override equal to the inherited value is dropped; a level key equal to its `glass.<group>` value is dropped; an extends change drops the overrides that now match |
| E5 | WP3 | Atomic write: the temp file is gone afterwards; when the rename fails (the target is a directory) the old file is untouched and the temp file removed; > 256 KiB → `TooBig` |
| E6 | WP3 | Duplicate a built-in → the file is `{$schema, schema-version, name "Liquid Dark copy", mode, extends}` only; duplicate a user theme → same overrides; the folder at 64 theme files → `FolderFull` |
| E7 | WP3 | Undo/redo: Live then Commit = one step; key steps on one path within 600 ms = one step; reset and reset-view undo; redo cleared by a new edit; limit 200 |
| E8 | WP3 | Save write-through: `store.kit()` of the selected edited theme changes before `save` returns; then the watcher's identical batch (a `start_with_sink` channel on a temp dir, the `watch_real_fs` pattern) produces **no** `ListChanged`, no `Applied`, no second compose (count events and the cache generation) |
| E9 | WP3 | Stale echo: save A, save B, deliver A then B → the store ends on B, A applied 0 times; then A's bytes from outside → the store takes them (the ring ends with the newest echo, 7.3) |
| E10 | WP3 | External change: clean draft → `Reloaded`; dirty → `ExternalChange`, draft kept, **`can_save` off and `save()` refused (`ChangedOnDisk`, file untouched)**; `keep_mine` + save overwrites; external delete → `ExternalState::Deleted` |
| E11 | WP3 | Preview: `set_preview(on)` → `Previewed` events, `selected()` unchanged, persisted file untouched, a fixed window untouched; `close()` → `Applied` of the selection; `select()` during preview clears it |
| E12 | WP3 | Rename of the selected theme: new file, old file gone, a dependant's `extends` rewritten, `selected()` = new id, persisted file = new id, **no** `Fallback` event |
| E13 | WP3 | Delete of the selected theme: the base is selected first, the file is gone, no `Fallback`; a built-in → `ReadOnly` |
| E14 | WP3 | App section: colour, number, bool edits; a type change refused; `check_app` warnings reach `issues()` after a preview apply (mock target, `mock.rs`) |
| E15 | WP3 | `rows()`: every `LEAVES` path appears once over all views (levels expanded); `inherited_from` names the nearest file in a 3-deep chain; read-only rows for built-ins |
| E16 | WP3 | A file with warnings opens with them in `issues()`; saving it writes the sanitized form; a broken file opens read-only and `save` refuses |

### 10.2 Slint probes (`nuk-tests`, `cargo test -p nuk-tests --test slint`)

Harness and helpers as Phase 3 (`key`, `chord`, `type_text`, `click_at`, `mock_drag`, `settle`, `advance`, `find`, `find_role`). `tests/Cargo.toml` enables `nuk/theme-edit`.

| Id | Owner | Checks |
|---|---|---|
| P1, G1, G2 | WP1 | P1 with the new literal; G1/G2 read the final values of 4.3 (dark `dim`, `faint`, `line-strong`; light `accent`, `on-accent`, `danger`, `lite` rim outer) |
| CF1 | WP2 | Trigger: role button, label "Accent: #2ee6d6", `expandable`, Enter opens, `expanded` true, panel found by label |
| CF2 | WP2 | Hex: typing `#ff8800` → `edited(#ff8800)` live; Enter → `committed`, closed, focus on the trigger; `zz` → error description, nothing committed; probe wired with `color_glue!` |
| CF3 | WP2 | Without `wire_color()`: a typed hex shows the error; presets and the SV keys still work |
| CF4 | WP2 | SV area: Right ×3 → saturation +3 %, Shift+Up → brightness +10 %, each key one `committed`; `accessible-value` text |
| CF5 | WP2 | Hue and alpha sliders: roles, values, Home/End; the alpha slider is absent with `alpha: false` |
| CF6 | WP2 | `mock_drag` on the SV area changes the colour; `committed` once on release |
| CF7 | WP2 | Presets: a click sets the value and commits; "Was" restores the opening value |
| CF8 | WP2 | Escape closes without committing a pending typed text; focus back on the trigger; disabled: not focusable |
| TE1 | WP4 | List: role list, row labels with status; built-in open → no editable controls, Duplicate button present; read-only rows are text with "accent: #…" labels |
| TE2 | WP4 | Rows by kind: a colour row holds a ColorField, a length row a Slider and a number field, a bool row a Switch, an enum row a Segmented; `choices` arrive |
| TE3 | WP4 | Reset button only on overridden rows; its label; the control's description ("Inherited from Liquid Dark") |
| TE4 | WP4 | Ctrl+S → `save`; Ctrl+Z / Ctrl+Y → `undo` / `redo`; with focus in the name field Ctrl+Z does not reach `undo` and Ctrl+S still saves |
| TE5 | WP4 | Check tab: rows are text with "pass"/"fail" in the label; a failing row's token link → `jump(path)`; the tab label shows the fail count |
| TE6 | WP4 | Tab order: list → Duplicate → Delete → name → mode → extends → preview → actions → tabs → filter → first row control |
| TE7 | WP4 | A focused Slider row keeps focus after its model row changes (in-place update), and after a sibling row changes |
| TE8 | WP4 | Unsaved dialog: opening another theme while dirty shows the Dialog; Discard / Save / Cancel answers reach `dialog-answer` |
| TE9 | WP4 | Narrow layout below 760 px: the list is a Select labelled "Theme"; the More menu has Duplicate, Rename, Delete |
| TE10 | WP4 | End to end on a temp folder (`UserDir::Custom`): duplicate Liquid Dark, set accent through the ColorField hex, save; the file text equals the expected minimal JSON; the probe window's `Theme.t.accent` changed during preview |
| TE11 | J6 | "Open the file in its folder": for a built-in the list's button is disabled and a callback raises nothing; for a user theme it raises `Reveal` once with the absolute path of the file; the narrow More menu has the entry and raises it; a file with problems and a broken file show the action in their banner |

### 10.3 Gallery (quiet mode, `--control stdin`, under `run-watched.ps1`)

- **Pages:** `color-field` (states `default` (skins matrix: rest, hover, pressed, focus-visible, open, disabled, with and without alpha), `open`, `open-alpha`, `bad-hex`) and `theme-editor` (the states of 6.12). Registered in `pages.rs` (26 rows; the count test updated).
- **Commands** go through the existing `demo-cmd <page> …` (no new control-channel command): `demo-cmd theme-editor open <id> | dup <id> | set <path> <value> | live <path> <value> | reset <path> | undo | redo | save | revert | rename <name…> | delete <id> | use | preview on|off | tab <tab> | level <level> | state | contrast | file | bench <n>`. `state` returns `{open, dirty, overrides, issues, fails, can_undo, hash}`; `file` returns the saved text; `bench n` does n live edits of `kit.accent` and returns compose+apply p50/p95. The demo reports store and editor events as demo events (`applied`, `previewed`, `list-changed`, `fallback`, `saved`, `external-change`, `reloaded`, `renamed`, `deleted`).
- Scripts start the gallery with `--compare --size 880,700 --themes-dir <scratch>` (a fresh `%TEMP%\nuk-gallery-checks\themes-p4`), so every `shot` writes the dark main window and the light compare window.
- **Objective checks:**
  - `shots-p4-themes.ps1` (WP1): every Phase 3 page state in both themes again (`check-phase3.ps1` rows), plus `pixel` on the page background → recorded; it must match `bg` over the Mica fallback within ±3 LSB (if not, WP1 updates `MICA_*` and re-runs C3, R1); `profile` across the light Segmented track edge and a light Card edge: a step ≥ 12 LSB; across the dark ones: no hairline step.
  - `shots-p4-color.ps1` (WP2): the color-field states; `demo-cmd color-field set #ff8800` → event `committed:#ff8800`.
  - `shots-p4-editor.ps1` (WP4): the theme-editor states; the flow: `dup builtin:liquid-dark` → `set kit.accent #3aa0ff` → events show `previewed`, the main window's accent `pixel` reads `#3aa0ff` and the compare window's does not change → `save` → wait 1000 ms → **exactly one** `saved`, **zero** `applied` and **zero** `list-changed` after the save's own write-through (echo suppressed), `file` equals the expected JSON; external edit (PowerShell writes the file) while clean → `reloaded`; while dirty → `external-change`; `rename Ocean` → `renamed`, no `fallback`; `delete user:ocean` while selected → no `fallback`; `bench 100` → p95 ≤ 4 ms (debug build: recorded only; release decides, as in Phase 3 WP6).
- `check-phase4.ps1` (WP4) runs the three scripts, then `check-phase3.ps1` (regression with the new colours), then checks every expected picture exists, is > 10 KB and was written by this run; prints `N check(s) failed`.

### 10.4 Owner checks (`docs/design/phase-4-owner-checks.md`, WP4; `cargo run -p nuk-gallery`, not quiet)

1. **Look of the final themes** over a light and a dark wallpaper, active and inactive, on every Phase 3 page and the Typical screen: Segmented, Cards and the docked Drawer visible in Light; the darker Light accent; the 3:1 field borders and scrollbar thumbs (questions 1, 2, 4).
2. **Contrast spot check** with a contrast tool (for example TPGi Colour Contrast Analyser) on T3, T11, T13, U4 per theme against the editor's Check tab: within ±0.2.
3. **Editor by keyboard only:** open a built-in, Duplicate, rename, change `accent` by hex, by the SV area and the hue slider with arrows, change a length by the slider and by the number field, reset a row, Ctrl+Z / Ctrl+Y, Ctrl+S, Use this theme, delete with the dialog.
4. **Narrator:** the theme list rows, a ColorField trigger and its panel parts, an inherited and an overridden row (descriptions), the Check tab rows, the announcements ("Saved Ocean").
5. **Accessibility Insights FastPass** on the `theme-editor` and `color-field` pages in both themes: 0 failures except the known gaps of Phase 3 §7.2.
6. **Pointer feel:** SV drag and hue drag, live preview while dragging (no stutter), the Slider rows.
7. **Notepad:** open the theme file of the open draft, change `accent`, save: clean draft reloads; dirty draft shows the banner.
8. **125 % and 150 %:** the picker marker and sliders, rings not clipped.

---

## 11. Work packages

Waves: **WP1 → (WP2 ∥ WP3) → WP4.** Each package owns exactly the files listed; a change to another package's file goes through the orchestrator. Common check of every package (as Phase 3 §11):

```powershell
$env:RUSTFLAGS="-D warnings"; cargo build --workspace --all-targets; Remove-Item Env:RUSTFLAGS
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p nuk --features theme-edit --all-targets -- -D warnings
cargo test --workspace
cargo test -p nuk --features theme-edit
cargo test -p nuk-tests --test slint | Select-String "^(PASS|FAIL|SKIP) (<ids>)"        # own checks: all PASS
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no hits
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script <own script>   # exit 0
```

### WP1: final themes, contrast, floor, scaffolding (wave 1)

| Owns | |
|---|---|
| `crates/nuk` | `themes/{liquid-dark,liquid-light,schema}.json`; `src/theme/contrast.rs` (new); `src/theme/resolve.rs` (floor, `Resolved.legibility`); `src/theme/tests.rs` (C1–C5, the `print`/`write_tokens_slint_default` helpers, updated value asserts, reconciling `segmented_thumb_outline_reads_on_the_track` with `MICA_*`); `src/theme/mod.rs` **only** `mod contrast; pub use contrast::…;` and `#[cfg(feature = "theme-edit")] pub mod edit;` (then handed to WP3); stub `src/theme/edit.rs` (final type names, empty bodies, no `unimplemented!`) → WP3; stub `src/color.rs` → WP2; `src/lib.rs` (`pub mod color;`, docs); `Cargo.toml` (feature `theme-edit`); `ui/tokens.slint` (markers, regenerated literal); `ui/glass.slint` (hairline condition, 4.5); `ui/menu.slint`, `ui/select.slint` (the 5 lines of 4.7, through the orchestrator); stubs `ui/color-field.slint` → WP2 and `ui/theme-editor.slint` → WP4 with the final exported names and the full `KitColorText` / `KitThemeEditor` globals and structs of 5 and 8.4 |
| `tests/` | `Cargo.toml` (`nuk` feature `theme-edit`); `ui/probe.slint` (imports of the two new files, two probe exports); stubs `ui/p-color-field.slint` → WP2, `ui/p-theme-editor.slint` → WP4; `tests/slint.rs` registry and `tests/checks/mod.rs` lines; stubs `tests/checks/{color_field,theme_editor}.rs` (SKIP) → WP2, WP4; `src/lib.rs` (`mod glue_color; mod glue_editor;`) with empty stub files `src/glue_color.rs` → WP2 and `src/glue_editor.rs` → WP3; `tests/checks/glass.rs` (G1, G2 values) |
| `gallery/` | `Cargo.toml` (`nuk` feature `theme-edit`); `src/pages.rs` (rows `color-field`, `theme-editor`; count 26); `ui/gallery.slint` (two page lines, two `Demo<X>` exports, `export { KitThemeEditor }`, `export { KitColorText, KitColorParse }`); `src/demo/mod.rs` (dispatch); stubs `src/demo/{color_field,theme_editor}.rs` and `ui/pages/w-{color-field,theme-editor}.slint` → WP2, WP4; `ui/pages/tokens.slint` (lists `track`, `field`, `on-danger`, `thumb`); `scripts/shots-p4-themes.ps1` |
| docs | `docs/design/phase-4-notes-wp1.md` (the page pixels of F20, the floor timing, the reconciled Segmented fix, the measured profiles) |

Steps: (1) reconcile the Segmented fix (landed or not) and record it; (2) `contrast.rs` + C1; (3) the floor + C2; (4) the theme files of 4.3 + C3 + C5; (5) `tokens.slint` markers, helper, C4, P1; (6) `glass.slint` hairline and the 4.7 lines; (7) scaffolding (everything compiles, stub checks print SKIP); (8) `shots-p4-themes.ps1` and the objective checks of 10.3; (9) run `check-phase3.ps1` with the new values (pictures for review).

Check ids: `P0 P1 P2 G1 G2 G3` and every Phase 3 id (no regression), `cargo test -p nuk` C1–C5. Script: `shots-p4-themes.ps1` and `check-phase3.ps1` exit 0.

### WP2: ColorField and `nuk::color` (wave 2)

| Owns | `crates/nuk/src/color.rs` (takes over the stub; `color_glue!`); `crates/nuk/ui/color-field.slint` (takes over the stub, keeps the contract of section 5); `tests/ui/p-color-field.slint`; `tests/tests/checks/color_field.rs`; `tests/src/glue_color.rs`; `gallery/ui/pages/w-color-field.slint`; `gallery/src/demo/color_field.rs` (its `wire` calls `ui.wire_color()` for each window); `gallery/scripts/shots-p4-color.ps1`; `docs/design/phase-4-notes-wp2.md` |
|---|---|

Check ids: `CF1`–`CF8`, `cargo test -p nuk color` (K1). Script: `shots-p4-color.ps1`. Record the [U] of F7 ranges (hue degrees, s/v/a 0–1) and of the `GradientSlider` keyboard.

### WP3: edit model and store hooks (wave 2)

| Owns | `crates/nuk/src/theme/edit.rs` (takes over the stub; `EditorTarget`, `EditorActions`, `theme_editor_glue!`) and `crates/nuk/src/theme/edit/tests.rs` (E1–E16); `crates/nuk/src/theme/mod.rs` (after WP1's lines: `ThemeEvent` `#[non_exhaustive]` + `Previewed`, the preview slot, `write_through`, echo suppression and the stale-hash ring, rename-aware selection, `base_view`, `source_hash`, `overlay_of`); `crates/nuk/src/theme/files.rs` (atomic theme write, folder count, stale temp cleanup); `tests/src/glue_editor.rs` (`nuk::theme_editor_glue!` on the stub probe window, so the macro compiles against the 8.4 contract); `gallery/src/app.rs` (the `_ => {}` arm only); `docs/design/phase-4-notes-wp3.md` |
|---|---|

Check: `cargo test -p nuk --features theme-edit` (E1–E16 and every existing theme test), `cargo test -p nuk` (feature off: builds, the hooks' non-edit tests pass), `cargo build -p nuk-tests` (the macro compiles), `cargo tree -p nuk -e normal` unchanged vs `b6a31bb` (no new dependency).

### WP4: the editor UI, gallery page, acceptance (wave 3)

| Owns | `crates/nuk/ui/theme-editor.slint` (takes over the stub; keeps the 8.4 contract; a change goes through the orchestrator because WP3's macro depends on it); `tests/ui/p-theme-editor.slint`; `tests/tests/checks/theme_editor.rs`; `gallery/ui/pages/w-theme-editor.slint`; `gallery/src/demo/theme_editor.rs`; `gallery/scripts/{shots-p4-editor,check-phase4}.ps1`; `docs/design/phase-4-owner-checks.md`; `docs/design/phase-4-notes-wp4.md` |
|---|---|

Steps: the component (layout, rows, header, banners, dialogs, Check and Issues tabs, narrow layout); the probes TE1–TE10; the gallery page and demo (attached to both windows; the editor works on `--themes-dir`); `shots-p4-editor.ps1`; `check-phase4.ps1`; the `bench` numbers (debug and release, as Phase 3 WP6); the exe-size measurement of section 9; the owner checklist. Check: the phase done check (section 12) except the owner's part.

---

## 12. Phase 4 done check

```powershell
$env:RUSTFLAGS="-D warnings"; cargo build --workspace --all-targets; Remove-Item Env:RUSTFLAGS
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p nuk --features theme-edit --all-targets -- -D warnings
cargo build -p nuk --no-default-features                                       # no renderer, no theme-edit: builds
cargo test --workspace
cargo test -p nuk --features theme-edit                                        # C1-C5, K1, E1-E16 and all earlier tests
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"            # no output
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no output
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-phase4.ps1
#   exit 0; "0 check(s) failed"; watcher: 0 foreground, 0 window, 0 cursor-clip changes;
#   the save flow shows no echo apply; bench p95 (release) <= 4 ms; Phase 3 perf budget still met
```

Then the owner works through `docs/design/phase-4-owner-checks.md` (10.4) and signs it.

---

## 13. Risks

| # | Risk | Mitigation |
|---|---|---|
| T-R1 | The Mica reference colours (F20) are not what users see; real pages may be lighter or darker than `#1c1c1c`…`#2c2c2c` / `#e5e5e5`…`#fbfbfb`. | WP1 records the quiet gallery's page pixels; the owner checks over wallpapers. The text tokens keep ≥ 0.1 margin at the worst reference (T19 dark 4.57 is the tightest). If a real Mica is outside the range, widen `MICA_*` and re-tune with the editor. |
| T-R2 | The look changes the owner did not ask for: brighter dark `dim`/`faint`, 3:1 borders and scrollbars, a deep Light accent with white text. | Owner questions 1–4 with the computed alternatives; every change is data in the two JSON files, so reverting one is a one-line edit plus the helper. |
| T-R3 | Live preview of a large app window costs more than 4 ms per edit (every binding on `Theme.t` re-evaluates). | Coalescing per event-loop turn; `bench`; fallback: preview on `committed` only (a constant in `edit.rs`). |
| T-R4 | Write-through and the watcher race (two saves within the debounce). | The stale-hash ring (E9); the watcher reads at flush time. |
| T-R5 | Replacing models drops the focus inside rows. | In-place `set_row_data` (F18); probe TE7. |
| T-R6 | `[string]` / `[color]` fields in a model struct through serde, or `SelectOption` reuse, do not compile or deserialize. | WP1's stub compiles them first. Fallback: the enum choices move to a second model `[KitEditorChoice { path, value, label }]` that each choice row filters by its path (a joined string cannot be split in Slint, F8), and the presets become a plain `[color]` global property (already so in 8.4). |
| T-R7 | Echo suppression hides a real change with the same bytes (none: same bytes = same theme) or a `ListChanged` an app relied on after `reload()` of unchanged files. | `reload()` uses `Replace`, not a delta: unchanged; suppression applies to deltas only. |
| T-R8 | Rename touches several files; a crash in the middle leaves both old and new files. | Order: write new, rewrite dependants, delete old; a leftover old file is just a second theme the user can delete; recorded in the notes. |
| T-R9 | The Segmented fix lands with values different from 4.3. | WP1 step 1 reconciles; C3 is the authority. |
| T-R10 | Users lose unknown keys (typos, keys of a newer kit) when the editor saves a file with warnings. | The open banner says so before any save (6.9); `schema-version` above 1 is Broken and never rewritten. |

---

## 14. Questions for the owner

**Owner request 2026-12-03, window backdrop per theme:** every theme (built-in or user) can pick its window material: **Off, Acrylic or Mica** (Mica Alt stays available as a fourth option). It already exists as `window-backdrop` and `Chrome::follow_theme` already switches it live; Phase 4 adds:
(a) `none` (Off) makes the page opaque: the resolver composes `bg` at α 1 (no see-through to a black or undefined window), WP1;
(b) Acrylic shows the blurred desktop behind the window, which can be much brighter than Mica: the resolver gets a page floor for Acrylic like the glass floor (raise `bg` alpha until the page text pairs pass over the Acrylic worst-case backdrop), and C3 covers the pairs for each of the three materials, WP1;
(c) the editor's live preview (`Previewed`) also switches the backdrop, WP3 (`follow_theme` reacts to `Previewed` too);
(d) the editor shows it as a `Segmented` "Window material: Off · Acrylic · Mica · Mica Alt" at the top of the Glass tab's Shared section, WP4; the gallery shell page gets the same switch.

**Owner request 2026-12-03, bundled font:** the kit ships **JetBrains Mono Nerd Font** (Regular + Bold, from the Nerd Fonts release, SIL OFL 1.1, licence text shipped with it) and uses it as the **main UI font everywhere** in both Liquid themes (`font.family`). This overrides DESIGN §3a rule 4 ("the kit embeds no font"). It lands in Phase 4 as package **WP1b** (after WP1, before WP2/WP3/WP4), which also re-checks every layout and screenshot for the wider monospace metrics.

**Owner answers 2026-12-03 after WP1:** Acrylic keeps the enforced page floor (bg ~93–95 % opaque with the built-ins); the `clear` glass level gets the legibility floor too (its built-in tints change accordingly); Mica Alt gets a page floor like Acrylic, against verified (or conservatively chosen and documented) Mica Alt reference colours, and C3 asserts it. Package **WP1c** after WP1b.

**Answered 2026-12-03: all nine as recommended.** 3:1 field/control borders; 3:1 scrollbar thumbs; brighter dark `dim`/`faint`; deep teal `#077066` accent in Light with white on primary; live preview restyles the whole app (with an off switch); rename also renames the file and fixes `extends`; delete is permanent after a confirmation; dim/faint text inside popovers is a usage guideline (no higher glass floor); page tint 0.50 dark / 0.40 light.

Original questions:

1. **Control borders at 3:1.** `line-strong` (text-field and select borders, slider thumb ring, docked drawer edge) goes from the apps' faint hairline (`rgba(255,255,255,.14)`, 1.5:1) to 3:1 (`#ffffff5c` dark, `#00000070` light, the WinUI "strong stroke" level), because WCAG 1.4.11 needs the boundary of a field that has no visible label. Accept, or keep the apps' hairline and accept that fields fail 1.4.11?
2. **Scrollbar thumbs at 3:1.** `scrollbar-thumb` goes from 1.4:1 (`.12`, the apps) to 3:1 (`#ffffff5c` / `#00000070`; hover `#ffffff8c` / `#00000099`). The thumb shows only on hover or while scrolling. Accept, or keep the apps' subtle thumb?
3. **Dark `dim` and `faint`.** `dim` `#8a94a3` → `#98a2b0` and `faint` `#636e7e` → `#86909f`, so unchecked Segmented labels (on the track), hints and placeholders reach 4.5:1 (the apps' `faint` was 3.4:1; SC and Better-Cam already lightened theirs). Accept?
4. **Light accent.** The brand teal `#2ee6d6` cannot carry text on a light page (1.4:1). Liquid Light uses `#077066` (5.5:1) for accent text, focus, slider fills and primary buttons, with **white** text on primary buttons (`on-accent` `#ffffff`, 4.9:1). Accept, or keep a brighter teal fill for buttons only (that needs a separate fill token)?
5. **Live preview scope.** The draft restyles every window that follows the selection (the whole app is the preview), with a "Live preview" switch to turn it off. Accept, or preview only inside a sample panel (needs a second window, because `Theme` is per window)?
6. **Rename renames the file.** Renaming "Ocean" to "Deep sea" also renames `ocean.json` to `deep-sea.json` and rewrites `extends` in themes that extend it (and moves the selection). Accept, or change only the display name and keep the file?
7. **Delete is permanent** after a confirmation dialog (no Recycle Bin: that needs the Windows shell API, which belongs in `nuk-shell`). Accept, or add a `nuk-shell` feature for the Recycle Bin?
8. **Over-glass guarantee for app content.** The floor keeps kit widgets readable over any backdrop (they use the on-glass tokens). App text inside a Popover in `dim` or `faint` passes over the app's page but not over a white image behind dark glass; covering it would raise the regular tint to α 0.86 (`dim`) or 0.93 (`faint`), an almost opaque glass. Accept the guideline "use `text-on-glass` / `dim-on-glass` inside popovers", or raise the floor?
9. **Page tint.** Dark `bg` `#090b0e80` (the apps' colour at 50 %) and Light `bg` `#f6f8fb66` (40 %). A higher alpha hides more of Mica's wallpaper tint. Accept these, or tune them in the editor at the owner check?

---

## 15. Edits for the orchestrator (not made here)

- **phase-2-skeleton.md §4.2:** the final values of 4.3 replace the [P] marks; `thumb` and the `lite` level `rim.outer` override; §5.2 gains `ThemeEvent::Previewed` and `#[non_exhaustive]`; §3.2 gains the feature `theme-edit`.
- **liquid-glass.md §2:** the Light lite hairline (4.5); §4.1: the floor is built (4.6), with `focus` at 3:1 added to the floor set; §3.3: the Light accent.
- **phase-3-widgets.md §4.1:** two more family-import exceptions (ColorField → TextField; the theme editor is a composite screen); §4.3 layer 5: the hairline follows `rim.outer`, not the material.
- **DESIGN.md §1b:** ColorField is built (Phase 4); §4a: `ui/color-field.slint`, `ui/theme-editor.slint`, `src/color.rs`, `src/theme/{contrast,edit}.rs`.
- **The Segmented fix in the working tree:** its dark `thumb` value and its test's stand-in page change with this spec (4.5).

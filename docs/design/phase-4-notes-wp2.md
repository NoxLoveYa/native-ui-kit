# Phase 4 WP2 notes: ColorField and `nuk::color`

Status: built December 3, 2026, on `7305bb2` (uncommitted). Spec: `phase-4-themes-editor.md` §5, §9, §10 (CF1 to CF8, K1), §11 WP2. Stubs of WP1: `phase-4-notes-wp1.md` "Stubs". UI font: JetBrainsMono Nerd Font (monospace); the trigger sizes from a hidden `Text` that measures `#rrggbbaa`, so it is exact.

## What was built

- **`crates/nuk/src/color.rs`** (always compiled, no dependency): `parse_hex` (`#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `#` optional, trimmed, case-insensitive; alpha forms only with `allow_alpha`; everything else `None`, non-ASCII included), `to_hex` (lowercase, alpha digits only with `with_alpha` and alpha < 255), `from_obs_abgr` / `to_obs_abgr` (`0xAABBGGRR`, red is the low byte), `ColorTarget`, `color_glue!` (unchanged from the WP1 stub, which was already complete). Tests K1 (three) and two doc tests.
- **`crates/nuk/ui/color-field.slint`**, exports: `KitColorParse`, `KitColorText` (as the stub), `ColorSwatch`, `ColorFieldSkin`, `ColorField`, and one new global `ColorMath` (`hex(color, with-alpha)`, `percent(alpha 0..255)`, pure; hex display is plain Slint, F9). Private: `Checker`, `Marker`, `SvArea`, `GradientSlider`, `ColorChip`, `ColorPanel`.
- Tests: `tests/tests/checks/color_field.rs` (CF1 to CF9), `tests/ui/p-color-field.slint`, `tests/src/glue_color.rs` (`nuk::color_glue!(ColorFieldProbe)`).
- Gallery: `gallery/ui/pages/w-color-field.slint`, `gallery/src/demo/color_field.rs` (`nuk::color_glue!(GalleryWindow)` lives here; `wire` calls `ui.wire_color()` for each window), `gallery/scripts/shots-p4-color.ps1`, and `gallery/src/pages.rs`: the `color-field` row is `Status::Ready` (one word; the file is not in the §11 WP2 list, the WP1 notes say WP2 flips it).

## How it works

- **State.** While the panel is open the colour is kept in private `h` (degrees), `s`, `v`, `a` of `ColorField` and written back as `hsv(h, s, v, a)`, so the hue survives a grey or a black (CF4 checks it: Home then End leaves a teal, not red). A colour that comes in as a whole (preset, Was, parsed hex) is read with `to-hsv()` and keeps the old hue when the new one has no saturation or no brightness. With `alpha: false` the alpha of `value` is kept as it is.
- **The panel is a view.** `ColorPanel` has no state; it reports through callbacks, in the way of Select's `SelectList` (the Phase 3 trap: an element inlined into a popup through `@children` must not call builtins on another one).
- **`edited` / `committed`.** `edited` fires on every change of the colour (only when the colour really changes). `committed` fires once per finished change: pointer up, a key step (moved + settled), Enter in the hex field, a preset, Was, blur of the hex field with a valid text, and the close of the panel when live edits have not been committed (a full hex typed live, then Escape: the value stays and the close commits it). Escape drops typed text that was not applied (CF8). `Now` commits and closes. Nothing is committed twice (`live-dirty`).
- **Hex entry.** Typing a full `#rrggbb` (or `rrggbb`; with alpha also `#rrggbbaa`) applies live and does not rewrite the text under the user's cursor; short forms wait for Enter or blur. Enter parses any accepted form through `KitColorText.parse`, commits, closes, focus goes back to the trigger. A failed parse (and an unwired window: every parse fails) shows the TextField `error` "Use #rrggbb" / "Use #rrggbb or #rrggbbaa", keeps the panel open, and the error goes when the user types again, on blur (the text is put back) or at the next open.
- **Disabled** (opacity 0.45, no focus, no opening, `show()` and `submit-hex()` do nothing). A field that is disabled while it has the focus keeps it (a FocusScope does not drop it); it still opens nothing.

## [U] outcomes

**F7 ranges (CF9, measured on the testing backend).** `hsv(h, s, v[, a])`: the hue is **degrees** as a plain number (`hsv(120, 1, 1)` = `#00ff00`; the angle form `hsv(120deg, 1, 1)` gives the same colour), saturation, value and alpha are **0 to 1**, hue 360 is red like 0 (`hsv(360, 1, 1)` = `#ff0000`). The conversion to bytes **truncates**: `hsv(240, 0.5, 0.5, 0.5)` = `(64, 64, 127, 127)`, not 128; alpha 0.99 gives 252, 0.6 gives 153. `to-hsv()` returns **hue in degrees 0 to 360** (`#2ee6d6`: 174.78), saturation, value and alpha 0 to 1 (0.8, 0.902, 1.0; `#0000ff80`: 240, 1, 1, 0.502); a grey has hue 0 and saturation 0. So the state can be held as degrees and 0..1 as the spec assumed.

**`GradientSlider` keyboard** (CF4, CF5): works as specified. Hue (0..360, step 1) and alpha (0..100, step 1): arrows ±1, Shift+arrows ±10 (`event.modifiers.shift` is set by the testing backend when the Shift key event is dispatched first), PageUp/PageDown ±10 % of the range (36 degrees, 10 %), Home/End the ends; each key that moves the value is one `moved` + one `settled`, so one `edited` + one `committed`; a key at the end of the range calls nothing. The accessibility actions increment/decrement/set-value work and also commit. Value text: "175 degrees", "60 %". SV area: arrows 1 % (Shift 10 %), Left/Right saturation, Up/Down brightness, Home/End brightness 0/100 %, value text "saturation 80 %, brightness 90 %", increment/decrement actions change the brightness by 1 %.

Other facts found:

- A single-line `TextInput` selects all text when it gets the focus through Tab (`FocusReason::TabNavigation`, `text.rs:1605`), so Tab to the hex field and typing replaces the text.
- Escape in the hex field reaches the popup and closes it; the destroyed hex field gets no focus-lost, so nothing applies at the close except the commit rule above.
- Positions of elements inside a popup are relative to the popup (the popup is at the trigger's x, y + height + 6), so CF6 and CF7 dispatch pointer events at window coordinates instead of `mock_drag` (which would use the wrong origin for a popup).
- `cargo build -p nuk-tests` alone fails (no image-format feature); `cargo test -p nuk-tests --test slint [--no-run]` compiles it. Not a regression.

## Deviations from §5

1. **Order inside the panel.** The hex row (field, Was, Now) is at the top, then the SV area, hue, alpha, presets. §5 lists the SV area first and also says "the first Tab lands in the hex field"; Slint's Tab order is the tree order, so both cannot hold. I kept the Tab statement (and Better-Cam's order). Tab order: hex, Was, Now, SV, hue, alpha, presets.
2. **Padding and width.** Popover `panel-padding` is `space.l` (16), `min-panel-width` 248, so the content is 216 wide as the SV area of §5 says; §5's "padding `space.m`" (12) would give 224. The areas fill the width, so a theme with another `space.l` still lays out.
3. **Presets:** 6 columns of **24 px** chips spread over the width (gap 14.4 px), row gap `space.s`, not 20 px with gap 6: 24 px is the WCAG 2.5.8 target size, and the 2 px focus ring plus offset (4 px each side) needs a gap above 8. A selected preset has a quiet 1.5 px ring in `dim-on-glass` (3:1 on the glass) outside the chip; `accessible-checkable` / `accessible-checked` carry it.
4. **Was / Now:** 32 px chips with a caption ("Was", "Now", `font.caption`) under each, so no text sits on an arbitrary colour. **Now** is a button too and means "accept": it commits and closes (§5 says only that both are buttons).
5. **Additive API.** `ColorMath` (exported global), `ColorField.submit-hex(text)` (public function: as if the text were typed and Enter pressed; works with the panel closed, so `demo-cmd` and apps can set a colour through the real parse; with the panel open and a bad text it shows the error), and `out` properties `focus-visible`, `hex-text`, `hex-invalid` (the tests and the gallery read them). `DemoColorField` has the extra `set-which`, `plain-hex`, `alpha-hex`.
6. **When the error shows:** on Enter, not while typing a partial text (a red field on every keystroke is noise for a screen reader); BC shows it live.
7. **`value` is in-out**, as the contract says, so a user edit ends a one-way binding on it (the Select rule). See "For WP4".
8. **Imports:** `tokens`, `focus`, `popup`, `text-field` (the family-import exception of §5); `icon` was not needed.
9. Check id **CF9** is extra: it holds the F7 measurements.

## Check output (final tree)

| Check | Result |
|---|---|
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets` | clean (target dir `target\wp2`, to stay out of the other devs' way) |
| `cargo clippy --workspace --all-targets -- -D warnings`, and `-p nuk --features theme-edit` | clean (one run in the middle failed on two lints in WP3's files while they were editing; gone on the next run) |
| `cargo test --workspace` | all ok (`nuk` 165 passed, 5 ignored) |
| `cargo test -p nuk --features theme-edit` | 149 passed, 5 ignored |
| `cargo test -p nuk color` (K1) | `k1_parse_hex_forms_and_refusals`, `k1_to_hex_round_trips`, `k1_obs_abgr_round_trips` ok; doc tests `parse_hex`, `to_hex` ok |
| `cargo test -p nuk-tests --test slint` | **135 PASS, 0 FAIL, 1 SKIP (TE1)**. PASS CF1 CF2 CF3 CF4 CF5 CF6 CF7 CF8 CF9 |
| `Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint \| Select-String "Theme\.t\.glass"` | no hits |
| `run-watched.ps1 -Script shots-p4-color.ps1` | **0 check(s) failed, watcher exit 0** (0 foreground, 0 window, 0 cursor-clip changes; 343 rows in 17.2 s) |

`shots-p4-color.ps1` checks: the four states in both themes (eight pictures, each > 10 KB and written by the run), `opened:plain` / `opened:alpha`, `demo-cmd color-field set #ff8800` gives `edited:#ff8800` and `committed:#ff8800` and `value` answers `#ff8800`; `set ff0` (a short form without `#`) commits `#ffff00`; `set zz` commits nothing and leaves the value; `set-alpha #11223380` commits `committed:alpha:#11223380`; `set #123456ff` on the RGB field (alpha forms refused) commits nothing.

Not checked: the focus ring inside the panel and the hover and pressed look of the chips (a quiet window has no focus or pointer; the skin matrix shows the trigger's states); pointer feel of the SV drag at 125 % and 150 % (owner check 6 and 8 of §10.4); Narrator.

## Pictures

`docs/design/phase-4-shots/color-field-<state>.png` (dark main window) and `color-field-<state>-compare.png` (light), 880 × 700, states `default`, `open`, `open-alpha`, `bad-hex` (git-ignored folder). The panel opens whole under the fields (about 358 px high); the `bad-hex` pictures show "zz" with the red field and "Use #rrggbb" under it.

## For WP4 (the editor UI)

- **Use:** `ColorField { label: row.label; value: row.colour; alpha: true; description: row.inherited-text; presets: KitThemeEditor.presets; focus-id: ...; edited(c) => { KitThemeEditor.set-colour(row.path, c, false); } committed(c) => { KitThemeEditor.set-colour(row.path, c, true); } }`. `edited` fires at pointer rate while dragging (coalesce in Rust as §6.6 says); `committed` fires once per gesture and at the close if live edits were not committed, so the editor's undo step is complete. `presets` is a plain `[color]`: pass the draft's colour tokens; an empty array shows no preset grid (the default of 12 only applies when `presets` is not set).
- **Binding trap:** `ColorField` writes `value` on every edit, so a one-way binding `value: row.colour` ends at the first edit and the field then ignores the model (a reset or an undo would not show). Keep it alive with a handler in the row: `changed row-colour => { field.value = row-colour; }` (`private property <color> row-colour: r.colour;`), or bind two-way to a per-row property. While the panel is open an assignment to `value` re-seeds the picker (`changed value`), so an undo (Ctrl+Z reaches the editor, not the field's text) shows at once.
- **Wire the glue:** the main file exports `KitColorText` and `KitColorParse` (the gallery does) and the app calls `nuk::color_glue!(Window)` and `wire_color()`. In the gallery `demo::color_field::wire` already calls `ui.wire_color()` for both windows, so the theme-editor page needs nothing more. Without it typed hex is refused with the error.
- **Read-only rows** (built-ins): use `ColorSwatch { value; size: 16px; }` and a `Text` (the swatch draws the checkerboard under alpha), or a `ColorField` with `enabled: false` (opacity 0.45, no focus). `ColorMath.hex(color, with-alpha)` and `ColorMath.percent(alpha)` are exported for the Check tab and the descriptions; they match `nuk::color::to_hex`.
- **From code:** `field.show()`, `field.close()`, `field.submit-hex("#3aa0ff")` (parse, apply, commit, close; works with the panel closed). `open`, `has-focus`, `focus-visible`, `hex-text`, `hex-invalid` are readable. `has-focus` is false while the panel is open (the panel holds the focus).
- **Layout:** the trigger is 28 px high (`size.control-small`), `min-width` 96, `preferred-width` about 88 px (RGB) or 101 px (RGBA) at the bundled font; set `width` in a row that wants a fixed column. The panel is 248 wide and about 358 px high with alpha and 12 presets (about 30 px more per extra preset row of 6); it flips up when there is more room above and scrolls when the window is short.
- **Tooltips** do not show inside the panel (the Phase 3 limit for popups).
- Panel tab order and keys are in the file header of `color-field.slint`; owner checks 3, 4, 6 and 8 of §10.4 apply to it.

## File list

Changed: `crates/nuk/src/color.rs`, `crates/nuk/ui/color-field.slint`, `tests/ui/p-color-field.slint`, `tests/tests/checks/color_field.rs`, `tests/src/glue_color.rs`, `gallery/ui/pages/w-color-field.slint`, `gallery/src/demo/color_field.rs`, `gallery/src/pages.rs` (one line).

New: `gallery/scripts/shots-p4-color.ps1`, this file.

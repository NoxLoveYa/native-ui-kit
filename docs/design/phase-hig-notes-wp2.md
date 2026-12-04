# HIG redesign, WP2 (controls): notes

Status: built, 2026-12-04. HEAD at the start was `8de64a3`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md` (owner answers of its section 13 override sections 5 to 11), WP1's notes: `phase-hig-notes-wp1.md`. WP3 (overlays) and WP4 (structure) ran in the same checkout.

What WP2 delivered: Switch (two sizes, new look) and ToggleRow (a FormRow), the new Checkbox and RadioGroup, Slider (lozenge thumb, glass lens while held, ticks, end labels and icons), Segmented (equal width, sizes, toolbar variant, icon-only segments), TextField (sizes, ring-only focus), the new SearchField, Meter and ProgressBar restyled, the new Spinner, the ColorField trigger, three new gallery pages (Checkbox, Radio, SearchField), the pages of the other controls updated, `gallery/scripts/shots-hig-wp2.ps1`.

## 1. Widget decisions

| Widget | Look and contract (beyond the spec's section 7) |
|---|---|
| **Switch** | `SwitchSize { regular, mini }`, `size` **defaults to `mini`** (32 x 18, knob 14: the v1 footprint, so every existing Switch keeps its size; spec 7.1 writes `size: mini`). `regular` is 40 x 24 with a 20 px knob. On: `accent` track; off: `track` with a 1 px `border` ring (U6/U7). The knob is `knob` with a soft shadow and a 1 px edge: `border` when off, `#0000004d` when on (spec 7.1). It slides `width - knob - 4` px with `Motion.spatial` over `motion.normal` (peak 16.x / 18.x: SW3). Colour change `motion.fast`. Hover = `fill-hover` over the track. New: `size`, `dim-disabled` (default true; ToggleRow turns it off because it dims its whole row), outs `knob-size`, `knob-x`. |
| **ToggleRow** | A `Rectangle` holding a `TouchArea` (under) and a `FormRow` with a mini Switch. Min height 40 and grows with the wrapped text (TR3, TR4). **No background and no hover fill: put it in a `FormSection`**, `first: true` on the first row (new property `first`). Label Body, hint Subheadline `label-secondary` (FormRow's). A click anywhere on the row flips (TR1). |
| **Checkbox** | `CheckboxSkin` (box 14, radius 4: off = `text-background` + `border`, on/mixed = `accent` with `check`/`minus` in `on-accent`: U15, U16, U18) + `Checkbox`. Text Body, optional `description` (Subheadline `label-secondary`, also the accessible description; mixed appends ", mixed" or is "mixed"). The whole row is the target. Space toggles on release; Enter does nothing. `toggle()` is a public function; `toggled(CheckState)`. Outs `has-focus`, `focus-visible`, `hovered`. Accessible name: `label`, else `text`. |
| **RadioGroup** | `RadioDotSkin` + `RadioOption` (internal) + `RadioGroup`. Roving focus exactly like Segmented (one Tab stop: the checked option, else the first choosable; arrows move and select, wrap, skip `state-only`; `focus()` and a `KitFocus` request land on the Tab stop). `horizontal` has its own `for` (Slint cannot switch an orientation). New: `description`, outs `focused-index`, `has-focus`. Up to 16 options (the unrolled search). Space chooses. |
| **Slider** | Thumb 22 x 14 `knob` lozenge, 1 px `border` ring (U9), soft shadow; **while the pointer holds it a 30 x 20 lite-glass lens** (`GlassSurface` under `if`, so no glass element exists at rest: SL7), grown with `Motion.spatial`. No hover change. The value maps to the thumb's **centre**, 11 px in from each end (was 7). New: `ticks` (count, first at the minimum, last at the maximum; 2 px `label-tertiary` dots under the track), `min-label`, `max-label` (Footnote `label-tertiary` under the ends), `leading-icon`, `trailing-icon` (16 px), outs `thumb-glass`, `thumb-width`, `thumb-height`; `SliderSkin` gets `ticks`, `glass-thumb`. The value text is now `label-secondary`. Height 24 (+ 13 with end labels). |
| **Segmented** | New: `size: ButtonSize` (track height 28 / 24 / 20 / 34 / 44, shape by `Theme.radius-for`), `toolbar` (always a capsule, padding 3), `equal-width` (default **true**; the width is the widest label's, measured with a hidden column of captions, semibold so a check never changes it), `SegmentItem.icon` (an empty `label` makes it icon-only: `tooltip` is the accessible name and the bubble, through a `TooltipSource`). Checked label `label` in semibold (Q10), the others `label-secondary`: **no accent text**. Thumb with the spring. **The track stays lite glass over the `track` fill (owner answer Q3 overrides spec 7.1's flat track)**; the toolbar variant differs only by shape and padding. |
| **TextField** | `size: ButtonSize` (28 regular, 24 small; the metrics are `ButtonMetrics`), radius `Theme.radius-for(height)`, border `border` (hover `label-tertiary`, error `system-red`), **focus = the ring only** (no accent border). Text size `ButtonMetrics.font-size(size)`. New: `capsule`, `trailing-space` (room for something drawn over the field; SearchField uses it for Clear). `TextFieldSkin` gets `size`, `capsule`, `trailing-space`, outs `text-size`. |
| **SearchField** | A `TextField` (icon `search`, `clear-on-escape`, `capsule: true` by default) plus a `circle-x` Clear button shown only with text (`clear-shown` out). Clear: role `button`, name "Clear", **no Tab stop**, click or default action clears, calls `edited("")` and puts the focus back in the field. `clear()` is a public function. `edited` per keystroke; `accepted` on Enter; Escape clears first, a second Escape goes on to the parent (TextField's rule). Accessible name: `label`, else "Search". Extra: `size`, `enabled`. |
| **Meter, MeterScale, ProgressBar** | Label and value Footnote (`label-secondary`), scale labels Footnote `label-tertiary`, peak 2 px (was 3), ProgressBar `bar-height` default **6** (was 4), the determinate fill eases `motion.normal` with `Motion.standard`. Meter `label-width` / `value-width` defaults stay 36 / 56 (spec mockup uses 28: kept for existing layouts). |
| **Spinner** | Eight ticks of `label-secondary` (`tint`), `size` 16, `running` (default true), `label` (accessible only), role `progress-indicator`, no value. The head steps 12.5 times a second (a turn in 800 ms), the tail fades. The position reads `animation-tick()` only while turning, so `running: false`, or no animation allowed (`motion.fast` 0), leaves a still frame and a hidden spinner asks for no frame (SP1). |
| **ColorField trigger** | 28 px (`size.control`; WP1 had made it 24), `fill` body with a 1 px `border`, 32 x 16 swatch with 4 px corners (`ColorSwatch` gained `swatch-width`, `corner`), `accent-soft` over it while the panel is open (no accent border), hover `fill-hover`, pressed `fill-pressed`. Preferred width grew by 16 px (swatch). |

## 2. Deviations from the spec

1. **Segmented track stays glass** (Q3), not a flat `track`; the toolbar variant is shape and padding, not a different material.
2. **Switch `size` defaults to `mini`**, as written in 7.1; every Switch of the kit and the template keeps its v1 footprint.
3. **Checkbox and Radio text use a plain `Text` with the numbers of the Body style** (`TypeStyle.size/weight` times `font.scale`), not `KitText`: see section 5, finding 1.
4. **ToggleRow is a FormRow only inside a FormSection**: the row itself draws nothing, so outside a section it is bare text and a switch.
5. **Slider thumb maps by its centre** (11 px in from the ends) so the lens can grow without the value jumping; the glass lens overflows the track by 4 px at each end while held.
6. **Meter keeps `label-width` 36** (spec mockup 28).
7. **Spinner is placed on the Meter page** (`meter.slint` holds it, as 7.2 says); it turns only in the page's `progress` demo state, so the static page holds no animation.
8. **Probes and checks live in the existing family files**, not in new ones: Checkbox and RadioGroup checks and probes are in `switch.rs` / `p-switch.slint`, SearchField in `text_field.rs` / `p-text-field.slint`, Spinner in `meter.rs` / `p-meter.slint`. New check modules would have needed lines in `checks/mod.rs` and `tests/slint.rs` (shared registration files). The only shared lines touched are listed in section 4.
9. **ColorField trigger uses `fill`, not `text-background`** (spec 7.1 "bordered button"); its `border` keeps the 3:1 edge in Light, where `fill` is white on white (A5).
10. The spec's SL "hover" thumb change is gone entirely (7.1: hover and press stay colour-only; WCAG ring stays).

## 3. Check results

Common check (`CARGO_TARGET_DIR=target\wp2`, so the build did not collide with WP3 and WP4 in `target`):

- `RUSTFLAGS=-D warnings cargo build --workspace --all-targets`: clean.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test --workspace`: every result ok (nuk 205, nuk-shell 41, gallery 14, the rest unchanged).
- `cargo test -p nuk-tests --test slint`: 208 PASS, 0 FAIL, 0 SKIP (WP3 and WP4 had replaced their stubs by then); every id of `SW TR CB RA SL SG TF SR ME SP CF` PASS.
- `run-watched.ps1 -Script shots-hig-wp2.ps1` (`--size 940,700`): exit 0, 170 PASS, 0 failed. An earlier run exited 2 only because the owner switched windows (another app to another app); the gallery log's `quiet-shown` events show `fg_pid_before == fg_pid_after`, so the gallery never took the focus.
- `shots-wp2.ps1` (phase 3, 8 s shot timeout) timed out once on `slider-disabled.png` under load and was not repeated.
- `Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"`: 0 hits.
- `check-glass-imports.ps1` is dropped (Q3).
- `cargo test -p nuk builtins_meet_contrast_floors`: ok (C3, 57 pairs, both themes). WP2 adds no pair; the widgets draw these (all in the table): U6 / U7 / U9 (off switch ring, accent track, knob and thumb ring on the page), U15 / U16 / U17 / U18 (checkbox and radio fill, border, focus ring, glyph on a section), T21 (label on `fill`: the ColorField trigger), T24 to T26 (label, description, hint on a section), A5 (`fill` against its section, advisory).

New ids: SW3, TR4, CB1 to CB4, RA1 to RA3, SL7, SG5, SG6, TF7, SR1 to SR3, ME5, SP1, CF11 (the spec lists SW3, CB1-4, RA1-3, SL7, SG5, SR1-3, SP1; TR4, SG6, TF7, ME5 and CF11 are extras).

## 4. Shared files touched (the slots WP1 left, surgical edits)

- `tests/ui/probe.slint`: four `export { ... } from` lines gained the new probe names (`SwitchSizesProbe`, `CheckboxProbe`, `RadioProbe`, `SpinnerProbe`, `SearchProbe`, `SegmentedSizesProbe`).
- `tests/tests/checks/stubs.rs`: the `CB1`, `RA1` and `SR1` SKIP entries and their functions are gone (`ST0` stays; `SB1` and `SH1` belong to WP4 and WP3).
- `tests/tests/checks/icon.rs` (I1): `minus` moved from the "unused" list to the "used" list (the mixed Checkbox draws it). `circle-x` (used by SearchField as well as Banner) was already in the used list.
- `gallery/ui/gallery.slint`: three imports, three `export { Demo... }` lines, the three `StubPage` lines of checkbox, radio and search-field replaced by their pages.
- `gallery/src/pages.rs`: the three pages `Status::Ready`.
- `gallery/src/demo/mod.rs`: three `mod` lines, three `wire` calls, the three `stubs::command` arms replaced.

## 5. Findings for the other packages

1. **A component that inherits `Text` keeps its text as its accessible label even with `accessible-role: none`** (`KitText` is one). The testing backend's `find(label)` then returns the decorative text before the control that carries the same name (`role None`); the real accessibility tree skips role-none items, so Narrator is not affected, but a check that finds a control by label sees the text first. `FormRow`'s label and description are KitTexts, so TR1, TR2 and TR4 now look the switch up by label **and role** (`find_switch` in `switch.rs`). Widgets whose text equals their name (Checkbox, RadioGroup) use a plain `Text` for that reason. Fix if wanted (WP1's `type.slint`): give `KitText` a label that is empty unless its role is `text`. WP3, WP4, WP5: when a check finds a control by a label that a KitText also shows, add the role to the query.
2. **The testing backend measures text with its own metrics** (about 0.52 em a character, not the font's 0.6), so checks compare widths with each other (SG5) and never compute them from the font.
3. **A popover scales in from 98 % with a timer and a spring** (WP3): a check that points inside a popup must `advance(20)` (the timer that starts the animation fires, and the animation starts at the new time) and then `advance(400)`. CF6 does now; other pointer checks inside popups will need the same.
4. **`demo` and `demo-cmd` drive the main window only**, not the compare window: a `-compare.png` taken after a command shows the page in its initial state (the checkbox "mixed parent" picture differs between the two files for that reason).
5. `shots-hig-wp1.ps1` still shoots the `checkbox` page as `stub-checkbox` and expects `demo-cmd checkbox click` to be refused: both still hold (the page is real now, and `click` is not a Checkbox command), but the picture name is stale.
6. The gallery's title bar at **560 px** crops the Dark / Light switch and the Compare button (the `-narrow` pictures). Not WP2's code; the toolbar region of the bar needs its own overflow rule (WP4 / WP7).
7. For **WP5 (editor)**: ToggleRow rows need a `FormSection`; Slider rows are 24 px with the thumb centre 11 px in; a Segmented pane picker should be `toolbar: true; size: ButtonSize.small` (equal widths, capsule); a `SearchField` fits the theme list; ColorField trigger is 28 px and about 117 px wide with an alpha hex (a column narrower than that elides the hex); TextField's focus no longer shows an accent border.
8. For **WP6 (template)**: Settings rows are `ToggleRow` in a `FormSection` with `first: true`; the pane picker is `Segmented { toolbar: true; size: ButtonSize.small; }` with Title Case labels; the About pane's Sheet is WP3's. `Switch` keeps its 32 x 18 footprint, so nothing else moves.
9. Slint facts learned: `Rectangle` has `color` (deprecated alias): a component property called `color` is "Cannot override property"; a named element inside an `if` cannot be referenced from outside it (RadioGroup measures through a wrapper layout); `transform-origin` takes a point literal; `animation-tick()` is only read when its binding is evaluated.

## 6. Assertions that pinned v1 values, updated

- `slider.rs` SL2: the expected value of a drag uses the thumb centre, 11 px and `width - 22` (was 7 and `width - 14`).
- `color_field.rs` `at()`: the popup offset 46 became 50 (the trigger is 28 px again), and CF6 waits `advance(20); advance(400)` for the popover's scale-in (finding 3).
- `switch.rs` TR1, TR2: the switch is found by label and role (finding 1); TR2's "the hint is not a node" accepts the role-none text of the FormRow.
- `icon.rs` I1: `minus` is used now.
- `segmented.rs` SG5: widths are compared, not computed (finding 2).

## 7. Files

New: `crates/nuk/ui/checkbox.slint` and `search-field.slint` are filled (WP1 made them stubs), `gallery/ui/pages/w-{checkbox,radio,search-field}.slint`, `gallery/src/demo/{checkbox,radio,search_field}.rs`, `gallery/scripts/shots-hig-wp2.ps1`, this file.

Changed: `crates/nuk/ui/{switch,slider,segmented,text-field,meter,color-field}.slint`; `tests/ui/{p-switch,p-slider,p-segmented,p-text-field,p-meter,probe}.slint`; `tests/tests/checks/{switch,slider,segmented,text_field,meter,color_field,stubs,icon}.rs`; `gallery/ui/pages/w-{switch,toggle-row,slider,segmented,text-field,meter,color-field}.slint` (the matrices, copy and new states; the ColorField matrix is three to a row because the trigger got wider; the slider, checkbox and radio matrices are narrower so a 560 px window does not scroll them sideways); `gallery/ui/gallery.slint`, `gallery/src/pages.rs`, `gallery/src/demo/mod.rs` (section 4).

## 8. Shots

`docs/design/phase-hig-shots/` (dark main window and `-compare` for the light one): `{switch,toggle-row,checkbox,radio,slider,segmented,text-field,search-field}-{default,disabled}`, `color-field-default`, `meter-{default,peaks,progress,level-low}`, `checkbox-mixed-parent`, `search-field-typed`, and `<page>-narrow` at 560 x 640 for the ten pages. Taken with `--size 940,700` (the gallery has the v2 title bar and sidebar since WP4).

## 9. Owner checks added

1. Narrator on a Checkbox (S5, now buildable): "Mute, check box, not checked"; the mixed one: "All channels, check box, not checked, mixed" (the description carries "mixed").
2. Narrator on a RadioGroup: "Mode, radio group", an option "Auto, radio button, selected, 1 of 4"; a SearchField: "Search settings, edit" and, with text, "Clear, button".
3. The glass lens of the Slider while dragging, over both themes and a bright wallpaper: is the 30 x 20 lens legible against the track and the accent fill? (the ring is `border`, the glass is lite).
4. The knob and thumb springs with Windows animation effects on and off (off: they jump).
5. Equal-width Segmented with a long label next to short ones: does the widest label make the control too wide at 150 % scaling?
6. A Spinner next to text (HIG: "avoid labeling a spinning progress indicator"): does the step rate (12.5 per second) read as a spinner, not a flicker?

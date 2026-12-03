# Phase 3 WP2 notes: controls

Status: December 3, 2026. Spec: `phase-3-widgets.md` (sections 5.3, 5.4, 5.5, 5.14, 5.15, 5.16, 7, 8, 9, 11 "WP2"). Starting point: `phase-3-notes-wp1.md`. Test machine: Windows 11 Insider build 10.0.26300, femtovg-wgpu on DX12, scale 100 %.

Built: **Switch, ToggleRow, Slider, Meter (with MeterScale and ProgressBar), TextField, Segmented**. Check ids `SW1 SW2 TR1 TR2 SL1 SL2 SL3 SL4 ME1 ME2 ME3 ME4 TF1 TF2 TF3 TF4 TF5 SG1 SG2 SG3` all print PASS (the spec asks for SW1, SW2, TR1, TR2, SL1 to SL4, ME1, ME2, TF1 to TF5, SG1 to SG3; ME3 and ME4 are added).

## Files

Kit (`crates/nuk/ui`): `switch.slint` (`SwitchSkin`, `Switch`, `ToggleRow`), `slider.slint` (`SliderSkin`, `Slider`), `meter.slint` (`MeterTick`, `Meter`, `MeterScale`, `ProgressBar`, private `Sweep`), `text-field.slint` (`TextFieldSkin`, `TextField`), `segmented.slint` (`SegmentItem`, `SegmentedSkin`, `Segmented`; the private `SegmentRing` is gone, the audit follow-up uses `FocusRing { inset: true }`).

Tests: `tests/ui/p-{switch,slider,meter,text-field,segmented}.slint`, `tests/tests/checks/{switch,slider,meter,text_field,segmented}.rs`.

Gallery: `ui/pages/w-{switch,toggle-row,slider,meter,text-field,segmented}.slint`, `src/demo/{switch,toggle_row,slider,meter,text_field,segmented}.rs`, `scripts/shots-wp2.ps1`.

## Check output

```
cargo test -p nuk-tests --test slint | Select-String "^(PASS|FAIL|SKIP) (SW|TR|SL|ME|TF|SG)"   -> 20 lines, all PASS
RUSTFLAGS=-D warnings cargo build --workspace --all-targets      exit 0
cargo clippy --workspace --all-targets -- -D warnings            exit 0 (also -p nuk-gallery --features test-control)
cargo test --workspace                                           exit 0
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   no hits
run-watched.ps1 -Script shots-wp2.ps1                            "0 check(s) failed", watcher exit 0:
   foreground pid changes 0, foreground window changes 0, cursor clip changes 0
```

`shots-wp2.ps1` checks: 13 page states (default and disabled for switch, toggle-row, slider, text-field, segmented; default, peaks, progress for meter), each a PNG pair above 10 KB, and 9 live-demo commands whose events must arrive (`demo-cmd switch flip denoise` gives `toggled:denoise:on`, `slider set gain 5` gives `set:gain:5 dB`, `text-field set search hello world` gives `text:search:hello world`, `segmented select high` gives `selected:mode:high`, and so on), plus `meter level 0.3` accepted and `meter level 7` refused.

Pictures: `docs\design\phase-3-shots\<page>-<state>.png` (Liquid Dark) and `-compare.png` (Liquid Light), all 880 x 700, for `switch`, `toggle-row`, `slider`, `text-field`, `segmented` (`default`, `disabled`) and `meter` (`default`, `peaks`, `progress`), plus `meter-level-low`.

## Deviations from the contracts (each is the smallest change that keeps the behaviour)

1. **`Segmented`: no loops in Slint, so the cells do the work.** A `for` cannot search a model and code has no loops. `SegmentedSkin` therefore takes `value` (a string) instead of `checked-index`; each cell compares its own value and reports back `checked-index` and the thumb's place. The arrow keys use an unrolled search for the next choosable segment (`step`, up to **16 segments**). `SegmentedSkin` also carries the behaviour when `interactive: true` (the cells' geometry depends on their labels, so the behaviour cannot live in a second layout). `hovered-index` is kept (an index).
2. **`Segmented`: `forward-focus` goes through an entry scope.** The segments are repeated elements and Slint cannot point `forward-focus` at one of them. `focus-id` goes to the Tab-stop segment (the checked one). *Audit fix:* `segmented.focus()` did nothing; `Segmented` now has `forward-focus: skin` and `SegmentedSkin` a `forward-focus` to a small `FocusScope` (never a Tab stop, not clicked) whose `focus-gained` hands the focus to the Tab-stop segment through the cells' `focus-seq` request (SG4: `focus()` and a `KitFocus` request). Additive: `out focused-index` (which segment has the focus, -1 for none).
3. **`Segmented` used a local inset ring (`SegmentRing`) instead of `FocusRing { inset: true }`.** *Superseded:* FocusRing's inset form negated the constant -1 px, and the generated Rust held `- - 1f64` (`double_negations`, an error under `-D warnings`); `focus.slint` is fixed (`x: 0px - root.grow`), `SegmentRing` is deleted and `Segmented` uses `FocusRing { inset: true }` (the ring is 1 px inside the segment, as every inset ring of the kit).
4. **`Switch` and `Slider` and `TextField`: `tooltip` is not drawn.** (WP1: `Tooltip { text: ... }` needs `@markdown`.) `Switch.tooltip` is the accessible description when `description` is empty. *Resolved for Switch and Slider by the review follow-up (R4): both draw it; Slider got a `tooltip` property. TextField has none.*
5. **`TextField`: no right-click menu** (cut, copy, paste). The std LineEdit has one through `ContextMenuArea`; Ctrl+C/V/X/A/Z work. Not in the contract.
6. **`TextField`: no hover look over the text itself.** The `TextInput` takes the pointer over its own area, so the hover border (the `TouchArea` under it) shows only over the padding and the icon.
7. **`Slider`: no tabular figures**: Slint's `Text` has no font-feature setting. The value column is 46 px, right-aligned, so a changing value does not jump much. *Review follow-up (R5): the box is now as wide as the widest text the range can show (`value-box-width`, a hidden `Text` measures nines, sign and unit; `value-sample` for an app `value-text`), so the layout does not move; Meter got `value-sample` too. The digits themselves are still proportional.*
8. **`Slider`: a double-click** also moves the value to the first click's place before it resets; the reset is the last word and `released` is called with the default.
9. **`Meter`: faint zone bands** in the empty part of the track (the zone colours at 25 % alpha), as Better-Mic's `.track` does with its dim zone colours; not in the contract table but in the reference. Meter, MeterScale and ProgressBar are flat (no glass).
10. **`ProgressBar` indeterminate** is not an `animate` loop: `Sweep` computes the position from `animation-tick()` (a smoothstep on a triangle wave, 2200 ms period). An infinite `animate` needs a state flip to start, and the position from a Rust-side clock is not needed. It runs only while an indeterminate bar exists (the page makes it only in the `progress` state), so a static screen costs nothing; with `motion.fast == 0` (animations off) a still 30 % segment stands in. "Repeating only while visible" is "while instantiated": Slint has no visibility signal, an app puts the bar behind an `if`.
11. **`ProgressBar` value** is the percentage 0..100 as a number (`accessible-value` "45", min 0, max 100), so that AccessKit sets a numeric value (UIA RangeValue). `Meter` says its `value-text` ("-12 dB"), min 0, max 1, which AccessKit takes as a string (no RangeValue): the gap A6.
12. **Additions to the APIs** (all additive): `Switch.hovered`, `Switch.focus-visible`, `Switch.flip()`, `Switch.focus-by-pointer()`, `ToggleRow.flip()`, `Slider.pressed`, `Slider.focus-visible`, `Slider.shown-text`, `Meter.peak-color` (the marker colour, which the check reads), `Meter/MeterScale.label-width, value-width, gap` (to keep the two on one grid), `ProgressBar.segment-x` (*removed by the audit follow-up: its `changed x` handler redrew a hidden indeterminate bar at every frame; ME3 reads the segment's geometry from the element*), `TextFieldSkin.draw-text, text-x, text-pad`, `SegmentedSkin.interactive, focus-id, out checked-index, out focused-index`.
13. **Pages**: the state matrices have no column headers (the subtitle names the columns, as the Button page does). Rows that are wider than the page used to make Slint shrink the whole gallery window to the row's maximum width (a layout with fixed-width children and the default `alignment: stretch` has a maximum width, and the window follows it and never grows back). The pages use `alignment: start` layouts for that; WP1's Button page still has the effect (832 px wide shots) and any page with a fixed-width row in a stretch layout will have it.

## What the checks do (and what they do not)

- Keys through `Window::dispatch_event` (`key`, `type_text`, `chord`), pointer through `click_at` and `mock_drag`, accessibility through the element search API, time through `advance`. ME3 samples the sweep over two periods (range 0 to 70 %, it moves).
- A drag (`SL2`) presses at the element's centre, which is the track's centre, then moves; the expected value is computed from the geometry.
- TR1 clicks 120 px left of the row's switch (the text side) and checks the click on the switch itself flips it once only (the row's own `TouchArea` is below the switch's).
- SG2 uses `chord(Shift, Tab)`: Slint maps it to the previous focus.

## Slint gaps and traps found

- **A child with `width` and no `x` is centred** (a Rectangle inside a Rectangle): fills and lit parts of Slider, Meter and ProgressBar need `x: 0px`. The first gallery run showed the fills starting mid-track.
- **No loops** in functions and callbacks; `%` is not an operator (`Math.mod`, which returns a float, so `Math.floor(...)` for an index). `let` and recursion-free helper functions work. Unrolled searches (Segmented) are the way.
- **A property of a non-root element** may be declared (`private property` inside a `for` cell) and `changed` handlers work on any element, so a repeated cell can report to its component (Segmented's thumb).
- **`TextInput.key-pressed` is called first**, and `reject` lets the default go on; Escape (not handled by the TextInput) bubbles on to the parent `FocusScope`, which is what TF3 shows.
- **AccessKit takes a numeric `accessible-value` as a number** (`value.parse()`), anything else as a string. Slider with a unit ("12 dB") is a string: no RangeValue (A6). A slider with no unit gets a numeric value.
- **The focus item of a TextField is the `TextInput`**, the wrapper element with `accessible-role: text-input` is its nearest accessible ancestor, so Narrator reads the wrapper (this is how the std LineEdit does it). The wrapper has to be an ancestor of the TextInput.
- **`FocusScope` without `focus-on-tab-navigation`** around a field would be a Tab stop of its own; the probe's one has it off.
- **`KitFocus.text-editing`** was a plain `bool` (two fields that take and lose the focus in one turn depended on the order of the `changed` handlers). *Superseded:* it is now derived from a counter, `KitFocus.editors` (`begin-edit()` / `end-edit()` from `TextField`; `text-editing` is true while `editors > 0`); TF5 checks field to button to field and field to field.
- `animation-tick()` is the way to a looping animation that does not need a state flip.
- `FocusRing { inset: true }` generated `- - 1f64`; fixed in `focus.slint` (see deviation 3).

## For the other packages and WP6

- **Typical page (WP6):** `Switch`, `ToggleRow`, `Slider`, `Segmented` and `TextField` are the building blocks; none of them reads `Theme.t.glass.*`. `Segmented` is two lite surfaces (track and thumb). `Segmented` takes at most 16 segments.
- **`Segmented`, `Select`, `Tabs`**: a focus ring inside a group is `FocusRing { inset: true }` (the double negation is fixed; Segmented, Select, Menu and Tabs all use it).
- A `Switch` inside a card header (WP4): `Switch` is 32 x 18 and brings its 6 px hit margin (the `TouchArea` is taller than the switch, so keep 6 px of room above and below it).
- A page whose rows are wider than its area must use `alignment: start` layouts (deviation 13), or the gallery window shrinks.
- `ToggleRow.flip()` and `Switch.flip()` click from code like `Button.click()`.

## Owner checks for WP2 (manual, `cargo run -p nuk-gallery`, not quiet)

FastPass (Accessibility Insights) on the six pages in both themes: 0 failures except the known gaps A6 (Slider and Meter value text replaces the numeric value) and A7 (no Focus action on switch and radio roles). Note in the owner-checks file each of these specifically:

1. **Switch**: role "switch", name from `label`, `checkable`/`checked`. FastPass may flag the missing Focus action (A7). Tab reaches it; Narrator's "set focus" may not.
2. **ToggleRow**: the texts must not be read twice. Expected: one stop, "Launch on Windows startup, switch, off", and the hint as the description.
3. **Slider**: role "slider", name, value. With a unit, the value is text, so there may be no RangeValue pattern (A6). Without one it is numeric (the Pan slider has text, the Mix slider does not). The increment/decrement/set-value actions.
4. **Meter / ProgressBar**: role "progress bar"; "In, progress bar, -12 dB". The Meter has no live region (30 Hz); an updating meter should not be chatty (check it does not announce each change).
5. **TextField**: role "edit", name, placeholder, the error read as the description. FastPass should find the keyboard focus on the wrapper's name. Check Ctrl+Z in a field while a toast offers an undo: the field keeps it (the `text-editing` flag).
6. **Segmented**: "Mode, radio button, Auto, selected, 1 of 4" (position in set), arrows move and speak; a state-only segment is read as disabled; Tab goes in at the selected one and out in one step. A7: no Focus action on radio buttons.

Narrator wording per spec 9.4 (to compare, not asserted): Switch / ToggleRow "Launch on Windows startup, switch, off" then Space "on"; Slider "Gain, slider, 12 dB"; Meter "In, progress bar, -12 dB"; TextField "Search settings, edit, Search settings"; Segmented "Mode, radio button, Auto, selected, 1 of 3".

Pointer feel (hover and press cannot be scripted): Switch hover ring and the 6 px margin above and below; ToggleRow hover fill over the whole row, also while the pointer is on the switch; Slider thumb growth on hover and press, drag outside the track still follows, double-click resets (Gain only); TextField caret and selection with the mouse, the hover border only over the padding (deviation 6); Segmented thumb slide over 150 ms, hover text colour. With Windows "Animation effects" off: the switch knob, the segmented thumb and the sweep jump or stop (the indeterminate bar shows a still segment).

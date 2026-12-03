# Phase 3 WP3 notes: overlays (Select, Menu, Dialog, Drawer)

Status: December 3, 2026. Spec: `phase-3-widgets.md` (sections 4.5, 4.6, 5.6, 5.8, 5.12, 5.18, 9.1, 11 "WP3"), WP1 facts in `phase-3-notes-wp1.md`. Test machine: Windows 11 Insider 10.0.26300, femtovg-wgpu on DX12, scale 100 % only (125 % and 150 % are the owner's check).

Owner answers (section 14) applied: Tab closes an open Select and keeps the focus on the trigger, a second Tab moves on (SE5); an outside click only closes a popup; an open Dialog blocks the whole window outside its area, the title bar too (DI4); the kit owns the Drawer footer (note and Done) and header.

## Files

Kit (`crates/nuk/ui`): `select.slint` (`Select`, `SelectSkin`, `SelectOption`; private `OptionRow`, `SelectList`), `menu.slint` (`Menu`, `MenuRowSkin`, `MenuEntry`, `MenuEntryKind`; private `MenuItemRow`, `MenuList`), `dialog.slint` (`Dialog`, `DialogFocus`), `drawer.slint` (`Drawer`, `DrawerMode`).
Tests: `tests/ui/p-{select,menu,dialog,drawer}.slint`, `tests/tests/checks/{select,menu,dialog,drawer}.rs`.
Gallery: `ui/pages/w-{select,menu,dialog,drawer}.slint`, `src/demo/{select,menu,dialog,drawer}.rs`, `scripts/shots-wp3.ps1`.

## Check output

`cargo test -p nuk-tests --test slint` (the whole binary, all families, now prints no `FAIL` and no `SKIP`):

```
PASS SE1 .. SE8   PASS MN1 .. MN5   PASS DI1 .. DI7   PASS DR1 .. DR6
PASS P0 I1 I2 PO1..PO7 (unchanged)
```

Workspace: `RUSTFLAGS=-D warnings cargo build --workspace --all-targets` ok, `cargo clippy --workspace --all-targets -- -D warnings` ok (also `-p nuk-gallery --features test-control`), `cargo test --workspace` ok, the `Theme.t.glass` grep prints nothing, `cargo build -p nuk-gallery` ok.

GUI: `run-watched.ps1 -Script shots-wp3.ps1`: `0 check(s) failed`; watcher: foreground pid changes 0, foreground window changes 0, cursor clip changes 0, exit 0. The script takes 24 pictures (12 states x dark and `-compare` light) and drives the live demos with `demo-cmd` (select pick, menu toggle/activate, dialog open/accept/cancel, drawer open/close) and checks the `demo-event` lines.

Pictures, `docs\design\phase-3-shots\`: `select-{default,open,open-long,empty}`, `menu-{default,open}`, `dialog-{default,open,open-busy}`, `drawer-{default,docked,overlay}`, each as `<name>.png` (Liquid Dark) and `<name>-compare.png` (Liquid Light).

## DR4: the Drawer sentinel hop (the [U] of section 4.6)

**It works, with no Timer fallback.** The sentinels are two zero-size `Focusable`s with `focus-on-tab-navigation` (the default) and `enabled: is-overlay && open`; a `changed has-focus` handler on each focuses the kit's button (end sentinel -> close button, start sentinel -> Done). On Slint's testing backend: Tab from Done lands on Close, Shift+Tab from Close lands on Done, after one `settle()` (the change handler runs in the same event-loop pass, so no frame shows the sentinel). Three more Tab presses stay inside, the opener behind the overlay is never reached, and a closed Drawer (`visible: false`) takes no focus at all (Slint skips hidden items in Tab navigation, `window.rs:1728-1732`). Not measured: the same hop on the real winit window with the real keyboard (owner check below).

## New Slint facts found (for the next author)

| # | Fact |
|---|---|
| T1 | **Compiler panic**: an element that was inlined into a popup through `@children` calls `focus()` (or any builtin function) on another such element: `llr/lower_expression.rs:50 "Could not find component"`. The fix is structural: the list lives in a component of its own (`SelectList`, `MenuList`, both `inherits Focusable`) whose `Timer` calls `root.focus()`. Reading such an element from outside is the known compile error; this is the same rule biting at lowering time. `PopupPanel` is safe because its `focus()` is local. |
| T2 | **Compiler panic**: a property of an array type with an empty literal default (`property <[T]> x: [];`) crashes the const-propagation pass (`const_propagation.rs:470 debug_assert`, debug compiler only). Declare it without a default (`property <[T]> x;`) to get an empty model. Hit in `p-select.slint`. |
| T3 | `Rectangle` has no `rotation-angle`; `rotation-angle` is deprecated on `Image`. Use `transform-rotation` (on an `Image`) and `transform-scale` (works on a `Rectangle`, used by the Dialog panel). `Icon` is a Rectangle (WP1 deviation 3), so the Select chevron is a plain `Image`. |
| T4 | An element id that equals a builtin enum value name (`list`) cannot be used as `accessible-role: list`. Rename the id (`lst`). |
| T5 | `focus-lost` does not reach elements that a closing popup destroys. State kept from `has-focus` (`focused-row`, `cancel-focus`, `primary-focus`) goes stale: the owner of the state resets it when the popup closes or opens. |
| T6 | A child with an explicit `width` and no `x` is centred in its parent, not put at 0 (a 1 px line in the docked Drawer showed in the middle). Always give `x`, `y` and `height` to such parts. |
| T7 | Slint has no loops, so "the next enabled option" cannot be a function. Select and Menu use a hidden zero-size element per option or entry (outside the popup, so it exists while the list is closed) that answers a walk request in a `changed` handler; the answers are reduced into the active index when a `commit` counter ticks (the commit is read in a `changed commit` handler, which runs once the batch is done, so a result equal to the previous one is still delivered). The same elements track the index of `value`. Cost: N tiny elements per Select or Menu; the walk lands one change-handler pass after the key (headless checks call `settle()` after each key; in the real loop it is the same iteration). |
| T8 | `accessible-role` cannot depend on a property (WP1 trap), so the Drawer has one role for both modes (deviation 6). |
| T9 | `Button.focus()` and `Focusable.focus()` called from a `Timer` inside a popup work when the call is inside the same component (`Dialog`'s Timer focuses its own Cancel button; `Drawer` calls `close-btn.focus()` from its own Timer). |
| T10 | The generated-Rust `double_negations` lint of `FocusRing { inset: true }` (`x: -(-1px)` folded into `- - 1`) bit this package first and was fixed by the orchestrator in `focus.slint` (`x: 0px - root.grow`). No workaround of mine remains in the kit files. |

## Behaviour as built

**Select.** Trigger = `SelectSkin` (field fill, 1 px `line-strong`, open: `accent` border, chevron turning 180 degrees, outside focus ring following `radius.control`) plus a `Focusable` (`combobox`, label, `accessible-value` = current label or placeholder, `expandable`, `expanded`, default and expand actions open it). List = a `Popover` (`match-width`, `align: start`, minimum width 280, the spec values) holding a `SelectList`: one `Focusable` that takes the keys (bubbled from the rows) and rows that are `Focusable`s (`list-item`, `item-selectable/selected/index/count`, `enabled`, description = `reason`). The active row takes the real focus one 2 ms tick after the list exists (the panel takes it at creation; the tick comes later); hover moves the active row and the focus with it (no ring: the ring shows only when the keyboard drove the list); `ensure-visible` is the builtin one on the row (`body.ensure-visible(ScrollBehavior.instant)`), so a long list opens scrolled to the current option. Empty list: "Nothing to choose from." and the list scope holds the focus (Escape and Tab still work, SE8). `selected(value)` fires only when the pick differs from `value`.

**Menu.** Same machinery, with wrap: Down/Up/Home/End over enabled `item` entries only (separators, headings, disabled items are skipped); Enter/Space `activated(id)` then close; Escape and Tab close; opened by keyboard (`show(true)`) the first item takes the focus, by pointer (`show(false)`) the list takes it and the first Down/Up goes to the first/last item (MN1). Rows: icon, label (medium), optional detail line (`font.small` `faint`), badge pill (`accent-soft`); headings are uppercase `font.small` with `label-tracking`; separators 1 px `line`. `MenuRowSkin` draws one item row from plain flags (`entry`, `active`, `focus-visible`).

**Dialog.** `PopupWindow` with `close-policy: no-auto-close`, as big as the `Dialog` element; `GlassScrim` + a thick elevated panel, padding 22/24/20, width `min(panel-width, area - 48)`. Escape, scrim and Cancel close the dialog and then call `cancelled()`; the primary button calls `accepted()` and leaves it open (the app calls `close()`); with `busy` the buttons are disabled and Escape and the scrim do nothing at all. Cancel (or primary, `initial-focus`) takes the focus one tick after the panel exists. Fade and scale 0.98 -> 1 over `motion.normal` on a wrapper; close is instant.

**Drawer.** In-window layer, last child of the stage, `clip: true`. Docked: only the panel (lite, flat, 1 px `line-strong` at its left edge) draws and everything else gets the pointer; overlay: `GlassScrim` over the stage (press closes), thick elevated panel whose right-hand corners are pushed past the stage edge, slide-in over `motion.slow`, close instant. Header (title, ghost close button "Close <title>", description "Close (Esc)"), scrolling body, footer (note, primary Done). Focus in: `KitFocus.request(initial-focus-id)` or the close button; out: `KitFocus.request(opener-focus-id)`. `reserved-width` = `panel-width` (at most the stage width) while docked and open, else 0.

## Deviations from the spec (each is the smallest change that keeps the contract)

1. **Dialog does not close itself.** *Resolved 2026-12-03 (owner decision, spec 5.12 "Closing").* This was the first build: `cancelled()` / `accepted()` did not close the popup and the app answered with `close()`. Now Escape, the Cancel button and the scrim close the dialog themselves and then fire `cancelled()` (nothing while `busy`); the primary button only fires `accepted()` and the app calls `close()` when it is done (so it can validate or show `busy` first). Checks DI3, DI4, DI5 changed and DI8 added.
2. **Additive public API** (nothing in the spec's API changed): `Select.choose(value)` and `Menu.activate(id)` (pick/activate as a click would, so the gallery's `demo-cmd` drives the real path; they use the same walk), plus read-only hooks the checks use: `Select.active-index`, `focused-row`, `focus-visible`; `Menu.active-index`, `focused-row`; `Dialog.cancel-focus`, `primary-focus`; `Drawer.close-focus`, `done-focus`.
3. **Menu position in the set counts every entry**, headings and separators included (`item-index` = index in `entries`, `item-count` = `entries.length`). A count of the items alone needs a prefix sum Slint cannot compute (T7 could be extended, not worth it). Narrator reads "Noise gate, button, 2 of 8" in the probe; with headings the numbers are larger than the number of actionable items.
4. **Disabled option reason** (`SelectOption.reason`) is the accessible description only: Slint tooltips are not drawn in Phase 3 (WP1 deviation 10). *Resolved by the review follow-up (R4): the list also draws the reason as a tooltip bubble after 500 ms of the pointer on the row (`Select.reason-tip`, check TT8).*
5. **`Menu.min-panel-width` is 260** (the spec says "like Popover", 280): a menu of short labels looked wide at 280. One literal in `menu.slint`.
6. **Drawer role is `complementary` in both modes** (spec: `complementary` docked, `groupbox` overlay): T8. The overlay therefore has the landmark role and no modal-group semantics (gap A2 covers that anyway).
7. **Drawer focus-out when closed by a close that did not come from the kit** (the app sets `open` itself): handled in `changed open`, so it also runs then. `closed()` is emitted from the same place (once per close, whoever closed it).
8. **Dialog: the scrim covers the `Dialog` element**, as the spec says ("the app gives it the area"). The gallery gives it the page, so the nav column is not dimmed but is inert (Slint swallows every press outside the popup, S5): the pictures show the dimmed page only.
9. **Select trigger radius** is `radius.control` (10 px), not the capsule, as the spec says; it sits next to capsule buttons, which looks intended in the pictures.

## Slint gaps (section 7.2) as met here

A1 (no menu roles): Menu is a list of buttons, checked in MN5. A2 (no dialog role, no `aria-modal`): Dialog is a group with title and description (DI7); focus is trapped (DI2) and the rest of the window is inert for the pointer; a screen reader's scan mode may still read behind it. A4 (no active-descendant): solved by real focus (SE1: `focused-row`). A8 (no "focus next"): SE5. A12 (a press outside is swallowed): kept as decided; the Select trigger click while open therefore only closes the list.

## Owner-check items for these widgets (section 9.4)

Narrator (Win+Ctrl+Enter, Tab and arrows), expected speech, to be confirmed on the gallery pages:

- **Select**: on the trigger "Noise model, combo box, collapsed, Standard" (the label, then the value). Down: "expanded", then the active row "Standard, list item, 2 of 4, selected" [wording U]; Down onto the disabled option is skipped; Enter: back on the trigger "Noise model ... Deep". The disabled option "Beta model" is read as unavailable with its reason as the description.
- **Menu**: opened by keyboard on "Noise gate, button, 2 of 8" with the detail as the description; headings are plain text; "Denoise" is read as unavailable; Escape returns to "Add filter, button".
- **Dialog**: "Pair a new Switch?, group" with the description, then "Cancel, button"; Tab cycles Cancel and Pair only; Escape returns to the opener button. (The group's role is not `dialog`: Narrator may announce a group, not a dialog.)
- **Drawer**: overlay: Tab never leaves (Close, body, Done, back to Close; the sentinel hop must not be heard as a stop on an unnamed element: please listen for a silent or spoken stop); docked: Escape closes and the "Settings" button is spoken.

FastPass (Accessibility Insights) per widget, Liquid Dark and Liquid Light: combobox with expanded state and its list; list items with selection and set position; buttons in the menu; group names (Dialog, panel of the popups); landmark name (Drawer). Expected known gaps: A1, A2.

Hands-on (headless cannot show them): real pointer hover in the Select list (the focus follows the hover; the ring must not show), Select scrolled list near the bottom edge, Menu flip near the bottom, Drawer overlay slide-in and the Tab hop with the real keyboard, "Animation effects off" (the popups, the dialog and the drawer must appear without motion), 125 % and 150 % (the inset rings must not be cut; the overlay Drawer's panel must still reach the right edge without a visible gap or rounded corners).

## What other packages and WP6 must know

- **Using them in an app** (all four are in `crates/nuk/ui/<family>.slint`, no other family is imported): `Select { options: …; value <=> state; label: @tr("…"); selected(v) => … }` (bind `value` two-way); `Menu` goes in the same box as its anchor, `anchor.clicked => menu.toggle(false)` and a key handler on the anchor calls `menu.show(true)`; `Dialog { width: parent.width; height: parent.height; … }` over the content area, the `accepted` handler calls `dlg.close()` when the app is done (Cancel, Escape and the scrim close it themselves, then `cancelled` fires); `Drawer { open <=> state; … }` last in the stage, content width `stage.width - drawer.reserved-width`.
- **Drawer and focus ids**: `initial-focus-id` and `opener-focus-id` use `KitFocus.request` directly (pure Slint), so they work without `focus_glue!`; the target widget needs a `focus-id` (Button, Select and the other kit controls have it).
- **Nothing in a Drawer's `@children` is built lazily** (Slint cannot put `@children` under an `if`): heavy body content goes behind the app's own `if drawer.open`. While closed the Drawer is `visible: false`, so its controls are out of the Tab order.
- **Popup content cannot be read from outside** (T1/T5): an app that wants the state of a control inside a Dialog's `@children` writes it from inside (the `Echo` pattern of `p-popover.slint`).
- **`demo-cmd` reaches the main (dark) window only**; the light compare window follows `demo <page> <state>` only. The new pages take both through their states, so every picture has a dark and a light version.
- **I1** (WP1's icon check) forbids `sliders` in the probes: `p-menu.slint` uses `Icons.plus`. The gallery pages use any icon (the check reads the test binary only).
- **A first GUI run under heavy CPU load** (other packages compiling) made the first `shot` of a fresh page take more than 8 s once. `shots-wp3.ps1` gives `shot` 30 s. If another script sees "no answer to command N", that is the first thing to try.
- WP6 `typical` page: a `Select` and a `Menu` fit the typical screen as they are; the blurred-surface budget counts the open popup (one regular surface per open Select or Menu) and the Dialog or overlay Drawer (one thick surface plus the scrim).

## Re-running

```powershell
cargo test -p nuk-tests --test slint | Select-String "^(PASS|FAIL|SKIP) (SE|MN|DI|DR)"
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp3.ps1     # pictures, exit 0
```

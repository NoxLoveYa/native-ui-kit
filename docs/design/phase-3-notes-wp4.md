# Phase 3 WP4 notes: feedback (Toast, Banner, Card)

Status: December 3, 2026. Spec: `phase-3-widgets.md` (section 5.9 to 5.11, 6, 7, 8, 9, 11 "WP4"). WP1's outcomes: `phase-3-notes-wp1.md`. Test machine: Windows 11 Insider build 10.0.26300, femtovg-wgpu on DX12, scale 100 % only (125 % and 150 % are the owner's manual check).

## What was built (files)

- `crates/nuk/src/toast.rs`: `ToastQueue` (timer, hold, undo, `attach`, new `attach_with`), `ToastView`, `ToastTarget`, `ToastActions`, `toast_glue!` (unchanged), 10 unit tests (`cargo test -p nuk toast`).
- `crates/nuk/ui/{toast,banner,card}.slint`.
- `tests/ui/p-{toast,banner,card}.slint`, `tests/tests/checks/{toast,banner,card}.rs`.
- `gallery/ui/pages/w-{toast,banner,card}.slint`, `gallery/src/demo/{toast,banner,card}.rs`, `gallery/scripts/shots-wp4.ps1`.

## Check output

`cargo test -p nuk-tests --test slint`: **TO1 to TO8, CA1 to CA5, BA1, BA2: all PASS.** `cargo test -p nuk toast`: 10 passed. `cargo test -p nuk-gallery`: 18 passed (including the two new command-map tests). `Select-String "Theme\.t\.glass"` over the kit files: no hits. `shots-wp4.ps1`: 0 check(s) failed (see the watcher note below).

Not mine, seen in the same runs (reported to the orchestrator):

- **I1 FAILS**: the icon `sliders` is in the test binary. `tests/ui/p-menu.slint` (WP3) and `tests/ui/p-tabs.slint` (WP5) use `Icons.sliders`. WP4's probes use `link`, `up`, `down`, `close`, `undo` only.
- *Fixed: `focus.slint` now has `x: 0px - root.grow`, `FocusRing { inset: true }` is used by Select, Menu, Tabs and Segmented, and the workspace builds clean under `-D warnings`.* **`-D warnings` and clippy failed on `double_negations`** in the generated code (`((- - 1f64))`): `FocusRing { inset: true }` in `menu.slint:93` and `select.slint:185` (WP3) makes `x: -root.grow` of WP1's `focus.slint` a constant `-(-1px)`. `tabs.slint:72` already works around it with `inset: root.width > -1px`. The fix belongs in `focus.slint` (`x: root.inset ? 1px : -(offset + width)`, not a negation of a constant). With `-A double_negations` the workspace build and clippy (also `--features test-control`) are clean.

## Deviations and decisions

1. **`Toast.max-width` is the builtin property**, not a declared one: a component cannot declare `max-width` ("Cannot override property"). `Toast` sets `max-width: 560px` on its root; an instance overrides it (`Toast { max-width: 480px; }`). Same trap as `ScrollArea.max-height` in the WP1 notes. *Changed by the review follow-up (R3): that root set `width` and `max-width` and a bare `Toast { }` (no `x`/`y`) did not compile. The root now sets `width: min(limit-width, ...)` with its own `limit-width` (the names `max-width` and `maximum-width` are both builtin), and places itself at the bottom centre of the window (`bottom-gap`) unless the instance sets `x`/`y`.*
2. **`ToastQueue::attach_with(set, wire)` (new, additive).** `attach<T>` is built on it. The check crate cannot implement `ToastTarget` for the generated `ToastProbe` (orphan rule), so the checks write the glue out through `attach_with`; the real `toast_glue!` is exercised by `ProbeWindow` (compile) and by the gallery (`attach` on both windows).
3. **Undo button = ghost `Button` with `checked: true`.** `ButtonSkin` draws accent text for `checked` on a ghost button; `Button` has no accent-text kind. `toggle` stays false, so `accessible-checkable` is false (TO7 checks it). A later `ButtonKind` or `tint` property of WP1 would replace the trick.
4. **`Card` draws its own header switch (`CardSwitch`, private, the 5.3 look).** A kit family does not import another family, and WP2 builds `Switch` in parallel. WP6 may swap in `Switch`. Its role, name, Space and Enter match the Switch contract.
5. **Card summary cap is 240 px, not 55 %.** A `max-width` that reads the header's own width is a Slint binding loop (compile error). The title keeps `min(its width, 96 px)` when the header is tight, so the summary gives way first.
6. **Added (additive):** `Card.toggle()` (public, same rules as a click: collapsible and not locked), `Card.has-focus`, `Card.focus-visible`, `Card.chevron-start`, `Banner.trigger-action()` and `Banner.dismiss()` (public: an app's shortcut, and the gallery's demo commands), `Toast.held` (out). `CardHeaderSkin` also has `collapsible`, `chevron-start`, `summary-warn`.
7. **A locked card's header is not focusable** (`Focusable.enabled: collapsible && !locked`, the kit rule "disabled is not focusable"); the reference keeps it focusable with `aria-disabled`. `accessible-enabled` is false (CA2).
8. **`Toast` hold = pointer over the toast (a `TouchArea` around the content, so the buttons count) or focus on Undo/Dismiss, only while the toast is open.** A new toast re-asserts a hold that is still true (`changed seq`), because Rust forgets the hold at every `show`. After a click on Dismiss the hidden button may still hold the focus; `held` is gated by `KitToast.open`, so the next toast is not held (TO8).
9. **Toast animation is a wrapper** (opacity and y, 0 then `motion.normal`, started one 16 ms tick after the toast appears so it is animated; out is instant: `duration: shown ? normal : 0ms`). The root keeps the app's `x`, `y`.
10. **`Banner` body in `@children` is inside a `VerticalLayout` under the text;** the headline's accessible name is `title. detail`; the detail text is `accessible-role: none` (not read twice).
11. **Gallery toast page:** the page asks Rust through `DemoToast.request(state)` (from `init` and from `changed Gallery.demo`, because a page made by `demo toast <state>` sees the state at init); Rust's thread-local `ToastQueue` is attached to both windows, only the main window's callback is wired. Banner and Card demos use `Holder`-style invisible, 0-high wrappers so the page's commands can reach every widget.
12. Demo states: toast `default`, `toast`, `toast-undo`, `toast-long`; card `default`, `skins` (scrolled to the CardHeaderSkin matrix); banner `default`. Extra pictures: `card-collapsed`, `banner-dismissed` (after the demo commands).

## Slint gaps and findings

- A `Text` with `max-width: parent-width * 0.55` in a layout is a binding loop; use a length or layout stretch.
- `Text.max-lines: 3` with `overflow: elide` is the 3-line clamp of the toast. In the picture `toast-long` the text is exactly 3 lines (it ends on its last word), so the ellipsis case itself is **not shown**; the clamp is Slint's own feature but unverified here. A longer text in `demo/toast.rs` (`LONG`) would show it.
- A forward reference to a component declared later in the same `.slint` file is an error ("Unknown element"): declare helpers first.
- `transform-rotation` works on a `Rectangle`-based component (`Icon`); the chevron animates over `motion.fast`.
- `accessible-live-region` is a normal (bindable) property of the enum `AccessibleLiveness` (`off`, `polite`, `assertive`); the testing backend reads it (`accessible_live_region()`).
- An invisible item is still in the AccessKit tree, marked hidden (`accesskit.rs:776`). The Toast message node therefore exists hidden while no toast shows and becomes visible with the new text; whether that raises the UIA live-region event is the first owner check below.
- `KitRoot` Ctrl+Z (`KeyBinding`) works from a focused descendant in the headless backend (TO5, `chord(&ui, &[Key::Control], "z")`).

## Pictures

`docs\design\phase-3-shots\` (git-ignored): `toast-{default,toast,toast-undo,toast-long}.png`, `card-{default,skins,collapsed}.png`, `banner-{default,dismissed}.png`, each with `-compare.png` (Liquid Light). Made by `shots-wp4.ps1` (`--compare --size 880,700`).

**One layout fix was made after the pictures and is not shot again.** The "Noise gate" card of the first run showed its title squeezed to "…" (title, badge, summary, switch and three actions in a 330 px column). The fix: the title's `min-width` (`min(preferred, 96px)`), the summary's `min-width: 0`, and the demo card is now "Gate" without a summary. The headless checks pass with it; the new picture is needed (re-run `shots-wp4.ps1`).

## Watcher result of the run

`run-watched.ps1 -Script shots-wp4.ps1`: the script passed every check (0 failed), the **watcher exited 2**: `foreground pid changes: 2`, `foreground window changes: 0`, `cursor clip changes: 0`. The two changes were `9584 'another app'` to `8496 ''` to `26508 'another app'`, 22 s into the run; the gallery's own log lines show `fg_pid_before == fg_pid_after` for every `quiet-shown`, and neither pid is the gallery's. Most likely the owner (or a notification) switched windows. As the brief says, **no GUI run was made after it**; the orchestrator decides about a re-run (see "one layout fix" above).

## Owner checks (manual, `cargo run -p nuk-gallery`, not quiet)

Toast, page `Toast`:

- **Is the message spoken without moving the focus?** Click "Saved" (or press the button from the keyboard): Narrator should say "Preset saved" (polite live region, A3). Repeat with "Removed, with Undo": "Removed Denoise from the chain". If nothing is spoken, W-R4 applies (move the announcement to a UIA `RaiseNotificationEvent` helper in `nuk-shell`, a later phase).
- Tab order: the Undo button, then Dismiss, last in the page. Narrator: "Undo, button, Undo (Ctrl+Z)" (the description is the tooltip text) and "Dismiss, button".
- Pointer feel: hover the toast: the timer waits; move away: it starts over in full (4 s + 40 ms per character). Hover a button of the toast too (the hold must not flicker between the toast and its buttons).
- Ctrl+Z with the focus anywhere on the page runs the Undo; not while a text field is edited (no text field on the page; the Shell and TextField pages have one).
- Animation effects off (Windows Settings): the toast appears without motion.

Card, page `Card`:

- "Denoise, button, expanded" (header), Enter: "collapsed". The card group is read as "Denoise, group". A folded card with a warning summary: the description says "warning: Not found". The locked card: "Locked open, button, expanded, unavailable".
- The header switch: "Denoise enabled, switch, on" (no UIA Focus action on switch roles, A7). The actions: "Move down, button" (disabled ones "unavailable").
- Hover and focus ring on the header button (inside the card, radius 6), chevron turns over 120 ms; collapse all / expand all.

Banner, page `Banner`:

- An error banner: use "Show them all again" and the commands to bring it back; Narrator should say it when it appears (assertive); the others politely. The banner's name is "title. detail".
- Tab: the action and Dismiss buttons are stops, the banner itself is not.

FastPass (both themes): expected 0 failures on these three pages except the known gaps A1 to A3 (no `status` or `alert` role, live regions); record the result in `phase-3-owner-checks.md` (WP6).

## What other packages and WP6 must know

- **Placing the Toast:** put `Toast { }` (bottom centre of the window) or `Toast { x: …; y: …; }` last in the window's tree (inside `KitRoot`; `limit-width` is the maximum width, not `max-width`), and call `toast_glue!` and export `KitToast` from the app's main `.slint` (the gallery does both). The gallery's Toast lives in `w-toast.slint`, because `gallery.slint` is WP1's: the toast shows on the Toast page only. WP6's `typical.slint` places one of its own and may use `crate::demo::toast`'s queue pattern (a `thread_local!` queue attached to every window).
- **Text fields:** a `TextField` must set `KitFocus.text-editing` while it has the focus (TF5 does), or Ctrl+Z would run the toast's undo in a text field.
- **Card:** for a switch, the header switch is `CardSwitch` (a local copy of the Switch look). Apps put heavy body content behind `if card.expanded:`.
- **Focus order:** `Card` has one Tab stop for the header, then the switch, then each enabled action.
- **I1 and `double_negations`:** see "Check output".

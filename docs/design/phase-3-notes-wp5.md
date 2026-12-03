# Phase 3 WP5 notes: navigation and lists

Status: December 3, 2026. Spec: `phase-3-widgets.md` (section 5.13 TitleBar, 5.17 Tabs, 5.19 ReorderList, 6 `nuk::reorder`, 9.1 checks TA, RL, TB, P4; section 11 "WP5"). WP5 built Tabs, ReorderList (with ReorderRow, `ReorderMath` and `nuk::reorder::move_in`) and the v1 TitleBar, their probes and checks, three gallery pages and `shots-wp5.ps1`. Test machine as in the WP1 notes (Windows 11 build 10.0.26300, femtovg-wgpu, scale 100 %).

## Files

Kit (`crates/nuk`): `ui/tabs.slint` (`TabItem`, `Tabs`, `TabPanel`, `TabSkin`), `ui/reorder.slint` (`ReorderMode`, `ReorderState`, `ReorderMath`, `ReorderList`, `ReorderRow`), `ui/title-bar.slint` (v1), `src/reorder.rs` (`move_in` and its unit tests).

Tests: `tests/ui/p-{tabs,reorder,title-bar}.slint`, `tests/tests/checks/{tabs,reorder,title_bar}.rs`.

Gallery: `ui/pages/w-{tabs,reorder-list,title-bar}.slint`, `src/demo/{tabs,reorder_list,title_bar}.rs`, `scripts/shots-wp5.ps1`. No shared file was edited.

## Check output

| Check | Result |
|---|---|
| `cargo test -p nuk-tests --test slint`: `P4 TB1 TB2 TB3 TA1 TA2 TA3 RL1 RL2 RL3 RL4 RL5 RL7 RL8` | all PASS (RL6 is the Rust unit test below) |
| `cargo test -p nuk reorder` | 4 passed (`moves_forward_and_backward`, `moves_to_the_ends`, `ignores_nothing_to_do`, `a_reported_move_reproduces_the_final_order`) |
| `cargo test -p nuk-shell --all-features` | 34 passed, the hit-test unit tests included |
| `RUSTFLAGS=-D warnings cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, clippy of the gallery with `--features test-control`, `cargo test --workspace` | pass |
| `Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint \| Select-String "Theme\.t\.glass"` | no hits |
| `run-watched.ps1 -Script shots-wp5.ps1` | exit 0, `0 check(s) failed`, watcher: 0 foreground pid changes, 0 foreground window changes, 0 cursor clip changes |

The builds and tests ran in a private target directory (`--target-dir target\wp5`), so they did not wait for the other packages' locks. The extra ids RL8 and TB2, TB3 are WP5's own additions (see below).

## Pictures

`docs\design\phase-3-shots\` (git-ignored), both themes (`<name>.png` dark, `<name>-compare.png` light): `tabs-default`, `tabs-second`, `tabs-log` (after `demo-cmd tabs select log`), `reorder-list-default`, `reorder-list-lifted`, `reorder-list-dragging`, `reorder-list-moved` (after `demo-cmd reorder-list move 0 2`), `title-bar-default`, `title-bar-settings-open`. The quiet windows came out 820 x 700 in the last run (880 x 700 in an earlier one: the second monitor's work area); the pages are laid out to work from 500 px up.

## What was built, and the decisions

### Tabs

As the contract (5.17). The bar is flat, 44 px high, with a 1 px `line` under it; a tab is the 32 px capsule of `TabSkin` (icon 15 px, label, `fill-hover` on hover, `accent` text when selected, inset focus ring). The underline is one element that slides over `motion.normal` (it jumps to its first place: a 50 ms timer turns the animation on after creation, and then stops). Right and Left move with wrap, Home and End jump, the selection follows the focus, only the current tab is a Tab stop; Space and Enter also choose the tab that has the focus (needed when the app changed `current` and the focus is on another tab). A click chooses and focuses a tab (`Focusable.focus-by-pointer()`).

Added to the contract (additive): `out focused-index` (which tab has the focus, -1 none: the tests read it) and `TabCell` stays private. `Tabs.current` is in-out: the bar writes it, which ends a one-way binding, so bind it two-way (`current <=> Nav.section`); `changed(id)` is only for the user's choice. The callback named `changed` compiles and works (no clash with the `changed <property>` handlers).

Content placed inside the `Tabs` element goes after the tabs, at the right, centred in the bar's height (a `VerticalLayout` centre around a `HorizontalLayout` with `space.s`).

### ReorderList and ReorderRow

How the parts talk (also in the header of `reorder.slint`): the list owns the one session (`ReorderState`), every row binds `state <=> list.state`. A row never moves anything; it writes what it knows (its index, the pointer's y, the gap it is under) and bumps `drop-seq` or `cancel-seq`; the list ends the session, announces, and raises `moved(from, to)` (`to` is the final index). The app moves its model with `nuk::reorder::move_in`. A cancel never touches the model.

- **Gap under the pointer:** each row decides for itself while the pointer is over it (above or below its own middle, from its `absolute-position`), so rows may have any height. The first row also covers what is above it and the last row what is below it. The absolute position changes when the list scrolls, so the gap keeps tracking during the edge auto-scroll. A pointer in the spacing between two rows keeps the previous gap.
- **Pointer:** press the grip, move 4 px, drag. The pointer's y is written from the grip's `moved` event (window coordinates). Left button up drops, `cancel` and Escape cancel. The dragged row fades to 0.4 (not animated); a regular-glass ghost pill with the label follows the pointer (clamped inside the list); the 2 px drop line is `accent` where a drop would move the row and `faint` where it would change nothing. The edge zone (56 px, up to 18 px per 16 ms) scrolls with a `Timer` that runs only while a row is dragged in the zone (RL8 checks both ways); `state.tick` counts those frames.
- **Keyboard:** the grip is a Tab stop (`grip-focusable`, default on) and a `button`. Space or Enter lifts, Up, Down, Home and End move the gap (`ReorderMath.keyboard-gap`), Space or Enter drops, Escape cancels, Tab and Shift+Tab cancel and move on, and the grip losing the focus cancels. The default action of the grip lifts (the screen reader's way in). Alt+Up and Alt+Down in a row, from any control inside it (the row's `FocusScope` takes the keys its content hands over), move it one step; the ends are no-ops.
- **After a move** the moved row focuses its grip. The list sets `state.focus-index` to the final index and the row that has that index AND the key of the lifted row (`state.key`, `ReorderRow.key`, the label by default) takes the focus from a 1 ms timer in the row, then resets `focus-index` to -1. *Audit fix.* This note used to say "the row at the new index focuses its grip ... works whether the app's model recreates the row or keeps it": it did not. The model change (`move_in` is remove plus insert) rebuilds the rows lazily, so when `moved()` returns the list set `focus-index` while the row that still held that index (a neighbour) grabbed the focus at once (the audit's AU6: lift Gate, Down twice, drop, Space lifted "Limiter"; AU7: Alt+Down on Denoise left the focus on Gate), and a recreated row cannot take the focus in its own `init` (it is not in the window yet). RL2 and RL4 now move a real `VecModel` with `nuk::reorder::move_in` and prove the focus by pressing Space (the probe's old model never changed, so both passed with the bug).
- **Announcements** (all `@tr`): a hidden 1 px `Text`, role `text`, `accessible-live-region: polite`, exposed as `out announcement` too. The wording is Better-Cam's. A pointer drag announces nothing (as the reference). A quick move (Alt+arrows, the row buttons) is announced like a keyboard drop.
- **Additions to the contract (additive):** `ReorderRow.move-up()` / `move-down()` (the app's own Move up and Move down buttons, Better-Mic's; they use `can-move-up` / `can-move-down` for `enabled`), `ReorderRow.grip-focus`, `ReorderList.row-spacing` (default `space.s`, the drop line is drawn half a spacing from the row), `ReorderList.announcement`. The list's `state` has a default with `focus-index: -1`, `from: -1`, `gap: -1`: a plain default of 0 would make every row take the focus at creation.
- `ReorderMath` is a global with `pure public function`s, as specified; `keyboard-gap`'s `key` is the key text (`Key.UpArrow`, `Key.DownArrow`, `Key.Home`, `Key.End`; anything else is End). A global the main file does not export has no Rust API, so the probe wraps each function in a `public function` (the checks call those).
- `nuk::reorder::move_in(model, from, to)`: take the row out and put it back at `to`; no-op when `from == to` or either index is out of range (a stale event).

### TitleBar v1

`GlassSurface { material: lite; radius: 0; elevated: false; edges: bottom }`, root `accessible-role: window-title-bar`, `accessible-label: title`. The caption buttons keep their names (Minimize, Maximize / Restore, Close; now `@tr`, which returns the same English text without a translation), role button, default action, and are not Tab stops. P4 passes unchanged. The title `Text` has `accessible-role: none` (the bar is named by the title; the Text made a second node that was read again, TB1 counts one).

**Slots.** Slint has one `@children` per component, so the "actions slot" and the "settings popover slot" are the same slot between the title and the caption buttons: the app puts its kit Buttons there, and a Button with a `Popover` over the same box as the last of them (the pattern is in the header of `title-bar.slint`, and the gallery page and the probe do exactly that; TB2 checks it). The popover opens under the title bar, closes on Escape, and the focus goes back to Settings. The slot is clipped (`clip: true`): content wider than the room is cut at the caption buttons instead of being drawn over them (the popup itself is not clipped). A control's outside focus ring is 4 px, the bar is 44 px high and a control 32 px, so the ring still fits.

## Found and fixed: the caption buttons were not flush (Phase 2 bug)

TB3 measures the caption buttons and failed on the first run: **the three buttons sat 8 px apart**, because the bar's layout has `spacing: space.s` and the buttons were its direct children. So the Maximize button was drawn at `[width - 100, width - 54)` while Rust's `HTMAXBUTTON` hit test (and the Phase 2 contract: "flush top-right") assumes `[width - 92, width - 46)`: the snap-layouts flyout area was shifted by 8 px against the drawn button. The three buttons now sit in a `HorizontalLayout { spacing: 0 }` of their own. TB3 pins the geometry (46 wide, as high as the bar (44), at `width - 46 x 1, 2, 3`). **Owner check:** the snap flyout must open over the whole drawn Maximize button and nowhere else (Phase 2's manual check, repeated).

## Slint gaps and facts found

| # | Finding | What WP5 did |
|---|---|---|
| 1 | A `Flickable` that can scroll takes a mouse drag from a `TouchArea` inside it: after 8 px (within 500 ms of the press) it starts to pan and cancels the child's press. `ScrollArea` (WP1) exposes no `interactive` or `mouse-drag-pan-enabled`. A grip drag in a `ScrollArea` would turn into a pan of the list. | *Superseded:* `ScrollArea.interactive` (default true) now exists (WP1 follow-up), and `ReorderList` uses `ScrollArea { interactive: false }` and its thumb; the wheel, `scroll-by` and `reveal` still scroll. RL9 checks that a drag of the content does not pan it and the wheel scrolls. (It first had its own `Flickable`.) |
| 2 | `ElementQuery` does not return an element that is clipped out of a scrolling list (RL8 first looked for the last row of a list 120 px high and found nothing). Cause not checked (clip, or the accessibility tree leaves out what is not visible). | RL8 follows a row that stays inside the list. If it is the accessibility tree, a screen reader sees only the visible rows of a scrolled list: owner check below. |
| 3 | `mock_drag` ends with a `PointerMoved` and a `PointerReleased` with no change handler run in between. A `changed` handler (the rows' gap) therefore never sees the last move. | In the real window every event is followed by a turn that runs the change handlers. RL5 aims at the middle of the target half, so the step before the last is on the same side. |
| 4 | `FocusRing { inset: true }` with a constant folded to `-(-1)` and rustc's `double_negations` lint failed `-D warnings`. | Reported to the orchestrator and fixed in `focus.slint` (`x: 0px - root.grow`) while WP5 was running; `TabSkin` uses `inset: true` again. |
| 5 | `Tooltip` is still not wired (WP1 note); the grip has no tooltip. | none (the kit tooltip of the review follow-up, R4, exists now; the grip does not use it) |
| 6 | `accessible-role: list-item` on a non-focusable `FocusScope` (the row) works as a plain accessible node; the keys of a row's content bubble to it. | used as is |
| 7 | An element in a `for` cannot be named from outside the repeater, so the probes carry the focus state out with `changed has-focus` handlers inside the row (`grip-focus`) or `Tabs.focused-index`. | as described |

## Gallery

- **Tabs page** (`demo tabs default | second`): the state matrix with `TabSkin` (rest, hover, selected, selected + focus, focus, with and without an icon; the underline under the selected cells is the page's own drawing), and the live bar with its four panels and a trailing Settings button. `demo-cmd tabs select <live|latency|firmware|log>` chooses a tab and reports `changed:<id>`; clicks report `changed` and `clicked:settings`.
- **ReorderList page** (`demo reorder-list default | lifted | dragging`): five filter rows (a lite glass card with Move up / Move down). `lifted` lifts the second row from the keyboard at the gap above the last row; `dragging` drags the first row with the pointer over the lower half of the third (ghost and line). `demo-cmd reorder-list move <from> <to>`, `reset`, `rows`; the page reports `moved:<from>><to>`. Rust owns the model (one per window) and moves it with `nuk::reorder::move_in`, so the page also proves the helper. The grip's hover and focus ring cannot be shown by a quiet inactive window (there is no skin for them); the headless checks cover the focus ring state (`focus-visible`), and the owner sees both.
- **TitleBar page** (`demo title-bar default | settings-open`): a Better-Mic bar (title, a status dot and word, Preview, Start / Stop, Settings with its popover with two toggle buttons) over the stripe board. It is the real component, so its caption buttons are live: a pane over them keeps a click from closing the gallery, and dragging an empty part of it still moves the window. Better-Mic's Mute button is left out so the bar fits a narrow window. `demo-cmd title-bar toggle`; events `clicked:<preview|run>`, `opened:settings`, `closed:settings`. The stripe board is a stress backdrop (10 px stripes, little blur on the lite level): the text on it is weaker than on Mica; the real bar sits on the window backdrop.
- The gallery window's own bar (`gallery.slint`) is the v1 bar too, so every shot shows it.

## Owner-check items (section 9.4)

1. **Narrator, Tabs:** "Sections, tab control" (or the tab list), then Tab onto the bar: "Live, tab, selected, 1 of 4"; Right: "Latency, tab, selected, 2 of 4" and the panel follows; Home and End; Tab leaves the bar (the other tabs are not stops). Whether Narrator says "selected" from `item-selected` on a `tab` role is [U].
2. **Narrator, ReorderList:** the list "Filters, list"; a row "Denoise, list item, 1 of 5"; the grip "Move Denoise, step 1 of 5, button"; Space: the lift announcement ("Lifted Denoise, step 1 of 5. Up and down arrows move it, Space drops it, Escape cancels."); Down: "Step 2 of 5."; Space: "Denoise moved to step 2."; Escape: "Move cancelled.". **Whether Narrator speaks the live region without a focus change is A3 [U]**; if it does not, tell the orchestrator (the fallback is `RaiseNotificationEvent` from `nuk-shell`). Also: a screen reader may see only the rows that are visible in a scrolled list (gap 2 above).
3. **Narrator, TitleBar:** the bar is announced as the title bar (FastPass: role `window-title-bar`), "Minimize, button", "Maximize, button", "Close, button". The gallery's TitleBar page holds a second, live copy of the bar, so FastPass sees the caption buttons twice on that page (expected).
4. **Snap flyout** (Win+Z / hover over Maximize) on the v1 title bar: the flyout opens over the drawn Maximize button (the 8 px shift fixed, see above), the button highlights from Win32 hover and press (`max-hover`, `max-pressed`) in step with the pointer; double click on the bar toggles maximize; right click opens the system menu; dragging moves the window and snaps. **FastPass** on the title bar and on both new pages in both themes.
5. **Pointer feel:** tabs hover, the underline slide (and a jump with Windows animation effects off); a grip drag with the pointer (4 px start, the ghost, the line, the edge auto-scroll speed at 56 px, a drop above the first and below the last row, Escape during a drag); the `grab` and `grabbing` cursors; a drag that starts while the list is scrolled; Alt+Up and Alt+Down with the focus in a Card's own controls (in the gallery the rows' content is Move up / Move down buttons).
6. **Focus rings:** the outside ring of the grip at the list's left edge (the 4 px of the content padding just hold it), the inset ring of a tab, at 125 % and 150 %. The 3 physical px bottom strip of the title bar's rim at 125 % and 150 %.
7. **Look:** the shots against the live window over a light and a dark wallpaper; the title bar's bottom edge (a gradient strip, no ring round the bar any more).

## What other packages and WP6 must know

- **Using them:** `Tabs { tabs: [...]; current <=> State.section; changed(id) => {...} <trailing Button> }` and an app `if tabs.current == "x": TabPanel { label: ...; ... }`. `ReorderList { count: rows.length; label: ...; max-height: ...; moved(a, b) => { nuk::reorder::move_in } for r[i] in rows: ReorderRow { state <=> list.state; index: i; label: ...; <content> } }` (in Slint, call a callback that Rust handles with `move_in`, as `gallery/src/demo/reorder_list.rs` does). Give the list a height (a layout or `max-height`).
- **TitleBar content** may be any layout; its controls centre themselves (`y: (parent.height - self.height) / 2`); a `Popover` goes over the same box as its anchor. The slot clips.
- **WP6 (typical screen):** the Tabs bar goes under the title bar; the title bar's Settings popover and a toast are the two blurred surfaces; the title bar itself is a `lite` surface with only a 3 physical px edge (cheap, about the lite budget). The ReorderList is not on the typical page unless WP6 wants Cards in it: `ReorderRow`'s content is the app's.
- **Unchanged and still true:** `crates/nuk-shell/**`, `chrome.slint`, every shared registration file. `title-bar.slint` keeps `TitleDragArea` and the WindowChrome contract.

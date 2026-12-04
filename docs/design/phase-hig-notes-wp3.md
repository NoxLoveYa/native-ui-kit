# HIG redesign, WP3 (overlays): notes

Status: built, 2026-12-04. HEAD at the start was `8de64a3`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md` with the owner answers of its section 13 (they override sections 5 to 11); WP1's notes: `phase-hig-notes-wp1.md`.

What WP3 delivered: Popover (no arrow), Menu (rows, shortcut, checked, destructive), the new MenuButton (pull-down), Select as a pop-up button, Dialog with the alert anatomy, the new Sheet, Toast as a capsule, Tooltip in Footnote; their probes, checks, gallery pages and demos; `shots-hig-wp3.ps1`.

## 1. What changed per widget

| Widget | v2 look and behaviour | New API |
|---|---|---|
| **Popover / PopupPanel** (`popup.slint`) | No arrow (owner answer Q8, spike S1): the gap to the anchor stays 6 px, placement, flip, room, clamp and every close rule are v1's (PO1 to PO7 unchanged). The panel comes in with a fade (`motion.fast`) and a scale of 0.98 to 1 with `Motion.spatial` over `motion.normal` (it rose 4 px before). Radius `radius.surface` (12). | none (`arrow` and `edge` are not built, PO8 is dropped) |
| **Menu** (`menu.slint`) | Regular glass, radius 12, padding 4. Rows 24 high (`size.control-small`), 39 with a detail line; highlight radius 8 = 12 - 4 (concentric); label Body, detail Subheadline, shortcut Callout, badge Footnote; a check column of 14 px at the leading edge; headings Footnote semibold, sentence case (the uppercase is gone); separators inset 10. Disabled at opacity 0.45. **The active row is the accent highlight of a macOS menu** (the mockup's `.mi.act`): `accent` fill and `on-accent` label (U18 passes, 12.12 dark and 5.97 light); a destructive row is `system-red` text and, when active, a `system-red` fill with an `on-system-red` label. The highlight is the focus indicator (HIG: a highlight in a list), with an inner 1.5 px ring in the label colour so a keyboard-driven row differs from a hover. Default `min-panel-width` 320 became 280. | `MenuEntry` gains `checked`, `shortcut`, `destructive` (struct literals that omit them still compile); `Menu.check-column` (reserve the check cell on every row so labels line up); `MenuRowSkin` gains `check-column` and the `out` properties `label-color`, `fill-color`, `row-radius` (the checks read the colours: the testing backend cannot read pixels) |
| **MenuButton** (`menu.slint`, new) | The pull-down button: the look of a standard Button (lite glass, `ButtonMetrics` sizes and shape, `Theme.radius-for`) with a label, an optional icon and a trailing down chevron (`Icons.chevron`); open = `accent-soft` fill. Click, Enter, Space, Down and Up open it (a key opens it with the first item active); the Menu inside is the Menu above, so every Menu rule and role holds; role `button`, `expandable`, `expanded`. | `text`, `icon`, `entries`, `label`, `size: ButtonSize`, `enabled`, `focus-id`, `align`, `check-column`; `out open`, `has-focus`, `focus-visible`, `active-index`; `callback activated(string)`; `show()`, `close()`, `activate(id)`; `MenuButtonSkin` for the gallery |
| **Select** (`select.slint`) | A pop-up button: the trigger has the look of a standard Button (lite glass; owner answer Q3 keeps glass in the content layer, so the spec's flat `fill` body is not used) with the label and `Icons.chevrons-up-down` trailing; open = `accent-soft` fill. The list is the Menu look: rows 24, radius 8, a check mark column for the current option (`accent`), regular label (the current option was semibold before), the accent highlight for the active row. The reason bubble of a disabled option uses the new row height. Every key rule is v1's (Tab closes and keeps the focus, held Enter does not pick, a disabled Select ignores `choose`). | `size: ButtonSize` (`normal` = 28, `small` = 24, ...), `SelectSkin.size` and `.radius` |
| **Dialog** (`dialog.slint`) | An alert: thick glass, radius `radius.sheet` (16), padding 20, `panel-width` default 300 (was 460), an optional 48 px `icon` above the title, the title in Headline (13 bold) centred, the text in Callout `label-secondary-on-glass` centred. Buttons: Cancel leading and the primary button trailing, half of the width each; **stacked full width** (primary on top, alternate, Cancel last) when there are three buttons or a label has more than 14 characters. The primary button is `primary` (prominent), or with `primary-danger` `danger` (red label, as the mockup draws it). It comes in with a fade and a scale of 0.96 to 1 with the spring over `motion.slow`; the scrim fades over `motion.normal`. | `icon: image`, `alternate-text` + `callback alternated()` (the third button), `DialogFocus.auto`, `out stacked`, `out alternate-focus` |
| **Sheet** (`sheet.slint`, new) | Built like Dialog: a PopupWindow with `no-auto-close` as big as the Sheet element, a dimmed area (`GlassScrim`), a thick-glass card of radius 16, padding 20, 520 wide (`panel-width`, at most the area less 48), as high as its content up to the area less 48 (`panel-height` forces a height); the title in Title 2 at the top leading, the body (`@children`) in a `ScrollArea`, Cancel (bordered) and Done (prominent) at the bottom trailing. Same scale-in as the alert. Owner decisions kept: Escape and Cancel close the sheet themselves and then call `cancelled()`; `busy` blocks both; Done calls `done()` and does NOT close (the app calls `close()`); the focus goes back to the opener. Return, when no control took it, is Done. | the contract of spec 7.2, plus `dismiss-on-scrim` (default `false`), `out cancel-focus`, `done-focus`, `shown-width`, `shown-height` |
| **Toast** (`toast.slint`) | A regular-glass capsule, 36 high (`size.control` + 2 x `space.xs`), radius = half the height (a three-line toast stops at the capsule's radius); a leading `Icons.info` in `label-secondary-on-glass`; the message in Body; **Undo as a borderless accent-label link** with the undo icon (the one accent text the kit keeps, spec 7.1 and HIG "links"); a ghost Dismiss. In: a fade and a spring rise of 8 px. The Rust timer, hold and undo are untouched. | none (`ToastLink` is private to the file) |
| **Tooltip** (`tooltip.slint`) | The bubble: solid, radius 6 (`radius.inner`), Footnote text with the HIG line height, padding 8 x 4. Delay, heartbeat, placement and Escape are v1's. | none |

## 2. Check ids

All v1 ids pass unchanged except where a number moved with a token: **TT7** expected the text 6 px (gap) + 6 px (v1 padding) under the button; the padding is `space.xs` (4) now, and the check reads the token. New ids:

| Id | What it proves |
|---|---|
| MN7 | The skins draw what HIG Menus asks (rest, active, destructive, active destructive, disabled row colours and fills read from the skin's `out` properties; row 24, two-line row 39, highlight radius 8). In a live menu a checked item is a checked, checkable button, an unchecked one is not, the shortcut and the detail are in the description, headings are text, a click on a checked item activates it. |
| MB1 | MenuButton opens by click (and a press outside closes it), by Down, Up, Enter and Space with the first item active, Escape gives the focus back; disabled it does not open (show, click); the five Button heights. |
| MB2 | An item reports its id once, closes the list and gives the focus back, by key and by click; a disabled item does nothing. |
| SE11 | The trigger is 28 (small 24) high, rows are 24, the current option is the selected item. |
| DI10 | The alert is 300 wide; side by side the buttons are 126 each; with the default `initial-focus` the primary button has the focus and Return accepts; with a destructive primary button Cancel has the focus and Return is Cancel; Return on an accessory that does not use it is the primary button, unless destructive; a label over 14 characters or a third button stacks the buttons full width (260), primary on top, 36 px apart. |
| SH1 to SH5 | Open (titled group, body, 520 wide, height follows the body and stops at the area less 48, the focus starts on the panel); the Tab cycle (body, Cancel, Done, back to the body) and the inert area outside, the scrim cancelling only when asked; Escape and Cancel (once each), busy, no Cancel button; Done by default action, by Return on the panel and on the button, never closing, a held Return does nothing, `close()` closes without `cancelled`; the focus returns to the opener, `opened` and `closed` once. |
| TO11 | A one-line toast is 36 high, with and without an Undo. |
| TO12 | Tab, Tab reaches the Undo link; Enter runs the undo once, a held Enter nothing, Space runs it on release. |
| TT10 | The bubble text is Footnote (the testing backend measures text at a fixed 0.47 em advance, which the check is calibrated to) and the padding is `space.xs`. |

`PO8` (arrow) is dropped by decision. SH1 was a `SKIP` entry in `checks/stubs.rs` (WP1's); it is removed there, and the Sheet checks live in `checks/dialog.rs` on the `DialogProbe` window (a second probe would need a line in `probe.slint`, a shared file).

## 3. Decisions the brief left to me

1. **Menu highlight** is the accent fill (the mockup), not `fill-hover` (the spec's other option, "owner check"). It is easy to switch back: one `background` in `MenuRowSkin` and in Select's `OptionRow`.
2. **Dialog `initial-focus` has a new default, `auto`**: the primary button, or Cancel when the primary button is destructive. The spec says "Return = primary unless destructive"; with the v1 default (Cancel) Return would be Cancel in every alert. Every caller in the repo (the theme editor, the checks) passes `initial-focus` explicitly, so none changed.
3. **A third button** (`alternate-text`, `alternated()`): the spec's stacking rule says "when 3", and v1 had no third button. It sits between Cancel and the primary button (side by side it would; with a third button it is always stacked: primary, alternate, Cancel). Tab order is declaration order (Cancel, alternate, primary), not the visual order of a stack.
4. **`primary-danger` is `ButtonKind.danger` (red label)**, as spec 7.1's Dialog row and the mockup say; spec 7.1's Button row says a danger *fill* only in alerts (`danger-prominent`). The two statements disagree; the row of the widget wins.
5. **The Sheet scrim does not cancel by default** (HIG: a stray click must not abandon a task); `dismiss-on-scrim: true` makes it Cancel like the Dialog's. Escape is always Cancel (also without a Cancel button).
6. **Toast keeps its Rust timer** (4000 + 40 ms per character, TO1 and TO2 pin it): the spec's `max(6000, ...)` [P] is `crates/nuk/src/toast.rs`, not a WP3 file. See section 5.
7. **The Dialog's `icon` has no default** ("the app icon if set" has no source in the kit): the app passes it.

## 4. Deviations

1. **No exit animations** (popover and toast 120 ms fade, spec 6.7): a Slint `PopupWindow` destroys its content in `close()` (gap A15, already known for Dialog), and a fading toast would keep its Undo link in the accessibility tree after the toast has closed, which TO6 forbids. In is animated (spring), out is instant.
2. **Select's trigger is glass, not `fill`** (Q3, as Button in WP1).
3. **Tooltip text is Footnote (10 px)** as the spec says; at 0.6 em that is 6 px a character: the owner may judge it in the look check. One constant to change: `font-size` in `TooltipBubble`.
4. **Sheet panel is centred vertically** (a macOS sheet hangs from the title bar; on Windows the window frame is custom, so the centre reads better and matches the Dialog). `shown-height` is an `out` property because the popup's content cannot be read from outside.
5. **Menu has no focus ring** on the active row: the accent highlight is the indicator (HIG), with the inner ring described above (`FocusRing` would be accent on accent). The spec's 6.9 asks for an inset ring in menus "plus the highlight": the inner ring is that, in the on-accent colour.
6. **The v1 GUI scripts** (`check-phase3.ps1`, `check-phase4.ps1`) were not run: the brief allows one GUI script. Menu rows are 24 high and the Dialog 300 wide now, so a pixel position in them may have moved.

## 5. For the other packages

- **Orchestrator / WP1's files**: `toast.rs` (`nuk::toast`) keeps 4000 + 40 n ms; if the owner wants `max(6000, ...)`, TO1 and TO2 change with it. `checks/icon.rs` (I1): `chevrons-up-down` moved from "unused" to "used" (Select draws it), as WP2 and WP4 did for their icons. `checks/stubs.rs`: the `SH1` skip is gone. Gallery registration: `gallery.slint` (imports, the `sheet` and `tooltip` page lines, exports), `pages.rs` (both `Ready`), `demo/mod.rs` (modules, wire, command arms) were edited for the two new pages, as the slots promised.
- **WP4 / WP7 (structure and integration)**: `KitTooltip.popups` is a counter that a popup raises when it opens and lowers when it closes. A page that is destroyed while its popup, dialog or sheet is open never lowers it, and no tooltip shows afterwards (found when the shot script left the Dialog page with a dialog open). Nothing in the kit fixes it (Slint has no destructor hook); `shots-hig-wp3.ps1` puts each page back to `default` before the next one. The same holds for the gallery's page list: a Dialog does not cover the sidebar, so a click on a page row while a dialog is open destroys it the same way.
- **WP5 (theme editor)**: its Dialogs are 300 wide now (the default changed); it passes `initial-focus` explicitly, and the TE ids pass. A Sheet is the right container for its larger tasks if it needs one.
- **WP6 (template)**: `templates/app/ui/pages/settings.slint` sets `panel-width: 560px` on its Dialog, which stays valid; the "Third-Party Licenses…" text of the About pane (spec 8.2) is a `Sheet` (body in `@children`, `show-cancel: false` gives a Done-only sheet, `done => { sheet.close(); }`). A destructive confirm: `primary-danger: true`, and leave `initial-focus` alone.
- **WP2 (controls)**: `Select.size` and `SelectSkin.size` share the Button sizes; the MenuButton is in `menu.slint`. A `Switch` or `Checkbox` inside a Sheet works (the Sheet body is an ordinary layout); do not put a Select (a popup) in a Sheet or Dialog body: a popup inside a popup was not tried.
- **Anyone writing a check against a popup**: `ElementHandle` reads positions inside a popup relative to the popup (the existing rule); text in the testing backend is measured at 0.47 em, not the font's 0.6 em.

## 6. Slint findings

- `Rectangle` children of `@children` inside a `PopupWindow` cannot be read from outside, and neither can `col.preferred-height`: the Sheet reports its content height through a `changed` handler of a private property inside the popup (as PopupPanel does).
- A `private property` on an element in the popup, written from a `changed` handler into the component's own private property, works (`content-h` of the Sheet).
- Buttons that must change place with a layout mode (side by side or stacked) are positioned by hand with expressions: one set of elements, so the focus code and the checks find them whatever the mode (a `GridLayout` with a conditional `row` was not tried).

## 7. The stale tooltip (bug report of WP4)

Report: a bubble that is open when its source is destroyed stays on screen (the Drawer's "Close (Esc)" stayed on the next page in WP4's first shots); TT9, the heartbeat check, should cover it.

What was checked: the heartbeat (`TooltipSource` pings, `TooltipLayer` counts missed checks) was not touched by the restyle, only the bubble's radius, font and padding. TT9 passes. **TT11 (new)** is the exact case of the report on the testing backend: a docked `Drawer` in an `if`, opened so that its close button takes the keyboard focus (the ring is drawn, so its tooltip shows after 500 ms), then destroyed with the pointer nowhere near; the bubble must go. It passes, and the bubble stays while the Drawer is alive for 10 s. In the real window (gallery under `run-watched.ps1`, `demo drawer docked`, then `demo button default`, in a single window and with `--compare`) the bubble was up before the page change and **gone in the picture taken 400 ms after it**, both times. I could not reproduce a bubble that stays.

What the report most likely saw: the heartbeat took **600 to 900 ms** (a check every 300 ms, two missed checks), and WP4's script took its picture 400 to 500 ms after the page change. Fix: the source pings every **50 ms** and the layer checks every **100 ms**, so a destroyed source's bubble goes **200 to 300 ms** after it (a check is longer than a ping, so a live source never misses one; the timers run only while a bubble is up). TT9 and TT11 now assert "gone within 350 ms" (was 900) and "still there after 30 s / 10 s". If a bubble ever stays for seconds, that is a different bug and needs a reproduction (the pointer, a `Select` open, or a leaked `KitTooltip.popups`, see section 5, are the places to look: a leaked popup count hides every bubble, it does not keep one).

A page change in an app can also call `KitTooltip.hide-all()` itself, which is immediate; the gallery's `Gallery.page-changed` handler is the place (WP4's file).

## 8. Check results

Run in the shared checkout while WP2 and WP4 were editing; everything below is from the last full runs (`cargo build` with `-D warnings` 11 min 43 s under four parallel builds).

- `$env:RUSTFLAGS="-D warnings"; cargo build --workspace --all-targets`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0 (re-run for `nuk-tests` after the last test edit: exit 0).
- `cargo test --workspace`: exit 0 (`nuk` 205 + 41 + others, no failure).
- `cargo test -p nuk-tests --test slint`: **208 PASS, 0 FAIL, 0 SKIP** after the last edit; my ids: `PO1-PO7 SE1-SE11 MN1-MN7 MB1 MB2 DI1-DI10 SH1-SH5 TO1-TO12 TT1-TT11`, all PASS.
- `Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"`: no hits.
- `cargo build -p nuk-gallery`: exit 0.
- `run-watched.ps1 -Script shots-hig-wp3.ps1`: **0 check(s) failed, 195 PASS**; 56 pictures (28 states x main and compare, `--compare --size 940,700`) in `docs/design/phase-hig-shots/`: `popover-{default,open-start,open-end,open-flip}`, `menu-{default,open,open-pulldown}`, `select-{default,open,open-long,empty}`, `dialog-{default,open,open-danger,open-three,open-busy}`, `sheet-{default,open,open-tall,open-busy}`, `toast-{default,toast,toast-undo,toast-long}`, `tooltip-{default,shown,shown-long,shown-above}`, each with `-compare.png` (Liquid Light). Also every live command of the script (toggle, activate, pull-down activate, pick, accept, cancel, done, undo, tooltip show and hide) reported its events, and `activate nope`, `pick std beta` and the disabled cases reported nothing.
- Focus watcher: the first full run exited 0. The last run exited 2: the foreground went from another app to a window titled "another app" (another process, 15952, a `glass_preview` snapshot of another agent) and back 3.4 s later. The gallery log's two `quiet-shown` events show `fg_pid_before == fg_pid_after == 26508` (another app): the gallery did not take the focus. An earlier diagnostic run of mine (`tt-repro`) exited 2 for the owner switching to another app, the same `quiet-shown` result. Noted, continued.
- Three of my runs waited 25 to 30 minutes for the GUI lock behind other packages' runs (and two builds were killed by their 30 minute timeout); nothing else was affected.

## 9. Files

New: `crates/nuk/ui/sheet.slint` (replaces WP1's stub; it keeps its property surface), `gallery/ui/pages/w-{sheet,tooltip}.slint`, `gallery/src/demo/{sheet,tooltip}.rs`, `gallery/scripts/shots-hig-wp3.ps1`, this file.

Changed: `crates/nuk/ui/{popup,menu,select,dialog,toast,tooltip}.slint` (`tooltip.slint` also for the heartbeat, section 7); `tests/ui/p-{dialog,menu,select,tooltip}.slint`, `tests/tests/checks/{dialog,menu,select,toast,tooltip}.rs` (and `icon.rs`, `stubs.rs`, see above); `gallery/ui/pages/w-{popover,menu,select,dialog,toast}.slint`, `gallery/src/demo/{menu,dialog}.rs`, `gallery/ui/gallery.slint`, `gallery/src/pages.rs`, `gallery/src/demo/mod.rs`.

Not touched, and wanted by the spec: `crates/nuk/src/toast.rs` (`max(6000, ...)` timer), `templates/**` (WP6), `gallery/ui/pages/typical.slint` (WP7; its `Menu` still passes `min-panel-width: 320px`).

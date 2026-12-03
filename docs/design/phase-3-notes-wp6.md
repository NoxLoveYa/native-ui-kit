# Phase 3 WP6 notes: integration and acceptance

Status: December 3, 2026. Spec: `phase-3-widgets.md` (sections 8.3, 9.4, 10, 11 "WP6", 12). Starting point: the notes of WP1 to WP5, HEAD `9bb9806` plus WP6's files. Test machine: Windows 11 Insider build 10.0.26300, Ryzen 7 9800X3D, RTX 5080, femtovg-wgpu on DX12, scale 100 %.

## Files

- `gallery/ui/pages/typical.slint`, `gallery/src/demo/typical.rs`: the Typical screen page and its demo.
- `gallery/scripts/check-phase3.ps1`: the acceptance script.
- `docs/design/phase-3-owner-checks.md`: the owner checklist (result columns, in the order to do them).
- This file. No kit file was edited (the optional `Card` to `Switch` swap was **not** done, see "Decisions").

## The Typical screen

One app window inside the gallery page, built like Better-Mic's main screen, using every widget family:

| Part | Widgets |
|---|---|
| Title bar | `TitleBar` (live caption buttons, covered by a pane as on the TitleBar page), status dot, `Button` Preview (toggle), Stop/Start (danger/primary), Settings `Button` + `Popover` with two `ToggleRow`s |
| Tab bar | `Tabs` (Chain, Devices, Log), `TabPanel` per tab |
| Toolbar | `Select` (preset, 5 options), `Segmented` (Latency), ghost `Button` Collapse all, `Button` + `Menu` Add filter (heading, separator, badge, detail), icon `Button` Advanced |
| Banner | `Banner` warn with primary action and Dismiss |
| Chain | `ReorderList` of `ReorderRow`s holding `Card`s: header switch, chevron first, badge Bypassed, folded summary, Move up/down/Remove actions; bodies hold a `Select` (Method) and `Slider`s (with default-value reset, unit, label) |
| Devices tab | two `Select`s and a `Button` Refresh |
| Footer | `Meter` In and Out with zone fractions, `MeterScale` |
| Floating | `Toast` with Undo (last in the page tree), `Dialog` (Remove confirm, danger), `Drawer` "Advanced" (overlay below 980 px) with a `TextField` and a `ToggleRow` |
| Everywhere | `Icon` (via `Icons.*`) |

Demo states (`demo typical <state>`): `default` (Settings popover open and the toast with Undo: the budget screen), `calm` (nothing open, nothing floating), `select`, `menu`, `dialog`, `drawer`, `devices`. Each has `typical-<state>.png` and `-compare.png`. `demo-cmd typical rows | move <from> <to> | remove <index> | add <gate|limiter|gain> | collapse | expand | toast | undo | settings | advanced`; events `moved`, `added`, `removed`, `undone`, `toggled`, `switched`, `value`, `tab`, `preset`, `latency`, `device`, `banner`, `opened`/`closed` (`settings`, `remove-dialog`, `drawer`).

How it works:

- Rust owns the chain (`VecModel<ChainRow>` per window). The cards bind **two-way to the model row** (`expanded <=> r.open`, `switch-on <=> r.on`, `value <=> r.value`, `option <=> r.option`): Slint 1.19.1 accepts that, so a fold, a switch, a slider or a select writes back and survives a reorder (`move_in` rebuilds the row from the model). No `edited` callback is needed.
- The chain panel is always built (`visible: tab == "chain"`) so the toolbar's `Select` and `Menu` can be reached by id from the demo states; an element inside an `if` cannot be.
- Toast: the page uses the Toast page's queue through its `demo-cmd` (`super::toast::command`). *(Review follow-up, R7: the watcher timer is gone. The real **Remove** goes through `toast::show_with_undo(app, text, closure)`, whose closure puts the row back at its place.)*
- The page reads `Gallery.perf-tick` in a 1 px element, so `perf` dirties every frame.
- Toast placement: bottom centre above the footer, last in the page tree. A `Toast { }` with **no `x`/`y`** failed to compile ("Cannot specify both 'width' and 'max-width'", `toast.slint:41`): found by the exe-size app (review gap R3, fixed in the follow-up below).

## `check-phase3.ps1`

`run-watched.ps1 -Script check-phase3.ps1`:

1. Runs `shots-wp1..5.ps1` in sequence (each starts its own gallery process, `--compare --size 880,700`), prints their output and counts their FAIL lines. WP4's card pictures are shot again by `shots-wp4.ps1` (the title fix is in them now: "Gate" is no longer squeezed).
2. One gallery for the typical page: 7 states x 2 themes, each picture also checked for its **nav pixel** (dark window dark, light window light), then the live demo (move, add twice, remove, Undo, collapse, expand, the Settings popover and the drawer from code) through `demo-cmd` and `events`.
3. Cost of glass: `perf 300` with `glass full` and `glass off`, 1 warm-up and 5 interleaved rounds, the toast shown again and held (`demo-cmd toast hold on`) before every timed run, and checked still open after it. Timed on the debug gallery (information) and on a **release build with the test channel** (built into `target\gui-test\release` by the script, or `NUK_PERF_EXE`), which decides: p95(full) - p95(off) <= 1.0 ms.
4. Checks every row of section 8.3 (94 pictures) exists, is above 10 KB and was written by this run. Prints `N check(s) failed`, throws if N > 0.

A first version timed only the debug build and failed (1.2 to 1.9 ms): a debug build runs every frame 7 to 8 times slower, and `glass off` also drops the window backdrop, so the delta is mostly noise at that scale. The release build is the realistic number and is what the budget means.

A scratch run of the typical page showed the light compare window grey (a 45 % scrim look). That was the harness: the scratch script shot the compare window before it had its backdrop. The real script waits for both windows and its nav-pixel check passes.

## Results

### Cost of glass on the typical page (`default`: Settings popover and the toast; 300 frames per run, Liquid Dark, 5 interleaved rounds)

| Build | p50 full | p50 off | p95 full (mean) | p95 off (mean) | **delta p95** | Budget |
|---|---|---|---|---|---|---|
| **Release** (the pass) | 1.52 ms | 1.25 ms | 1.77 ms | 1.48 ms | **0.29 ms** (rounds 0.22 to 0.39) | <= 1.0 ms: **pass** |
| Debug (information) | 11.51 ms | 9.71 ms | 12.89 ms | 10.96 ms | 1.93 ms (rounds 1.33 to 2.92) | not the budget's build |

(The spec's estimate was about 0.55 ms; measured 0.29 ms.) Blurred surfaces on screen: 2 (the popover and the toast).

### Executable sizes (release, `opt-level 3`, thin LTO, `strip`; throwaway apps outside the workspace in `%TEMP%\nuk-size`, one shared target dir, the repo's `Cargo.lock`; none was run)

| Binary | Bytes | MiB | What |
|---|---|---|---|
| `size-a` | 19 382 272 | 18.48 | a window with one kit `Button` (the floor: Slint, femtovg-wgpu, wgpu, nuk) |
| `size-b` | 19 382 272 | 18.48 | the same, plus **every kit file imported and nothing used** |
| `size-c` | 21 601 280 | 20.60 | **every widget instantiated once** |
| `nuk-shell` `chrome` example | 19 805 184 | 18.89 | chrome, tray, autostart, single instance, dialogs; a small UI |
| `nuk-gallery` release | 32 547 840 | 31.04 | the whole gallery (24 pages, all demos, 40 icons, tray, dialogs) |
| `nuk-gallery` release + `test-control` | 32 853 504 | 31.33 | with the control channel |

- **Unused imports cost 0 bytes** (b = a, byte for byte): the claim of DESIGN 3b (<= +50 KB) holds with room. The Slint compiler drops what is imported and not instantiated.
- **Using every widget costs +2.2 MB** (c - a = 2 218 008 B) over the floor, which includes glass (S-D guessed 1.2 MB for the renderer's glass features once) and the icons those widgets use.
- The gallery is 11 MB larger than "all widgets": generated code for 24 pages and their states, the demos, and the shell services. That is a test app, not a size target.
- The floor itself (18.5 MB) is the renderer stack, not the kit.

### Done check (section 12), final run after commit `9bb9806` (Dialog closes itself)

```
RUSTFLAGS=-D warnings cargo build --workspace --all-targets     exit 0
cargo clippy --workspace --all-targets -- -D warnings           exit 0
cargo test --workspace                                          exit 0 (every "test result" ok)
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"        no output (102 PASS lines)
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   no output
run-watched.ps1 -Script check-phase3.ps1                        exit 0, "0 check(s) failed", 358 PASS lines
   watcher: foreground pid changes 0, foreground window changes 0, cursor clip changes 0
```

## Review of the pictures against the reference apps

Compared: all pictures of `docs\design\phase-3-shots\` (dark and light) with Better-Mic (title bar, toolbar, filter cards, meters, toast, select, popover), Scuf-Switch (segmented, switch, slider, banners, tabs, drawer), Better-Cam (menu, navigator, toast) and WE-Grab (slider). The look matches: capsule buttons, teal accent, glass popups with a rim and outside shadow, meter zone bands in the empty track, card header with chevron, badge and summary, banner with a tone edge, tab underline, drawer on thick glass. Gaps, each with its owner:

| # | Gap | Owner and file | Severity |
|---|---|---|---|
| R1 (fixed, see "Review follow-up") | **Segmented in Liquid Light**: the track and the raised thumb are very faint against the page (`segmented-default-compare.png`, the Typical toolbar). The thumb is told apart only by its ring and the accent label. Scuf-Switch's track is a visible tinted pill. | WP2 `crates/nuk/ui/segmented.slint` (or the light `lite` tint/rim values in `themes/liquid-light.json`, WP1) | medium (look) |
| R2 | **TitleBar page**: the Settings popover holds two On/Off toggle `Button`s where Better-Mic has Switch rows (`ToggleRow`). The Typical page uses the real `ToggleRow`s. The bar's text is weak over the stripe board (a stress backdrop). | WP5 `gallery/ui/pages/w-title-bar.slint` | low (page content) |
| R3 | **`Toast { }` without `x` and `y` does not compile** ("Cannot specify both 'width' and 'max-width'", `toast.slint:41`); with `x`/`y` it does. The header comment's own usage is fine, a bare `Toast { }` is not. | WP4 `crates/nuk/ui/toast.slint` | low (compile error, easy to hit) |
| R4 | **Tooltips are not drawn anywhere.** All four reference apps use `title=` tooltips (Better-Mic: "Rescan audio devices", "Apply earlier", Preview's hint). `tooltip` is the accessible description only (WP1 deviation 10: `Tooltip` needs `@markdown`, and the empty-text bubble was not checkable without a pointer). A hover check by the owner can settle it. | WP1 `button.slint` (and `switch.slint`, `slider.slint`) | medium (behaviour) |
| R5 | **No tabular figures** for the Slider value column and Meter values (Slint `Text` has no font-feature setting); the 46 px right-aligned column limits the jump (WP2 deviation 7). | WP2 `slider.slint`, `meter.slint` | low |
| R6 | **`toast-long` did not show the ellipsis case** (text was exactly 3 lines). The orchestrator lengthened `LONG` in `demo/toast.rs` after this review; the owner check A2.13 covers it. | `gallery/src/demo/toast.rs` | low (done) |
| R7 | **Undo in the typical demo is wired by event polling.** `demo/toast.rs` keeps its `ToastQueue` private, and its Undo closure only reports an event. A `pub(crate) fn show_with_undo(app, text, FnOnce())` would remove the watcher in `typical.rs`. | `gallery/src/demo/toast.rs` | low (demo plumbing) |
| R8 | **TextField**: no right-click menu (cut, copy, paste) and the hover border only over the padding (WP2 deviations 5 and 6). Better-Mic's and Scuf-Switch's inputs are native, so both exist there. | WP2 `text-field.slint` | low |
| R9 | **Card header switch is a private copy** (`CardSwitch`), the same look as `Switch`. Any future change to `Switch` must be made twice. | WP4 `card.slint` | low (see "Decisions") |
| R10 | Better-Mic's step numbers (`01`, `02`) and the "Microphone in" / "Virtual cable out" terminal rows are app content, not kit parts; not built on the Typical page. | none | none |

Behaviour gaps already decided by the owner (not findings): outside click only closes a popup, Tab closes a Select and keeps the focus, an open Dialog blocks the title bar, the Drawer footer is kit-owned.

## Review follow-up (R1 to R7 fixed, R8 and R9 left)

Status: December 3, 2026, on top of `b6a31bb`. Gaps and what was done:

| # | Status | What changed |
|---|---|---|
| R1 | fixed | `segmented.slint`: the track gets a `Theme.t.track` fill over its lite glass; the thumb is its lite glass plus a new `Theme.t.thumb` fill and a 1 px `Theme.t.dim` outline (the animation moved to a wrapper). New colour token `thumb` (`#ffffff29` dark, `#ffffffe6` light [P]) in both themes, `schema.json`, `LEAVES`, `SlintKit`/resolver, `tokens.slint` default literal (P1 green); leaf counts in the tests 162/55 became 163/56. WCAG 1.4.11 cannot be met by fills alone (white thumb on a light track is 1.2:1), so the outline carries it. Measured in the pictures, Liquid Light: outline against track **5.11:1**, track against page 1.28, thumb against track 1.38 (before: thumb against track 1.02, track against page 1.04). Liquid Dark: outline against track **3.51:1**, track against page 1.62, thumb against track 1.79 (dark was a lite tint with a rim; it keeps its look, with a lighter track and a clear ring). Unit test `segmented_thumb_outline_reads_on_the_track` pins both themes at >= 3:1 on flat stand-in pages. Pictures: before `docs\design\phase-3-shots\review-before\segmented-default[-compare].png`, after `docs\design\phase-3-shots\segmented-default[-compare].png`. |
| R2 | fixed | `w-title-bar.slint`: the Settings popover holds two `ToggleRow`s (as the Typical page). |
| R3 | fixed | `toast.slint`: the root set `width` and the builtin `max-width`, which Slint refuses without `x`/`y`. The root now has `limit-width` (560, own property: `max-width` and `maximum-width` are both builtin names) and `bottom-gap` (48) and places itself at the bottom centre of the window through `KitWindow` (a root cannot read `parent`; the default is right when the Toast is a child of `KitRoot` or of an element that fills the window). Instances (`typical.slint`, `w-toast.slint`, `p-toast.slint`) use `limit-width`. Check TO9 (`ToastBareProbe`: a bare `Toast { }` compiles, x centred, y = window height - height - 48). |
| R4 | fixed | See "Tooltips" below. |
| R5 | fixed (as far as Slint allows) | See "Tabular figures" below. |
| R6 | done earlier | |
| R7 | fixed | `demo/toast.rs`: `pub(crate) fn show_with_undo(app, text, FnOnce)`; `demo/typical.rs`: `Pending`, `POLL`, `watch` and `undone_count` are gone, the Remove closure inserts the row and reports `typical:undone:<kind>`. Events are the same as before (`toast:shown`, `toast:undone`, `typical:removed`, `typical:undone`); the check-phase3 Remove/Undo steps pass unchanged. |
| R8 | **left** | TextField has no right-click menu and the hover border shows only over the padding (WP2 deviations 5 and 6). Known gap. |
| R9 | **left** | `Card` still has its private `CardSwitch` copy of `Switch`; a change to `Switch` has to be made twice. Known gap. |

### Tooltips (R4)

**Mechanism chosen: an in-window overlay through `KitRoot`**, new shared file `crates/nuk/ui/tooltip.slint`. Why not the alternatives:

- Slint 1.19.1's own `Tooltip` element lowers to an input-transparent popup, but it is hover-only (no keyboard focus), follows the pointer (`mouse-x`/`mouse-y` + 8 px, no anchor placement, no flip), cannot be shown from code (the quiet window cannot hover) and takes its look from `std-widgets-impl.slint`, which no kit file imports. It also needs styled text.
- A `PopupWindow` of our own takes the focus out of the window when it shows (S3) and swallows the press that should reach the control (S5): a hover tooltip would eat the click.

How it works: `KitTooltip` (global: `open`, `text`, anchor rectangle in window coordinates, `owner`, `popups`), `TooltipSource` (invisible, fills a control; holds the 500 ms `Timer` and the state: shown after hover or `focus-visible`, gone on pointer-out, press, focus-out and Escape; after a press or Escape it stays gone until the pointer has left and come back or the focus has moved), `TooltipLayer` (last child of `KitRoot`, draws one `TooltipBubble`: solid glass, up to 280 px, wrapping, 6 px under the anchor or above it when there is no room below, held 8 px inside the window; `TooltipMath` holds the placement), and `KitRoot.key-pressed` takes the bubble down on Escape (Escape reaches the root when no control used it). The bubble is an accessible text node while it is up (so the tests find it); the controls keep the text as their accessible description.

Wired: `Button.tooltip` (+ `show-tooltip()`, `out tooltip-shown`; so the Toast's Undo ("Undo (Ctrl+Z)") and the Drawer's Close ("Close (Esc)") show theirs), `Switch.tooltip` (the switch, not its 6 px margin; `show-tooltip()`), `Slider.tooltip` (new property; the track; not while dragging; also the accessible description when `description` is empty), and **Select's disabled-option reason**, drawn by the list itself inside the popup (the window layer is under a popup) under the row or over it near the bottom, after the same delay (`Select.reason-tip`). A disabled TouchArea does not track the hover, so a disabled row with a reason has a second `TouchArea`.

Known limits (also in the spec, 4.9): a popup draws above the layer, so a control **inside** a Popover, Select, Menu or Dialog shows no tooltip (`Popover` and `Dialog` count themselves in `KitTooltip.popups`, and the layer stays down while one is open, instead of placing a bubble in the wrong coordinates: positions inside a popup are popup-relative); in a Select list that scrolls, the viewport can cut the reason bubble; disabled options have no keyboard path to the reason (they cannot take the focus); `SegmentItem.tooltip`, the ReorderRow grip and TextField still carry no tooltip bubble (segment tooltips are the accessible description only). A shown bubble does not follow a control that moves under it (the first version tracked `absolute-position` with `changed` handlers and **broke the Tab order of the Drawer** (check DR4: Tab from Close went to the opener): do not put change trackers on `absolute-position` in a widget; the bubble hides when the pointer leaves, and a wheel scroll normally moves the pointer off the control anyway).

Gallery: Button page, demo state `tooltip` (the live "Rescan" button shows its bubble; a 120 ms timer after the page exists), `demo-cmd button tooltip <show|hide>`; the live row has "Rescan" ("Rescan audio devices") and "Save" ("Save the preset"). Pictures: `docs\design\phase-3-shots\button-tooltip.png` and `button-tooltip-compare.png` (new; no "before": nothing was drawn before). `check-phase3.ps1` lists the two pictures in its section 8.3 table (96 pictures now), `shots-wp1.ps1` shoots the state and checks the two commands.

Checks (`tests/tests/checks/tooltip.rs`, `p-tooltip.slint`, mock time): TT1 shown at 500 ms and not at 499, text equals the property; TT2 pointer-out hides, leaving before the delay shows nothing, the delay starts over; TT3 a press hides (the click still arrives), hold-off until the pointer has left and come back; TT4 Escape through KitRoot, same hold-off; TT5 keyboard focus shows it after the delay, focus-out and Escape hide it; TT6 Switch and Slider, an empty tooltip shows nothing, accessible descriptions kept; TT7 6 px under the control, above near the bottom, inside the window, wrapped at 280 px; TT8 Select reason (not at 499, shown at 500, gone with the pointer and by a press, the list stays open). Slint traps found: a component property named `text` shadows the enum value in `accessible-role: text` (write `AccessibleRole.text`); a button in a probe without `width` is as wide as its parent (a `Rectangle` root fills a non-layout parent), so hover positions from a probe need explicit widths; `changed` handlers that write the bubble's rectangle into a global were stale in the testing backend (read the layout through the accessibility tree instead).

### Tabular figures (R5)

Slint 1.19.1 `Text` has no font-feature setting. Done instead: **a value box as wide as the widest text it can show, text right-aligned in it.** `Slider.value-box-width` = max(46 px with no label above, the width of a hidden `Text` holding nines in as many places as the larger end of the range needs, with the sign and the unit); an app `value-text` gets `Slider.value-sample` (the widest text, e.g. "Centre"; the Pan slider of the gallery uses it), without which the box follows the current text. `Meter.value-sample` and `MeterScale.value-sample` (default empty: the 52 px column as before) widen the column to the sample on both, so the track ends stay aligned. Check SL5 (the box keeps its width over the range; at least 46 px). Remaining gap: the digits themselves are proportional, so the text can still change by a pixel inside the box (not measured against the font here; the layout around it no longer moves).

### Check output (this follow-up)

```
RUSTFLAGS=-D warnings cargo build --workspace --all-targets     exit 0
cargo clippy --workspace --all-targets -- -D warnings           exit 0
cargo test --workspace                                          every "test result" ok (nuk: 101 passed)
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"   no output (112 PASS lines: + TT1..TT8, TO9, SL5)
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   no output
run-watched.ps1 -Script check-phase3.ps1                        every script line PASS, "0 check(s) failed" (shots-wp1..5, typical, 96 pictures)
   release perf: p95(full) - p95(off) = 0.35 ms (rounds 0.29 to 0.45), budget <= 1.0 ms: pass (debug, information: 2.57 ms)
   watcher: cursor clip changes 0, foreground window changes 0, foreground pid changes 4 (exit 2), see below
```

**Watcher exit 2, not the gallery's.** The four pid changes (another app 9584 to 8496 to another app 34680 back to 8496 to another app 26508) happened while the owner switched windows. The gallery's own log: every `quiet-shown` has `fg_pid_before == fg_pid_after` (9584, 34680, 26508 in the successive scripts, i.e. whatever was in front); no csv row has the gallery's title in front; clip changes 0. As the brief says, not a gallery fault, no stop; the script's own result is 0 failed. Same pattern as the WP4 run.

## Decisions

- **Card `CardSwitch` not swapped for `Switch`.** The spec's rule 4.1 says a family file does not import another family; `card.slint` would have to import `switch.slint`. The two are the same look, and the swap would edit a kit file for no visible change. It is listed as R9 for the orchestrator to decide.
- **Release build decides the perf budget** (see "A first version ..."). The script still prints the debug numbers.
- **The typical page uses `Dialog.cancelled => dlg.close()`.** Since commit `9bb9806` the dialog closes itself on Escape, Cancel and the scrim, so that handler is redundant but harmless; after Remove (`accepted`) the page calls `close()` itself.

## What is left for the owner

`docs/design/phase-3-owner-checks.md`: A (look, pointer feel, real keyboard including the Drawer trap, snap flyout), B (FastPass in both themes per page, the Narrator script per widget, live regions), C (animation effects off, 125 % and 150 %). Nothing there was run by WP6. The A3 [U] items (does Narrator speak a live region without a focus change; the wording of "selected" on a tab; the unnamed-stop question for the Drawer sentinel hop) are decided only by those checks.

## Re-running

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-phase3.ps1
# optional: use an existing release exe with the test channel for the cost numbers
$env:NUK_PERF_EXE = "D:\...\nuk-gallery.exe"
```

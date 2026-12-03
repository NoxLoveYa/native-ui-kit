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
- Toast: the page uses the Toast page's queue through its `demo-cmd` (`super::toast::command`). That queue's Undo only reports a `toast`/`undone` event. For a real **Remove** the page watches those events with a 100 ms timer that runs only while an undo is pending (about 10 s at most) and puts the row back at its place. If `demo/toast.rs` ever exposes `show_with_undo(app, text, closure)`, the watcher can go (review gap R7).
- The page reads `Gallery.perf-tick` in a 1 px element, so `perf` dirties every frame.
- Toast placement: bottom centre above the footer, last in the page tree. A `Toast { }` with **no `x`/`y`** fails to compile ("Cannot specify both 'width' and 'max-width'", `toast.slint:41`): found by the exe-size app (review gap R3).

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
| R1 | **Segmented in Liquid Light**: the track and the raised thumb are very faint against the page (`segmented-default-compare.png`, the Typical toolbar). The thumb is told apart only by its ring and the accent label. Scuf-Switch's track is a visible tinted pill. | WP2 `crates/nuk/ui/segmented.slint` (or the light `lite` tint/rim values in `themes/liquid-light.json`, WP1) | medium (look) |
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

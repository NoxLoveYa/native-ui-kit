# Phase 3 owner checks

Status: December 3, 2026 (written by WP6). Spec: `phase-3-widgets.md` section 9.4. What the scripts cannot do is yours: real keyboard into an active window, real pointer feel, screen readers, Windows settings and display scaling. The scripted part (pictures of every page and state in both themes, the `perf` A/B) passed in `check-phase3.ps1`; this file is the rest.

How to fill it in: type **P** (pass), **F** (fail) or **N** (not applicable) in a Result column and put what you saw in Notes. A fail names the page and what happened; the orchestrator files it with the owning package.

## Before you start

1. `cargo run -p nuk-gallery` (a normal, not quiet, run). The window opens on the **Themes** page. The title-bar chips switch **Dark** / **Light**; **Compare** opens the second theme beside it.
2. The pictures to compare with: `docs\design\phase-3-shots\<page>-<state>.png` (Liquid Dark) and `<page>-<state>-compare.png` (Liquid Light), 880 x 700, from the last `check-phase3.ps1` run.
3. Tools: **Accessibility Insights for Windows** (FastPass) and **Narrator** (Win+Ctrl+Enter to start and stop it).
4. Do the sections in order. A and B leave Windows as it is; C changes Windows settings, so it is last. Put every setting back when you are done.
5. Known gaps (do **not** count these as failures; write them down once): **A1** no `menu`/`menuitem` role (Menu is a list of buttons), **A2** no `dialog` role and no `aria-modal` (Dialog and overlay Drawer are groups; Narrator's scan mode may still read the window behind them), **A3** no `status`/`alert` role (live regions on a text; whether Narrator speaks them is checked in B3), **A6** a Slider with a unit or a Meter has a text value instead of a number (no UIA RangeValue), **A7** no UIA Focus action on switch and radio-button roles (Switch, ToggleRow, Card's header switch, Segmented segments).

## A. Look and feel (100 % scaling, default Windows settings)

### A1. Look against the pictures (spec 9.4.6)

Open each page in the live window over a light wallpaper, then over a dark one (move the window), in Dark and Light. Compare with the pictures.

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| A1.1 | Glass surfaces over a **dark** wallpaper (Popover, Menu, Select list, Dialog, Toast, Card, Segmented, TitleBar) | text readable; rim a soft gradient, not a hard line; no light wedge at the corners; shadow only outside the surface | | |
| A1.2 | The same over a **light** wallpaper | as above; the dark rim of Liquid Light shows; nothing washes out | | |
| A1.3 | **Typical screen** page, both themes | looks like Better-Mic's main screen: title bar with Live, Preview, Stop, Settings; tabs; toolbar (preset Select, Latency Segmented, Collapse all, Add filter); a warning banner; three cards in a list with grips; levels footer | | |
| A1.4 | Typical screen states, one by one with `demo` (or by clicking): Settings popover, preset Select open, Add filter menu, a card's Remove (confirm Dialog), the Advanced drawer button, the Devices tab | each opens in the right place, under its anchor, nothing clipped | | |
| A1.5 | Segmented in **Liquid Light** (Segmented page, Typical toolbar) | the track and the raised thumb can be told apart from the page; **review finding G1**: in the pictures the light track and thumb are very faint | | |
| A1.6 | TitleBar page over the stripe board | the bar is legible enough (the board is a stress backdrop; **review finding G2**: the bar's text is weak on it) | | |

### A2. Pointer feel (spec 9.4.3)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| A2.1 | Hover and press on every control of the Button, Switch, ToggleRow, Slider, Segmented, Tabs, Card pages, both themes | hover fill appears at once (120 ms), pressed fill is darker, the cursor is the pointing hand | | |
| A2.2 | Switch: hover the 6 px above and below the track | it still reacts (the hit margin) | | |
| A2.3 | ToggleRow: hover anywhere on the row, also on its switch | the whole row fills; a click on the text flips the switch once | | |
| A2.4 | Slider: drag the thumb, drag past the end of the track, double-click (Gain) | follows the pointer, clamps, resets to 0 on a double-click; the thumb grows on hover and press | | |
| A2.5 | Select: open it, move the pointer over the options | the active row follows the pointer; **no focus ring** shows from the pointer; a click picks and closes | | |
| A2.6 | Menu: same, then open it with the pointer near the bottom of the window | rows follow the pointer; the menu opens **upward** when there is more room above | | |
| A2.7 | Click outside an open Popover, Select or Menu | it only closes; the click does not reach the control under it (owner decision 2) | | |
| A2.8 | Segmented: click another segment | the thumb slides over about 150 ms | | |
| A2.9 | ReorderList page: drag a grip to another place | after 4 px the row fades, a ghost with its name follows, a 2 px accent line shows the drop place (dim where nothing would change) | | |
| A2.10 | ReorderList: drag near the top and the bottom edge of a list that scrolls (shrink the window height) | it scrolls up to 18 px per tick while you stay in the 56 px edge zone; Escape during a drag cancels | | |
| A2.11 | ReorderList and Typical: the `grab` / `grabbing` cursor on the grip | shown | | |
| A2.12 | Toast page: show "Removed, with Undo", hover the toast, hover its Undo and Dismiss buttons | the timer waits while the pointer is anywhere on the toast (no flicker between toast and buttons); after you leave it starts over in full (4 s + 40 ms per character) | | |
| A2.13 | Toast page: "A long one" | three lines, then an ellipsis (the 3-line clamp; the picture `toast-long` does not show the ellipsis case) | | |
| A2.14 | TextField: select text with the mouse, type, Ctrl+A/C/V/X/Z | works; the hover border shows only over the padding and icon (known, WP2 deviation 6); no right-click menu (known, deviation 5) | | |
| A2.15 | Typical screen: collapse and expand a card, move a card by its grip, by its Move up/down buttons, and with Alt+Up / Alt+Down inside a card | the card keeps its Slider value, Select choice and switch after the move | | |

### A3. Keyboard, with the real keyboard (spec 9.4, WP3 and WP5 notes)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| A3.1 | Tab through the **Typical screen** from the top | every control gets a visible focus ring in order: Preview, Stop, Settings, tabs (only the current tab is a stop), Preset, Latency (one stop), Collapse all, Add filter, Advanced, Download and install, Dismiss, then each card's grip, header, switch, Move up/down, Remove; the toast's Undo and Dismiss come last | | |
| A3.2 | A mouse click on a control, then Tab | after a click there is no ring until a key is pressed (focus-visible rule) | | |
| A3.3 | Select: Down opens with the current option; Down/Up skip the disabled one and stop at the ends; Home/End; Enter picks; Escape closes and the trigger is focused; **Tab closes the list and keeps the focus on the trigger, a second Tab moves on** (owner decision 1) | as listed | | |
| A3.4 | Menu opened with the keyboard (focus the Add filter button, Enter) | the first item takes the focus; Down/Up **wrap** and skip headings, separators and the disabled item; Enter or Space activates and closes; Escape returns to the button; Tab closes | | |
| A3.5 | Dialog (Dialog page, "Pair a new Switch"): Cancel has the focus; Tab and Shift+Tab stay inside; Escape cancels; the focus goes back to the opener. While it is open the **title bar and the nav column do not react** (owner decision 3) | as listed | | |
| A3.6 | Dialog, "Install runtime" (busy) | the buttons are disabled; Escape and a click on the dim area do nothing until it finishes (about 6 s) | | |
| A3.7 | **Drawer keyboard trap** (Drawer page, `overlay` mode: the window is narrower than 980 px). Open it with the Settings button, then Tab and Shift+Tab around | the focus never leaves the drawer: Close, the body controls, Done, back to Close; Shift+Tab from Close lands on Done; the hop is not heard as a stop on an unnamed element (listen with Narrator on); Escape closes and the focus returns to the Settings button | | |
| A3.8 | Drawer, `docked` (maximise the window past 980 px, open it) | no trap; the content narrows by the drawer's width; Escape closes; the Settings button is focused again | | |
| A3.9 | Drawer: TextField inside with text in it, Escape | an inner widget that uses Escape takes it first; a second Escape closes the drawer | | |
| A3.10 | Tabs: Right/Left wrap, Home/End; the selection follows the focus; Tab leaves the bar | as listed | | |
| A3.11 | Segmented: arrows wrap and skip "Custom" (state-only); Tab goes in at the chosen segment and out in one step | as listed | | |
| A3.12 | ReorderList: Tab to a grip, Space lifts, Down moves the gap, Space drops, Escape cancels, Tab cancels and moves on; Alt+Up / Alt+Down inside a row | as listed; after a move the grip of the moved row has the focus | | |
| A3.13 | Ctrl+Z on the **Toast** page after "Removed, with Undo" (also after the toast went away) | runs the Undo once; it does **not** run while a TextField is being edited (try the TextField page after a toast) | | |
| A3.14 | Typical screen: Remove a card (its X), confirm; press Undo on the toast, or Ctrl+Z | the card comes back at its place | | |

### A4. Snap-layouts flyout on the v1 title bar (WP5 fixed the caption-button spacing)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| A4.1 | Hover the Maximize button of the gallery's own title bar for about a second (or press Win+Z) | the snap-layouts flyout opens over **the whole drawn Maximize button and nowhere else** (before the fix it was shifted 8 px) | | |
| A4.2 | The Maximize button highlight while the pointer is on it and while it is pressed | follows the pointer exactly; no gap between the three buttons | | |
| A4.3 | Double-click the empty part of the bar; right-click it; drag it | maximises/restores; the system menu opens; the window moves and snaps | | |
| A4.4 | The same on the TitleBar page's **second** bar | its caption buttons are covered by a pane (they must not close the gallery); dragging an empty part still moves the window | | |

## B. Screen readers and accessibility tools (100 % scaling)

### B1. Accessibility Insights FastPass (spec 9.4.1)

Run FastPass on every page, once in **Liquid Dark** and once in **Liquid Light** (title-bar chip). Expected: 0 failures except the known gaps. Write the number of failures and what they are.

| # | Page | Known gaps to expect | Dark | Light | Notes |
|---|---|---|---|---|---|
| B1.1 | Icon | none | | | |
| B1.2 | Button | none | | | |
| B1.3 | Switch | A7 | | | |
| B1.4 | ToggleRow | A7 | | | |
| B1.5 | Slider | A6 | | | |
| B1.6 | Select | none (combobox, expanded, list, list items) | | | |
| B1.7 | Popover | A2-like: panel is a group | | | |
| B1.8 | Menu | A1 | | | |
| B1.9 | Toast | A3 | | | |
| B1.10 | Card | A7 (header switch) | | | |
| B1.11 | Banner | A3 | | | |
| B1.12 | Dialog | A2 | | | |
| B1.13 | TitleBar | none; the page holds a second live bar, so the caption buttons are seen twice (expected) | | | |
| B1.14 | Meter | A6 (Meter value is text); ProgressBar has a numeric value | | | |
| B1.15 | TextField | none (focus lands on the wrapper's name) | | | |
| B1.16 | Segmented | A7 | | | |
| B1.17 | Tabs | none | | | |
| B1.18 | Drawer | A2; the landmark is `complementary` in both modes (WP3 deviation 6) | | | |
| B1.19 | ReorderList | none | | | |
| B1.20 | Typical screen | all of the above that apply | | | |

### B2. Narrator script (spec 9.4.2)

Start Narrator (Win+Ctrl+Enter). On each page Tab to the control and use the arrows. "[U]" in the expected text means the exact wording is unverified: write what you heard.

| # | Widget | Do | Expected speech | Heard / Result |
|---|---|---|---|---|
| B2.1 | Button | Tab onto Save; onto Preview (toggle) | "Save, button"; "Preview, toggle button, off" [U] | |
| B2.2 | Switch | Tab onto it, Space | "Denoise enabled, switch, off", then "on" (A7: Narrator may not offer "set focus") | |
| B2.3 | ToggleRow | Tab onto it | one stop: "Launch on Windows startup, switch, off" and the hint as the description; the texts are **not** read a second time | |
| B2.4 | Slider | Tab onto Gain, Right, End | "Gain, slider, 12 dB", then the new value each step (A6: a unit makes it text; the Mix slider without a unit is numeric) | |
| B2.5 | Select | Tab onto it, Down, Down, Enter | "Noise model, combo box, collapsed, Standard"; "expanded"; "Standard, list item, 2 of 4, selected" [U]; the disabled option is skipped; Enter: back on the trigger with the new value | |
| B2.6 | Popover | open Settings, Escape | "Settings, group" on open; "Settings, button" after Escape | |
| B2.7 | Menu | open with the keyboard | "Noise gate, button, 2 of 8" with the detail as the description; headings are plain text; "Denoise" unavailable; Escape: "Add filter, button" | |
| B2.8 | Card | Tab to a card header, Enter | "Denoise, button, expanded", then "collapsed"; the card is "Denoise, group"; a locked card "Locked open, button, expanded, unavailable"; a warning summary adds "warning: ..." | |
| B2.9 | Card switch and actions | Tab on | "Denoise enabled, switch, on"; "Move down, button"; a disabled one "unavailable" | |
| B2.10 | Dialog | open "Pair a new Switch" | "Pair a new Switch?, group" with its description, then "Cancel, button"; Tab stays inside; Escape returns to the opener | |
| B2.11 | TitleBar | Tab/arrow around the bar | the bar as a title bar; "Minimize, button", "Maximize, button", "Close, button" | |
| B2.12 | Meter | read it | "In, progress bar, -12 dB"; it does **not** announce every 30 Hz change | |
| B2.13 | TextField | Tab onto it, type | "Search settings, edit, Search settings" (placeholder); an error is read as the description | |
| B2.14 | Segmented | Tab in, arrows | "Mode, radio button, Auto, selected, 1 of 3"; arrows move and speak; "Custom" unavailable | |
| B2.15 | Tabs | Tab onto the bar, Right | "Live, tab, selected, 1 of 4"; "Latency, tab, selected, 2 of 4" and the panel follows [U on "selected"] | |
| B2.16 | Drawer | overlay: Tab around; docked: Escape | overlay: Tab never leaves, no silent or unnamed stop; docked: Escape closes and "Settings, button" is spoken | |
| B2.17 | ReorderList | Tab to a grip, Space, Down, Space | "Move Denoise, step 2 of 4, button"; "Lifted Denoise, step 2 of 4. Up and down arrows move it, Space drops it, Escape cancels."; "Step 3 of 4."; "Denoise moved to step 3."; Escape: "Move cancelled." A screen reader may see only the visible rows of a scrolled list | |
| B2.18 | Typical screen | Tab through the whole page | every control has a name; nothing is read twice; the order matches A3.1 | |

### B3. Live regions (gap A3: does Narrator speak a live region without a focus change?)

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| B3.1 | Toast page: "Saved" | Narrator says "Preset saved" without the focus moving (polite) | | If nothing is heard: W-R4, tell the orchestrator |
| B3.2 | Toast page: "Removed, with Undo" | "Removed Denoise from the chain" | | |
| B3.3 | Banner page: "Show them all again", then the error banner | the error is spoken at once (assertive), the others politely; the banner's name is "title. detail" | | |
| B3.4 | ReorderList: lift, move, drop with the keyboard | the announcements of B2.17 are spoken with no focus change (a pointer drag announces nothing, as the reference) | | |
| B3.5 | Typical screen: Add filter > Gain | the toast "Added Gain to the chain" is spoken | | |

## C. Windows settings (change, test, put back)

### C1. Animation effects off (spec 9.4.4)

Settings > Accessibility > Visual effects > **Animation effects: off**. Restart the gallery.

| # | Check | Expected | Result | Notes |
|---|---|---|---|---|
| C1.1 | Open and close a Popover, Select and Menu | they appear at once, no fade or rise | | |
| C1.2 | Show a Toast | appears at once | | |
| C1.3 | Segmented: choose another segment | the thumb jumps | | |
| C1.4 | Tabs: choose another tab | the underline jumps | | |
| C1.5 | Drawer (overlay) open and close | no slide, no scrim fade | | |
| C1.6 | Switch knob, Card chevron | jump | | |
| C1.7 | Meter page, progress state | the indeterminate bar shows a still segment, nothing moves | | |

**Transparency effects** off: nothing changes until `nuk-shell` has `system-appearance` (expected). The gallery's `glass off` control command shows the target look; you do not need to run it.

### C2. Scaling 125 % and 150 % (spec 9.4.5)

Settings > System > Display > Scale. Sign out and in if Windows asks. Run the gallery at each scale.

| # | Check | 125 % | 150 % | Notes |
|---|---|---|---|---|
| C2.1 | Focus rings are not cut off (Button, Switch, a Card header, the ReorderList grip at the list's left edge, a Tab) | | | |
| C2.2 | Popover, Select, Menu sit directly under their anchors (6 px gap) and stay inside the window | | | |
| C2.3 | The rim is still a gradient: zoom in on a Popover corner, no hard 1 px line, no light wedge at the corners | | | |
| C2.4 | The title bar's bottom edge strip (3 physical px) is visible and not doubled | | | |
| C2.5 | The Drawer overlay reaches the right edge without a visible gap or rounded corners there | | | |
| C2.6 | The snap flyout still lines up with the Maximize button (A4.1) | | | |
| C2.7 | Typical screen: nothing overlaps or clips (title bar actions, toolbar, banner, cards, levels) | | | |

## Sign-off

| Item | Value |
|---|---|
| Date | |
| Windows build | |
| Scales tested | 100 % / 125 % / 150 % |
| Screen reader | Narrator (version) |
| FastPass total failures beyond the known gaps | |
| Open findings sent back (page and what) | |
| Signed | |

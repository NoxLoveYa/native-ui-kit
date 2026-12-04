# HIG redesign, WP4 (structure): notes

Status: built, 2026-12-04. HEAD at the start was `8de64a3`; nothing is committed. Spec: `docs/design/phase-hig-redesign.md` with the owner answers of its section 13 (they override sections 5 to 11). WP2 (controls) and WP3 (overlays) ran in the same checkout at the same time; this file is about WP4 only.

What WP4 delivered: TitleBar v2 with `ToolbarGroup` and `ToolbarSpacer` and the Windows caption buttons restyled on the right, the new `Sidebar`, Tabs as a tab view, Drawer as the inspector (and `Inspector`), Card as a disclosure group, Banner with tone icons, the ReorderList restyle, their probes and checks, the gallery pages (`title-bar`, `sidebar`, `tabs`, `drawer`, `card`, `banner`), `shots-hig-wp4.ps1`, and the gallery window itself rebuilt on them (unified bar over the kit Sidebar).

## 1. How an app lays out sidebar + toolbar + content (for WP5, WP6, WP7)

This is the layout of `gallery/ui/gallery.slint` (it is proven by the shots) and of the probe `tests/ui/p-title-bar.slint` (it is proven by TB1 to TB4 and SB1 to SB7).

```slint
export component AppWindow inherits Window {
    no-frame: true;  background: transparent;  resize-border-width: 6px;  min-width: 500px;
    default-font-family: Theme.t.font.family;  default-font-size: Theme.t.font.body;

    private property <bool> narrow: root.width < 760px;       // below 760 px the docked sidebar hides (owner answer Q2)
    private property <bool> sidebar-open: true;
    private property <bool> menu-open: false;
    changed narrow => { root.menu-open = false; }

    KitRoot {
        Rectangle { background: Theme.t.window-background; }
        VerticalLayout {
            TitleBar {
                title: "App Name";                  icon: @image-url("app.png");   // the sidebar header: icon + name over the sidebar's width
                sidebar-width: sb.docked-width;     // 0 when collapsed or narrow: the toolbar moves to the left edge
                page-title: Nav.page-title;         // Headline after the toggle: the page, not the app
                show-sidebar-toggle: true;
                sidebar-open: root.narrow ? root.menu-open : root.sidebar-open;
                toggle-sidebar => { if (root.narrow) { root.menu-open = !root.menu-open; } else { root.sidebar-open = !root.sidebar-open; } }
                HorizontalLayout {                  // ONE root element in the slot
                    spacing: Theme.t.space.s;  padding-right: Theme.t.space.s;
                    ToolbarSpacer { }
                    ToolbarGroup { label: @tr("Edit");  Button { kind: ButtonKind.ghost; icon: Icons.undo; label: @tr("Undo"); tooltip: @tr("Undo (Ctrl+Z)"); } }
                    Button { kind: ButtonKind.primary; text: @tr("Start"); }           // at most one prominent action, outside a group
                }
            }
            stage := Rectangle {                    // a plain Rectangle, not a layout: the overlay Sidebar must be able to be the last child
                sb := Sidebar { items: Nav.items;  current <=> Nav.page;  open: root.sidebar-open && !root.narrow;  focus-id: "nav";
                                selected(id) => { Nav.changed(id); } }
                Rectangle { x: sb.docked-width;  width: parent.width - self.x;  clip: true;  /* the page */ }
                Sidebar { overlay: true;  items: Nav.items;  current <=> Nav.page;  open: root.narrow && root.menu-open;
                          selected(id) => { Nav.changed(id); root.menu-open = false; }  dismissed => { root.menu-open = false; } }
            }
        }
    }
}
```

Rules that came out of building it:

- **Two Sidebar instances, one `current`.** The docked one comes first in the stage (so it is before the page in the Tab order), the overlay one is the stage's last child (so it draws over the page and over nothing else). `docked-width` is 0 for an overlay and runs between 0 and `size.sidebar` (220) while a docked one opens and closes: the page starts at `x: sb.docked-width` and the TitleBar's header takes the same number, so header, sidebar and page open and close together.
- **The stage is a Rectangle, not a layout.** A Sidebar fills what it is given; the docked one draws only its own box (a box of `docked-width`, clipped) and lets everything else through.
- **The TitleBar must not size the window.** An app that reads `root.width` for the narrow mode (`narrow: root.width < 760px`) gets a Slint binding loop (`docked-width -> sidebar-width -> the bar's layout -> the window's size -> narrow`) unless the bar's layout is out of its parent's size. `TitleBar` sets `x: 0px` on its own layout for that reason; an app that puts its own layout in the slot is not affected (the slot is clipped and has `min-width: 0`).
- **Sidebar sections and items:** `{ id, label, icon, badge, section }` in model order; `section: ""` has no header. Settings is a sidebar item in the "App" section, and `Ctrl+,` opens it; the Settings panes are the toolbar's Segmented (WP6, `phase-hig-redesign.md` 8.2), which goes in the slot between `ToolbarSpacer`s.
- **Page title:** `TitleBar.page-title` is a string; Slint cannot look a title up in a model, so the gallery keeps `page-label` up to date from a zero-size row per page (see `gallery.slint`). The template has few pages and can bind it directly.
- **Content layer:** the page column starts below the bar (48 px). A page that scrolls puts `ScrollArea { edge-top: true }` below the bar; there is no line under the bar.
- **Window width:** the sidebar takes 220 px, so a page that was laid out for 712 px has 720 at a 940 px window. The gallery's window is 940 x 700 now and its shots use `--size 940,700`.
- **Keyboard:** toolbar controls come first in the Tab order, then the sidebar (one stop: the current row), then the page; Up and Down in the sidebar move AND select, so `current` changes while the user arrows through it (the page follows at once; an app that makes a page expensive to open should debounce in `selected`).

## 2. What each widget is now

### TitleBar v2 (`ui/title-bar.slint`)

- Properties added: `sidebar-width` (0 = no header), `page-title`, `show-sidebar-toggle`, `sidebar-open` (the toggle's tooltip says Hide or Show), callback `toggle-sidebar()`, outs `toolbar-x` and `toolbar-end`. `title` is still the accessible name of the bar and is the app name in the header; `page-title` is the bar's accessible description. With no header and no `page-title` the icon and the title are drawn at the left of the bar, as in v1 (a window without a sidebar keeps working untouched).
- Regions in one 48 px row: the header (lite glass, trailing edge hairline, icon 16 + name in Headline, over `sidebar-width`; it continues the Sidebar's glass so the two read as one full-height sidebar), the toolbar (toggle, page title, the slot), the caption buttons. No background over the content column and no line under the bar (the scroll edge of the content below does that job).
- `ToolbarGroup { label }`: a lite-glass capsule (`Theme.radius-for(36)`: a capsule), padding 4, gap 2, centred in the bar's height, role `groupbox` named by `label`. `ToolbarSpacer`: `horizontal-stretch: 1`.
- **Caption buttons (owner answer Q1):** geometry unchanged (46 x 48 flush top-right, `Minimize`, `Maximize` or `Restore`, `Close`; the Rust hit test in `nuk-shell` was not touched and TB3 is the same function as before). The look: the hit area is the whole 46 x 48 cell, the fill is a pill of the regular control shape (`size.control` high, 3 px in from the sides, `Theme.radius-for`) in `fill-hover` / `fill-pressed`, Close takes `system-red` with an `on-system-red` glyph, the glyph is a 1.2 px round-capped stroke in `label` (`label-secondary` when the window is inactive). `ext-hover` / `ext-pressed` still drive the maximize pill from Win32.
- Title text: Headline (bold, `font.body`), inactive window `label-secondary`; the Texts are `accessible-role: none` (the bar is named once).

### Sidebar (`ui/sidebar.slint`)

- `SidebarItem { id, label, icon, badge, section }` as in the stub; `Sidebar { items, current (in-out), label ("Sidebar"), overlay, selected(id) }` as in the spec plus: `open` (true), `panel-width` (`size.sidebar`), `focus-id` (a KitFocus request lands on the Tab-stop row), `opener-focus-id` (an overlay gives the focus back there), `dismissed()` (overlay: a press on the scrim or Escape), outs `docked-width`, `has-focus`, `focused-index`. `@children` is under the list (extras). `SidebarRowSkin` is exported for state matrices.
- Look: lite glass with a 1 px `separator` line and the glass's trailing rim; rows 28 high (`size.row`), inset 8, radius 6 (`radius.inner`), icon 16 in `accent`, Body `label`, badge Caption in a `fill` capsule, selection `selected-content-background` (neutral; the accent icon marks it), hover `fill-hover`, inset 2 px focus ring. Section header Footnote semibold `label-secondary`, 14 px above (4 above the first), 4 below. A label that does not fit elides and its row shows the whole label as a tooltip (`TooltipSource`, only while elided).
- Overlay: thick glass, `radius.sheet` with the leading corners pushed past the window edge (as Drawer does), scrim, slides in from the leading edge over `motion.slow` with `Motion.spatial`, the colours switch to the on-glass tokens, the focus goes to the current row one tick after it opens (the same timer trick as Drawer), closing is immediate.
- Collapse (owner answer Q7: the spring on movement only): `open: false` runs `docked-width` to 0 over `motion.slow` with `Motion.spatial` when opening and `Motion.standard` when closing (a closing spring would dip below 0); the panel inside keeps its width and is clipped, so labels never reflow; at 0 the sidebar is `visible: false`, which removes it from the Tab order and the accessibility tree (SB7).
- Keyboard and a11y as the spec: one Tab stop (the current row, the first when `current` matches none), Up and Down move and select without wrap, Home and End, Space and Enter select (already selected: no `selected` call). Roles: `list` "Sidebar", rows `list-item` with `item-selected`, index and count over all rows (headers are not counted), the badge is the row's description.

### Tabs (`ui/tabs.slint`)

The tab view of HIG. The bar is 36 px high and holds one `track` rounded rectangle (28 px, the shape of its height) with 24 px tabs, centred in the bar (the trailing `@children` does not push it off the centre; it keeps the right edge, as TA2 pins). A `thumb` (with a soft 1 px shadow) slides under the current tab over `motion.normal` with `Motion.spatial` (it jumps to its first place). Labels are Callout: the selected one is semibold in `label` with an accent icon, the others `label-secondary` (no accent text). `TabPanel` is the box: `grouped-background`, `radius.group`; the app pads its content. `TabSkin` gained `thumb-shown` (the gallery's matrix). API otherwise unchanged; TA1 to TA4 pass as they were.

### Drawer, the inspector (`ui/drawer.slint`)

`panel-width` 300 (v1 460; `panel-width: 460px` brings it back), header 48 (the bar's height; title Headline bold, close button centred), body, footer note plus the prominent Done. Docked: lite glass and a 1 px `separator` on the leading edge. Overlay: thick glass, `radius.sheet`, the scrim fades over `motion.normal` and the panel slides with `Motion.standard` over `motion.slow` (a whole panel does not overshoot). `Inspector` is `export component Inspector inherits Drawer { }` and is what the gallery page uses. The sentinel trap, the focus fallback and `reserved-width` are untouched (DR1 to DR7; DR5 now says 300). **A finding in WP1's `glass.slint`:** `GlassEdges.leading` draws its rim as `Rectangle { width: 3phx; ... }` without an `x`, and Slint centres a child that has a size and no position, so the "leading" rim shows in the middle of the surface (seen in the first docked shot at x = 148 of 300). The Drawer therefore leaves the glass's rim unlit when docked (`lit: root.is-overlay`) and draws its own 1 px line; the fix is `x: 0px;` on that Rectangle in `glass.slint` (not applied: not my file). `GlassEdges.trailing` sets its `x` and is right.

### Card (`ui/card.slint`)

Owner answer Q3 overrides the spec here: the glass stays (lite, no shadow), the radius is `radius.group` (10). Disclosure: `chevron-start` is true by default and the glyph is `chevron-right` turned 90 degrees when open (`motion.normal`, standard curve); the header row is 36; the title is a Headline (bold, `label`, no accent on hover: the hover is a fill); the badge is a Caption in a `fill` capsule with no uppercase; the header switch is the v2 mini switch (32 x 18, filled `accent` track when on, `track` with a `border` ring when off, a `knob` with its ring that slides over `motion.normal` with `Motion.spatial`; the same look WP2 builds in Switch, kept private to the Card because a kit family does not import another). `active` is a 2 px accent bar inside the leading edge (no accent rim: Q6, accent on indicators only). CA1 to CA5 pass unchanged; CA6 is new.

### Banner (`ui/banner.slint`)

`grouped-background`, `radius.group`, no border, no coloured edge. A 16 px tone mark at the leading edge: `info` (accent), `circle-check` (`system-green`), `warn` (`system-orange`), `circle-x` (`system-red`), and for `busy` a 270 degree arc in `accent` that turns once a second (`animation-tick()`; it exists only while a busy banner does, so a static screen runs nothing). The icons are decorative (BA3: no image node); the tone is in the live region and the words. Title Headline, detail Subheadline `label-secondary`, padding 12 / 10 / 8. BA1 and BA2 pass unchanged.

### ReorderList (`ui/reorder.slint`)

Behaviour untouched (RL1 to RL9 pass unchanged). The ghost is a regular-glass capsule (`size.control-large`, 34: a capsule by the shape rule) in Body regular; the drop line stays a 2 px accent indicator (`label-tertiary` where a drop would do nothing); the grip is `label-secondary` in a `size.control-small` box that fills on hover and turns accent while its row is held.

## 3. Check ids

All are in `tests/tests/checks/{title_bar,tabs,card,banner,drawer}.rs`; the Sidebar checks sit in `title_bar.rs` on `TitleBarProbe` because the Sidebar is part of the window layout that probe models and a new probe window would need an export in `tests/ui/probe.slint` (a shared registration file I did not touch).

| Id | What it proves |
|---|---|
| P4, TB1, TB3 | unchanged: the caption buttons by name and role, the bar's role and name, the 46 x 48 flush top-right geometry (now also with a header, a toggle and a toolbar around them) |
| TB2 | the v1 slot checks, plus the regions: the header is 220 wide and the toolbar starts there, the toggle is right of it and centred, a `ToolbarGroup` is a 66 px `groupbox` whose buttons are 28 high at y 10 and click |
| TB4 | the toggle calls `toggle-sidebar` once per press; the header runs to 0 and the toolbar and toggle move to the left edge; a second press brings it back; the caption buttons stay exactly where the Rust hit test expects them, with their roles |
| SB1 | Up, Down, Home, End move and select, `selected` once per change, no wrap, a click selects, setting `current` from code calls nothing |
| SB2 | one Tab stop (the current row, the first when `current` matches none), Tab leaves, Shift+Tab comes back, `focus()` lands on the stop |
| SB3 | no header for the unnamed first section (the first row is 8 px under the bar), a header above "App", rows 28 high and 204 wide at x 8 |
| SB4 | roles: `list` "Sidebar", `list-item`, selectable, selected, index and count; the default action selects |
| SB5 | overlay: the docked one hides, the overlay opens with the focus on the current row and the panel at the leading edge, a press on the panel stays, Escape and the scrim call `dismissed`, the focus goes back to the opener, a row click selects |
| SB6 | the badge is the row's description |
| SB7 | collapse: mid-animation widths, 0 at the end, out of the tree and the Tab order, opens again to 220 |
| TA5 | the control is centred in the bar, 24 high tabs, the bar is 36 high |
| CA6 | `chevron-start` default true, the header is 36 high and spans the card, the switch and actions take room |
| BA3 | tone icons are decorative, a one-line banner is 36 to 44 high |
| DR8 | the inspector: 300 wide at the trailing edge, a 48 px header with the close button centred in it, Done ends 16 px from the edge |

Assertions that pinned v1 values, updated: `drawer.rs` DR5 (460 became 300; DR3's comment), `icon.rs` I1 (the list of icons that are in the test binary: `panel-left` for the toggle and `circle-check`, `circle-x` for Banner moved from "unused" to "used"; WP2 and WP3 edit the same list for their icons), `stubs.rs` (the `SB1` SKIP entry is gone).

Facts about Slint and the testing backend that cost time:

- `100%` cannot be mixed with a length in a conditional (`overlay ? 100% : docked-width` is an error); a component root without a width already fills its parent.
- There are no `for` statements in functions (the Tabs trick, cells that report their index, is used again), and `for x in m: if c: Element` is a syntax error (use `visible`, or a wrapper).
- An element with a size and no `x` or `y` is centred in its parent (it hid the `GlassEdges.leading` bug above and misplaced two gallery labels).
- A change that a Timer makes (the overlay's `shown`) starts its animation at the mock time after the jump: a check needs `advance(20)` and then `advance(600)`.
- `visible: false` removes an element from the Tab order and the testing backend's accessibility tree (SB5, SB7 rely on it).

## 4. Pictures, GUI run and the hit test

- `gallery\scripts\shots-hig-wp4.ps1` through `run-watched.ps1`: **0 check(s) failed**, watcher exit 0 on the last run (no foreground, window or cursor-clip change). The first run exited 2 because the owner switched windows (another app to another app) between the two gallery runs; the gallery log's `quiet-shown` events show `fg_pid_before == fg_pid_after` for all four windows (9584 / 9584 and 6616 / 6616), so the gallery did not take the focus. Every picture is larger than 10 KB.
- Pictures in `docs/design/phase-hig-shots/` (each with `-compare`, the light window): `title-bar-{default,settings-open,no-sidebar,header-closed}`, `sidebar-{default,collapsed,overlay,selected}`, `tabs-{default,second,firmware}`, `drawer-{default,docked,overlay}`, `card-{default,skins,collapsed}`, `banner-default`, `reorder-list-{default,lifted,dragging}`, `gallery-narrow-{card,tabs}` (640 px wide: the sidebar hidden, the toggle and the page title in the bar). Every other picture in those pages shows the structure too: the gallery window is the unified bar over the kit Sidebar.
- Hit test: `gallery\scripts\spike-s3-hittest.ps1` on the v2 bar (the gallery window, which now has the sidebar header, the toggle, the page title, the theme Segmented and the Compare button in the 48 px bar; window 880 x 700, so the sidebar is docked): **0 check(s) failed**, watcher exit 0. `WM_NCHITTEST` answers `HTMAXBUTTON` (9) over the maximize button only (first column, centre, last column, and the last row of the 48 px bar; row 48 under it is `HTCLIENT`), `HTCLIENT` (1) for the minimize and close buttons and everywhere else in the bar (the scan every 3 px along the bar found 16 samples over the button and no miss; the header at x = 20 and 80, the toolbar, the gaps). The snap-layout flyout itself (hover) is still an owner check.

## 4b. Final check results

`cargo build --workspace --all-targets` with `-D warnings`: clean. `cargo clippy --workspace --all-targets -- -D warnings`: clean. `cargo test --workspace --no-fail-fast`: `nuk` 205, `nuk-gallery` 14 (the `pages.rs` tests included), `nuk-shell` 51 (with `--all-features`: 51 passed, 1 ignored), no failure. `nuk-tests --test slint`: **207 PASS, 0 FAIL, 0 SKIP** at the end (WP2 and WP3 had finished their families by then); WP4's ids are `P4 TB1 TB2 TB3 TB4 SB1 SB2 SB3 SB4 SB5 SB6 SB7 TA1 TA2 TA3 TA4 TA5 DR1 DR2 DR3 DR4 DR5 DR6 DR7 DR8 CA1 CA2 CA3 CA4 CA5 CA6 BA1 BA2 BA3 RL1 RL2 RL3 RL4 RL5 RL7 RL8 RL9`, all PASS. `Theme.t.glass` outside `glass.slint`: 0 hits. `check-glass-imports.ps1` is not run (owner answer Q3 dropped it). The builds and tests were run with a separate `CARGO_TARGET_DIR` (so as not to block the other packages' builds in the shared `target\`); the GUI runs use `target\gui-test` as `run-watched.ps1` makes them.

During the work the shared checkout was not always compiling (`segmented.slint` and `sheet.slint` of WP2 and WP3 were mid-edit for a while); the first checks of the WP4 files were run in an isolated copy of HEAD plus the WP4 files, and all were run again in the shared tree at the end.

## 5. Deviations, decisions and things left open

1. **Gallery registration files.** The brief said not to touch shared registration files; the slots WP1 pre-created are edited as WP1's own notes prescribe (a package replaces its `StubPage` line and its `Status::Planned`, adds its demo module and removes its arm in `demo::command`), and nothing else shared changed except: `gallery/ui/state.slint` (`Gallery.pages` is `[SidebarItem]` now, `PageRow` is gone), `gallery/src/pages.rs` (`PageRow` is an alias of the generated `SidebarItem`; the fields are `label` and `badge`), `gallery/src/app.rs` (one type name), `gallery/ui/gallery.slint` (the layout of section 1, the window's preferred width 940, imports), `tests/tests/checks/{icon,stubs}.rs` (above). No change in `crates/nuk-shell/**`, `tests/src/lib.rs`, `tests/tests/slint.rs`, `tests/tests/checks/mod.rs`, `tests/ui/probe.slint`, `p-stubs.slint`.
2. **Card keeps the glass (Q3) and has no accent rim**, so the spec's "flat `surface` fill" is not built; `active` is the leading bar only.
3. **Tabs keep the trailing `@children`** that section 7.1 moves to the app, because TA2 pins it (the Settings button of esp32-procon-bridge).
4. **Tab and sidebar labels** use semibold for the selected state (the SemiBold face WP1 bundled), not Bold; Card and Banner titles use Bold (Headline).
5. **No `RL` check was added** for the ghost capsule and the grip: both are look, and the ghost is a node without an accessible role. RL1 to RL9 pass unchanged.
6. **Gallery nav icons:** the page list has no icons (the rows come from Rust, which cannot hand over the kit's `Icons` images); the Sidebar page shows rows with icons.
7. **The stale tooltip:** a tooltip bubble that is open when its source is destroyed stays on screen (the Drawer's "Close (Esc)" bubble stayed on the next page in the first shots). `shots-hig-wp4.ps1` closes the drawer before leaving it. The bug is in `tooltip.slint` (WP3); the cure is to hide the bubble when its source goes away.
8. **`glass.slint` `GlassEdges.leading`** has the missing `x: 0px` (section 2, Drawer).
9. **`SidebarItem` icon in the gallery list** and `page-title` helper rows are gallery code, not kit code.
10. **Not done on purpose:** Sidebar type-ahead, resizing by drag (width is a token), a Tab trap in the overlay Sidebar (Escape and the scrim close it; the page behind stays reachable by Tab, unlike the Drawer overlay's sentinels), a Windows "Narrator" run (owner check).

## 6. Owner checks added

1. Snap layouts: hover over the maximize button of the v2 bar in a real window (S3's flyout): the pill must show its hover while the flyout is up (`ext-hover`).
2. Narrator on the Sidebar: "Home, list item, selected, 1 of 2" (the row names and the badge as description), and on the toggle: "Toggle Sidebar, button".
3. The sidebar collapse spring on a real screen: does the 5 % overshoot of `docked-width` read as a spring or as a jolt of the page? (`motion.spring: false` in a theme turns it into the plain curve.)
4. Animation effects off: the sidebar, the tabs' thumb and the Card's chevron jump.
5. The overlay at 125 % and 150 % scaling at the 760 px boundary.

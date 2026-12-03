# Phase 3: the core widgets (build spec)

Status: design, December 3, 2026. Nothing here is built. A dev builds Phase 3 from this file, in the work packages of section 11.

Inputs:

- `docs\design\phase-2-skeleton.md` (Â§4 tokens, Â§6 `glue!`, Â§8 `.slint` contracts, Â§10 gallery, Â§12 package style) and `docs\design\phase-2-skeleton-notes.md` (what was built; the test-channel rule).
- `docs\design\liquid-glass.md`: the owner decisions at its top, Â§2 (glass per element), Â§3 (tokens), Â§4 (accessibility).
- `spikes\results\glass\glass-summary.md` and `spikes\slint-glass\ui\glass\surface.slint`, `spikes\slint-glass\themes\*.json` (S-D tuning).
- `<workspace>\native-ui-kit-design\DESIGN.md` Â§1a, Â§1b, Â§3b, Â§4c.
- Built code: `crates\nuk\ui\{tokens,glass,title-bar,chrome}.slint`, `crates\nuk\src\`, `gallery\` (`src\pages.rs`, `src\control.rs`, `ui\gallery.slint`, `ui\state.slint`, `ui\pages\placeholder.slint`, `scripts\common.ps1`, `scripts\run-watched.ps1`), `tests\` (`ui\probe.slint`, `tests\slint.rs`).
- Reference components (read only): Better-Mic `src\components\{Select,Popover,Toast,AddFilter,FilterCard,TitleBar,Meters,NvidiaPrompt,Icon}.tsx` and `styles.css`; esp32-procon-bridge `app\src\components\{Popover,Toast,Tabs,Segmented,SettingsDrawer,Switch,ToggleRow,Slider,PairDialog,Banners,Icon,modal.ts,settings\Row.tsx,useMedia.ts}` and `styles.css`; Better-Cam `src\components\{Popover,Select,Toast,AddFilter,Navigator,ToggleRow,Icon}.tsx`, `src\ui\{useChainDrag,chainDrag}.ts`; WE-Grab `src\components\{Slider,Icon}.tsx`.
- Slint 1.19.1 sources in `%USERPROFILE%\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\` (`i-slint-compiler-1.19.1`, `i-slint-core-1.19.1`, `i-slint-common-1.19.1`, `i-slint-backend-winit-1.19.1`, `i-slint-backend-testing-1.19.1`, `i-slint-renderer-femtovg-1.19.1`).

Claim marks, as in Phase 2:

- **[V]**: checked in the named local source on 2026-12-03 (paths are relative to the crate folder).
- **[U]**: unverified. The work package that first depends on it confirms it and records the outcome in its notes file.
- **[P]**: a placeholder value chosen here; it needs the owner's or the Phase 4 editor's sign-off.

---

## 0. Decisions applied (not reopened)

| Decision | Effect here |
|---|---|
| Slint `=1.19.1`, femtovg-wgpu only | Every rendering claim is about femtovg-wgpu. No Skia fallbacks. |
| Liquid Dark (default) and Liquid Light only | Every gallery page is shot in both, through compare mode. |
| 14 px corners, capsule buttons, Mica, text readable over any backdrop | `radius.surface` for surfaces, `height / 2` for controls when `radius.pill`; the legibility defaults of liquid-glass Â§4.1 stay. |
| Refraction only through a later `nuk-glass` | `Material.clear` resolves to `regular` in Phase 3. No wgpu code. |
| Rust logic lives in the app or in small kit helpers | Three helpers: `nuk::toast::ToastQueue`, `nuk::focus::FocusReturn`, `nuk::reorder::move_in`. Widgets expose tokens, `in` properties and callbacks. |
| One SVG per icon, by name; no sprite sheet, no icon font; the kit embeds JetBrains Mono Nerd Font as its UI font (owner decision 2026-12-03, Phase 4 WP1b) | Section 4.7. |
| Slint lacks the menu, menu-item and dialog roles | Nearest roles plus labels; gaps in section 7.2. |
| Test scripts use `--control stdin` in `--quiet` mode, never UI Automation | Accessibility Insights and Narrator are owner-run manual steps (section 9.4). |

---

## 1. Recommendation (what Phase 3 builds)

1. **19 widgets in 19 family files** under `crates/nuk/ui/`, plus 6 shared files (`glass`, `focus`, `root`, `icon`, `scroll`, `popup`). Each file imports only `tokens.slint` and the shared files it uses. No barrel file.
2. **Popup model: Slint's `PopupWindow`** for Popover, Select, Menu and Dialog. On the winit backend in 1.19.1 a `PopupWindow` is drawn **inside** the main window, so the glass blur sees the window content, and Slint already gives clamping to the window, outside-click and Escape closing, a Tab cycle that stays inside, and focus return to the opener (section 4.5). The kit adds placement under the anchor, the cap to the room below, and closing on resize. **The Drawer is the one exception:** it is a layout element when docked and an in-window modal layer when the window is narrow, because one `@children` cannot move between a layout slot and a popup.
3. **Icons: the owner's own 16 px stroke glyphs** (the same 38 paths the four apps draw today) as one SVG file each, tinted with `Image.colorize`, named through an `Icons` global. New icons come from **Lucide (ISC)**, redrawn on the 16 px grid. Only the icons an app references are embedded (verified by test I1).
4. **`GlassSurface` v1** = the S-D build: blur first, tint, an **outside-only shadow** (the fix for the shadow showing through translucent glass), zero-mean noise on blurred levels, the R3 `inner-shadow` rim with a band of at least 3 physical px, a 1 px outer hairline and the conic specular ring. The interface grows only by intent flags (`tone`, `lit`, `raised`, `selected`, `edges`). The S-D token values go into both theme files.
5. **Tests:** headless probe checks per family on Slint's testing backend (properties, callbacks, keyboard through `Window::dispatch_event`, accessibility through the element search API, timers through mock time); gallery screenshots of every page and demo state in both themes through the control channel under `fg-watch`; Narrator and Accessibility Insights FastPass by the owner.
6. **Six work packages in three waves:** WP1 foundation (shared parts, `GlassSurface` v1, Icon, Button, Popover, all scaffolding with pre-created slots) â†’ WP2 controls âˆ¥ WP3 overlays âˆ¥ WP4 feedback âˆ¥ WP5 navigation and lists â†’ WP6 integration and acceptance.

---

## 2. Requirements and constraints found

| # | Requirement | Source |
|---|---|---|
| R1 | Every widget is keyboard-operable, shows a visible focus ring and has an accessible name. Checked with Accessibility Insights and Narrator (owner, manual). | Brief |
| R2 | Every widget matches the reference behaviour (keys, timers, roles). Deviations are listed per widget and as owner questions. | Brief; DESIGN Â§1a/Â§1b |
| R3 | The gallery shows every widget, in every state, in both themes. | Brief |
| R4 | Load only what you use: one `.slint` file per family, imported per file; heavy children behind `if` or popups; unused icons not embedded. | DESIGN Â§3b |
| R5 | Only `glass.slint` reads `Theme.t.glass.*`; `GlassSurface` carries intent only; lens and quality stay Rust-only. | Phase 2 Â§8.3 |
| R6 | UI-thread time added by glass â‰¤ 1 ms (p95) on a typical screen; each regular surface costs about 0.09â€“0.12 ms. | Brief; S-D G9 |
| R7 | No foreground or cursor-clip change during any scripted run. | Phase 2 notes |
| R8 | Builds pass with `-D warnings`, `cargo test --workspace` and clippy. | Brief |
| R9 | Kit strings are translatable (`@tr`). | DESIGN Â§4c (extension), this spec |
| C1 | Widgets expose tokens, `in` properties and callbacks only; Rust logic is in the app or in a small kit helper. | Decisions |
| C2 | Slint has no named slots in stable 1.19.1: one `@children` per component, not inside `if` or `for`. | Section 3, S12 |

---

## 3. Slint 1.19.1 facts this spec depends on

| # | Fact | Mark |
|---|---|---|
| S1 | The winit backend does not implement `create_child_window_adapter`, so every `PopupWindow` is a `ChildWindow` drawn inside the parent window. | [V] `i-slint-core-1.19.1/window.rs:2330-2352` (child window when the adapters are equal), no `create_child_window_adapter` anywhere in `i-slint-backend-winit-1.19.1` |
| S2 | A child-window popup is clamped into the window and re-placed when the properties its position and size read change. | [V] `window.rs:2335-2342`, `window/popup.rs:19-42`, `window.rs:1857-1947` |
| S3 | Showing a popup takes the focus out of the parent and stores it; closing restores it (reason `popup-activation`). | [V] `window.rs:2371-2377, 2449-2451` |
| S4 | `close-policy`: `close-on-click-outside` closes on a press outside and on Escape; `no-auto-close` does neither. Escape reaches the policy only if no element accepted it. | [V] `window.rs:1077-1086, 1495-1514`; `i-slint-common-1.19.1/enums.rs:633-642` |
| S5 | While a non-menu popup is open, a pointer event outside it reaches nothing (it is not passed to the window below). Wheel events too. | [V] `window.rs:1103-1126` |
| S6 | Key events bubble from the focused item up to the popup root and stop there. | [V] `window.rs:1436-1472` (`StopAtPopups`) |
| S7 | Tab and Shift+Tab cycle inside the active popup's item tree. | [V] `item_tree.rs:986-1031`, `window.rs:1757-1799` |
| S8 | Showing a popup closes the other popups of the same parent item; a popup can open from inside a popup. | [V] `window.rs:2280-2291, 2306-2320` |
| S9 | A window resize does not close popups. | [V] `i-slint-core-1.19.1/api.rs:752-759` |
| S10 | A popup's content exists only while it is open; `is-open` can be read from outside; elements inside cannot be read from outside. | [V] `i-slint-compiler-1.19.1/builtin_elements.rs:3511-3560` |
| S11 | Child-window popups are in the AccessKit tree, as children of the nearest accessible parent. | [V] `i-slint-backend-winit-1.19.1/accesskit.rs:643-669` |
| S12 | `@children` may appear once per component and not inside `if`, `for` or `match`; inside a plain sub-element (such as a `PopupWindow`) it is accepted. Named slots exist but are experimental. | [V] `object_tree/typed_slots.rs:363-389, 402-410, 521-534`, `object_tree.rs:728, 1757-1814`. `@children` inside a `PopupWindow` compiling and rendering: [U], WP1 step 1 |
| S13 | `FocusScope` has `capture-key-pressed`, bubbling `key-pressed`, `focus-gained(reason)`, `focus-lost(reason)`, `focus-on-click`, `focus-on-tab-navigation`, `enabled`, `focus()`, `clear-focus()`. `FocusReason` is `programmatic`, `tab-navigation`, `pointer-click`, `popup-activation`, `window-activation`. | [V] `builtin_elements.rs:1493-1587`; `enums.rs:167-180` |
| S14 | `KeyBinding { keys: @keys(Control + Z); activated => â€¦ }` inside a `FocusScope` reacts to a matching key event that reaches the scope. | [V] `builtin_elements.rs:1475-1491, 1553-1557` |
| S15 | Tab and Shift+Tab move the focus only after no element accepted the key. | [V] `window.rs:1474-1494` |
| S16 | Accessible roles: no `menu`, `menu-item`, `dialog`, `alert`, `status`, `option`, `listbox`. There are `combobox`, `list` (â†’ ListBox), `list-item` (â†’ ListBoxOption), `switch`, `slider`, `tab`, `tab-list`, `tab-panel`, `radio-group`, `radio-button`, `groupbox`, `progress-indicator`, `text-input`, `window-title-bar` and the landmarks. | [V] `enums.rs:467-535`; `accesskit.rs:697-750` |
| S17 | Accessible properties: `checkable`, `checked`, `description`, `enabled`, `expandable`, `expanded`, `id`, `label`, `value`, `value-minimum/maximum/step`, `placeholder-text`, `item-selectable/selected/index/count`, `read-only`, `orientation`, `live-region`; actions `default`, `increment`, `decrement`, `set-value`, `expand`. | [V] `i-slint-compiler-1.19.1/typeregister.rs:365-390, 439-449` |
| S18 | AccessKit adds the Focus action only for button, checkbox, combobox, list-box option, slider, spin button, tab and text roles (not switch, radio). Position-in-set and live regions apply to any role. | [V] `accesskit.rs:823-839, 894-924` |
| S19 | Testing backend: `ElementQuery` by label, role, id; `ElementHandle` reads every accessible property, invokes default/increment/decrement/expand actions, sets the accessible value, `mock_single_click`, `mock_drag`, `scroll`. `mock_elapsed_time` advances animations, fires timers and runs change handlers. `set_motion_preference` exists. | [V] `i-slint-backend-testing-1.19.1/search_api.rs:239-317, 634-1011, 1064-1180`; `testing_backend.rs:44-57`; `lib.rs:83-103` |
| S20 | Keys reach a window through the public `Window::dispatch_event(WindowEvent::KeyPressed { text })` / `KeyReleased`; modifiers are tracked from the modifier keys' own events. | [V] `api.rs:724-747`; `window.rs:1389-1394` |
| S21 | The winit backend reads `SPI_GETCLIENTAREAANIMATION`; with animations off, Slint animations jump to their end. | [V] `i-slint-backend-winit-1.19.1/windows_settings.rs:19-32`, `lib.rs:930`; `i-slint-backend-testing-1.19.1/lib.rs:97-99` |
| S22 | Elements: `Timer`, `Tooltip`, `Image.colorize`, `inner-shadow-*`, `DragArea`/`DropArea` (not used: opaque data transfer). | [V] `builtin_elements.rs:3722-3775, 3587-3616, 830, 686-706, 1883-1968` |
| S23 | femtovg returns early from a backdrop blur with Ïƒ â‰¤ 0; an `Opacity` over a `BackdropBlur` is drawn correctly (popover fades keep their blur). | [V] `i-slint-renderer-femtovg-1.19.1/itemrenderer.rs:1374, 1338-1347` |
| S24 | Units and colour functions: `phx`; `mix`, `with-alpha`, `transparentize`, `brighter`, `darker`. | [V] `expression_types.rs:87`; `lookup.rs:1413-1417` |
| S25 | Unreferenced, non-public properties are removed before images are embedded. So an `@image-url` in an unused property of a non-exported global is not embedded. | [V] pass order `passes.rs:318, 357`; `remove_unused_properties.rs:10-55`. That globals take this path: [U], test I1 |

---

## 4. Shared parts

### 4.1 File map and import rules

```
crates/nuk/ui/
  tokens.slint        (Phase 2; 3 new colour tokens, S-D values)            WP1
  glass.slint         GlassSurface v1, GlassScrim, Material, GlassTone, GlassEdges   WP1
  glass/noise.png     64Ã—64 zero-mean dither tile                            WP1
  focus.slint         FocusRing, Focusable, KitFocus                         WP1
  root.slint          KitRoot, KitWindow, KitToast                           WP1
  icon.slint          Icons, Icon                                            WP1
  icons/*.svg         one file per icon; icons/NOTICE.md                     WP1
  scroll.slint        ScrollArea                                             WP1
  popup.slint         Popover, PopoverAlign, PopupPanel                      WP1
  tooltip.slint       KitTooltip, TooltipMath, TooltipBubble, TooltipLayer, TooltipSource   review gap R4
  button.slint        Button, ButtonSkin, ButtonKind, ButtonSize             WP1
  switch.slint        Switch, SwitchSkin, ToggleRow                          WP2
  slider.slint        Slider, SliderSkin                                     WP2
  meter.slint         Meter, MeterScale, MeterTick, ProgressBar              WP2
  text-field.slint    TextField, TextFieldSkin                               WP2
  segmented.slint     Segmented, SegmentItem, SegmentedSkin                  WP2
  select.slint        Select, SelectOption, SelectSkin                       WP3
  menu.slint          Menu, MenuEntry, MenuEntryKind, MenuRowSkin            WP3
  dialog.slint        Dialog, DialogFocus                                    WP3
  drawer.slint        Drawer, DrawerMode                                     WP3
  toast.slint         Toast                                                  WP4
  banner.slint        Banner, BannerTone                                     WP4
  card.slint          Card, CardAction, CardHeaderSkin                       WP4
  tabs.slint          Tabs, TabItem, TabPanel, TabSkin                       WP5
  reorder.slint       ReorderList, ReorderRow, ReorderState, ReorderMode, ReorderMath   WP5
  title-bar.slint     (Phase 2) v1 look and role                             WP5
  chrome.slint        (Phase 2, unchanged)
```

Rules:

- A family file imports `tokens.slint` and only the shared files it uses (for example `select.slint` imports `focus.slint`, `icon.slint`, `popup.slint`, `scroll.slint`). A family never imports another family, except `switch.slint` (ToggleRow uses Switch, same file) and the use of `Button` from `button.slint` (shared, WP1).
- No kit file imports `std-widgets.slint`.
- The app's main `.slint` file exports what Rust must reach: `Theme`, `KitTokens` (always), `KitFocus` (with `focus_glue!`), `KitToast` (with `toast_glue!`), `WindowChrome` (with `chrome_glue!`).

### 4.2 Tokens and resolver changes

**S-D tuning into the theme files** (`crates/nuk/themes/liquid-{dark,light}.json`, and the `tokens.slint` default literal regenerated with the Phase 2 Â§11.3 helper):

| Path | Dark | Light | Source |
|---|---|---|---|
| `glass.rim.mid` | `#ffffff1f` (was `14`) | `#1b2b4a1f` | S-D |
| `glass.rim.inner` / `end` | unchanged | `#1b2b4a38` / `#1b2b4a00` (a dark rim; white cannot lead on light glass) | S-D issue 5 |
| `glass.specular.intensity` | 0.35 | **0.8** | S-D |
| `glass.levels.thick.specular.intensity` | 0.25 | 0.56 | S-D per-level multipliers (dark 0.7, light 0.7), baked in as level overrides (no schema change) |
| `glass.levels.lite.specular.intensity` | 0.14 | 0.24 | multipliers 0.4 / 0.3 |
| `glass.levels.clear.specular.intensity` | 0.49 | 0.8 | multipliers 1.4 / 1.0 |
| `glass.levels.solid.specular.intensity` | 0 | 0 | |

`glass.lens.fringe` (S-D: â‰¥ 0.45) is Rust-only and unused until `nuk-glass`; it is not changed in Phase 3.

**New colour tokens** (file form, render form, `LEAVES`, `schema.json`, both themes; parity tests P1/P2 cover them):

| Token | Use | Dark | Light |
|---|---|---|---|
| `track` | switch off-track, slider and meter track | `#ffffff1f` [P] | `#0000001f` [P] |
| `field` | text-field and select-trigger interior (opaque enough for text, liquid-glass Â§2 "stays opaque") | `#0000004d` [P] | `#ffffffb3` [P] |
| `on-danger` | text on a danger fill | `#1a0306` [P] (6.2:1 on `#ff5c6c`, computed WCAG) | `#ffffff` [P] (5.0:1 on `#d32f3f`; `on-accent` would give 3.7:1) |
| `thumb` | the fill of the raised segmented thumb, over the `track` fill (review gap R1: a lite tint alone is white on white in Liquid Light) | `#ffffff29` [P] | `#ffffffe6` [P] |

**Resolver (`crates/nuk/src/theme/resolve.rs`): the Phase 3 effect of `SystemOverrides` and a quality ceiling.** Phase 2 stored the overrides without effect. Phase 3 adds:

```rust
impl ThemeStore {
    /// App or user ceiling; the effective quality is min(theme glass.quality, this, system override). Re-applies at once.
    pub fn set_glass_quality(&self, q: GlassQuality);
}
```

| Effective quality | Effect on the render form (every level) |
|---|---|
| `full` | as the theme says (`clear` â†’ `regular` values, because Phase 3 has no lens) |
| `reduced` | `blur` 0, tint alpha raised to max(Î±, 0.92), `noise` 0 |
| `off` (also `SystemOverrides.transparency == false`) | every level takes `levels.solid` (tint, blur 0, sheen 0), `specular.intensity` 0, `rim.width` 1, `noise` 0; `Resolved.backdrop = None` |
| `SystemOverrides.animations == false` | `motion.*` = 0 (Slint also jumps its own animations, S21) |
| `SystemOverrides.high_contrast` | stored, no effect yet (Phase 4 / `nuk-shell` `system-appearance`) |

The legibility floor stays Phase 4: the shipped tints already meet it (liquid-glass Â§4.1).

### 4.3 `GlassSurface` v1 (`glass.slint`, WP1)

Interface (intent only; rule 8.3.2 of Phase 2 still holds):

```slint
export enum Material { regular, thick, lite, clear, solid, auto }   // unchanged; auto and clear â†’ regular in Phase 3
export enum GlassTone { neutral, accent, danger }
export enum GlassEdges { all, bottom }

export component GlassSurface inherits Rectangle {
    in property <Material> material: Material.regular;
    in property <length> radius: Theme.t.radius.surface;
    in property <bool> elevated: true;          // drop shadow (outside only)
    in property <GlassTone> tone: GlassTone.neutral;   // accent / danger: the fill takes that colour at alpha 0.9 (primary, danger buttons)
    in property <bool> lit: true;               // rim, hairline and specular drawn (a default button at rest: false)
    in property <bool> raised: false;           // specular Ã—2 (max 1) and sheen Ã—1.5 (segmented thumb, primary button)
    in property <bool> selected: false;         // the rim takes the accent (the active card)
    in property <GlassEdges> edges: GlassEdges.all;    // title bar: a bottom edge only
    @children
}
/// The dim layer behind a modal (Dialog, overlay Drawer). In glass.slint because only this file reads Theme.t.glass.*.
export component GlassScrim inherits Rectangle { background: Theme.t.glass.scrim; }
```

Layers, in drawing order (one Slint element each unless stated):

| # | Layer | Content | When |
|---|---|---|---|
| 1 | Base | `backdrop-blur: lv.blur` (first, so it reads the clean backdrop), `background: tone-fill or lv.tint`, `border-radius`. No `drop-shadow-*` here (that is what showed through). | always |
| 2 | **Outside shadow** | Four clip strips around the bounding box (top, bottom, left, right, each `clip: true`, each extending `E = shadow.blur + abs(offset-y) + spread` outward and stopping exactly at the box edge), each holding one opaque caster rounded rectangle with the level's `drop-shadow-*`. The caster's fill lies inside the box, which no strip covers, so only the shadow outside the box is drawn. A strip's caster is cut to `2E` deep (the far part of the shape adds nothing to the shadow within `E`). The four corner notches (inside the box, outside the rounded corner, at most 0.29 Ã— radius deep) get one `Path` with the four notch shapes filled with `shadow.color` at 30 % alpha. Drawn **after** the base, so the blur never reads the shadow. | `elevated` and tint alpha < 0.85 (regular, clear) |
| 2b | Plain shadow | The level's `drop-shadow-*` on the base (the old build). The shadow-through is â‰¤ 5 LSB at alpha â‰¥ 0.85 [computed from S-D issue 2: 17 LSB at Î± 0.78 scales with 1 âˆ’ Î±]. | `elevated` and tint alpha â‰¥ 0.85 (thick, solid) |
| 3 | Noise | `clip: true` rounded rectangle with a tiled `@image-url("glass/noise.png")` at `opacity: Theme.t.glass.noise`. The tile is zero-mean (white and black texels, alpha = \|v\|), so it adds no tint shift. | blurred levels (regular, thick, clear) and `noise > 0` |
| 4 | Rim + sheen | One rounded rectangle: `background: @linear-gradient(180deg, white Î± sheenâ€² 0%, white Î± 0 45%)`; `inner-shadow-color: selected ? Theme.t.accent.with-alpha(0.45) [P] : lv.rim.inner`; `inner-shadow-blur: max(lv.rim.width * 2.5, 3phx)` (the S-D band floor of 3 physical px); offsets 0. With `edges: bottom`: a `3phx` strip at the bottom with a vertical gradient from transparent to `lv.rim.inner` instead. | `lit` |
| 5 | Outer hairline | 1 px border of `lv.rim.outer` on a rectangle 1 px larger on every side. | `lit`, `edges: all`, not `lite` |
| 6 | Specular | Ring of `max(lv.rim.width, 1px)`, `border-color: @conic-gradient(from angle âˆ’ spread, â€¦)` exactly as the spike (`surface.slint:120-132`), intensity Ã— (raised ? 2 : 1), capped at 1. | `lit`, `edges: all`, intensity > 0 |
| 7 | Content | `@children` | |

Primitive count (drives the UI-thread cost; S-D: about 10 primitives = 0.094 ms):

| Use | Layers | Elements | Target UI-thread cost [U, measured by WP1] |
|---|---|---|---|
| regular, elevated (Popover, Menu, Select list, Toast) | 1, 2, 3, 4, 5, 6 | 16 | â‰¤ 0.15 ms |
| thick, elevated (Dialog, overlay Drawer) | 1, 2b, 3, 4, 5, 6 | 7 | â‰¤ 0.12 ms |
| lite, lit (Card, docked Drawer, Segmented, title bar) | 1, 4, 6 | 3 | â‰¤ 0.03 ms |
| lite, unlit (Button at rest) | 1 | 1 | â‰¤ 0.01 ms |

Rules (code review plus the WP1 grep): widgets put content **inside** `GlassSurface` and draw only **fills** on top (hover `fill-hover`, pressed `fill-pressed`, selection `accent-soft`), never rims, tints, blur or shadows; at most 3 blurred surfaces are visible at once (liquid-glass Â§5). A later backend (the Slint fork, `nuk-glass`) replaces the body of `glass.slint` behind the same interface; the five flags are intent and map to any backend.

**WP1 measures** on the gallery glass page (section 8.4, `stats` and `profile` commands), both themes, 100 % scale:

| Check | Pass |
|---|---|
| Shadow-through gone | The interior of a regular elevated tile over the white patch equals `Î±Â·tint + (1âˆ’Î±)Â·white` (sRGB) within Â±3 LSB per channel (S-D measured +17 / +9 LSB before). |
| Shadow still there | 12 px below the bottom edge over the white patch, the backdrop is â‰¥ 10 LSB darker (dark theme) / â‰¥ 5 LSB (light) than 60 px below. |
| No light corner wedge | Along the outward 45Â° line at each corner, no sample is brighter than both neighbours by > 6 LSB. |
| Rim gradient | Over the grey patch, across the left edge: â‰¥ 3 inward samples fall monotonically, no step > 60 % of the total, total 6â€“40 LSB (S-D G1). |
| Blur first | Stripe variance under a regular tile drops â‰¥ 90 % vs a `blur 0` tile (94 % expected with noise on, S-D issue 3). |
| Cost | `perf` A/B (glass `full` vs `off`) on the glass page states `perf-regular-6` and `perf-lite-20`: per-surface slope within the targets above. If the outside shadow alone adds > 0.05 ms per surface, record it and ask the orchestrator (owner question 6). |

### 4.4 Focus ring, focus-visible, focus return (`focus.slint`, `nuk::focus`, WP1)

```slint
export component FocusRing inherits Rectangle {          // drawn by a widget around (or inside) its own shape
    in property <bool> show;
    in property <length> shape-radius;                    // radius of the shape it surrounds
    in property <bool> inset: false;                      // inside the shape: list rows, segments, tabs
    // outside: x/y = -(offset + width), size + 2Â·(offset + width), radius = shape-radius + offset + width
    // inset:  x/y = +1px, size âˆ’ 2px, radius = max(shape-radius âˆ’ 1px, 0)
    border-width: Theme.t.focus-ring.width;  border-color: Theme.t.focus;  background: transparent;
    visible: root.show;                                   // instant, no animation
}

/// FocusScope plus the focus-visible rule; every focusable kit part is one.
export component Focusable inherits FocusScope {
    in property <string> focus-id;                        // KitFocus requests by this id
    out property <bool> focus-visible;                    // has-focus and the focus did not come from a pointer click
    // focus-gained(r): focus-visible = r != FocusReason.pointer-click
    // capture-key-pressed: any key while focused sets focus-visible = true, then reject (keyboard use shows the ring)
    // focus-lost: focus-visible = false
    // changed of KitFocus.seq: if KitFocus.target == focus-id and enabled â†’ self.focus(); if it has the focus now: KitFocus.ack(focus-id)
}

export global KitFocus {
    in-out property <string> target;  in-out property <int> seq;
    in-out property <bool> text-editing;                  // true while editors > 0: a text field has the focus (Ctrl+Z belongs to it then)
    out property <int> editors;                           // how many text fields have the focus; TextField calls begin-edit() / end-edit()
    in-out property <string> last-acked;                  // in-out: focus_glue! clears it before a request, so an answer is fresh
    public function request(id: string) { root.target = id; root.seq += 1; }
    public function ack(id: string) { root.last-acked = id; root.acked(id); }
    callback acked(string);                               // Rust (FocusReturn) listens
}
```

- **Ring:** 2 px `Theme.t.focus`, 2 px outside the shape (`focus-ring.width`, `focus-ring.offset`), following its radius (a capsule stays a capsule). Inside popups and lists the ring is **inset**, so a popup's clip never cuts it. Contrast: dark `#2ee6d6` and light `#0b7f75` meet 3:1 against both backgrounds [computed in Phase 2 Â§4.2]. Containers keep â‰¥ 4 px padding (`space.xs`) so a parent clip does not cut an outside ring; `ScrollArea` content has that padding.
- **Focus-visible rule** = the browsers' `:focus-visible`: ring for Tab, programmatic, popup-return and window-activation focus; none for a pointer click until the next key press.
- **Where the accessible properties go:** on the `Focusable` itself (the focus item), so Narrator reads the role and name of what has focus.
- **`text-editing` is a counter** (`editors`), not a flag written by each field: two fields that lose and gain the focus in one turn give the right answer in either order. Every text field counts, read-only ones too (Ctrl+Z belongs to the focused field, TO5).
- **Acks:** a widget answers a `KitFocus` request (`ack`) only when it is enabled and has the focus after `focus()`. (Slint 1.19.1 hands the focus to a `visible: false` widget as well, so a hidden opener still answers.) `Drawer` checks `last-acked` 16 ms after its `initial-focus-id` request and falls back to its close button.
- **`forward-focus`** on every widget root points at its `Focusable`, so `widget.focus()` works. Where the focus item is one of several repeated elements (`Segmented`, `Tabs`) the root forwards to a small entry `FocusScope` (not a Tab stop) whose `focus-gained` hands the focus to the Tab-stop segment or tab; `Segmented.focus-id` and `Tabs.focus-id` name that Tab stop (the checked segment, the current tab; the first when none is).

**Focus return.** `PopupWindow` already returns the focus to the opener (S3). The kit helper covers the rest: the docked Drawer, a Dialog opened from the tray (no opener), and an opener that disappeared.

```rust
// crates/nuk/src/focus.rs
pub struct FocusReturn { /* Rc<RefCell<Vec<String>>>, Box<dyn FocusTargetDyn> */ }
impl FocusReturn {
    /// Thin generic: boxes a weak handle of the window.
    pub fn attach<T: FocusTarget + slint::ComponentHandle + 'static>(ui: &T) -> FocusReturn;
    pub fn push(&self, opener: &str);                  // "" = opened from outside the window
    /// Requests the opener; if no widget acked it within 16 ms (one timer turn after the change handlers ran),
    /// requests the fallbacks in order. Returns at once.
    pub fn pop(&self, fallbacks: &[&str]);
    pub fn request(&self, id: &str);
}
pub trait FocusTarget { fn request_focus(&self, id: &str); fn last_acked(&self) -> String; }
/// In the module of the generated code; the main .slint file exports KitFocus.
#[macro_export] macro_rules! focus_glue { ($ui:ident) => { impl $crate::focus::FocusTarget for $ui { /* KitFocus.request / get_last_acked */ } }; }
```

Deviation from Phase 2 Â§6.2 ("Phase 3 adds arms to `glue!`"): separate macros `focus_glue!` and `toast_glue!` (like `nuk_shell::chrome_glue!`), because arms would multiply with every combination of options. `glue!` is unchanged.

### 4.5 Popup and anchor model (`popup.slint`, `root.slint`, WP1)

**Choice: Slint `PopupWindow`, not an in-window overlay of the kit's own.** Why:

| Need | `PopupWindow` on winit 1.19.1 | Own overlay (`if open: Rectangle` last in the tree) |
|---|---|---|
| Drawn above everything, not clipped by a parent's `clip` or a `Flickable` | yes (own item tree, S1) | only if the app places it at the window root; a widget cannot place itself there |
| Glass blur sees the window content | yes, it is inside the window (S1) | yes |
| Clamped to the window | yes (S2) | kit code |
| Outside click and Escape close | yes (S4) | kit code, and every app must forward key events |
| Tab stays inside, keys do not leak | yes (S6, S7) | not possible: Slint has no API to enumerate or step focusables |
| Focus back to the opener | yes (S3) | Rust helper |
| In the accessibility tree | yes (S11) | yes |
| Cost | content built at open (S10): free while closed | always instantiated, or `if` |

What `PopupWindow` does differently from the reference, and the kit's answer:

| Reference behaviour | 1.19.1 | Kit |
|---|---|---|
| Positioned under the anchor, 6 px gap; `left` = anchor left, or right-aligned; `min-width` = anchor width (`matchWidth`); flip up when there is more room above (BC, SC) | popup `x`/`y` are relative to the element that declares it | `Popover` computes x, y and max-height from its own size, `absolute-position` and `KitWindow` (below) |
| `max-height = max(120, window.height âˆ’ anchor.bottom âˆ’ 14)` | no window size in components | `KitWindow.height`, fed by `KitRoot` |
| Closes on resize | not closed (S9) | `changed` of `KitWindow.width/height` â†’ close |
| Closes on scroll of the page | wheel outside a popup reaches nothing (S5), so the page cannot scroll under it | `changed` of the anchor's `absolute-position` â†’ close (layout moves) |
| A press outside closes the popup **and** reaches the control under the pointer | the press only closes (S5) | **deviation**, owner question 2 |
| Focus stays on the Select trigger while the list is open (`aria-activedescendant`) | focus leaves the trigger at show (S3) | the active option takes real focus (Narrator reads it); see Select |

```slint
// root.slint
export global KitWindow { in-out property <length> width; in-out property <length> height; }
export global KitToast { /* section 5.9 */ }
/// The app's window content goes inside. Fills the window, feeds KitWindow, owns Ctrl+Z â†’ Undo, draws the tooltip
/// bubble last (`TooltipLayer`, tooltip.slint) and takes it down on Escape.
export component KitRoot inherits FocusScope {
    focus-on-tab-navigation: false;        // never a Tab stop; a click on empty space still takes the focus from a control
    width: 100%; height: 100%;
    init => { KitWindow.width = self.width; KitWindow.height = self.height; }
    changed width => { KitWindow.width = self.width; }
    changed height => { KitWindow.height = self.height; }
    KeyBinding { keys: @keys(Control + Z); enabled: KitToast.can-undo && !KitFocus.text-editing; activated => { KitToast.undo(); } }
    @children
}
```

Whether a `FocusScope` with a `KeyBinding` child also takes ordinary children is [U] (`builtin_elements.rs:1584-1586` lists `children: KeyBinding`); if not, `KitRoot` becomes a `Rectangle` holding the `FocusScope` and the `KeyBinding`.

```slint
// popup.slint
export enum PopoverAlign { start, end }
export component Popover {                     // fills its parent: the anchor box (see the pattern below)
    in property <PopoverAlign> align: start;
    in property <bool> match-width: false;     // panel at least as wide as the anchor
    in property <bool> flip: false;            // open upward when there is more room above
    in property <length> min-panel-width: 280px;      // Better-Mic .pop-menu
    in property <length> panel-padding: 4px;
    in property <string> label;                // accessible name of the panel
    in property <Material> material: Material.auto;   // â†’ regular
    out property <bool> open;                  // popup is-open
    out property <length> room;                // the max-height the panel got
    callback opened();  callback closed();
    public function show();  public function close();  public function toggle();
    @children                                  // the panel content
}
```

Placement (logical px; `A` = the Popover's own rectangle in window coordinates = the anchor):

- below = `KitWindow.height âˆ’ (A.y + A.height) âˆ’ 14px`; above = `A.y âˆ’ 14px`; `up = flip && above > below`.
- `y = up ? âˆ’(panel height + 6px) : A.height + 6px`; `max-height = max(120px, up ? above : below)`.
- `align: start` â†’ `x = 0`; `align: end` â†’ `x = A.width âˆ’ panel width`.
- panel width = max(min-panel-width, match-width ? A.width : 0), at most `KitWindow.width âˆ’ 16px`.
- The panel is `PopupWindow { close-policy: close-on-click-outside; â€¦ }` containing `PopupPanel` = `GlassSurface { material: regular; elevated: true }` + `ScrollArea` capped to `max-height` + a root `Focusable { focus-on-tab-navigation: false; accessible-role: groupbox; accessible-label: label }` that takes the focus at open (so Escape and Tab work at once; Tab then goes to the first control inside, S7).
- Open/close motion: opacity 0 â†’ 1 and y offset 4 px â†’ 0 over `motion.fast`, ease-out (S23 keeps the blur under the fade). Close is instant.

Pattern in an app (the anchor and the popover share a box):

```slint
Rectangle {                                   // the anchor box
    settings := Button { text: @tr("Settings"); toggle: true; checked: pop.open; clicked => { pop.toggle(); } }
    pop := Popover { align: PopoverAlign.end; label: @tr("Settings");
        VerticalLayout { ToggleRow { â€¦ } ToggleRow { â€¦ } } }
}
```

### 4.6 Modal layers: Dialog and Drawer

| | Dialog | Drawer, overlay mode | Drawer, docked mode |
|---|---|---|---|
| Built on | `PopupWindow`, `close-policy: no-auto-close`, sized to the `Dialog` element (the app gives it the content area, usually the window under the title bar) | an in-window layer: the `Drawer` element fills the app's "stage" (the area it may cover) and draws a `GlassScrim` plus the panel | a layout element of `reserved-width` |
| Rest of the window inert to the pointer | yes (S5): also the title bar and its caption buttons (deviation, owner question 3) | the scrim's `TouchArea` covers the stage; the title bar stays usable (as SC) | not modal |
| Tab trap | yes (S7) | **sentinels**: an invisible `Focusable` before the header close button and one after the footer Done button. When the end sentinel gains focus by `tab-navigation`, a `changed` handler focuses the close button; the start sentinel focuses the Done button. Both targets are kit-owned, so the kit knows them. [U: the focus hop from a `changed` handler; tested DR4] | none |
| Escape | the panel `Focusable` (`key-pressed`, bubbling, S6) â†’ closes the dialog, then `cancelled()`, unless `busy` (5.12) | the drawer root `Focusable` â†’ close; an inner widget that uses Escape (a `TextField` with text, an open `Select`) takes it first | same |
| Focus in | `initial-focus` (Cancel by default, as SC PairDialog) | `initial-focus-id` via `KitFocus`, else the close button | same |
| Focus back | automatic (S3); opened from the tray â†’ the app calls `FocusReturn::pop(&[fallback])` | `opener-focus-id` via `KitFocus` | same |
| Screen reader | the window behind stays in the UIA tree (no `aria-modal`, gap) | same | landmark `complementary` |

### 4.7 Icons (`icon.slint`, `icons/*.svg`, WP1)

**Source and licence.** v0.1 ships the owner's own glyphs: the 16Ã—16 stroke paths the four apps already draw (`Icon.tsx` of Better-Mic, Better-Cam, esp32-procon-bridge and WE-Grab), so the kit matches the reference pixel for pixel. They are the owner's work and ship under the kit's MIT OR Apache-2.0. **New icons come from Lucide (ISC)**, redrawn on the same 16 px grid with stroke 1.5 and round caps; each such file keeps an SPDX comment, and `icons/NOTICE.md` carries the ISC notice. Lucide is chosen over Fluent (MIT) because its outline style with round caps and joins is the style of the existing glyphs; Fluent's 20/24 px regular/filled system is a different look.

**Set (38).** Union of the four apps: `chevron`, `check`, `close`, `plus`, `trash`, `up`, `down`, `undo`, `reset`, `grip`, `more`, `play`, `stop`, `pause`, `camera`, `sliders` (= SC `settings`), `monitor` (= BC `output`), `compare`, `eyedropper`, `crop`, `chevrons-left`, `chevrons-right`, `dock`, `folder`, `record`, `info`, `warn`, `search`, `live`, `latency`, `firmware`, `log`, `gamepad`, `console`, `link`, `touch`, `plug`, `app`. Where two apps draw the same name differently (`reset`: BM/BC/WG vs SC), the majority path wins and the other becomes `reset-alt`.

**File format.** `icons/<name>.svg`: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><!--nuk-icon:<name>--><path d="â€¦"/></svg>`. `grip` and `more` use stroke-width 2 (as the apps). The comment is the marker test I1 searches for.

```slint
export global Icons {                        // one property per icon; names are the API
    out property <image> check: @image-url("icons/check.svg");
    out property <image> chevron: @image-url("icons/chevron.svg");
    // â€¦ 38 lines
}
export component Icon inherits Image {
    in property <length> size: Theme.t.size.icon;   // 16; Theme.t.size.icon-small = 12
    in property <brush> tint: Theme.t.text;
    in property <string> label;                     // empty: decorative (accessible-role none)
    width: size; height: size; colorize: tint; image-rendering: smooth;
    accessible-role: label == "" ? none : image;  accessible-label: label;
}
```

Use: `Icon { source: Icons.undo; }`. Apps may pass their own `@image-url(...)`. Only referenced `Icons` properties are embedded (S25), verified by I1; if I1 fails, the fallback is that widgets reference their SVGs with literal `@image-url` paths and apps do the same, and `Icons` is dropped.

### 4.8 `ScrollArea` (`scroll.slint`, WP1)

A `Flickable` with a themed overlay thumb (`scrollbar-thumb`, `scrollbar-thumb-hover`, 6 px wide, 3 px from the edge, shown on hover or while scrolling), `in property <length> max-height`, `in property <bool> interactive` (false: a pointer drag does not pan the content; ReorderList needs it), `public function reveal(y: length, h: length)` (moves the viewport the least amount so the band is visible; the gallery's card page uses it) and `public function scroll-by(d: length)` (ReorderList's edge scroll). Not named `ensure-visible`: that is a builtin of every element in Slint 1.19, which Select and Menu call on their active row (it scrolls the enclosing `Flickable`); ReorderList scrolls through `scroll-by`. Content padding `space.xs`, so outside focus rings are not cut.

### 4.9 Conventions every widget follows

- **Names:** `enabled: bool` (default true), `out has-focus: bool`, `focus-id: string`, `label: string` = the accessible name (drawn only where the widget draws a label), `description: string` = accessible description (the reference's `aria-describedby` hint), `tooltip: string` (Button, Switch, Slider; also read as the accessible description). **Tooltips (review gap R4, `tooltip.slint`):** a small solid bubble drawn by `KitRoot` (an in-window layer, last in its tree), not Slint's `Tooltip` element (hover-only, follows the pointer, styled text, a look from `std-widgets-impl`) and not a `PopupWindow` (it would take the focus out of the window on show, S3, and swallow the press that should reach the control, S5). A control holds a `TooltipSource` (invisible, fills the control) that shows the bubble 500 ms after the pointer rests (`hovered`) or after the keyboard focus lands (`focus-visible`), and takes it down on pointer-out, press, focus-out and Escape (`KitRoot`); after a press or Escape it stays down until the pointer has left and come back. The bubble is under the control (6 px gap), above it when there is no room below, held 8 px inside the window, up to 280 px wide then wrapping (`TooltipMath`). While a popup (Popover, Select, Menu, Dialog) is open the layer stays down (`KitTooltip.popups`: a popup draws above it), so a control inside a popup shows no tooltip; Select draws a disabled option's `reason` itself, inside its list, after the same delay. `Button.show-tooltip()` shows it from code (the gallery's picture; a quiet window cannot hover).
- **Disabled:** content opacity 0.45, no hover, not focusable (`Focusable.enabled: false`), `accessible-enabled: false`.
- **Pointer:** `mouse-cursor: pointer` on clickable parts.
- **Shapes:** controls `size.control` (32) or `size.control-small` (28) high; capsule (`radius = height / 2`) when `radius.pill`, else `radius.control`; surfaces `radius.surface` (14); rows `size.row` (32), radius `radius.inner` (6).
- **Skins:** every interactive part whose states need input (hover, pressed, focus-visible) has an exported `*Skin` with those states as plain `in` flags. The widget is its skin plus behaviour. The gallery's state matrix draws skins (a quiet, inactive window cannot hover or focus), and apps may reuse a skin with their own behaviour.
- **Motion:** `motion.fast` (120) for state changes (colour, knob, chevron), `motion.normal` (150) for small moves (segmented thumb, toast in), `motion.slow` (300) for large moves (drawer slide). No animation runs on a static screen except an indeterminate `ProgressBar`. Windows "animation effects off" jumps them (S21) and the resolver zeroes the tokens.
- **Strings:** every kit-visible string uses `@tr(...)` ("Selectâ€¦", "Dismiss", "Undo", "Close", "Done", announcements).
- **Gallery demo hook:** every widget with a popup has `public function show()` / `close()`; pages drive them from `Gallery.demo` (section 8).

---

## 5. Widgets

Each entry: the API sketch (types abbreviated), then a table. "Ref" lists the reference files whose behaviour is matched.

### 5.1 Icon (`icon.slint`, WP1)

API in 4.7.

| Aspect | Contract |
|---|---|
| Keyboard, focus | none (not focusable) |
| A11y | decorative by default (`none`); with `label`: role `image`, that label |
| Material, states | none; colour from `tint` (callers pass `dim`, `faint`, `accent`, `danger`, `on-accent` per state) |
| Ref | `Icon.tsx` Ã—4: 16 grid, stroke 1.5 (`grip`, `more` 2), round caps; default size 14 in the apps â†’ kit default 16 (`size.icon`), apps that want 14 set `size: 14px` |

### 5.2 Button (`button.slint`, WP1)

```slint
export enum ButtonKind { standard, primary, ghost, danger }
export enum ButtonSize { normal, small }
export component Button {
    in property <string> text;  in property <image> icon;
    in property <ButtonKind> kind: standard;  in property <ButtonSize> size: normal;
    in property <bool> enabled: true;
    in property <bool> toggle: false;  in-out property <bool> checked;     // a toggle button (BM "Preview", the Settings anchor)
    in property <string> label;            // accessible name; required when text is empty (icon-only)
    in property <string> tooltip;  in property <string> focus-id;
    out property <bool> has-focus;
    callback clicked();
}
export component ButtonSkin { in property <ButtonKind> kind; in property <bool> hovered, pressed, focus-visible, enabled, checked; in property <string> text; in property <image> icon; in property <ButtonSize> size; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Enter: `clicked` on press. Space: pressed look on press, `clicked` on release (Windows convention). With `toggle`: `checked = !checked` before `clicked`. |
| Focus | Tab stop; outside ring, capsule |
| Tooltip | `tooltip` is drawn as the bubble of 4.9 (500 ms hover or keyboard focus; hidden on pointer-out, press, Escape); `show-tooltip()` shows it from code; `out tooltip-shown` |
| A11y | role `button`; label = `label` if set, else `text`; description = `tooltip`; with `toggle`: `accessible-checkable: true`, `accessible-checked: checked`; default action = click |
| Material | standard: `GlassSurface { material: lite; lit: hovered or focus-visible or checked; elevated: false }`; primary: `tone: accent; raised: true` (text `on-accent`); danger: `tone: danger` (text `on-danger`); ghost: no surface, `fill-hover` on hover |
| States | rest, hover (`fill-hover` over the surface; standard becomes lit), pressed (`fill-pressed`), checked (`accent-soft` fill, `accent` text: BM `.toggled`), focus-visible, disabled. Icon-only: square, icon 16 |
| Motion | fill and lit changes over `motion.fast` |
| Ref | BM `TitleBar.tsx` (toggled Preview, primary Start, danger Stop, Settings anchor), `styles.css` buttons, SC `Banners.tsx` (ghost icon Dismiss) |

### 5.3 Switch (`switch.slint`, WP2)

```slint
export component Switch {
    in-out property <bool> checked;  in property <bool> enabled: true;
    in property <string> label;      // required: what it turns on or off ("Denoise enabled")
    in property <string> description;  in property <string> tooltip;  in property <string> focus-id;
    out property <bool> has-focus;
    callback toggled(bool);
}
export component SwitchSkin { in property <bool> checked, hovered, focus-visible, enabled; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Space and Enter flip it (`checked = !checked`, then `toggled(checked)`) |
| Focus | Tab stop; outside ring (capsule) |
| Tooltip | `tooltip` is drawn as the bubble of 4.9 over the switch (not over its 6 px margin); `show-tooltip()`, `out tooltip-shown` |
| A11y | role `switch`, `checkable: true`, `checked`, label, description (else the tooltip); default action flips. No UIA Focus action on this role (S18, gap) |
| Look | 32Ã—18 capsule (SC); knob 12 px, inset 3 px, slides 14 px. Off: track `track`, knob `dim`. On: track `accent-soft` with a 1 px inset `accent` ring, knob `accent`. Hover: 1 px inset `accent` ring. A 6 px invisible hit margin above and below (SC `::before`). Fills, not glass (liquid-glass Â§2) |
| Motion | knob and colours over `motion.fast` |
| Ref | SC `Switch.tsx` (role switch, label, Space/Enter, describedby), BM `.switch` |

### 5.4 ToggleRow (`switch.slint`, WP2)

```slint
export component ToggleRow {
    in property <string> label;  in property <string> hint;
    in-out property <bool> checked;  in property <bool> enabled: true;  in property <string> focus-id;
    out property <bool> has-focus;
    callback toggled(bool);
}
```

| Aspect | Contract |
|---|---|
| Keyboard | the inner Switch: Space/Enter |
| Focus | the Switch is the only Tab stop; the ring goes around the Switch |
| A11y | Switch label = `label`, description = `hint`; the texts themselves are `accessible-role: none` (no double reading) |
| Behaviour | a click anywhere on the row flips the switch |
| Look | padding 10/12 px (BM `.row`), label `font.body` weight medium, hint `font.small` `faint`, switch at the end, label wraps beside it; hover `fill-hover` row fill, radius `radius.inner` |
| Ref | SC `ToggleRow.tsx`, BC `ToggleRow.tsx`, BM `TitleBar.tsx` `Setting` |

### 5.5 Slider (`slider.slint`, WP2)

```slint
export component Slider {
    in-out property <float> value;  in property <float> minimum: 0;  in property <float> maximum: 100;  in property <float> step: 1;
    in property <float> default-value;  in property <bool> has-default: false;   // double-click resets
    in property <string> label;  in property <bool> show-label: false;          // WG/BM draw "Label   12 dB" above the track
    in property <string> value-text;   // default: value with 0/1/2 decimals from step (BM/WG toFixed rule) + " " + unit
    in property <string> unit;  in property <bool> show-value: true;
    in property <string> value-sample;  // the widest value-text ("Centre"); the value box is as wide as it (see the Look row)
    in property <string> description;  in property <string> tooltip;  in property <bool> enabled: true;  in property <string> focus-id;
    out property <bool> has-focus;  out property <bool> tooltip-shown;  out property <length> value-box-width;
    callback changed(float);           // every move, as the reference onChange
    callback released(float);          // pointer up, and after each key step
}
export component SliderSkin { in property <float> fraction; in property <bool> hovered, pressed, focus-visible, enabled; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Left/Down âˆ’step, Right/Up +step, PageDown/PageUp âˆ’/+ max(step, (maxâˆ’min)/10), Home/End min/max (the native range input's keys). Values snap to `step` and clamp. |
| Pointer | press on the track jumps there and drags; double-click resets to `default-value` when `has-default` (BM, WG) |
| Focus | Tab stop; outside ring around the thumb |
| A11y | role `slider`; label; `accessible-value` = `value-text` (the reference's `aria-valuetext`); `value-minimum/maximum/step`; increment/decrement actions step; set-value parses a number. A string value loses UIA's numeric RangeValue [U, gap] |
| Look | 4 px `track` with an `accent` fill up to the value; 14 px thumb (`text-on-glass` fill, 1 px `line-strong`); value text right-aligned in a value box (SC `.slider`). **Tabular figures (review gap R5): Slint 1.19.1 has no font-feature setting**, so the box is as wide as the widest text the range can show (nines in as many places as the larger end needs, with the sign and the unit; at least 46 px with no label above; an app `value-sample` replaces the guess) and the text sits at its right edge: the layout does not move while the value changes. Digits of a proportional font still differ by a pixel or so inside the box [gap, documented; Segoe UI digits are close to equal] |
| Tooltip | `tooltip` is drawn as the bubble of 4.9 over the track (not while dragging); `show-tooltip()`, `out tooltip-shown`; it is also the accessible description when `description` is empty |
| Motion | none on value (follows input); thumb hover/pressed scale over `motion.fast` |
| Ref | SC `Slider.tsx` (label, valuetext, describedby), WG `Slider.tsx` (format, unit, double-click default, hint), BM `FilterCard.tsx` range |

### 5.6 Select (`select.slint`, WP3)

```slint
export struct SelectOption { value: string, label: string, disabled: bool, reason: string }   // reason: the tooltip of a disabled entry (BC)
export component Select {
    in property <[SelectOption]> options;  in-out property <string> value;
    in property <string> placeholder: @tr("Selectâ€¦");
    in property <string> label;            // required accessible name (the visible label is the app's)
    in property <bool> enabled: true;  in property <string> focus-id;
    out property <bool> open;  out property <bool> has-focus;
    callback selected(string);             // only when the pick differs from value (reference)
    public function show();  public function close();
}
export component SelectSkin { in property <string> text; in property <bool> placeholder, open, hovered, focus-visible, enabled; }
```

| Aspect | Contract |
|---|---|
| Keyboard, closed | Down/Up: open with the current option active (or the first enabled one). Enter/Space: open (the trigger is a button). |
| Keyboard, open | Down/Up: next/previous **enabled** option, no wrap (stays at the end). Home/End: first/last enabled. Enter/Space: pick the active option if enabled, close. Escape: close, focus back on the trigger (S3, S4). Tab: close; the focus returns to the trigger (**deviation**: the reference moves on to the next control in the same keystroke; Slint has no "focus next" call; owner question 1). |
| Pointer | trigger click toggles; hover on an enabled option makes it active; click picks; press outside closes (and is swallowed, S5) |
| Focus | trigger: Tab stop, outside ring. Open: the active option **takes real focus** (each option row is a `Focusable` with `focus-on-tab-navigation: false`; a `changed` handler focuses the row whose index becomes active), with an inset ring when focus-visible. The active row is scrolled into view (`ensure-visible`). |
| A11y | trigger: role `combobox`, label, `accessible-value` = current label (or placeholder), `expandable: true`, `expanded: open`, default and expand actions toggle. List: role `list`, label = `label`. Options: role `list-item`, `item-selectable: true`, `item-selected: value == option.value`, `item-index`, `item-count`, `enabled: !disabled`, description = `reason` |
| Popover | `match-width: true`, `align: start`, min width 280 (BM `.pop-menu`), panel padding 4 |
| Material | list: regular, elevated (rows are fills). Trigger: `field` fill + 1 px `line-strong`, radius `radius.control`; open: border `accent` |
| States | trigger rest/hover/open/focus/disabled; row active (`fill-hover`), selected (label `accent`, check icon), disabled (opacity 0.4 + the reason as a tooltip bubble), empty list ("Nothing to choose from.") |
| Reason tooltip | the pointer on a disabled option with a `reason` shows the reason in the bubble of 4.9 after 500 ms, inside the list (under the row, over it near the bottom; in a list that scrolls the viewport may cut it); a move to another row, leaving, a press and closing the list take it down. Disabled options cannot take the focus, so there is no keyboard path (the reason stays the accessible description). `out reason-tip` |
| Motion | chevron rotates 180Â° over `motion.fast`; popover fade (4.5) |
| Ref | BM/BC `Select.tsx` (keys, enabled stepping, pick only on change, scroll into view, empty text, check mark), BC `title` reason |

### 5.7 Popover (`popup.slint`, WP1)

API and placement in 4.5.

| Aspect | Contract |
|---|---|
| Keyboard | Escape closes (S4), focus back to what had it (S3). Tab cycles inside the panel (S7). |
| Focus | at open the panel root takes the focus (not a Tab stop itself), so the first Tab lands on the first control inside (BC/SC `autoFocusFirst`); on close the opener gets it back |
| A11y | panel: role `groupbox`, `label` (no `menu`/`dialog` role, gap). The anchor sets its own `expanded` if it is an expandable control |
| Closes on | outside press, Escape, `KitWindow` size change, anchor position change, `close()` |
| Material | regular, elevated, radius `radius.surface` |
| Ref | BM/BC/SC `Popover.tsx` (6 px gap, 14 px margin, 120 floor, align, matchWidth, flip, autoFocusFirst, label), BM `.pop-menu` (min-width 280, padding 4, max-width viewport âˆ’ 16) |

### 5.8 Menu (`menu.slint`, WP3)

```slint
export enum MenuEntryKind { item, separator, heading }
export struct MenuEntry { id: string, label: string, detail: string, icon: image, badge: string, disabled: bool, kind: MenuEntryKind }
export component Menu {                        // fills the anchor box like Popover
    in property <[MenuEntry]> entries;  in property <string> label;
    in property <PopoverAlign> align: start;  in property <bool> flip: true;
    out property <bool> open;
    callback activated(string /* id */);
    public function show(focus-first: bool);   // true when opened by keyboard
    public function close();  public function toggle(focus-first: bool);
}
export component MenuRowSkin { in property <MenuEntry> entry; in property <bool> active, focus-visible; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Down/Up: next/previous item **with wrap** (BC `walkMenu`), skipping separators, headings and disabled items. Home/End: first/last. Enter/Space: `activated(id)`, then close. Escape: close, focus to the anchor. Tab: close (native menu behaviour; the reference left the portal) |
| Pointer | hover makes a row active; click activates; outside press closes |
| Focus | opened by keyboard: the first item takes focus. By pointer: the panel root takes focus, and the first Down/Up focuses the first/last item. Items have an inset ring |
| A11y | panel: role `list`, label = `label` + "menu" is **not** added (the app's label says it). Items: role `button` (nearest to `menuitem`, gap), label, description = `detail`, `item-index`, `item-count` (S18: position in set for any role), `enabled`. Headings: role `text`. Separators: `none` |
| Look | row height 34 (one line) or auto two-line (label weight medium, detail `font.small` `faint`), padding 8/10, icon 16 at left, badge pill at right (`accent-soft`), separator 1 px `line`, heading `font.small` `faint` uppercase tracking `label-tracking` |
| Material | regular, elevated; rows are fills (`fill-hover`, liquid-glass Â§2) |
| Out of scope | dragging an entry out of the menu (BC `beginInsertDrag`) stays app code |
| Ref | BC `AddFilter.tsx` (arrow walk with wrap, groups, badges, flip, focus first), BM `AddFilter.tsx` (two-line items), BC `Navigator.tsx` RowMenu |

### 5.9 Toast (`toast.slint` + `root.slint` `KitToast` + `nuk::toast`, WP4)

```slint
// root.slint (WP1 writes it; WP4 owns the meaning)
export global KitToast {
    in property <bool> open;  in property <string> text;  in property <bool> can-undo;  in property <int> seq;
    callback dismiss();  callback undo();  callback hold(bool);
}
// toast.slint
export component Toast {                   // bare: bottom centre of the window, `bottom-gap` up; the app may set x and y (SC/BC: footer left)
    in property <length> limit-width: 560px;   // not the builtin `max-width`: width + max-width on a root fails to compile without x/y (review gap R3)
    in property <length> bottom-gap: 48px;
}
```

```rust
// crates/nuk/src/toast.rs
pub struct ToastQueue { /* Rc<RefCell<Inner>>: UI thread only */ }
#[derive(Clone, Debug, PartialEq)] pub struct ToastView { pub open: bool, pub text: String, pub can_undo: bool, pub seq: u64 }
impl ToastQueue {
    pub fn new() -> ToastQueue;
    /// Thin generic; several windows may be attached (the gallery's compare window).
    pub fn attach<T: ToastTarget + slint::ComponentHandle + 'static>(&self, ui: &T);
    pub fn show(&self, text: impl Into<String>);                           // replaces the current toast (latest wins)
    pub fn show_with_undo(&self, text: impl Into<String>, undo: impl FnOnce() + 'static);
    pub fn dismiss(&self);                                                 // hides; an offered undo stays valid
    pub fn undo(&self) -> bool;                                            // runs the undo once, clears it, hides; false if none
    pub fn clear_undo(&self);
    pub fn view(&self) -> ToastView;
    pub fn duration_for(text: &str) -> std::time::Duration;              // 4000 ms + 40 ms Ã— chars
}
pub trait ToastTarget { fn set_toast(&self, v: &ToastView); fn on_toast_actions(&self, a: std::rc::Rc<dyn ToastActions>); }
pub trait ToastActions { fn dismiss(&self); fn undo(&self); fn hold(&self, on: bool); }
#[macro_export] macro_rules! toast_glue { ($ui:ident) => { /* impl ToastTarget via KitToast */ }; }
```

| Aspect | Contract |
|---|---|
| Timer | `duration_for(text)` = 4000 + 40 per character (all three apps). A `slint::Timer` single shot. A new `show*` replaces the text, increments `seq`, resets the hold and restarts the timer. |
| Hold | pointer over the toast or focus inside it â†’ `hold(true)`: the timer stops; when both leave â†’ `hold(false)`: it **starts over in full** (BC/SC) |
| Undo | the Undo button shows while `open && can-undo`. Ctrl+Z runs it while an undo is offered and the focus is not in a text field (`KitRoot` `KeyBinding` + `KitFocus.text-editing`; BC). The undo stays valid after the toast hides, until the next `show*` or `clear_undo` (BC registers Ctrl+Z on `canUndo`, not on the notice). |
| Keyboard | Undo and Dismiss are Tab stops (in the normal window order; the toast does not take the focus when it appears) |
| A11y | message: role `text` with `accessible-live-region: polite` (the reference's `role=status`; S17). Undo: button "Undo", description "Undo (Ctrl+Z)". Dismiss: icon button, label "Dismiss" |
| Look | message up to 3 lines (SC clamp) then elided, Undo (`undo` icon + "Undo", `accent` text, ghost), Dismiss (ghost, `close` icon); padding 8/8/8/16; max width 560 (BM) |
| Material | regular, elevated, radius `radius.surface` |
| Motion | in: opacity 0 â†’ 1 and y +8 â†’ 0 over `motion.normal`, ease-out (BM/SC `toast-in` 0.18 s); out: instant |
| Placement | an in-window element (not a popup: it must neither take focus nor block clicks), last in the window tree so it draws on top. A bare `Toast { }` places itself at the bottom centre of the window (`KitWindow`, `bottom-gap` 48 px above the bottom edge; a root cannot read its `parent`, so the default is right when the Toast is a child of `KitRoot` or of an element that fills the window); `x` and `y` on the instance place it elsewhere (review gap R3, check TO9) |
| Ref | BM/BC/SC `Toast.tsx`, BM `.toast`, SC `.toast` |

### 5.10 Card, collapsible (`card.slint`, WP4)

```slint
export struct CardAction { id: string, label: string, icon: image, disabled: bool }
export component Card {
    in property <string> title;  in property <image> icon;  in property <string> badge;          // "Bypassed", "Advanced"
    in property <string> summary;  in property <bool> summary-warn;                              // shown while folded (SC)
    in-out property <bool> expanded: true;  in property <bool> collapsible: true;  in property <bool> locked;   // locked: SC search keeps it open
    in property <bool> active;                                                                    // accent rim (liquid-glass Â§2)
    in property <bool> has-switch;  in-out property <bool> switch-on;  in property <string> switch-label;     // BM "<title> enabled"
    in property <[CardAction]> actions;                                                           // trailing icon buttons (Move up/down, Remove)
    in property <string> focus-id;
    callback toggled(bool);  callback switched(bool);  callback action(string);
    @children                                                                                     // the body
}
export component CardHeaderSkin { /* title, icon, badge, summary, expanded, hovered, focus-visible, enabled */ }
```

| Aspect | Contract |
|---|---|
| Keyboard | header button: Enter/Space toggle (`collapsible && !locked`). Each action and the switch are Tab stops in header order |
| Focus | outside ring around the header button (chevron + icon + title) |
| A11y | card: role `groupbox`, label = title. Header button: role `button`, label = title, `expandable: collapsible`, `expanded`, expand and default actions toggle, `enabled: !locked` (the reference's `aria-disabled`). A warn summary is also said in words in the description ("warning: â€¦"). Actions: buttons named by `label` |
| Body | `@children` in a container with `visible: expanded` and height 0 when folded (a folded body is out of the Tab order and the UIA tree). Slint cannot put `@children` under `if` (S12): apps put heavy body content behind their own `if card.expanded:` (DESIGN Â§3b) |
| Look | header min height 32 (BM `.card-head`), title `font.body` weight semibold, badge pill, summary `faint` right-aligned, max 55 % (SC), chevron at right (SC) or left (BM): `chevron-start: bool` [default false]. Padding 12/16 |
| Material | lite, not elevated; `selected: active` |
| Motion | chevron rotation over `motion.fast` (BM/SC 0.15 s). The body opens and closes at once (as the reference) |
| Ref | BM `FilterCard.tsx`, `.card*`; SC `settings/Row.tsx` `Group` |

### 5.11 Banner (`banner.slint`, WP4)

```slint
export enum BannerTone { info, success, warn, error, busy }
export component Banner {
    in property <BannerTone> tone: info;  in property <string> title;  in property <string> detail;
    in property <string> action-text;  in property <bool> action-primary;  in property <bool> dismissible;
    callback action();  callback dismissed();
    @children                                   // under the text (SC FlashBar progress)
}
```

| Aspect | Contract |
|---|---|
| Keyboard | the action Button and Dismiss are Tab stops; the banner itself is not |
| A11y | headline text: role `text`, label "title. detail", `accessible-live-region: assertive` for `error`, `polite` otherwise (the reference's `alert` / `status`, gap) |
| Look | flat, not glass (liquid-glass Â§2: semantic colour must read): `surface` fill, 1 px `line`, 3 px left edge in the tone colour (`danger`, `warn`, `accent` for success/busy/info), radius `radius.control`, padding 9/14, headline bold, detail `font.small` `dim`; action at right; dismiss ghost icon "Dismiss" |
| Motion | none |
| Ref | SC `Banners.tsx`, BM `.banner`, BC `EngineBanner.tsx` |

### 5.12 Dialog (`dialog.slint`, WP3)

```slint
export enum DialogFocus { cancel, primary }
export component Dialog {                      // the app gives it the area it covers (usually the window); invisible while closed
    in property <string> title;  in property <string> text;
    in property <string> primary-text;  in property <string> cancel-text: @tr("Cancel");
    in property <bool> primary-danger;  in property <bool> busy;            // busy: buttons disabled, Escape and scrim do nothing (BM)
    in property <bool> dismiss-on-scrim: true;
    in property <length> panel-width: 460px;   // min(panel-width, area âˆ’ 48 px) (BM .modal)
    in property <DialogFocus> initial-focus: cancel;
    out property <bool> open;
    callback accepted();  callback cancelled();  callback opened();  callback closed();
    public function show();  public function close();
    @children                                   // extra body (lists, progress, an error line) between text and buttons
}
```

| Aspect | Contract |
|---|---|
| Closing | **Owner decision of 2026-12-03.** Escape, the Cancel button and a press on the scrim (when `dismiss-on-scrim`) **close the dialog themselves** (the focus returns to the opener, as `close()` does) and then fire `cancelled()` once. The primary button fires `accepted()` and **does not close**: the app validates or shows `busy`, then calls `close()`. While `busy` Escape, Cancel and the scrim do nothing, so a running action cannot be abandoned. `close()` is public and idempotent; `closed()` fires once per close, whoever closed it. The app must not call `close()` in its `cancelled` handler (harmless, but redundant) and must call it after `accepted` |
| Keyboard | Escape â†’ close, then `cancelled()` (not when `busy`); Tab/Shift+Tab cycle inside (S7); Enter/Space on a button |
| Focus | at open: Cancel (default, as SC) or primary; ring on buttons; on close the focus returns to the opener (S3), else the app's `FocusReturn` fallback |
| Pointer | a press on the scrim â†’ close, then `cancelled()` when `dismiss-on-scrim && !busy`; everything outside the dialog's area is inert (S5) |
| A11y | panel: role `groupbox`, label = title, description = text (gap: no `dialog`/`alertdialog`, no `aria-modal`) |
| Look | title `font.title` semibold; text `dim`; buttons right-aligned, gap 8, primary last (BM); padding 22/24/20 |
| Material | `GlassScrim` (not blurred) + thick panel, elevated, radius `radius.surface` |
| Motion | scrim fade and panel opacity + scale 0.98 â†’ 1 over `motion.normal`; close instant |
| Ref | SC `PairDialog.tsx`, `modal.ts` (inert, trap, Escape only to the top layer, focus back), BM `NvidiaPrompt.tsx` (busy, scrim close), `.modal` |

### 5.13 TitleBar (`title-bar.slint`, WP5)

Phase 2 contract (Â§8.2 and the notes) unchanged. Phase 3 adds:

| Aspect | Contract |
|---|---|
| A11y | root `accessible-role: window-title-bar` (S16), label = title. Caption buttons unchanged (button role, "Minimize" / "Maximize"/"Restore" / "Close", default action; P4) |
| Keyboard | caption buttons stay out of the Tab order (native); the app content in `@children` (kit Buttons, a Popover anchor) follows the normal rules; Alt+Space, Alt+F4, Win+arrows are native (Phase 2 notes) |
| Material | `GlassSurface { material: lite; radius: 0; elevated: false; edges: bottom }` (liquid-glass Â§2: bottom edge only, specular 0.15) |
| Ref | BM/SC `TitleBar.tsx` (brand, status, actions, settings popover) |

### 5.14 Meter (`meter.slint`, WP2)

```slint
export struct MeterTick { at: float, label: string }       // at: fraction 0..1
export component Meter {
    in property <float> value;     // fraction 0..1 of the lit part (BM rms)
    in property <float> peak: -1;  // fraction; < 0 hides the peak marker
    in property <float> warn-at: 2;  in property <float> danger-at: 2;   // fractions; > 1 = never
    in property <color> normal-color: Theme.t.accent;  in property <color> warn-color: Theme.t.warn;  in property <color> danger-color: Theme.t.danger;
    in property <string> label;  in property <string> value-text;      // "In", "âˆ’12 dB"
    in property <string> value-sample;                                  // the widest value-text ("-60.0 dB"); the value column is at least this wide (R5)
    out property <length> value-box-width;
}
export component MeterScale { in property <[MeterTick]> ticks;  in property <string> value-sample; }      // the tick row under meters (BM: 13 ticks, âˆ’60..0)
export component ProgressBar {
    in property <float> value;  in property <bool> indeterminate;  in property <string> label;  in property <length> bar-height: 4px;
}
```

| Aspect | Contract |
|---|---|
| Keyboard, focus | none (display only) |
| A11y | Meter: role `progress-indicator`, label, `accessible-value` = value-text, min 0, max 1 (no live region: it updates at 30 Hz). ProgressBar: role `progress-indicator`, label, value as a percentage, none when indeterminate. MeterScale: `none` |
| Look | Meter grid `28px | 1fr | 52px` (BM `.meter`): label, track (`track`, 6 px), lit part `normal-color` clipped to `value`, a 3 px peak marker in the zone colour of `peak`, value text right-aligned. **No tabular figures (review gap R5): Slint has no font-feature setting.** The value column is fixed (`value-width`, 52 px) and at least as wide as `value-sample` when the app gives one (the widest text `value-text` takes; give the MeterScale the same), and the text sits at its right edge, so the track does not move with the value. ProgressBar: 4 px (`.big` 8 px), radius 2, `accent` fill; indeterminate: a 30 % segment sliding 0 â†’ 70 % and back over 1100 ms ease-in-out, repeating only while visible |
| Material | none (meters and plots stay flat, liquid-glass Â§2) |
| Motion | value changes are not animated (the app drives them); determinate width eases over 200 ms linear (BM `.progress`) |
| App colours | Better-Mic passes `AppTheme.t.meter-green/amber/red` and its âˆ’20 / âˆ’9 dB zones as fractions |
| Ref | BM `Meters.tsx`, `.meter`, `.track`, `.progress`; SC `Banners.tsx` `FlashBar` |

### 5.15 TextField (`text-field.slint`, WP2)

```slint
export component TextField {
    in-out property <string> text;  in property <string> placeholder;
    in property <string> label;      in property <bool> show-label;      // accessible name; drawn above when show-label
    in property <image> icon;        // leading (Icons.search for a search field, SC)
    in property <string> hint;  in property <string> error;               // error replaces hint, red border
    in property <InputType> input-type: InputType.text;                   // Slint's TextInput type: text, password, number, decimal, search
    in property <bool> read-only;  in property <bool> enabled: true;
    in property <bool> clear-on-escape: false;                            // SC search: Escape clears first
    in property <bool> accept-on-save: false;                             // Phase 4 audit: Ctrl+S calls `accepted` first for text typed and not yet accepted, then the key goes on (a Save command above sees the applied value)
    in property <string> focus-id;
    out property <bool> has-focus;
    callback edited(string);  callback accepted(string);                  // accepted: Enter
}
export component TextFieldSkin { in property <string> text, placeholder; in property <bool> focused, hovered, error, enabled; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Slint `TextInput` editing (arrows, Home/End, selection, Ctrl+A/C/V/X/Z). Enter â†’ `accepted`. Escape: with `clear-on-escape` and non-empty text â†’ clear (`edited("")`) and accept the key; else reject, so it bubbles (a Drawer or Dialog closes). |
| Focus | Tab stop; while focused the field shows an `accent` border and the outside ring (the reference's `:focus-within`); sets `KitFocus.text-editing` |
| A11y | the wrapper takes role `text-input` (S16), label, `placeholder-text`, `read-only`, description = error or hint; the inner `TextInput` is `accessible-role: none` (the enum docs' rule) |
| Look | height 30â€“32, radius `radius.control`, `field` fill (opaque, liquid-glass Â§2), 1 px `line-strong`; error: border `danger`, message `danger` `font.small` below; hint `faint` |
| Ref | SC `SettingsDrawer.tsx` search field and `.search`; BM/BC `PresetMenu.tsx` name input with a validation hint |

### 5.16 Segmented (`segmented.slint`, WP2)

```slint
export struct SegmentItem { value: string, label: string, tooltip: string, state-only: bool }   // state-only: shows a state, cannot be chosen (SC "Custom")
export component Segmented {
    in property <[SegmentItem]> items;  in-out property <string> value;
    in property <string> label;  in property <string> description;  in property <bool> enabled: true;  in property <string> focus-id;
    in property <Material> material: Material.auto;     // auto â†’ lite; clear over video later
    out property <bool> has-focus;
    callback selected(string);
}
export component SegmentedSkin { in property <[SegmentItem]> items; in property <int> checked-index; in property <int> hovered-index; in property <bool> focus-visible, enabled; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Right/Down: next choosable segment, Left/Up: previous, **wrap**, skipping `state-only`; the choice moves with the focus (radio group). Tab enters at the checked segment and leaves the group (roving: only the checked segment has `focus-on-tab-navigation`) |
| Pointer | click a choosable, unchecked segment selects it |
| Focus | inset ring on the checked segment |
| A11y | group: role `radio-group`, label, description. Segments: role `radio-button`, `checkable: true`, `checked`, `enabled: !state-only && enabled`, description = tooltip. No UIA Focus action on radio buttons (S18, gap) |
| Look | track: lite capsule, padding 2, gap 2 (SC); segments height 24, padding 0/10, `font.small`+1 (12 px, SC); checked: thumb `GlassSurface { material: lite; raised: true }` under the label, label `accent` weight semibold; hover label `text`. **Review gap R1:** a lite tint alone is white on white in Liquid Light, so the track also carries a `track` fill over its glass, and the thumb a `thumb` fill and a 1 px `dim` outline. The outline is what is measured: `dim` against the track is at least 3:1 in both themes (WCAG 1.4.11; unit test `segmented_thumb_outline_reads_on_the_track`), because a white thumb on a light track is only about 1.2:1 by fill |
| Motion | the thumb slides to the checked segment over `motion.normal`, ease-out |
| Ref | SC `Segmented.tsx` (radiogroup, arrows, state-only), WG `Segmented.tsx` |

### 5.17 Tabs (`tabs.slint`, WP5)

```slint
export struct TabItem { id: string, label: string, icon: image }
export component Tabs {                         // the bar; panels are the app's TabPanel elements
    in property <[TabItem]> tabs;  in-out property <string> current;
    in property <string> label: @tr("Sections");
    out property <bool> has-focus;
    callback changed(string);
    @children                                   // trailing content after a spacer (SC: the Settings button)
}
export component TabPanel { in property <string> label; @children }   // accessible-role tab-panel; the app writes `if tabs.current == "x": TabPanel { â€¦ }`
export component TabSkin { in property <TabItem> item; in property <bool> selected, hovered, focus-visible; }
```

| Aspect | Contract |
|---|---|
| Keyboard | Right/Left: next/previous tab **with wrap**, Home/End: first/last; the selection follows at once and the focus moves with it (SC: automatic activation, roving tabindex) |
| Focus | only the current tab is a Tab stop; inset ring |
| A11y | bar: role `tab-list`, label. Tabs: role `tab`, label, `item-selectable: true`, `item-selected`, `item-index`, `item-count`. Panel: `tab-panel`, label = tab label |
| Look | bar height 44, padding 0/16, gap 2 (SC `.tabs`); tab: icon 15 + label, height 32, capsule; hover `fill-hover`; selected: `accent` text and a 2 px `accent` underline [P] |
| Material | flat (it sits on the window backdrop under the title bar) |
| Motion | underline slides over `motion.normal` |
| Ref | SC `Tabs.tsx` |

### 5.18 Drawer (`drawer.slint`, WP3)

```slint
export enum DrawerMode { auto, docked, overlay }
export component Drawer {                       // fills the app's stage (the area it may cover); last child there, so it draws on top
    in property <string> title;  in-out property <bool> open;
    in property <DrawerMode> mode: auto;  in property <length> overlay-below: 980px;   // SC OVERLAY_QUERY (max-width 979px)
    in property <length> panel-width: 460px;   // SC --drawer-w; min(panel-width, stage width) in overlay
    in property <string> done-text: @tr("Done");  in property <string> footer-note;      // "Saved as you go"
    in property <string> initial-focus-id;  in property <string> opener-focus-id;
    out property <bool> is-overlay;  out property <length> reserved-width;               // the app: content.width = stage.width âˆ’ reserved-width
    callback closed();
    @children                                   // the body (scrolls in a ScrollArea)
}
```

| Aspect | Contract |
|---|---|
| Modes | `auto`: overlay when `KitWindow.width < overlay-below`, else docked. A switch while open keeps it open in the new mode |
| Keyboard | Escape closes (after inner widgets used it); docked: no trap; overlay: Tab wraps through the sentinels (4.6); the Done button and the close button ("Close " + title, tooltip "Close (Esc)") are kit Buttons |
| Focus | on open: `initial-focus-id` (SC: the search field), else the close button; on close: `opener-focus-id` |
| Pointer | overlay: a press on the scrim closes (SC) |
| A11y | docked: role `complementary` landmark, label = title; overlay: role `groupbox`, label = title (dialog gap) |
| Look | header: title `font.title`, close icon button; body ScrollArea; footer: note `dim` `font.small` + Done (primary) at right; docked: left border 1 px `line-strong` |
| Material | docked: lite, not elevated; overlay: `GlassScrim` over the stage + thick panel, elevated (liquid-glass Â§2) |
| Motion | overlay slides in from the right over `motion.slow`, scrim fades over `motion.normal`; docked opens at once (the layout reflows) |
| Deviation | SC's footer "Reset allâ€¦" confirm goes into the app's body; the kit footer is fixed (note + Done) because it carries the trap targets (owner question 4) |
| Ref | SC `SettingsDrawer.tsx` (dock/overlay at 980, scrim, trap, Escape order, focus in/out), `modal.ts`, `useMedia.ts`, `.drawer` |

### 5.19 ReorderList (`reorder.slint` + `nuk::reorder`, WP5)

```slint
export enum ReorderMode { idle, pointer, keyboard }
export struct ReorderState { mode: ReorderMode, from: int, gap: int, count: int, label: string, key: string,
                             pointer-y: length, line-y: length, tick: int, drop-seq: int, cancel-seq: int, focus-index: int }
export global ReorderMath {                     // the pure logic of BC chainDrag.ts
    pure public function final-index(from: int, k: int) -> int;     // k > from ? k âˆ’ 1 : k
    pure public function gap-for(from: int, final: int) -> int;     // final > from ? final + 1 : final
    pure public function snap-to-source(from: int, k: int) -> int;  // k == from or from + 1 â†’ from
    pure public function keyboard-gap(from: int, k: int, key: string, count: int) -> int;
    pure public function edge-speed(y: length, top: length, bottom: length) -> length;   // zone 56 px, max 18 px per 16 ms tick
}
export component ReorderList {
    in property <int> count;  in property <string> label;                 // "Filters"
    in-out property <ReorderState> state;                                  // rows bind state <=> list.state
    callback moved(int /* from */, int /* to */);                          // the app moves its model (nuk::reorder::move_in)
    @children                                                              // ReorderRow elements, usually a `for`
}
export component ReorderRow {
    in-out property <ReorderState> state;  in property <int> index;  in property <string> label;
    in property <bool> show-grip: true;  in property <bool> grip-focusable: true;
    out property <bool> can-move-up;  out property <bool> can-move-down;  // for the app's Move up/down buttons (BM)
    @children                                                              // the row content (a Card, a navigator row)
}
```

```slint
// in an app
list := ReorderList { count: Chain.rows.length; label: @tr("Filters"); moved(a, b) => { Chain.move(a, b); }
    for r[i] in Chain.rows: ReorderRow { state <=> list.state; index: i; label: r.label;  Card { title: r.label; â€¦ } } }
```

```rust
// crates/nuk/src/reorder.rs: thin generic over a VecModel
pub fn move_in<T: Clone + 'static>(model: &slint::VecModel<T>, from: usize, to: usize);
```

| Aspect | Contract |
|---|---|
| Pointer | press on the grip, move â‰¥ 4 px â†’ drag (`DRAG_THRESHOLD`). Each row computes the gap when the pointer is over it (above/below its own midpoint, from its `absolute-position`), so rows may have any height. A 2 px `accent` drop line at the gap (dim when the drop does nothing); the dragged row fades to 0.4; a regular-glass ghost pill with the label follows the pointer. Near the list's top/bottom 56 px the list scrolls up to 18 px per 16 ms (`Timer`). Release â†’ `moved(from, final)` if it changed. Escape cancels. |
| Keyboard, lift | on the grip: Space/Enter lift; Up/Down/Home/End move the gap (`keyboard-gap`); Space/Enter drop; Escape cancels; Tab cancels and moves on; focus leaving the grip cancels (BC `useChainDrag.ts`) |
| Keyboard, quick move | Alt+Up / Alt+Down anywhere in a row moves it one step (BC `onCardKeyDown`) |
| Focus | grip: Tab stop when `grip-focusable` (BC keeps it out; the kit includes it so every widget is keyboard-operable; owner may turn it off), outside ring. After a move, the moved row (the row with the index `focus-index` AND the key `key` of the lifted row; `ReorderRow.key` is its label by default) focuses its grip from a short timer |
| Announcements | a hidden `text` with `accessible-live-region: polite`: "Lifted {label}, step {n} of {N}. Up and down arrows move it, Space drops it, Escape cancels." / "Step {k} of {N}." / "{label} moved to step {k}." / "{label} stays at step {n}." / "Move cancelled." (BC, `@tr`) |
| A11y | list: role `list`, label. Rows: role `list-item`, `item-index`, `item-count`, label. Grip: role `button`, label "Move {label}, step {n} of {N}", enabled when count > 1 |
| Material | rows: flat (the app's content brings its own); ghost: regular, elevated |
| Ref | BC `Navigator.tsx`, `ui/useChainDrag.ts`, `ui/chainDrag.ts`; BM `App.tsx` + `FilterCard.tsx` (grip, Move up/down) |

---

## 6. Rust helpers and glue, summary

| Item | File | Owner | Notes |
|---|---|---|---|
| `nuk::toast::{ToastQueue, ToastView, ToastTarget, ToastActions}`, `toast_glue!` | `crates/nuk/src/toast.rs` | WP4 (stub by WP1) | 5.9 |
| `nuk::focus::{FocusReturn, FocusTarget}`, `focus_glue!` | `crates/nuk/src/focus.rs` | WP1 | 4.4 |
| `nuk::reorder::move_in` | `crates/nuk/src/reorder.rs` | WP5 (stub by WP1) | 5.19 |
| `ThemeStore::set_glass_quality`, override effects | `crates/nuk/src/theme/{mod,resolve}.rs` | WP1 | 4.2 |
| `lib.rs`: `pub mod focus; pub mod toast; pub mod reorder;` and the macros' `__private` re-exports | `crates/nuk/src/lib.rs` | WP1 | written once with all three modules |

All are UI-thread only (`Rc`, `!Send`) and thin-generic (Phase 2 Q2). No new crate dependency (`png` becomes a dev-dependency of `nuk` for the noise-tile generator test).

---

## 7. Accessibility

### 7.1 Role map

| Widget | Focus item role | Name | State and value |
|---|---|---|---|
| Icon | none / image | label | â€“ |
| Button | button | text or label | checkable/checked (toggle), enabled |
| Switch, ToggleRow | switch | label | checkable, checked, description |
| Slider | slider | label | value text, min/max/step, increment/decrement/set-value |
| Select | combobox â†’ list â†’ list-item | label; option labels | value, expandable/expanded; item selected/index/count |
| Popover | groupbox | label | â€“ |
| Menu | list â†’ button | label; item labels | item index/count, description |
| Toast | text (live polite) + buttons | message; "Undo", "Dismiss" | â€“ |
| Card | groupbox + header button | title | expandable/expanded, enabled (locked) |
| Banner | text (live polite/assertive) | title + detail | â€“ |
| Dialog | groupbox | title | description = text |
| TitleBar | window-title-bar + buttons | title; caption names | â€“ |
| Meter, ProgressBar | progress-indicator | label | value, min/max |
| TextField | text-input | label | placeholder, read-only, description = error/hint |
| Segmented | radio-group â†’ radio-button | label; segment labels | checkable/checked, enabled |
| Tabs | tab-list â†’ tab; tab-panel | label; tab labels | item selected/index/count |
| Drawer | complementary / groupbox | title | â€“ |
| ReorderList | list â†’ list-item; grip button | label; row labels | item index/count; live announcements |

### 7.2 Slint gaps found (with the kit's workaround)

| # | Gap in 1.19.1 | Workaround | Reported to owner as |
|---|---|---|---|
| A1 | No `menu`, `menuitem` roles | list + button items, with position in set | known FastPass/Narrator difference |
| A2 | No `dialog`, `alertdialog`, no `aria-modal`, no way to hide the background subtree | groupbox with label and description; focus is trapped (S7), but Narrator's scan mode can still read the window behind | known |
| A3 | No `status`, `alert` roles | `accessible-live-region` polite/assertive on a text (S17). Whether AccessKit raises UIA live-region events that Narrator speaks: [U], owner check | known |
| A4 | No `listbox`/`option` naming beyond `list`/`list-item`; no `aria-activedescendant` | the active option takes real focus | â€“ |
| A5 | No `aria-describedby` link | the description text is copied into `accessible-description` | â€“ |
| A6 | No separate value text: a non-numeric `accessible-value` replaces the numeric value | value text wins (as `aria-valuetext`); UIA RangeValue may be missing on Slider [U] | owner check |
| A7 | AccessKit gives no Focus action to switch and radio-button roles (S18) | Tab works; Narrator's "set focus" on those may not | known |
| A8 | No programmatic "focus next" | Select's Tab closes and stays on the trigger | owner question 1 |
| A9 | Named slots are experimental (S12) | one `@children`: Card has fixed header parts, Popover fills the anchor box, Drawer has a fixed header and footer | â€“ |
| A10 | No inverse clip or shadow cut-out | outside-only shadow from four clipped casters (4.3) | owner question 6 |
| A11 | Components cannot read the window size | `KitRoot` feeds `KitWindow` | â€“ |
| A12 | A press outside a popup is swallowed (S5) | none | owner question 2 |
| A13 | Popups are not closed by a resize (S9) | `KitWindow` change closes them | â€“ |

---

## 8. Gallery

### 8.1 Page registry (`gallery/src/pages.rs`, written once by WP1)

```rust
pub(crate) const PAGES: &[(&str, &str, Status)] = &[
    ("themes", "Themes", Status::Ready), ("tokens", "Tokens", Status::Ready),
    ("glass", "Glass", Status::Ready),   ("shell", "Shell", Status::Ready),
    ("icon", "Icon", Status::Ready),     ("button", "Button", Status::Ready),
    ("switch", "Switch", Status::Ready), ("toggle-row", "ToggleRow", Status::Ready),
    ("slider", "Slider", Status::Ready), ("select", "Select", Status::Ready),
    ("popover", "Popover", Status::Ready), ("menu", "Menu", Status::Ready),
    ("toast", "Toast", Status::Ready),   ("card", "Card", Status::Ready),
    ("banner", "Banner", Status::Ready), ("dialog", "Dialog", Status::Ready),
    ("title-bar", "TitleBar", Status::Ready), ("meter", "Meter", Status::Ready),
    ("text-field", "TextField", Status::Ready), ("segmented", "Segmented", Status::Ready),
    ("tabs", "Tabs", Status::Ready),     ("drawer", "Drawer", Status::Ready),
    ("reorder-list", "ReorderList", Status::Ready), ("typical", "Typical screen", Status::Ready),
];
```

The `widgets` placeholder page and `ui/pages/placeholder.slint` are deleted by WP1. The nav column becomes a kit `ScrollArea` (24 entries do not fit 700 px).

### 8.2 Slots that remove shared-file conflicts

| Shared file | Pre-created by WP1 | Later packages edit |
|---|---|---|
| `gallery/ui/gallery.slint` | one import, one `if Gallery.page == "<id>": <X>Page { }` line and one `export { Demo<X> } from "pages/w-<id>.slint";` line per page | nothing |
| `gallery/src/pages.rs` | the full registry above | nothing |
| `gallery/ui/pages/w-<id>.slint` | a stub page (`PageHeader` + "in progress") and an empty `export global Demo<X> { }` | their own pages only |
| `gallery/src/demo/mod.rs` | dispatch `wire(app, ui)` and `command(page, args)` to `demo/<id>.rs` | nothing |
| `gallery/src/demo/<id>.rs` | `pub(crate) fn wire(..) {}` and `pub(crate) fn command(..) -> Result<Value, String> { Err("not implemented") }` | their own files only |
| `tests/ui/probe.slint` | imports every kit file (P0) and `export { <Family>Probe } from "p-<family>.slint";` per family | nothing |
| `tests/ui/p-<family>.slint` | `export component <Family>Probe inherits Window { }` stubs | their own probes only |
| `tests/tests/slint.rs` | `mod checks;` and a registry that concatenates `checks::<family>::checks()` | nothing |
| `tests/tests/checks/<family>.rs` | `pub fn checks() -> Vec<Entry>` returning one `SKIP:` entry | their own files only |
| `crates/nuk/ui/<family>.slint` | a stub with the final exported names and an empty body (so P0 compiles) | their own files only |
| `crates/nuk/src/{toast,reorder}.rs` | stubs with the final signatures and empty bodies (no `unimplemented!()`, so the workspace tests run) | WP4 / WP5 |
| `tests/tests/checks/title_bar.rs` | the Phase 2 P4 check moved here unchanged (it must keep passing) | WP5 |
| `gallery/scripts/shots-wp<N>.ps1` | â€“ | each package writes its own |
| `docs/design/phase-3-notes-wp<N>.md` | â€“ | each package writes its own |

### 8.3 Page layout and demo states

Each widget page shows, top to bottom: a header; a **state matrix** drawn with the skins (rest, hover, pressed, focus-visible, checked/selected, disabled, error where it applies), so a quiet inactive window shows every state; a **live demo** wired through `Demo<X>` and `demo/<id>.rs` (callbacks write `demo-event` log lines). Popups and transient states are driven by `Gallery.demo` (a string set by the control channel in every window); the page calls the widget's `show()`/`close()` from a `changed` handler.

| Page | Demo states (`demo <page> <state>`) |
|---|---|
| icon | `default` (all 38 at 16 and 12 px, in `text`, `dim`, `accent`) |
| button | `default`, `tooltip` (the bubble of the live "Rescan" button, shown from code; `demo-cmd button tooltip <show\|hide>`) |
| switch, toggle-row, slider, meter, text-field, segmented | `default`, `disabled` (meter: `default`, `peaks` with peaks in each zone, `progress`) |
| select | `default`, `open` (list open, option 2 active, one disabled), `open-long` (capped, scrolled), `empty` |
| popover | `default`, `open-start`, `open-end`, `open-flip` (anchor near the bottom) |
| menu | `default`, `open` (icons, two-line, heading, separator, badge, disabled) |
| toast | `default`, `toast` (text), `toast-undo`, `toast-long` (3-line clamp) |
| card | `default` (expanded, folded with summary, warn summary, active, locked, with switch and actions) |
| banner | `default` (all five tones, with action, dismissible, with progress) |
| dialog | `default`, `open`, `open-busy` |
| title-bar | `default` (with brand, status, actions, settings anchor), `settings-open` |
| tabs | `default`, `second` |
| drawer | `docked`, `overlay` (forced mode) |
| reorder-list | `default`, `lifted` (keyboard lift at gap 3), `dragging` (pointer mode state set from the demo) |
| typical | `default` (title bar, tabs, banner, 3 cards with toggles/sliders/segmented/select, a popover open, a toast) â€” the budget screen |
| glass (WP1 update) | `default` (material Ã— flags grid on the stripe board), `perf-regular-6`, `perf-lite-20` |

### 8.4 Control-channel additions (`gallery/src/control.rs`, WP1)

| Command | Effect | Result |
|---|---|---|
| `demo <page> <state>` | shows the page and sets `Gallery.demo` in every window | `{page, state}` |
| `demo-cmd <page> <argsâ€¦>` | `demo/<page>.rs::command` (e.g. `demo-cmd toast show-undo Moved to step 2`) | page-defined |
| `events [clear]` | the `demo-event` lines since the last clear | `{events: [{page, name, value}]}` |
| `glass full\|reduced\|off` | `ThemeStore::set_glass_quality` | `{quality, apply_ms}` |
| `geom <name>` | the physical rectangle a page reported with `Gallery.report-rect(name, â€¦)` | `{x, y, w, h}` |
| `stats <x> <y> <w> <h>` | mean and variance per channel of a region of the main window picture | `{mean: [r,g,b], var: [r,g,b], laplacian_var}` |
| `profile <x0> <y0> <x1> <y1> <n>` | `n` samples along a line | `{samples: [[r,g,b], â€¦]}` |
| `perf <frames>` | forces `frames` redraws of the main window (a `Gallery.perf-tick` toggled per frame and `request_redraw`), times `BeforeRendering` â†’ `AfterRendering` with the rendering notifier | `{p50_ms, p95_ms, frames}` |
| `ping` | now also `scale` | |

No command calls a focus API, moves the cursor or sends input (Phase 2 rule). Pictures stay `PrintWindow` of the gallery's own windows.

---

## 9. Tests

### 9.1 Headless probe checks (`nuk-tests`, `cargo test -p nuk-tests --test slint`)

Harness as Phase 2 (`init_no_event_loop`, `PASS`/`FAIL`/`SKIP` lines, exit 1 on a failure). Helpers in `tests/tests/checks/mod.rs` (WP1): `key(ui, Key)` (pressed + released through `Window::dispatch_event`, S20), `chord(ui, &[Key::Control], 'z')`, `settle()` = `mock_elapsed_time(0)` (runs change handlers, S19), `advance(ms)`, `find(ui, label)`, `find_role(ui, role)`. Each family's probe window exposes `out` properties for what the check reads (open, has-focus, the last callback value).

| Family (owner) | Checks |
|---|---|
| glass, tokens (WP1) | G1 `tokens.slint` default == resolved liquid-dark with the new tokens (P1 updated). G2 the S-D values arrive (`glass.regular.rim.mid`, light `specular.intensity`, level overrides). G3 `glass off` â†’ every level equals `solid`, noise 0 (through the store, read back from `Theme.t`). |
| focus (WP1) | F1 Tab onto a Button â†’ `focus-visible`; pointer click â†’ not; a key press afterwards â†’ visible. F2 `KitFocus.request("x")` focuses the widget with `focus-id` "x" and acks. F3 `FocusReturn::pop(&["fallback"])` with a missing opener focuses the fallback after `advance(16)`. |
| icon (WP1) | I1 the `nuk-tests` binary (read from `current_exe`) contains `nuk-icon:check` and `nuk-icon:chevron` but not `nuk-icon:eyedropper` or `nuk-icon:camera` (no probe uses them). I2 `Icon` with no label has role none; with a label, role image. |
| button (WP1) | B1 `mock_single_click` â†’ `clicked` once. B2 Enter â†’ clicked on press; Space â†’ clicked on release. B3 disabled: no callback, not reached by Tab, `accessible-enabled` false. B4 role button, label from text, label override, default action. B5 toggle flips `checked`, `accessible-checked`. |
| popover (WP1) | PO1 `toggle()` opens; `open` true; panel found by label (popup children, S11). PO2 Escape closes; the anchor Button has focus again. PO3 a click outside closes. PO4 placement: panel y = anchor bottom + 6; `align: end` right edges equal; `flip` with the anchor near the bottom opens upward; `room` = max(120, below). PO5 a `KitWindow.height` change closes. PO6 Tab from the last control inside lands on the first. PO7 `@children` inside the popup render (S12). |
| switch, toggle-row (WP2) | SW1 Space, Enter, click, default action flip; `toggled` value. SW2 role switch, checkable, checked, label. TR1 a click on the row text flips; TR2 label and description on the switch. |
| slider (WP2) | SL1 arrows Â±step, PageUp/Down Â±10 %, Home/End; clamp; snap. SL2 `mock_drag` on the thumb changes the value; `released`. SL3 double-click resets when `has-default`. SL4 value text, min/max/step, increment/decrement/set-value actions. SL5 the value box keeps its width while the value changes (R5). |
| meter (WP2) | ME1 role progress-indicator, value text; peak colour per zone (probe exposes the marker colour). ME2 ProgressBar indeterminate has no value. |
| text-field (WP2) | TF1 typed characters (dispatched key events) â†’ `text`, `edited`. TF2 Enter â†’ `accepted`. TF3 Escape with `clear-on-escape` clears and is accepted; without, it bubbles to a probe `FocusScope`. TF4 role text-input, placeholder, description = error. TF5 `KitFocus.text-editing` follows focus. |
| segmented (WP2) | SG1 Right/Left wrap and skip `state-only`; `selected`. SG2 only the checked segment is a Tab stop. SG3 roles radio-group/radio-button, checked. |
| select (WP3) | SE1 Down opens with the current option active. SE2 Down/Up skip disabled, stop at the ends; Home/End. SE3 Enter picks; `selected` fires only on change. SE4 Escape closes, trigger focused. SE5 Tab closes. SE6 hover then click picks. SE7 roles and states (combobox expanded, value; list-item selected, index, count). SE8 empty list text. |
| menu (WP3) | MN1 opened by keyboard focuses item 0. MN2 Down/Up wrap, skip separator/heading/disabled. MN3 Enter â†’ `activated(id)` and closed; anchor focused. MN4 Escape. MN5 roles: list, button items with index/count. |
| dialog (WP3) | DI1 `show()` â†’ Cancel focused. DI2 Tab cycles inside. DI3 Escape â†’ closes and `cancelled`; with `busy`, nothing. DI4 scrim click â†’ closes and `cancelled`. DI5 primary â†’ `accepted`, stays open. DI6 focus back on the opener after close. DI7 groupbox with label and description. DI8 Escape and Cancel close and fire `cancelled` once, OK fires `accepted` and stays open until `close()`, busy blocks Escape and Cancel. |
| drawer (WP3) | DR1 `auto` mode flips with `KitWindow.width` across 980. DR2 docked Escape closes, `opener-focus-id` focused. DR3 overlay: scrim click closes. DR4 overlay: Tab from Done lands on Close; Shift+Tab from Close lands on Done. DR5 `reserved-width` 460 docked, 0 overlay. DR6 roles. |
| toast (WP4) | TO1 `duration_for` (Rust unit test). TO2 `show` â†’ `KitToast.open`; `advance(4000 + 40n âˆ’ 1)` still open, `+1` closed. TO3 hold stops; release restarts in full. TO4 a new `show` replaces and restarts. TO5 Undo button â†’ undo runs once; Ctrl+Z through `KitRoot` runs it; not while `text-editing`. TO6 undo stays valid after dismiss, cleared by the next `show`. TO7 live region polite on the message. TO8 Dismiss by a click hides it and the next toast times out. TO9 a bare `Toast { }` compiles and sits at the bottom centre (R3). |
| tooltip (review gap R4) | TT1 a Button's tooltip shows 500 ms after the pointer rests (mock time: not at 499) and its text equals the property. TT2 pointer-out hides it; leaving before the delay shows nothing. TT3 a press hides it, the click still arrives, no bubble until the pointer has left and come back. TT4 Escape (through KitRoot) hides it, same hold-off. TT5 keyboard focus shows it after the delay; the focus moving on or Escape hides it. TT6 Switch and Slider show theirs, an empty tooltip shows nothing, the accessible description stays. TT7 placement: 6 px under the control, above near the bottom, inside the window, wrapped at 280 px. TT8 Select: a disabled option's reason shows after the delay and goes with the pointer or a press. |
| card (WP4) | CA1 header click/Enter/Space toggles `expanded`, `toggled`. CA2 locked: no toggle, `enabled` false. CA3 folded body not reachable by Tab. CA4 switch and actions callbacks. CA5 expandable/expanded roles. |
| banner (WP4) | BA1 action and dismiss callbacks. BA2 error â†’ assertive live region; others polite. |
| tabs (WP5) | TA1 Right/Left wrap, Home/End; `changed`; focus follows. TA2 only the current tab is a Tab stop. TA3 roles and item selected/index/count; TabPanel role. |
| title-bar (WP5) | P4 (Phase 2) still passes; TB1 role window-title-bar with the title as label. |
| reorder-list (WP5) | RL1 `ReorderMath` table (the BC `chainDrag.test.ts` cases). RL2 keyboard lift, Down Ã—2, Space â†’ `moved(1, 3)`; announcements text. RL3 Escape and Tab cancel. RL4 Alt+Down on a row â†’ `moved(i, i+1)`; ends are no-ops. RL5 `mock_drag` of the grip over the next row's lower half â†’ `moved`. RL6 `move_in` (Rust unit test). RL7 roles; grip label. |

Added by the Phase 3 audit follow-up (each fails without its fix; the audit's scratch probes AU3 to AU11 are ported into the families): RL2 and RL4 now move a real `VecModel` with `nuk::reorder::move_in` and prove the focus by pressing Space; RL7 also checks that a disabled grip's default action does not lift; SL6 and TF6 (a disabled slider, a read-only or disabled field, ignore the accessibility actions and keys); SE9, MN6, B2 and DI9 (an auto-repeated Enter or Space does not pick, activate, click or accept); SE10 (a disabled Select picks nothing); TO3 (also the focus on Undo holds), TO5 (Ctrl+Z in a real focused read-only `TextField`) and TO10 (an Undo that goes away with the focus does not hold later toasts); TA2 (`current` matches no tab) and TA4, SG4 (`focus()` and a `KitFocus` request reach the Tab-stop tab or segment); DR4 (docked: Tab leaves through Done, no trap) and DR7 (a wrong `initial-focus-id` falls back to the close button); F4 (a widget that cannot take the focus does not ack); G4 (the item budget of a surface and of a ghost Button, read from the generated code); PO3 (the press that closes a popup does not click the button under it) and PO4 (where the popup really lands, by pressing at its edges); TB1 (the title is one accessible node); ME1/ME3 (the sweep read from the element, the percentage value).

Rust unit tests: `nuk` resolver (quality ladder, overrides, new tokens in `LEAVES`/schema/both themes: the Phase 2 drift tests cover them), `nuk::focus`, `nuk::toast`, `nuk::reorder`, the gallery's new control-command parser cases.

### 9.2 Gallery control-channel checks (quiet mode, under `fg-watch`)

Every script starts the gallery with `--compare --size 880,700`, so each `shot` writes the dark main window and the light compare window (`<name>.png`, `<name>-compare.png`) into `docs/design/phase-3-shots/`. Per page and demo state: `demo <page> <state>`, wait 400 ms (longer than `motion.slow`), `shot`. Pass = every command `ok`, every PNG > 10 KB, and `run-watched.ps1` exits 0 (no foreground, window or cursor-clip change).

Objective checks on top of the pictures:

- WP1: the glass table of 4.3 (via `geom`, `stats`, `profile`), and the `perf` A/B of the glass page.
- WP2â€“WP5: for each live demo with a `demo-cmd` (e.g. `demo-cmd select pick deep`), the expected `demo-event` arrives through `events`.
- WP6: `perf 300` on `typical` with `glass full` and `glass off`: **p95(full) âˆ’ p95(off) â‰¤ 1.0 ms** (R6), at most 3 blurred surfaces on screen.

### 9.3 What stays headless-only and what stays manual

Real pointer hover and press feel, real keyboard input into an active window, screen readers, Windows settings and DPI cannot be scripted under the test-channel rule. They are the owner's (9.4).

### 9.4 Owner checks (manual; `cargo run -p nuk-gallery`, not quiet)

1. **Accessibility Insights for Windows, FastPass**, on every widget page in Liquid Dark and Liquid Light (switch with the title-bar chip): 0 failures except the known gaps A1â€“A3 and A6 (record each result in `docs/design/phase-3-owner-checks.md`).
2. **Narrator script** (Win+Ctrl+Enter, then Tab and the arrows), per page, expected speech:
   - Button: "Save, button"; toggle: "Preview, toggle button, off" [U wording].
   - Switch / ToggleRow: "Launch on Windows startup, switch, off", then Space: "on"; the hint is read as the description.
   - Slider: "Gain, slider, 12 dB"; arrows read the new value.
   - Select: "Noise model, combo box, collapsed, Standard"; Down: "expanded", then "Deep, 2 of 4, selected/not selected"; Enter: "Deep".
   - Popover: "Settings, group" when it opens; Escape: back on "Settings, button".
   - Menu: "Add filter â€¦ , button, 1 of 6" per item.
   - Toast: the message is spoken without moving the focus (live region, A3).
   - Card: "Denoise, button, expanded"; Enter: "collapsed".
   - Banner: an error banner is spoken when it appears.
   - Dialog: "Pair a new Switch?, group" and "Cancel, button" at open; Tab stays inside; Escape returns to the opener.
   - TitleBar: "Minimize, button", "Maximize, button", "Close, button".
   - Meter: "In, progress bar, âˆ’12 dB".
   - TextField: "Search settings, edit, Search settings" (placeholder); an error is read as the description.
   - Segmented: "Mode, radio button, Auto, selected, 1 of 3"; arrows move and speak.
   - Tabs: "Live, tab, selected, 1 of 4"; arrows.
   - Drawer: overlay: Tab never leaves the drawer; docked: Escape closes and the Settings button is spoken.
   - ReorderList: grip "Move Denoise, step 2 of 4, button"; Space: the lift announcement; Down: "Step 3 of 4."; Space: "Denoise moved to step 3."
3. **Pointer feel** in both themes: hover and press on every control; Select/Menu hover tracking; slider drag and double-click reset; reorder drag with auto-scroll; toast hold under the pointer.
4. **Windows settings:** Settings â†’ Accessibility â†’ Visual effects â†’ Animation effects off: popovers, toast, segmented thumb and drawer appear without motion. Transparency effects off: nothing changes until `nuk-shell` `system-appearance` exists (expected; the gallery's `glass off` command shows the target look).
5. **Scaling 125 % and 150 %:** focus rings not clipped, popovers placed under their anchors, the rim still a gradient (zoom in on a popover corner).
6. **Look:** compare `docs/design/phase-3-shots/*.png` with the live window over a light and a dark wallpaper.

---

## 10. Performance budget

| Item | Budget | Measured by |
|---|---|---|
| Typical screen (`typical` page), UI-thread p95 added by glass | â‰¤ 1.0 ms | WP6 `perf` A/B |
| Regular elevated surface | â‰¤ 0.15 ms | WP1 `perf-regular-6` slope |
| Lite surface (lit) | â‰¤ 0.03 ms | WP1 `perf-lite-20` slope |
| Blurred surfaces visible at once | â‰¤ 3 | design rule; the typical page has 2 (popover, toast) |
| Static screen | 0 added CPU (no timer runs: Toast's timer only while shown, ProgressBar only while indeterminate and visible, ReorderList's scroll timer only while dragging in the edge zone) | review |
| Exe size | measured once by WP6: gallery release build with and without the kit pages, recorded in the notes (S-D: glass features cost about 1.2 MB of renderer code once) | WP6 |

Estimate for the typical page [computed from the 4.3 element counts at about 0.009 ms per element]: 2 regular (â‰ˆ 0.30 ms) + 3 lit lite cards, title bar, segmented track and thumb (â‰ˆ 0.17 ms) + 8 unlit buttons (â‰ˆ 0.07 ms) â‰ˆ 0.55 ms.

---

## 11. Work packages

Waves: **WP1 â†’ (WP2 âˆ¥ WP3 âˆ¥ WP4 âˆ¥ WP5) â†’ WP6.** Each package owns exactly the files listed; a change to another package's file goes through the orchestrator. Wave-2 demo pages use only WP1 widgets and their own; pages that combine families come in WP6.

**Every package's check** (the common part; `<ids>` are its check ids):

```powershell
$env:RUSTFLAGS="-D warnings"; cargo build --workspace --all-targets; Remove-Item Env:RUSTFLAGS
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p nuk-tests --test slint | Select-String "^(PASS|FAIL|SKIP) (<ids>)"          # own checks: all PASS
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no hits (rule 8.3.1)
cargo build -p nuk-gallery
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-wp<N>.ps1   # exit 0
```

### WP1: foundation (wave 1)

| Owns | |
|---|---|
| `crates/nuk` | `themes/{liquid-dark,liquid-light,schema}.json`; `src/theme/{mod,tokens,parse,resolve}.rs` (new tokens, `set_glass_quality`, override effects); `src/lib.rs`; `src/focus.rs`; stubs `src/toast.rs`, `src/reorder.rs` (â†’ WP4, WP5); `Cargo.toml` (`png` dev-dependency); `ui/tokens.slint`, `ui/glass.slint`, `ui/glass/noise.png`, `ui/focus.slint`, `ui/root.slint`, `ui/icon.slint`, `ui/icons/*`, `ui/scroll.slint`, `ui/popup.slint`, `ui/button.slint`; stubs of every other family file (â†’ owners) |
| `tests/` | `ui/probe.slint`, `ui/p-*.slint` stubs (â†’ owners), own probes `p-{glass,focus,icon,button,popover}.slint`; `tests/slint.rs`, `tests/checks/{mod,glass,focus,icon,button,popover}.rs`, stubs `tests/checks/<family>.rs` (â†’ owners) |
| `gallery/` | `ui/gallery.slint`, `ui/state.slint`, `src/pages.rs`, `src/control.rs`, `src/app.rs`, `src/main.rs`, `src/demo/mod.rs`, own demos `src/demo/{icon,button,popover,glass}.rs`, stubs `src/demo/<id>.rs` (â†’ owners); `ui/pages/glass.slint` (v1 board), `ui/pages/w-{icon,button,popover}.slint`, stubs `ui/pages/w-<id>.slint` (â†’ owners); delete `ui/pages/placeholder.slint`; `scripts/common.ps1` (adds `$Shots3` = `docs\design\phase-3-shots`), `scripts/shots-wp1.ps1` |
| docs | `docs/design/phase-3-notes-wp1.md` |

Steps:

1. **Spike the two blockers first:** `@children` inside a `PopupWindow` (S12) and a `FocusScope` with both a `KeyBinding` and other children (4.5). Record the outcomes; adjust `Popover`/`KitRoot` per the stated fallbacks before going on.
2. Tokens: the S-D values and the three new tokens through file form, render form, `LEAVES`, schema, both themes; regenerate the `tokens.slint` literal; resolver ladder and `set_glass_quality`.
3. `glass.slint` v1 and the noise tile (`cargo test -p nuk -- --ignored write_noise_tile`, seeded); the glass page v1 board; the measurements of 4.3.
4. `focus.slint`, `root.slint`, `nuk::focus`, `focus_glue!`.
5. Icons: port the 38 paths into SVG files, `Icons`, `Icon`, `NOTICE.md`; test I1.
6. `scroll.slint`, `popup.slint`, `button.slint`.
7. Scaffolding of 8.2 (all stubs compile; every stub check prints `SKIP`).
8. Control commands of 8.4; `shots-wp1.ps1` (pages `glass`, `icon`, `button`, `popover`).

Check ids: `P0 P1 P2 P3 P4 P5 G1 G2 G3 F1 F2 F3 I1 I2 B1 B2 B3 B4 B5 PO1 PO2 PO3 PO4 PO5 PO6 PO7`. Plus the 4.3 table passes (recorded in the notes with the numbers), and `cargo test -p nuk-tests --test slint` prints `SKIP` (not `FAIL`) for every other family.

### WP2: controls (wave 2)

| Owns | `crates/nuk/ui/{switch,slider,meter,text-field,segmented}.slint`; `tests/ui/p-{switch,slider,meter,text-field,segmented}.slint`; `tests/tests/checks/{switch,slider,meter,text_field,segmented}.rs`; `gallery/ui/pages/w-{switch,toggle-row,slider,meter,text-field,segmented}.slint`; `gallery/src/demo/{switch,toggle_row,slider,meter,text_field,segmented}.rs`; `gallery/scripts/shots-wp2.ps1`; `docs/design/phase-3-notes-wp2.md` |
|---|---|

Widgets: Switch, ToggleRow, Slider, Meter (+ MeterScale, ProgressBar), TextField, Segmented. Check ids: `SW TR SL ME TF SG` (all numbered checks of 9.1).

### WP3: overlays (wave 2)

| Owns | `crates/nuk/ui/{select,menu,dialog,drawer}.slint`; `tests/ui/p-{select,menu,dialog,drawer}.slint`; `tests/tests/checks/{select,menu,dialog,drawer}.rs`; `gallery/ui/pages/w-{select,menu,dialog,drawer}.slint`; `gallery/src/demo/{select,menu,dialog,drawer}.rs`; `gallery/scripts/shots-wp3.ps1`; `docs/design/phase-3-notes-wp3.md` |
|---|---|

Widgets: Select, Menu, Dialog, Drawer. Check ids: `SE MN DI DR`. Record the outcome of the Drawer sentinel hop [U] (DR4).

### WP4: feedback (wave 2)

| Owns | `crates/nuk/src/toast.rs` (takes over the stub); `crates/nuk/ui/{toast,banner,card}.slint`; `tests/ui/p-{toast,banner,card}.slint`; `tests/tests/checks/{toast,banner,card}.rs`; `gallery/ui/pages/w-{toast,banner,card}.slint`; `gallery/src/demo/{toast,banner,card}.rs` (the gallery's `ToastQueue` lives in `demo/toast.rs`, attached to every window); `gallery/scripts/shots-wp4.ps1`; `docs/design/phase-3-notes-wp4.md` |
|---|---|

`KitToast` and the `KitRoot` Ctrl+Z binding are in WP1's `root.slint` with the contract of 5.9; a needed change goes through the orchestrator. Check ids: `TO CA BA` and `cargo test -p nuk toast`.

### WP5: navigation and lists (wave 2)

| Owns | `crates/nuk/src/reorder.rs` (takes over the stub); `crates/nuk/ui/{tabs,reorder,title-bar}.slint`; `tests/ui/p-{tabs,reorder,title-bar}.slint`; `tests/tests/checks/{tabs,reorder,title_bar}.rs`; `gallery/ui/pages/w-{tabs,reorder-list,title-bar}.slint`; `gallery/src/demo/{tabs,reorder_list,title_bar}.rs`; `gallery/scripts/shots-wp5.ps1`; `docs/design/phase-3-notes-wp5.md` |
|---|---|

Widgets: Tabs, ReorderList, TitleBar v1. WP1 already moved the Phase 2 P4 check, unchanged, into `checks/title_bar.rs`; WP5 owns that file and adds TB1. Check ids: `TA RL TB P4` and `cargo test -p nuk reorder`.

### WP6: integration and acceptance (wave 3)

| Owns | `gallery/ui/pages/typical.slint`, `gallery/src/demo/typical.rs`, `gallery/scripts/check-phase3.ps1`, `docs/design/phase-3-owner-checks.md` (the 9.4 checklist with result columns), `docs/design/phase-3-notes-wp6.md` |
|---|---|

Steps: the typical page (all families, both themes); `check-phase3.ps1` runs `shots-wp1..5` in sequence in one gallery process per page set, then the WP6 `perf` A/B; review all shots against the references and file fixes as orchestrator asks to the owning package; the exe-size measurement; the owner checklist document. Check: the phase done check (section 12) except the owner's part.

---

## 12. Phase 3 done check

```powershell
$env:RUSTFLAGS="-D warnings"; cargo build --workspace --all-targets; Remove-Item Env:RUSTFLAGS
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p nuk-tests --test slint | Select-String "^(FAIL|SKIP)"                          # no output
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no output
cargo build -p nuk-gallery
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-phase3.ps1
#   exit 0; "0 check(s) failed"; perf: p95(full) âˆ’ p95(off) â‰¤ 1.0 ms on `typical`;
#   docs\design\phase-3-shots\ holds <page>-<state>.png and -compare.png for every row of 8.3
```

Then the owner works through `docs/design/phase-3-owner-checks.md` (section 9.4: FastPass in both themes, the Narrator script, pointer feel, animation effects off, 125 %/150 %, look) and signs it.

---

## 13. Risks

| # | Risk | Mitigation |
|---|---|---|
| W-R1 | `@children` inside `PopupWindow` fails to compile or render (S12 [U]). Popover and Dialog depend on it (Select and Menu do not: they build their rows from a model). | WP1 step 1, before anything else. Fallback: Popover and Dialog become in-window layers like the Drawer (the element fills an area the app gives it, draws the panel on top, blocks the pointer with a scrim or a transparent `TouchArea`, and traps Tab with the sentinel pattern of 4.6); Escape and focus return then come from the kit (`KitFocus`) instead of Slint. More kit code, same public API. |
| W-R2 | The outside-only shadow costs more than budgeted or leaves visible corner seams. | Measured in WP1 (4.3); owner question 6 decides between dropping shadows on regular surfaces and accepting the shadow-through. |
| W-R3 | Popups swallow the outside press (S5); users must click twice to move from an open Select to another control. | Owner question 2. A Slint patch is out of scope (no fork in Phase 3). |
| W-R4 | Live regions are not spoken by Narrator through AccessKit (A3). | Owner check; fallback: move the focus-free announcement to a `FocusReturn`-style "announce" helper in Rust using UIA `RaiseNotificationEvent` from `nuk-shell` (later phase). |
| W-R5 | The Drawer sentinel hop (focus from a `changed` handler) races Slint's own focus move. | DR4 headless; fallback: `Timer` of 0 ms in the sentinel. |
| W-R6 | Unused icons get embedded (S25 [U] for globals). | I1; fallback in 4.7. |
| W-R7 | `i-slint-backend-testing` search API across popups or `dispatch_event` key handling differs from the window backend. | Headless results are checked again by the owner's manual pass; differences go to the notes. |
| W-R8 | The quiet compare window never becomes active, so real focus states cannot be shot. | Skins draw every state; focus behaviour is covered headlessly. |
| W-R9 | 24 nav entries and 19 pages make the gallery heavy to build. | Pages instantiate their content behind `if Gallery.page == â€¦` (already the pattern); only one page exists at a time. |

---

## 14. Questions for the owner

**Answered 2026-12-03: all six as recommended.** (1) Tab closes an open Select and keeps focus, a second Tab moves on. (2) An outside click only closes the popup. (3) An open Dialog blocks the title bar. (4) The kit owns the Drawer footer; "Reset allâ€¦" moves into the body. (5) Ship placeholder `track`, `field`, `on-danger`. (6) If the outside shadow costs > 0.05 ms per surface or seams, drop shadows on regular surfaces (popovers and dialogs keep theirs).

Original questions:

1. **Select and Tab.** Slint 1.19.1 cannot move the focus to "the next control" from code. With the list open, Tab closes it and the focus stays on the trigger; a second Tab moves on (the reference moves on with the first Tab). Accept?
2. **Clicks outside an open popup.** A click outside an open Popover, Select or Menu only closes it; it does not also press the control under the pointer (the web apps do both). Accept, or should the kit avoid `PopupWindow` (much more kit code, no Tab trap)?
3. **Dialog blocks the title bar.** While a Dialog is open, the title bar (drag, minimize, maximize, close) does not react, like a native modal dialog; Better-Mic keeps its title bar active. Accept?
4. **Drawer footer.** The overlay drawer's Tab trap needs a known first and last control, so the kit owns the header (title, close) and the footer (note, Done). esp32-procon-bridge's "Reset allâ€¦" confirm moves into the drawer body. Accept?
5. **New placeholder colours** `track`, `field`, `on-danger` (4.2): ship them in v0.1 for the Phase 4 editor to tune, as with the Phase 2 placeholders?
6. **Shadow fix fallback.** If the outside-only shadow measures more than 0.05 ms per surface or shows corner seams: drop the elevation shadow on regular surfaces (Popover, Menu, Select list, Toast keep the rim and hairline), or keep the plain shadow and accept the darker, greyer glass S-D measured (+17 LSB dark / +9 LSB light over white)?

---

## 15. Edits for the orchestrator (not made here)

- **phase-2-skeleton.md Â§6.2:** Phase 3 adds `focus_glue!` and `toast_glue!` as separate macros, not arms of `glue!`.
- **phase-2-skeleton.md Â§8.3:** `GlassSurface` gains the intent flags `tone`, `lit`, `raised`, `selected`, `edges`, and `GlassScrim`.
- **liquid-glass.md Â§1.5, Â§3.2, Â§3.3:** the S-D rim (R3), the outside-only shadow, the zero-mean noise tile on blurred levels only, the light rim and specular values, the per-level specular overrides.
- **DESIGN.md Â§4a:** `ui/` gains `focus.slint`, `root.slint`, `scroll.slint`, `popup.slint` (replacing `popover.slint`), `icons/NOTICE.md`; `src/` gains `focus.rs`, `toast.rs`, `reorder.rs`; Phase 3 ships 19 widgets (Icon, Button, Switch, ToggleRow, Slider, Select, Popover, Menu, Toast, Card, Banner, Dialog, TitleBar, Meter, TextField, Segmented, Tabs, Drawer, ReorderList).
- **DESIGN.md Â§1a "Icon":** the set is the apps' own glyphs; new icons from Lucide (ISC).

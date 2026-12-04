# HIG redesign: native-ui-kit v2 (design spec)

Status: design, December 3, 2026. Nothing here is built. **The owner answers the direction questions of section 4 first**; the build plan of section 11 assumes the recommended answers and says what changes if another option is picked.

Mockup of the proposed look: `docs/design/hig-mockup.html` (typical screen and Settings, dark and light; open it in a browser from its folder so the relative font path resolves).

Inputs:

- Apple Human Interface Guidelines, read on 2026-12-03 through Apple's documentation JSON (`https://developer.apple.com/tutorials/data/design/human-interface-guidelines/<page>.json`, the data behind `https://developer.apple.com/design/human-interface-guidelines/<page>`). Pages: Layout, Typography, Color, Materials, Icons, Motion, Accessibility, Dark Mode, Designing for macOS, Buttons, Toggles, Sliders, Segmented controls, Pop-up buttons, Pull-down buttons, Menus, Popovers, Sheets, Alerts, Tab views, Tab bars, Toolbars, Sidebars, Lists and tables, Text fields, Search fields, Progress indicators, Gauges, Disclosure controls, Windows, Color wells, Scroll views, Focus and selection, Keyboards, Settings, Feedback, Modality, Undo and redo. There is no separate "Liquid Glass" HIG page (`liquid-glass.json` returns 404); Liquid Glass guidance lives in Materials, Color and Layout, and in the WWDC25 sessions 219 "Meet Liquid Glass" and 356 "Get to know the new design system" (transcripts on their video pages).
- The kit: `docs/design/liquid-glass.md`, `phase-3-widgets.md`, `phase-4-themes-editor.md`, `phase-5-app-template.md`; `crates/nuk/ui/*.slint`, `crates/nuk/themes/*.json`, `crates/nuk/src/theme/{contrast,parse}.rs`; `templates/app/ui/pages/settings.slint`.
- Screenshots: `docs/design/phase-4-shots/` (typical, theme editor, every widget page) and `docs/design/phase-5-shots/` (generated app Home and Settings, both themes).
- Microsoft Learn: "Geometry in Windows 11" and "Title bar design" (for the parts HIG cannot cover on Windows).
- Slint 1.19.1 sources in the local Cargo registry; the bundled font files.

Claim marks, as in Phases 2 to 5, plus one:

- **[HIG *Page › Section*]**: what that HIG page says, read on 2026-12-03 from the JSON above. Quotes are verbatim; paraphrases keep the page's meaning. Section 15 lists the URLs.
- **[V]**: checked on 2026-12-03 in the named local file or source.
- **[U]**: unverified. The work package that first depends on it confirms it in its notes file.
- **[P]**: a value proposed here; the owner or the theme editor signs it off.
- **computed**: WCAG 2.x arithmetic with the method of phase-4 §4.1 (8-bit source-over, three Mica references per mode, typical / worst). Test C3 re-derives every number and is the authority.

---

## 0. Owner constraints applied (not reopened)

| Constraint | Effect in this spec |
|---|---|
| Keep the theme editor, theme files dropped in a folder and switched live, per-theme window material (Off / Acrylic / Mica / Mica Alt), the token system and `glue!`, the app template, load only what you use | v2 changes values, adds tokens and restyles `.slint` files. `ThemeStore`, `theme-files`, `theme-watch`, `nuk::theme::edit`, `glue!`, `theme_editor_glue!`, `window-backdrop` and the template mechanism stay. |
| JetBrains Mono Nerd Font is the UI font everywhere | The HIG type ramp is mapped onto it (section 5.3). No SF Pro, no second family. |
| Windows 11 only; SF Pro and SF Symbols must not ship | HIG principles with the kit's own SVG icons; new icons from Lucide (ISC), redrawn on the kit grid (section 5.8). |
| Liquid glass stays the material language | HIG Materials and Liquid Glass are the reference (section 5.6). Where HIG narrows the use of glass (content layer), that is direction question Q3. |
| Accessibility: WCAG AA (4.5:1 text, 3:1 UI), keyboard, visible focus, accessible names, Narrator; current checks stay | C3 keeps every v1 pair and gains the v2 pairs (section 10). The kit stays at WCAG even where HIG is looser (HIG allows 3:1 for bold text of any size [HIG *Accessibility › Vision*]; the kit does not). |
| Testing: quiet mode, control channel, focus watcher; no UI Automation | Every new check goes through `demo` / `demo-cmd` / `shot` and headless probes (section 10). |
| femtovg-wgpu, Slint `=1.19.1` | Every rendering claim is about it. |

---

## 1. Recommendation

1. **Restructure around two layers, as HIG does.** A *functional layer* of liquid glass (sidebar, unified toolbar, popovers, menus, sheets, alerts, toast) floats over a *content layer* of plain, standard-material fills (grouped sections, buttons, fields, switches). Today the kit puts lite glass on cards, buttons and segmented controls, which HIG asks not to do: "Don't use Liquid Glass in the content layer" [HIG *Materials › Liquid Glass*]. Content controls get glass only while they are being dragged (slider thumb), the HIG exception for "Sliders and Toggles" [same].
2. **Sidebar + content with a unified toolbar** replaces title bar + tabs: a full-height lite-glass sidebar on the left, a 48 px bar that holds the page title and toolbar groups, and the **Windows caption buttons kept on the right** (snap layouts stay). HIG asks not to build custom window UI and to use the system's window appearance [HIG *Windows › Best practices*, *macOS window states*]; on Windows the system's caption buttons are that appearance.
3. **macOS control sizes and shapes:** mini 20, small 24, regular 28, large 34, extra large 44 px. Mini, small and regular are rounded rectangles; large and extra large are capsules [HIG via WWDC25 356]. The regular size is HIG's default control size, 28 × 28 [HIG *Accessibility › Mobility*].
4. **The HIG macOS text styles in JetBrains Mono at the same pixel sizes** (Large Title 26 … Footnote 10), Regular and Bold faces only, zero tracking (a monospace keeps its grid), HIG line heights for one- and two-line labels and the font's natural leading for paragraphs. A system text-size factor from Windows ("Text size") scales content styles, not chrome, as HIG asks for text-size changes [HIG *Typography › Conveying hierarchy*].
5. **Accent used sparingly:** on prominent button fills, switch and checkbox "on" fills, slider fill, sidebar icons, selection markers and focus. Labels in bars and controls are monochrome [HIG *Color › Liquid Glass color*]. The built-ins keep their names and ids (`builtin:liquid-dark`, `builtin:liquid-light`) and are retuned, not renamed.
6. **New widgets that HIG patterns need:** Sidebar, Toolbar groups (in TitleBar), FormSection / FormRow (inset grouped form), Sheet, Checkbox, RadioGroup, SearchField, Spinner, MenuButton (pull-down). Existing widgets keep their names and APIs (additive properties); Dialog takes the HIG alert look, Select the pop-up button look, Card the disclosure-group look, Drawer the inspector look, Tabs the tab-view look.
7. **Settings follows the HIG Settings pattern:** panes (General, Appearance, About) chosen in the toolbar, the title showing the pane, the last pane restored, rows as an inset grouped form with mini switches [HIG *Settings › macOS*; *Toggles › Switches*].
8. **Tokens:** v1 names stay; HIG colour roles are mapped onto them (label = `text`, secondary label = `dim`, tertiary = `faint`, separator = `line` …). 22 new leaves, a handful of retuned values, `schema-version: 2` with a loader shim that reads v1 files. Pre-v0.1, so breaking is allowed; v2 ships as v0.1.0 and the two `.slint` field removals (`radius.pill`, `font.label-tracking`) are the only Slint-side breaks.
9. **Seven work packages in four waves** (section 11): WP1 foundation → WP2 controls ∥ WP3 overlays ∥ WP4 structure → WP5 editor ∥ WP6 template → WP7 integration and acceptance.

---

## 2. Requirements and constraints found

| # | Requirement | Source |
|---|---|---|
| R1 | Gap analysis per widget and pattern, ranked by visual impact | Brief |
| R2 | Direction questions with 2–3 options and a recommendation each, before any build | Brief |
| R3 | Design system v2 mapped onto the existing token schema; new tokens with editor rows | Brief; phase-4 §6.4 |
| R4 | Per-widget contract deltas; new widgets for HIG patterns | Brief |
| R5 | Template layout and Settings page per HIG; gallery shows v2 | Brief; phase-5 §5 |
| R6 | Migration: breaking changes listed, shim or version bump | Brief |
| R7 | C3 pair table, floors and screenshot checks carry over | Brief; phase-4 §4, §10 |
| R8 | Work packages in the style of phase-3 §11 | Brief |
| R9 | Load only what you use: one family per file; new widgets are new files | DESIGN §3b; phase-3 R4 |
| R10 | Only `glass.slint` reads `Theme.t.glass.*` | phase-3 R5 (grep rule) |
| R11 | Glass budget: ≤ 3 blurred surfaces visible; typical screen ≤ 1.0 ms UI-thread p95 added by glass | phase-3 R6, §10 |
| R12 | Static screen adds 0 CPU (no idle animation) | liquid-glass §5; phase-3 §10 |
| C1 | One `@children` per component, not under `if`/`for`; named slots experimental | phase-3 S12 |
| C2 | `cubic-bezier` arguments must be number literals: easing curves cannot come from tokens | [V] `i-slint-compiler-1.19.1/tests/syntax/basic/easing.slint:17-20` |
| C3 | `backdrop-blur` is a `Rectangle` property: a `Path` (a popover arrow) cannot blur | [V] liquid-glass F1 |
| C4 | Windows 11 rounds top-level windows at 8 px and in-page controls at 4 px; DWM owns the window corner | Microsoft Learn "Geometry in Windows 11" (8 px "top-level containers such as app windows, flyouts and dialogs"; 4 px "in-page elements such as buttons") |

## 3. Facts this spec depends on

| # | Fact | Mark |
|---|---|---|
| F1 | JetBrains Mono Nerd Font (bundled): units per em 1000, ascender 1020, descender −300, line gap 0 (natural line height **1.32 em**), x-height **550**, cap height 730, average advance **600** (every glyph 0.6 em). Two faces: Regular (400) and Bold (700), about 2.57 MB each. | [V] `head`/`hhea`/`OS/2` tables of `crates/nuk/ui/fonts/*.ttf`, read with a throwaway script; file sizes from the folder |
| F2 | Slint `Text` has `letter-spacing` and `line-height-factor` ("relative to the natural line height", default 1). | [V] `i-slint-compiler-1.19.1/builtin_elements.rs:1165-1190` |
| F3 | Slint easing names include `ease-out-back` = `cubic-bezier(0.34, 1.56, 0.64, 1.0)`, `ease-in-out-back`, `ease-out-elastic`, `ease-out-bounce`, and custom `cubic-bezier(...)`. | [V] `lookup.rs:978-993` |
| F4 | Whether `easing:` accepts a conditional between two easing literals (`cond ? ease-out : ease-out-back`) is not tested. The error for `easing: a` ("Cannot convert int to easing") shows it is a typed expression. | [U] WP1 spike |
| F5 | With Windows "Animation effects" off, Slint animations jump to their end. | [V] phase-3 S21 |
| F6 | Slint has accessible roles `checkbox`, `radio-button`, `radio-group`, `list`, `list-item`, `switch`, `tab`, `progress-indicator`, `text-input`, `window-title-bar`; no `menu`, `dialog`, `alert`, `toolbar`, `tree`. | [V] phase-3 S16, S18 |
| F7 | macOS does not support Dynamic Type; HIG asks apps to let people enlarge text "by at least 200 percent". | [HIG *Typography › macOS*; *Accessibility › Vision*] |
| F8 | Windows exposes a user text-scale factor (Settings › Accessibility › Text size), read through `Windows.UI.ViewManagement.UISettings.TextScaleFactor` with a `TextScaleFactorChanged` event. | [U] name and range (1.0–2.25) from memory; WP1 confirms |
| F9 | Windows title bars are 32 px by default and "Increase the size of the title bar to 48px when you include a searchbox". | Microsoft Learn "Title bar design" |
| F10 | The current look (screenshots): lite-glass capsule buttons at 32/28 px, a 44 px title bar with a hard 1 px line, tabs under it with accent text and underline, cards with glass rims and right-side chevrons, uppercase tracked section labels ("LEVELS", "DYNAMICS"), Settings as three stacked cards with labels above controls. | [V] `phase-4-shots/typical-*.png`, `phase-5-shots/*-settings.png` |

---

## 3b. What HIG says that the kit follows, and what does not carry over to Windows

Carries over (the spec relies on these):

- **Layers.** "Liquid Glass forms a distinct functional layer for controls and navigation elements — like tab bars and sidebars — that floats above the content layer" and "Don't use Liquid Glass in the content layer … An exception to this is for controls in the content layer with a transient interactive element like Sliders and Toggles" [HIG *Materials › Liquid Glass*]. "Use Liquid Glass effects sparingly" [same].
- **Variants.** Regular for "components [that] have a significant amount of text, such as alerts, sidebars, or popovers"; clear only "over visually rich backgrounds", with "a dark dimming layer of 35% opacity" when the content is bright [same]. Thicker materials give better contrast for fine text [HIG *Materials › Standard materials*].
- **Colour on glass.** "Apply color sparingly … To emphasize primary actions, apply color to the background rather than to symbols or text … Refrain from adding color to the background of multiple controls"; bars use "a monochromatic color scheme"; "Liquid Glass appears more opaque in larger elements like sidebars" [HIG *Color › Liquid Glass color*].
- **Scroll edge effect** instead of hard dividers under toolbars: "Only use a scroll edge effect when a scroll view is behind floating interface elements. Apply one scroll edge effect per view" [HIG *Scroll views › Scroll edge effects*]; "replacing hard dividers with subtle blur" [WWDC25 356].
- **Shapes.** "Fixed shapes have a constant corner radius. Capsules use a radius that's half the height of the container. And concentric shapes calculate their radius by subtracting padding from the parent's" … "in dense desktop environments, [capsules are] best used for standout actions" … "On macOS, Mini, Small, and Medium controls will continue using rounded rectangles … Large controls will now use capsule shapes, alongside the new X-Large size" … "use a concentric shape with a fallback radius" [WWDC25 356].
- **Sizes.** macOS default control size 28 × 28 pt, minimum 20 × 20; about 12 pt of padding around bezeled elements and about 24 pt around unbezeled ones [HIG *Accessibility › Mobility*]. macOS text: default 13 pt, minimum 10 pt [HIG *Typography › Ensuring legibility*].
- **Hierarchy.** Order by importance, leading and top first; align and indent; group with negative space, container shapes or separators; progressive disclosure [HIG *Layout › Visual hierarchy*]. Avoid controls or critical information at the bottom of a window [HIG *Layout › macOS*].
- **Motion.** "Add motion purposefully"; "Make motion optional"; "In apps, generally avoid adding motion to UI interactions that occur frequently"; "Let people cancel motion" [HIG *Motion › Best practices*, *Providing feedback*]. With Reduce Motion: tighten springs, replace x/y/z transitions with fades [HIG *Accessibility › Cognitive*].
- **Focus.** "In general, use a focus ring for a text or search field, but use a highlight in a list or collection" [HIG *Focus and selection*].

Does not carry over (and the Windows answer):

| HIG item | Why not on Windows | Kit answer |
|---|---|---|
| Menu bar, App menu, Settings item in the App menu | No global menu bar | Settings in the sidebar and `Ctrl+,`; every toolbar command also reachable by keyboard |
| Traffic-light window controls on the left | Windows caption buttons own snap layouts (hover flyout through `HTMAXBUTTON`, phase-2 chrome) | Q1 |
| SF Pro, SF Symbols | Apple-platform licence | JetBrains Mono, own SVG icons (Lucide for new ones) |
| Dynamic Type sizes | Not on macOS either (F7) | Windows Text size factor (F8) on content styles |
| Key / main / inactive window appearances | Windows has active / inactive; Mica falls back to a flat colour when inactive | No change: the kit already follows DWM |
| Desktop tinting (graphite accent), spring loading, force click, detachable popovers | No equivalent | Dropped |
| User accent colour overriding the app accent [HIG *Color › macOS*] | Windows has a user accent colour too | Optional, Q6 (c) |
| Window corner concentricity (macOS windows have large radii) | DWM rounds at a fixed 8 px (C4) | Flush full-height sidebar (no floating inset sidebar); concentric radii start from 8 px only where a surface touches the window corner |

---

## 4. Gap analysis

### 4.1 Top ten by visual impact

Rank = how much of a typical screen changes. "Today" from the code and screenshots (F10).

| # | Area | Today | HIG | v2 |
|---|---|---|---|---|
| 1 | **App structure** | 44 px title bar (brand, status, actions, caption buttons) + a tab row with accent text and underline; the gallery has a plain list column | Sidebar for top-level areas: "Consider taking advantage of larger spaces to switch from a Tab bars to a Sidebars" [HIG *Layout › Size classes*]; toolbar in the window frame "below or integrated with the title bar", items without bezels [HIG *Toolbars › macOS*]; a useful window title, not the app name [HIG *Toolbars › Titles*] | Full-height lite-glass sidebar + 48 px unified bar (page title, toolbar groups, caption buttons on the right) |
| 2 | **Glass in the content layer** | Cards, standard buttons and segmented tracks are lite glass with rims and specular | "Don't use Liquid Glass in the content layer" [HIG *Materials*] | Content = flat fills (`surface`, `fill`, `field`, `track`); glass only on the functional layer; slider thumb turns to glass while dragged |
| 3 | **Settings and forms** | Stacked cards; label above each control; full-size switches at the far right of wide rows; buttons in a row | Panes in a toolbar, title shows the pane, last pane restored [HIG *Settings › macOS*]; "Within a grouped form, consider using a mini switch" [HIG *Toggles › Switches*] | Inset grouped form (FormSection / FormRow: label leading, control trailing, inset separators), mini switches, pane picker in the toolbar |
| 4 | **Control shape and size** | Everything a capsule at 32 (normal) / 28 (small) | Rounded rects for mini/small/regular, capsules for large and XL and standout actions [WWDC25 356]; default 28 [HIG *Accessibility*] | Five sizes, shape by size (`radius.capsule-from`), regular 28 |
| 5 | **Accent use** | Teal text on tabs, checked labels, the Settings button, selected Segmented label, Undo, card rims | Colour sparingly, on the background of prominent controls, not on text; monochrome bars [HIG *Color › Liquid Glass color*]; one or two prominent buttons per view [HIG *Buttons › Style*] | Accent on fills and indicators only; labels `text`/`dim` |
| 6 | **Type hierarchy** | Five sizes (10/11/13/15/20); semibold everywhere for titles; uppercase tracked section labels | Eleven text styles with weight, size and line height; hierarchy by weight, size and colour; few typefaces [HIG *Typography*] | Ten styles on JetBrains Mono (section 5.3); sentence-case section headers in Footnote Bold, `dim` |
| 7 | **Modals** | One `Dialog` (460 px thick glass, title 15 semibold, buttons right) for every modal | Alerts: title, optional informative text, up to three buttons, Esc cancels, destructive style, primary on Return [HIG *Alerts*, *Buttons › Role*]; sheets: "cardlike view with rounded corners that floats on top of its parent window. The parent window is dimmed" [HIG *Sheets › macOS*] | Dialog takes the alert anatomy; new Sheet for tasks |
| 8 | **Toggles** | One 32 × 18 switch: `accent-soft` track with an accent ring, accent knob; no checkbox, no radio | Switch for emphasised settings, checkbox for hierarchies and lists, radio for 3–5 exclusive options; mini switch in form rows; obvious state differences, not colour alone [HIG *Toggles*] | Switch (regular 40 × 24, mini 32 × 18) with a filled accent track and a white knob; new Checkbox and RadioGroup |
| 9 | **Bars and edges** | A hard 1 px line under the title bar; the status line at the window bottom (gallery) | Scroll edge effect instead of dividers; avoid information at the bottom of a window [HIG *Scroll views*; *Layout › macOS*] | `ScrollEdge` fade under the bar; nothing important at the bottom |
| 10 | **Popovers, menus, pop-up buttons** | Popover without arrow, 6 px under the anchor; Select is a text-field-like box with a chevron; menu rows 34 px, uppercase headings | Popover arrow "points as directly as possible to the element that revealed it" [HIG *Popovers*]; pop-up button for exclusive choices, pull-down for commands [HIG *Pop-up buttons*, *Pull-down buttons*]; title-case items, ellipsis, checkmarks, destructive items in red [HIG *Menus*, *Pull-down buttons*] | Popover arrow (Q8), Select as a pop-up button, compact menu rows (24), MenuButton |

### 4.2 Every widget and pattern

| Widget / pattern | Today (phase-3/4 contract) | HIG says | Gap (H high, M medium, L low) |
|---|---|---|---|
| Button | 4 kinds; normal 32, small 28; capsule; standard = lite glass, lit on hover; primary accent glass with specular | Style, content, role; prominent style for the most likely action, one or two per view; "Use style — not size — to visually distinguish the preferred choice"; press state required; hit region; push buttons; trailing ellipsis when it opens another view; destructive uses red; never primary on a destructive action [HIG *Buttons*] | H: glass in content, sizes, shapes, ellipsis rule |
| Switch / ToggleRow | 32 × 18; accent-soft track + accent ring; knob dim/accent; row label above hint | Switch vs checkbox vs radio; mini switch in grouped forms; state not by colour alone; switch colour may be the app accent with enough contrast against the off state [HIG *Toggles*] | H |
| Checkbox, Radio | missing | macOS checkbox (on / off / mixed) and radio buttons (2–5 options) [HIG *Toggles › macOS*] | H (missing) |
| Slider | 4 px track, 14 px round thumb with `line-strong` ring | Linear thumb "a narrow lozenge shape"; tick marks with labels; live feedback; optional text field and stepper; min on the leading side [HIG *Sliders*]; glass while active [HIG *Materials*] | M |
| Segmented | 24 px capsule track with lite glass, raised glass thumb, checked label accent semibold | Equal-width segments; text or images, not both; nouns, title case; ≤ 5–7 segments; use a tab view, not a segmented control, for view switching in the window body; segmented control fits toolbars and inspectors [HIG *Segmented controls*] | M |
| Select | field-like trigger (fill + border), chevron; list = regular glass menu | Pop-up button: flat list of exclusive options, useful default, predictable via a label [HIG *Pop-up buttons*] | M (look) |
| Menu | rows 34, two-line items, uppercase headings, badges | Title-case labels, no articles, ellipsis for more input, unavailable items shown dimmed, icons sparingly and uniformly, grouping with separators, checkmarks for toggled attributes, submenus sparingly [HIG *Menus*]; destructive items in red [HIG *Pull-down buttons*] | M |
| Pull-down button | missing (apps pair a Button with a Menu) | Commands related to the button; ≥ 3 items [HIG *Pull-down buttons*] | M (missing) |
| Popover | no arrow, 6 px gap, 14 px radius, regular glass | Arrow toward the source; no popover cascade; nothing over a popover except an alert; save work on auto-close; not for warnings [HIG *Popovers*] | M |
| Toast | regular glass at the bottom centre; 4000 + 40 ms/char; hold on hover/focus; Undo | No HIG toast. Feedback: "Consider integrating status feedback into your interface"; "Minimize use of time-boxed interface elements … Prefer dismissing views with an explicit action" [HIG *Feedback*; *Accessibility › Cognitive*]; undo must show its result [HIG *Undo and redo*] | L (keep, retune: capsule; the timer stays 4000 + 40 ms/char; Ctrl+Z after it hides already works) |
| Card | lite glass with rim; header 32; chevron at the right (BM at left); title semibold; active = accent rim | Disclosure triangle "points inward from the leading edge when its content is hidden and down when its content is visible" [HIG *Disclosure controls*]; grouping via container shapes [HIG *Layout*] | H (look, glass, chevron side) |
| Banner | flat `surface`, 3 px tone edge at the left, bold headline | Status integrated in the interface; not colour alone [HIG *Feedback*; *Color › Inclusive color*] | L–M (tone icon instead of the colour edge) |
| Dialog | thick glass 460, title 15 semibold, text dim, buttons right, primary last | Alert anatomy (title, informative text, ≤ 3 buttons; Esc/Cmd-. cancel; avoid OK unless informational; destructive style; Cancel when destructive) [HIG *Alerts*] | M–H |
| Sheet | missing | Cardlike, parent dimmed, reasonable default size, Cancel/Done, not all three of Cancel/Done/Back [HIG *Sheets*] | H (missing) |
| TitleBar | 44 px, lite glass, bottom edge rim, brand + status + app children + caption buttons | Toolbar in the frame, items without bezel, groups leading / centre / trailing, title per window, `.prominent` for the key action, no switches/checkboxes in toolbars [HIG *Toolbars*; *Toggles › macOS*] | H |
| Tabs | bar 44, tab capsules, selected = accent text + 2 px underline | Tab view: "tabbed control appears on the top edge of the content area", ≤ 6 tabs; app sections belong in a sidebar [HIG *Tab views*; *Layout*] | H (app level) / M (in content) |
| Drawer | docked 460 px / overlay with scrim; header, body, footer (note + Done) | macOS inspectors are trailing sidebars; HIG has no drawer [HIG *Sidebars*] | M (look) |
| Sidebar | missing (the gallery's nav column is app code) | Two levels max, group titles, familiar symbols, icon colour with purpose (accent by default), hide on narrow windows, no critical items at the bottom; macOS sizes small/medium/large [HIG *Sidebars*] | H (missing) |
| Forms (inset grouped) | missing (cards + labels above) | Grouped table/list styles; settings rows [HIG *Lists and tables › Style*; *Settings*] | H (missing) |
| Meter / ProgressBar | 6 px track, zones; 4 px bar; indeterminate bar | Level indicator capacity style, fill colour for significant parts [HIG *Gauges › macOS*]; spinner for background work, determinate when possible [HIG *Progress indicators*] | L–M (Spinner missing) |
| TextField | 30–32 px, radius 10, `field` + `line-strong`, accent border + ring on focus | Hint text, size to expected text, evenly spaced, tab order, validation [HIG *Text fields*]; focus ring for text fields [HIG *Focus and selection*] | M (size, radius) |
| Search field | TextField with a search icon | Search icon, Clear button, placeholder; start searching as people type [HIG *Search fields*] | M (missing clear button) |
| ReorderList | grip leading, 2 px accent drop line, regular-glass ghost pill | Lists: edit when it makes sense, feedback on selection [HIG *Lists and tables*] | L |
| Tooltip | solid bubble, 500 ms | macOS shows a tooltip on hover [HIG *Buttons › Content*] | L |
| ScrollArea | overlay thumb 6 px | Make scrollability apparent; scroll edge effect [HIG *Scroll views*] | L–M |
| ColorField | capsule trigger with swatch + hex, picker popover | Color well; highlight when active [HIG *Color wells*] | L |
| Theme editor | tabs, rows, list column | Sidebar list of themes, toolbar actions, panes [HIG *Sidebars*, *Toolbars*] | M (inherits the new parts) |
| Icon | 16 px grid, stroke 1.5, round caps | Consistent size, detail and stroke; match weight to adjacent text; optical centring with padding; vector; alternative text [HIG *Icons*] | L |
| Focus ring | 2 px accent outside, inset in popups and lists | Ring for text fields, highlight in lists [HIG *Focus and selection*] | L (WCAG keeps the inset ring in lists, plus the highlight) |
| Motion | fast 120 / normal 150 / slow 300 ms, ease-out, fades | Purposeful, optional, brief; springs tightened with Reduce Motion [HIG *Motion*; *Accessibility*] | M |
| Window / caption buttons | Windows caption buttons, snap layouts | Avoid custom window UI [HIG *Windows*] | none (keep) |

---

## 5. Direction questions for the owner

Each has a recommendation; the rest of the spec assumes it. "Rules out" says what the choice closes.

### Q1. Window controls

| Option | Cost | Risk | Rules out |
|---|---|---|---|
| **(a) Windows caption buttons on the right, snap layouts kept (today)** | none | none | macOS look of the window frame |
| (b) macOS traffic lights on the left (12 px dots: close, minimize, zoom) | redraw the three buttons; move the drag region; the sidebar header holds them | **Snap layout flyout lost** (it hangs on `HTMAXBUTTON` hit-testing of a button where Windows expects it); users' Windows muscle memory; Narrator still says "Close, button" | Snap layouts on hover; Windows 11 consistency |
| (c) Windows buttons, restyled as a glass capsule group | custom painting of the three buttons | Departs from the system look that both HIG and Windows ask for | – |

**Recommendation: (a).** HIG itself says "Avoid creating custom window UI" and "Make sure custom windows use the system-defined appearances" [HIG *Windows*]. On Windows the system appearance is the caption buttons.

### Q2. App structure

| Option | Cost | Risk | Rules out |
|---|---|---|---|
| **(a) Full-height sidebar + content, unified 48 px bar (title + toolbar groups + caption buttons)** | new Sidebar and toolbar parts; TitleBar API additions; template and gallery relayout | Title-bar hit-testing over the sidebar header and between toolbar groups (WP1 spike S3); narrow windows need the sidebar to collapse | Tabs as top-level navigation |
| (b) Keep title bar + tabs, restyle only | least work | Misses the largest HIG change; apps with 4+ areas crowd the tab row | – |
| (c) Adaptive: sidebar when the window is ≥ 760 px wide, a compact icon rail below | (a) + a rail mode | More states to test | – |

**Recommendation: (a)**, with the sidebar collapsing to hidden (not a rail) below 760 px and a toolbar toggle (`panel-left` icon) to show it as an overlay, as HIG suggests ("Consider automatically hiding and revealing a sidebar when its container window resizes" [HIG *Sidebars › macOS*]). Settings is a sidebar item (and `Ctrl+,`), not pinned to the bottom ("Avoid putting critical information or actions at the bottom of a sidebar" [same]). Inside Settings the panes sit in the toolbar (section 8.2).

### Q3. Glass on the content layer

| Option | Cost | Risk | Rules out |
|---|---|---|---|
| **(a) HIG: glass only on the functional layer (sidebar, bar, toolbar groups, popovers, menus, select lists, sheets, alerts, toast, inspector overlay); content controls flat; slider thumb becomes glass while dragged** | restyle Button, Card, Segmented; GlassSurface used by fewer widgets | Less "glassy" at rest; the owner's liquid look concentrates in bars and overlays | Rims and specular on cards and buttons |
| (b) Keep lite glass on cards, buttons and segmented tracks (today) | none | Contradicts HIG Materials; busy screens | – |
| (c) Flat content, but cards keep a faint rim (no specular, no blur) | a rim-only flag | Half-way: neither HIG nor today | – |

**Recommendation: (a).** It is also cheaper: the typical screen loses about 14 lit or unlit lite surfaces (phase-3 §10 estimate: 3 lit cards ≈ 0.09 ms, 8 unlit buttons ≈ 0.07 ms) and gains a lit sidebar and two or three toolbar groups (≈ 0.06 ms).

### Q4. Control shapes

| Option | Cost | Risk | Rules out |
|---|---|---|---|
| **(a) HIG macOS: rounded rectangles for mini/small/regular, capsules for large and XL; toolbar groups and the search field in the toolbar are capsules** | one token `radius.capsule-from` (34) replaces `radius.pill` | none | the all-capsule look |
| (b) All capsules (today's `pill: true`) | none | Capsules everywhere in a dense desktop layout, which HIG reserves for standout actions [WWDC25 356] | – |
| (c) All rounded rectangles, Windows-like (4 px) | value change | Loses the Liquid Glass identity | capsules |

**Recommendation: (a).** A theme can still pick (b) with `capsule-from: 0` or (c) with `capsule-from: 999`; the token makes the three options a theme choice, not a code fork.

### Q5. Density

| Option | Cost | Risk | Rules out |
|---|---|---|---|
| **(a) macOS sizes: mini 20, small 24, regular 28, large 34, XL 44; list rows 28; form rows ≥ 40** | `size.*` values and new leaves | Mono labels are 0.6 em per character (F1), so 28 px buttons with long labels get wide; WP2 checks every gallery label fits | today's roomier look |
| (b) Keep 32 / 28, add large and XL | additive only | Heavier than macOS; mixed rhythm | – |
| (c) A density token (compact = (a), comfortable = (b)) | two value sets in each theme | Doubles the screenshot matrix | – |

**Recommendation: (a)**, in tokens, so a theme can still grow them (the editor's Layout tab).

### Q6. Accent usage and built-in themes

Accent:

| Option | Rules out |
|---|---|
| **(a) HIG: accent on fills and indicators only (prominent buttons, switch/checkbox on, slider fill, sidebar icons, selection marker, focus, links); labels monochrome** | teal text labels |
| (b) Today: accent text for selected tabs, checked buttons, Segmented, Settings button | – |

Built-in themes:

| Option | Cost | Risk |
|---|---|---|
| **(a) Keep "Liquid Dark" / "Liquid Light" and their ids; retune values for v2** | value edits | none: persisted selections (`%APPDATA%\<app>\nuk\theme.json`) and user themes' `extends: "builtin:liquid-dark"` keep working |
| (b) Rename (for example "Glass Dark" / "Glass Light") with an id alias | alias table in the store, editor, persisted file | every existing reference needs the alias forever |
| (c) (a) plus an optional "follow the Windows accent colour" switch (`accent-source: theme \| system`), with the contrast floor clamping a system accent that fails | Windows `UISettings.GetColorValue(Accent)` in `nuk-shell` `system-appearance`; a resolver clamp | a user accent that fails 3:1 must be darkened or lightened by the resolver |

**Recommendation: accent (a); themes (a)**, and (c) later as its own small package (it mirrors HIG's user accent colour [HIG *Color › macOS*] but is not needed for v2).

### Q7. Motion

| Option | Cost | Risk | Rules out |
|---|---|---|---|
| (a) None beyond today's fades and 120–300 ms eases | none | Feels static next to HIG's springs | – |
| **(b) Springs on spatial moves only: switch knob, segmented thumb, sidebar show/hide, sheet and alert appear (scale 0.96 → 1 + fade), popover appear (scale 0.98 → 1), slider thumb glass grow; colour changes stay 120 ms ease-out; nothing animates at rest** | kit curve constants; one `motion.spring` token if F4 holds | Overshoot can look cheap if too big: the kit curve overshoots about 5 % [P] | elastic or bouncy motion |
| (c) Liquid: morphing glass between controls, pointer-following specular, elastic deformation | large; needs continuous redraw | Breaks the static-screen 0 CPU rule (liquid-glass §1.7) | – |

**Recommendation: (b)**, honouring HIG's "generally avoid adding motion to UI interactions that occur frequently" (hover and press stay colour-only) and "Let people cancel motion" (every transition is interruptible: a new target restarts the animation). With Windows animation effects off, Slint jumps every animation (F5) and the resolver sets `motion.*` to 0.

### Q8. Sheets vs dialogs; popover arrows

Modals:

| Option | Cost | Risk |
|---|---|---|
| **(a) Two components: `Dialog` takes the HIG alert anatomy (≤ 3 buttons, title, informative text, optional icon); new `Sheet` for tasks (title, body, Cancel / Done at the bottom trailing)** | new `sheet.slint`; Dialog restyle (API kept) | none |
| (b) One `Dialog`, restyled only | least work | Long tasks in a small alert-like card |

Popover arrow:

| Option | Cost | Risk |
|---|---|---|
| **(a) Arrow on Popover (14 × 7 px), none on Menu, Select list and MenuButton lists (macOS menus have none)** | an arrow element on the popover edge, flipped with placement | The arrow cannot blur (C3): it is drawn with the composite colour of the tint over a mid backdrop, so it shows a seam over high-contrast content; spike S1 measures it. Fallback (b) |
| (b) No arrows (today) | none | HIG asks for the arrow [HIG *Popovers*] |

**Recommendation: (a) and (a)**, arrow subject to spike S1 (pass = the arrow-to-panel seam is ≤ 6 LSB over the `glass` page's grey and app-replica backdrops).

### Q9. Toggle style

| Option | Rules out |
|---|---|
| **(a) Switch for settings that matter (regular in a section header, mini in form rows), checkbox for lists and dependent options, radio group for 3–5 exclusive options** [HIG *Toggles › macOS*] | – |
| (b) Switch only (today) | checklists, mixed states |
| (c) Checkbox only (Windows-like) | the macOS look |

**Recommendation: (a).** Switch look: filled accent track when on, white knob in both states, a `line-strong` border on the off track so the off state meets 3:1 (section 10).

### Q10. Typography scale

| Option | Risk |
|---|---|
| **(a) HIG macOS styles 1:1 in px (26/22/17/15/13/13/12/11/10), Regular and Bold faces, zero tracking, HIG line heights for labels, natural leading for paragraphs** | Mono looks larger than SF at the same size (x-height 0.55 em, F1); the ramp stays legible at 10 px |
| (b) Ramp shrunk by one step above Body (24/20/16/14) to offset Mono's width | departs from HIG's numbers; tighter titles |
| (c) Keep today's five sizes | no hierarchy gain |

Sub-question: add a **SemiBold** face (+≈ 2.6 MB per app binary, by F1's file sizes) so Headline and emphasised styles can be 600 instead of Bold 700? **Recommendation: (a), no SemiBold face** (load only what you use; Bold reads clearly in Mono).

### Q11. Capitalisation

HIG uses title-style capitalisation for buttons, menu items, segment labels and window titles [HIG *Buttons › Content*; *Menus › Labels*; *Segmented controls › Content*], sentence style for slider labels ending with a colon [HIG *Sliders › macOS*]. Windows uses sentence case. Phase 5 copy is sentence case ("Edit themes…").

| Option |
|---|
| **(a) HIG: Title Case for buttons, menu items, segments, toolbar titles and pane names; sentence case for descriptions, hints and row labels** |
| (b) Keep Windows sentence case everywhere |

**Recommendation: (a)**, applied to kit strings (`@tr("Done")`, "Open the File in Its Folder…") and to the template; apps choose their own.

### Q12. Token names

| Option | Cost | Risk |
|---|---|---|
| **(a) Keep v1 names; map HIG roles onto them (section 6.2); add only new leaves** | none for theme files | Names differ from HIG vocabulary (documented in the editor's row descriptions: "text — Label") |
| (b) Rename to HIG roles (`label`, `label-2`, `separator` …) with a v1 alias table | parser aliases, editor writes new names, every widget edited | Every user theme and app reading `Theme.t.text` changes; long alias tail |

**Recommendation: (a).**

---

## 6. Design system v2

### 6.1 Layers

| Layer | What | Material |
|---|---|---|
| Window | Mica / Mica Alt / Acrylic / none (per theme, unchanged) + `bg` | DWM |
| Content | page, grouped sections, rows, buttons, fields, switches, sliders, meters, text | flat fills: `surface`, `fill`, `field`, `track`, `thumb`, `selection` |
| Functional (bars) | sidebar (and the bar's sidebar header above it), toolbar groups, inspector (docked) | glass `lite` (no in-window blur: no content scrolls under it). The bar itself has no background over the content column: "Reduce the use of toolbar backgrounds and tinted controls" [HIG *Toolbars › Best practices*] |
| Functional (floating) | popover, menu, select list, MenuButton list, toast | glass `regular` |
| Modal | sheet, alert (Dialog), inspector overlay | glass `thick` over `glass.scrim` |
| Over media | compare grip, chips over video (later, `nuk-glass`) | glass `clear` (+ a 35 % dim layer when the content is bright, per HIG) |

Rule (review and grep): a content-layer widget file does not import `glass.slint`. Exceptions: `slider.slint` (thumb while dragged), `segmented.slint` (toolbar variant), `button.slint` (toolbar variant through `ToolbarGroup`, see 7.2).

### 6.2 Colour roles

HIG macOS dynamic colours [HIG *Color › macOS*] mapped onto the kit (Q12 (a): names kept).

| HIG role | Kit token | Dark v1 → v2 | Light v1 → v2 | Use |
|---|---|---|---|---|
| Window background | `bg` | `#090b0e80` (same) | `#f6f8fb66` (same) | page over Mica |
| Control background / grouped background | `surface` | `#ffffff09` → **`#ffffff0d`** | `#ffffff59` → **`#ffffffcc`** | FormSection, Card, Banner, list background |
| Control color | **`fill`** (new) | **`#ffffff1f`** [P] | **`#ffffffe6`** [P] | bordered button, pop-up button, MenuButton at rest |
| Separator | `line` | `#ffffff12` (same) | `#0000001a` (same) | row separators, light button hairline |
| (WCAG 1.4.11 boundary; no HIG role) | `line-strong` | same | same | field, checkbox and off-switch borders |
| Label | `text` | same | same | primary text |
| Secondary label | `dim` | same | same | descriptions, inactive segment labels, section headers |
| Tertiary label | `faint` | same | same | placeholders, footers, hints |
| Label on glass | `text-on-glass`, `dim-on-glass` | same | same | inside regular/thick glass |
| Control accent | `accent`, `on-accent`, `accent-soft` | same | same | see Q6 (a) |
| Selected content background | **`selection`** (new) | **`#ffffff1a`** [P] | **`#0000001a`** [P] | sidebar and list selection (neutral; the accent icon marks it) |
| Keyboard focus indicator | `focus` | same | same | rings |
| System red / orange | `danger`, `on-danger`, `warn` | same | same | |
| System green | **`success`** (new) | **`#4cd97b`** [P] | **`#1b7a3e`** [P] | success banner icon and text |
| (switch and slider knob) | **`knob`** (new) | **`#f5f7fa`** [P] | **`#ffffff`** [P] | switch knob, slider thumb at rest |
| Fills (hover, pressed), track, field, thumb, scrollbar | `fill-hover`, `fill-pressed`, `track`, `field`, `thumb`, `scrollbar-thumb(-hover)` | same | same | |

Every required pair still passes; the new ones are in section 10.1.

### 6.3 Type ramp (JetBrains Mono)

HIG macOS built-in text styles [HIG *Typography › Specifications*]: Large Title 26/32, Title 1 22/26, Title 2 17/22, Title 3 15/20, Headline 13/16 Bold, Body 13/16, Callout 12/15, Subheadline 11/14, Footnote 10/13, Caption 1 10/13, Caption 2 10/13 Medium (size/line height in points; macOS points render as Windows DIPs 1:1 here).

| Style | Size px | Line height px (labels) | Weight | Kit token (size) | Slint `line-height-factor` (F2: of 1.32 em) | Used for |
|---|---|---|---|---|---|---|
| Large Title | 26 | 32 | Regular | `font.large-title` (new) | 0.93 | About pane app name, empty states |
| Title 1 | 22 | 26 | Regular | `font.display` 20 → **22** | 0.90 | page headings in content (rare) |
| Title 2 | 17 | 22 | Regular | `font.title2` (new) | 0.98 | sheet titles |
| Title 3 | 15 | 20 | Regular | `font.title` (15) | 1.01 | section titles of big pages, Settings pane title in content |
| Headline | 13 | 16 | **Bold** | `font.body` + `weight-bold` | 0.93 | card / disclosure titles, alert title, toolbar title |
| Body | 13 | 16 (one or two lines), natural 17 for paragraphs | Regular | `font.body` | 0.93 / 1.0 | everything else |
| Callout | 12 | 15 | Regular | `font.callout` (new) | 0.95 | alert informative text, menu shortcuts |
| Subheadline | 11 | 14 | Regular | `font.small` (11) | 0.96 | row descriptions |
| Footnote | 10 | 13 | Regular | `font.caption` (10) | 0.98 | footers, meter scales, section headers (Bold) |
| Caption | 10 | 13 | Regular | `font.caption` | 0.98 | badges |

What changes for a monospace (the adaptation):

1. **Weights.** Only Regular 400 and Bold 700 exist (F1). Slint picks the nearest face, so HIG's Semibold and Heavy render as Bold and Medium renders as Regular. Hierarchy comes from size, Bold and colour (`text` / `dim` / `faint`), as HIG allows [HIG *Typography › Conveying hierarchy*]. New token `font.weight-bold` 700; `weight-medium` and `weight-semibold` stay for themes that ship more faces.
2. **Tracking 0.** HIG's tracking table is for SF's optical sizes [HIG *Typography › Tracking values*]. A monospace keeps its 0.6 em grid; non-zero `letter-spacing` breaks column alignment (the value boxes of Slider and Meter rely on it, phase-3 R5). `font.label-tracking` (1.1 px for the uppercase labels) is **removed** with the uppercase labels.
3. **Line height.** Mono's natural line height (1.32 em) is looser than HIG's (≈ 1.23 em at Body). Single- and two-line labels use HIG's line heights through `line-height-factor` (`font.leading` 0.93 [P], one value for the ramp; the per-style factors above round to it within ±1 px); paragraphs of three or more lines use the natural leading (`font.leading-loose` 1.0), as HIG asks: "If you need to display three or more lines of text, avoid tight leading" [HIG *Typography › Using system fonts*].
4. **Width.** Every character is 0.6 em, so a 13 px label is 7.8 px per character (≈ 20 % wider than a proportional UI font [U estimate]). Layout rules: buttons size to content (never fixed widths), form labels wrap, segmented labels are nouns (HIG) and short.
5. **Case.** No uppercase labels. Section headers are Footnote Bold in `dim`, sentence case, as macOS sidebars and grouped forms do.
6. **Minimum size** stays 10 px (HIG macOS minimum [HIG *Typography*]).
7. **Text size (Dynamic Type-like).** `nuk-shell` `system-appearance` reads the Windows text-scale factor (F8) and `SystemOverrides` gains `text_scale_percent` (M7). The resolver multiplies the **content** sizes (`caption` … `large-title` as used by content widgets) by it, capped at 2.0 (HIG's 200 %); chrome text (toolbar title, sidebar rows, tab and segment labels, caption buttons) does not scale, following HIG: "when people increase text size to read the content in a tabbed window, they don't expect the tab titles to increase in size" [HIG *Typography › Conveying hierarchy*]. Implementation: the render form gets `font.scale` (float, not in theme files) and content widgets multiply; rows hug their text, so heights grow. WP1 checks 100 / 150 / 200 % in the gallery's `type` page.

A small kit file `type.slint` exports `enum TextStyle { large-title, title1, title2, title3, headline, body, callout, subheadline, footnote, caption }` and `component KitText inherits Text { in property <TextStyle> style; in property <bool> emphasized; in property <bool> paragraph; }` that sets size, weight and `line-height-factor` from the tokens. Widgets use it; apps may.

### 6.4 Spacing grid

4 px base, the existing `space.*` scale. HIG gives about 12 pt around bezeled elements and about 24 pt around unbezeled ones [HIG *Accessibility › Mobility*].

| Token | v1 | v2 | Use |
|---|---|---|---|
| `xxs` | 2 | 2 | icon–label nudges |
| `xs` | 4 | 4 | toolbar group padding, menu panel padding |
| `s` | 8 | 8 | icon–label gap, row vertical padding pair (6 + 2) |
| `m` | 12 | 12 | between bezeled controls, form row horizontal padding, popover padding |
| `l` | 16 | 16 | sidebar horizontal padding, sheet padding sides |
| `xl` | 20 | 20 | window content margin, gap between sections |
| `xxl` | 28 | **24** | around unbezeled content (empty states, About) |

Layout rules (v2, all widgets and the template):

- Content column: margin `xl` (20); readable width capped at 680 px for forms (centred), full width for data screens.
- Section: header (Footnote Bold `dim`) 6 px above the section; footer (Footnote `faint`) 6 px below; `xl` between sections.
- Form row: label leading, control trailing; padding `m` horizontally, 6 px vertically; minimum height 40 (`size.form-row`); separators inset `m` from the leading edge.
- Concentric nesting [WWDC25 356]: a child's radius = max(parent radius − inset, `radius.inner`). Examples: menu panel 12, rows inset 4 → row radius 8; sheet 16, button rows inset 16 → buttons keep their own (fixed shapes); group 10, selected row inset 4 → 6.

### 6.5 Sizes and radii

| Token | v1 | v2 | Note |
|---|---|---|---|
| `size.control-mini` | – | **20** | HIG minimum control size [HIG *Accessibility › Mobility*] |
| `size.control-small` | 28 | **24** | |
| `size.control` | 32 | **28** | HIG default control size |
| `size.control-large` | – | **34** [P] | capsule |
| `size.control-xl` | – | **44** [P] | capsule; Liquid Glass emphasis areas |
| `size.row` | 32 | **28** | list and sidebar rows ("medium" sidebar) |
| `size.form-row` | – | **40** [P] | grouped form row minimum |
| `size.titlebar` | 44 | **48** | unified bar; Windows' height for a title bar with a search box (F9) |
| `size.caption-button` | 46 | 46 | Windows |
| `size.sidebar` | – | **220** [P] | default width; min 180, max 320 when resizable |
| `size.icon` / `icon-small` | 16 / 12 | 16 / 12 | |
| `size.icon-large` | – | **20** | Large Title contexts, empty states |
| `radius.control` | 10 | **7** [P] | regular (28) rounded rectangle; other sizes scale: r(h) = round(h × 7 / 28) → mini 5, small 6 |
| `radius.capsule-from` | – | **34** | a control at least this tall is a capsule; replaces `radius.pill` |
| `radius.inner` | 6 | 6 | rows; floor for concentric radii |
| `radius.group` | – | **10** [P] | FormSection, Card, Banner |
| `radius.surface` | 14 | **12** [P] | popover, menu, select list, toast panel |
| `radius.sheet` | – | **16** [P] | sheet, alert |
| window corner | DWM 8 | DWM 8 | not a token (C4); the sidebar is flush, so nothing has to be concentric with it |

### 6.6 Materials and glass levels mapped to HIG

| HIG material | Kit level | v2 change | Elements |
|---|---|---|---|
| Liquid Glass, regular | `regular` | radius `surface` 12; values unchanged (S-D tuning, legibility floor) | popover, menu, select list, MenuButton list, toast |
| Liquid Glass, regular, larger and more opaque | `thick` | radius `sheet` 16 | sheet, alert, inspector overlay |
| Liquid Glass, regular, on bars over the window | `lite` | **retuned for bars**: dark tint `#ffffff0a` (same), light `#ffffff59` (same); the specular stays at the lite intensity; the hairline (`rim.outer`) only on the edge that faces content (`edges`) | sidebar, toolbar groups, docked inspector, segmented track in a toolbar |
| Liquid Glass, clear | `clear` | unchanged (`nuk-glass` later); a 35 % dim layer under text when content is bright (HIG) | over video |
| Standard materials (content layer) | – (fills) | new role, no glass | sections, buttons, fields |
| Scroll edge effect | **`ScrollEdge`** (new element in `scroll.slint`) | the scroll viewport starts **below** the bar (content never scrolls behind it: Slint cannot sample the Mica colour, so nothing could hide it there); at the viewport top a `glass.scroll-edge` px tall gradient from the page colour to transparent, shown only while the content is scrolled. The page colour is `bg` composited over the window material's typical reference colour (`contrast::MICA_DARK[0]` / `MICA_LIGHT[0]`, Mica Alt likewise; opaque `bg` for `none`); for **Acrylic** (the desktop shows through, no stable colour) the edge is the hard 1 px `line` instead | replaces the bar's hard bottom line |

`GlassSurface` interface: unchanged, plus `edges` gains `GlassEdges.trailing` and `GlassEdges.leading` (sidebar: hairline on the trailing edge; inspector: leading). Quality ladder, legibility floor, system overrides: unchanged.

Why the scroll edge is a fade, not a blur: a blurred full-width bar costs a 960 × 96 px footprint per frame while content scrolls (F5 of liquid-glass) for a barely visible gain over a fade; the fade costs one gradient rectangle and nothing at rest. A theme can set `glass.scroll-edge: 0` to get a hard 1 px `line` instead. Cost of the reference colour: active Mica is tinted by the wallpaper, up to the darkest/lightest references of phase-4 §4.1 (`#1c1c1c` … `#2c2c2c` dark), so the fade's start can differ from the real page by up to about 12 LSB over a tinted wallpaper [computed from those references]; the owner judges it in the look check, and spike S6 (WP1) shoots it over two wallpapers.

### 6.7 Motion

| Token | v1 | v2 | Use |
|---|---|---|---|
| `motion.fast` | 120 | 120 | colour, opacity of hover/press/focus (ease-out) |
| `motion.normal` | 150 | **200** | knob, thumb, chevron rotation, popover in |
| `motion.slow` | 300 | 300 | sheet, alert, sidebar overlay, inspector |
| `motion.spring` | – | **true** (new, if F4 holds) | overshoot on spatial moves |

Curves (kit constants in a new `motion.slint`, because easing cannot come from tokens, C2) [P, tuned in WP1 against the gallery]:

| Name | Curve | Where |
|---|---|---|
| standard | `cubic-bezier(0.2, 0, 0, 1)` | fades, colour, sidebar and inspector slides |
| spring | `cubic-bezier(0.3, 1.25, 0.5, 1)` (≈ 5 % overshoot) | knob, segmented thumb, sheet/alert scale-in, popover scale-in, slider thumb grow |
| exit | `cubic-bezier(0.3, 0, 1, 1)`, `motion.fast` | sheet, popover and toast out (today: instant; v2: 120 ms fade) |

If F4 fails (no conditional easing), `motion.spring` is dropped and the spring curve is a constant. Reduced motion: Windows animation effects off → Slint jumps (F5) and the resolver zeroes the durations; HIG's "replace … with fades" cannot be honoured because Slint drops fades too (documented gap A15).

### 6.8 Icons

- Grid 16 × 16, stroke 1.5, round caps and joins (unchanged); 12 px (`icon-small`) and 20 px (`icon-large`) renders scale the same files. HIG: "use a consistent size, level of detail, stroke thickness … match the weights of interface icons and adjacent text" [HIG *Icons › Best practices*]. A 1.5 px stroke at 16 px is 0.094 em, close to JetBrains Mono Regular's stems [U: stem width not measured]; Bold contexts (Headline) keep the same icons.
- Optical centring: asymmetric icons (`down`, `play`, `undo`) carry their padding in the SVG so geometric centring is optical centring [HIG *Icons*]; WP1 audits the 40 files.
- New icons (Lucide, ISC, redrawn on the grid; `icons/NOTICE.md` updated): `panel-left` (sidebar toggle), `chevron-right` (disclosure; today's `chevron` is down), `chevrons-up-down` (pop-up button), `circle-check` (success), `circle-x` (clear in SearchField, error), `house` (Home), `settings` (gear), `palette` (Appearance pane), `power` (Startup), `arrow-left` (Back), `minus` (checkbox mixed), `ellipsis` already exists as `more`.
- Sidebar icons are `accent` by default; a fixed colour only with purpose [HIG *Sidebars*].
- Toolbar icons have no bezel at rest [HIG *Toolbars › macOS*]; they sit inside a glass `ToolbarGroup`.

### 6.9 Focus and selection

- Text and search fields: 2 px `focus` ring outside, following the shape (unchanged).
- Buttons, switches, checkboxes, sliders, pop-up buttons: same ring.
- Lists, sidebar, menus, segmented: the **highlight** is the selection fill (`selection` in lists, `thumb` in segmented); the keyboard focus adds the 2 px inset ring (WCAG 2.4.7; HIG asks for a highlight [HIG *Focus and selection*], the ring stays because the owner's floor requires a visible focus indicator distinct from selection).

### 6.10 Schema delta and editor rows

New leaves (22) in `parse.rs` `LEAVES`, `SlintKit`, `tokens.slint`, `schema.json`, both themes; removed 2; `schema-version` 1 → 2.

| Path | Kind | Editor tab › heading | Row |
|---|---|---|---|
| `fill`, `selection`, `knob` | Colour | Colours › Surfaces | ColorField |
| `success` | Colour | Colours › Accent and state | ColorField |
| `radius.group`, `radius.sheet` | Length(0, 32) | Layout › Radius | Slider + field |
| `radius.capsule-from` | Length(0, 999) | Layout › Radius | Slider + field; description "0 = every control is a capsule" |
| `size.control-mini`, `control-large`, `control-xl`, `form-row`, `sidebar`, `icon-large` | Length | Layout › Size | Slider + field |
| `font.large-title`, `font.title2`, `font.callout` | Length(8, 48) | Type | Slider + field |
| `font.weight-bold` | Int(100, 900) | Type | Slider step 100 |
| `font.leading`, `font.leading-loose` | Float(0.7, 1.6) | Type | Slider + field |
| `motion.spring` | Bool | Motion | Switch |
| `glass.scroll-edge` | Length(0, 64) | Glass › Shared | Slider + field |
| removed: `radius.pill`, `font.label-tracking` | | | |

The Type tab gains a live specimen row per style (KitText in that style, "The quick brown fox — 0123456789").

### 6.11 Theme files (excerpt, v2)

```json
{
  "$schema": "./schema.json",
  "schema-version": 2,
  "name": "Liquid Dark",
  "mode": "dark",
  "kit": {
    "bg": "#090b0e80", "surface": "#ffffff0d", "fill": "#ffffff1f", "selection": "#ffffff1a", "knob": "#f5f7fa",
    "line": "#ffffff12", "line-strong": "#ffffff5c",
    "text": "#eceff3", "dim": "#98a2b0", "faint": "#86909f", "text-on-glass": "#eef1f5", "dim-on-glass": "#b8c0cc",
    "accent": "#2ee6d6", "accent-soft": "#2ee6d61f", "on-accent": "#041311",
    "danger": "#ff5c6c", "on-danger": "#1a0306", "warn": "#ffb84d", "success": "#4cd97b", "focus": "#2ee6d6",
    "radius": { "control": 7, "inner": 6, "group": 10, "surface": 12, "sheet": 16, "capsule-from": 34 },
    "space": { "xxs": 2, "xs": 4, "s": 8, "m": 12, "l": 16, "xl": 20, "xxl": 24 },
    "size": { "control-mini": 20, "control-small": 24, "control": 28, "control-large": 34, "control-xl": 44,
              "row": 28, "form-row": 40, "titlebar": 48, "caption-button": 46, "sidebar": 220,
              "icon": 16, "icon-small": 12, "icon-large": 20 },
    "font": { "family": "JetBrainsMono Nerd Font",
              "caption": 10, "small": 11, "callout": 12, "body": 13, "title": 15, "title2": 17, "display": 22, "large-title": 26,
              "weight-regular": 400, "weight-medium": 500, "weight-semibold": 600, "weight-bold": 700,
              "leading": 0.93, "leading-loose": 1.0 },
    "motion": { "fast": 120, "normal": 200, "slow": 300, "spring": true },
    "glass": { "scroll-edge": 24, "...": "unchanged from v1" }
  }
}
```

Liquid Light: the same structure; colours from 6.2.

---

## 7. Per-widget redesign (contract deltas)

Conventions of phase-3 §4.9 hold (names, disabled at opacity 0.45, skins for every state, `@tr`). "API" lists additions; nothing listed is removed unless marked **break**.

### 7.1 Existing widgets

| Widget | Look v2 | Sizes | States | API, keyboard, a11y |
|---|---|---|---|---|
| **Button** | standard = `fill` (light: + 1 px `line` hairline), no glass; primary = "prominent": `accent` fill, `on-accent` label; danger = `fill` with `danger` label (HIG destructive role; a danger *fill* only in alerts' destructive button: `kind: danger-prominent`); ghost = borderless, label `text`, icon `dim` | mini 20, small 24, normal 28, large 34 (capsule), xl 44 (capsule); padding 10/12/12/16/20; icon-only square (capsule from large) | press: `fill-pressed` + scale 0.98 over `motion.fast`; hover `fill-hover`; checked (toggle) = `accent-soft` fill, label stays `text`, icon `accent` | `ButtonSize` gains `mini`, `large`, `xl` (`normal` stays = regular); `ButtonKind` gains `danger-prominent`. Rule in the docs: titles that open another view end with "…" [HIG *Buttons › macOS*]. Keys unchanged |
| **Switch** | on: track `accent`, knob `knob` with a 1 px `#0000004d` [P] edge; off: track `track` with 1 px inset `line-strong`, knob `knob` | regular 40 × 24 (knob 20), mini 32 × 18 (knob 14) [P]; 6 px hit margin | knob slides with the spring curve; hover: track `fill-hover` overlay | `in property <SwitchSize> size: mini` (new enum `regular, mini`); ToggleRow uses mini. Keys, roles unchanged |
| **ToggleRow** | becomes a `FormRow` with a mini Switch: label `body`, hint `small` `dim` under it | min height `form-row` | row hover fill removed (forms do not highlight rows) | API unchanged; **look break** only |
| **Slider** | track 4 px `track`, fill `accent`; thumb = horizontal lozenge 22 × 14 `knob` with a soft shadow; while pressed/dragged the thumb becomes a lite-glass lens 30 × 20 (spring) — HIG's glass-on-activate | height 24 (small) / 28 | optional ticks (`ticks: int`, dots 2 px `faint`), min/max labels (`min-label`, `max-label`, Footnote `faint`) | additive: `ticks`, `min-label`, `max-label`, `leading-icon`, `trailing-icon`. Keys unchanged. Pair U9 now `knob` on `track` |
| **Segmented** | track `track` (rounded rect, `radius.control`), thumb `thumb` fill + soft shadow (light) / `fill` (dark); labels: checked `text` Bold, others `dim`; **equal-width segments**; in a toolbar (`material: lite`): glass lite track | regular 28, small 24 | thumb slides (spring) | `in property <bool> equal-width: true`; `SegmentItem.icon` (icon-only segments, then each needs `tooltip`, HIG). **look break**: checked label no longer accent |
| **Select** (pop-up button) | trigger = bordered button (`fill`) with the label and a `chevrons-up-down` icon at the trailing edge; list = Menu look with a check mark column | regular 28 / small 24 | open: `fill-pressed`; selected option: check mark (`accent`, G5) | API unchanged. Placement unchanged (below or above, `match-width`). Option rows 24 |
| **Popover** | regular glass, radius 12, padding 12, **arrow** 14 × 7 toward the anchor (Q8), gap 2 px from the anchor to the arrow tip | – | in: opacity + scale 0.98 → 1 (spring), out: 120 ms fade | `in property <bool> arrow: true`; `out property <PopoverEdge> edge` (top/bottom, for the arrow). Arrow x = anchor centre clamped to [radius + 8, width − radius − 8] |
| **Menu** | regular glass, radius 12, padding 4; rows 24, radius 8 (concentric), label `body` Title Case, `detail` second line `small` `dim-on-glass`; check column 16 at the leading edge; `shortcut` trailing in Callout `dim-on-glass`; headings Footnote Bold `dim-on-glass`, sentence case; destructive items `danger` | – | active row = `accent` fill with `on-accent` label (macOS menu highlight) [P] or `fill-hover` (owner check) | `MenuEntry` gains `checked: bool`, `shortcut: string`, `destructive: bool` (struct literal additions default) |
| **Toast** | regular-glass capsule (radius = height / 2) at the bottom centre, 12 px from the bottom of the content area; leading tone icon; Undo as a borderless accent-label button (the one accent text kept, as a link) | height 36 [P] | in: spring rise 8 px + fade; out: 120 ms fade | timer: 4000 + 40 ms per character, unchanged from v1 (WP7: the proposed `max(6000, …)` was not adopted; the toast holds on hover and focus, and Ctrl+Z after it hides still undoes); everything else unchanged |
| **Card** | `surface` fill, radius `group`, no glass, no rim; header row 36: **chevron-right at the leading edge** rotating to down (HIG disclosure triangle), title Headline, badge Caption, summary `small` `faint`, trailing switch (mini) and borderless icon actions | header 36 | active: a 2 px `accent` bar inside the leading edge + the badge (not colour alone) | `chevron-start` default **true** (**look break**); `active` look changes. Keys, roles unchanged |
| **Banner** | `surface`, radius `group`, leading 16 px tone icon (`info`, `circle-check`, `warn`, `circle-x`, spinner for busy) in the tone colour (3:1), title Headline, detail Subheadline `dim`; no coloured edge | padding 10 / 12 | – | `BannerTone.success` uses `success`; API unchanged |
| **Dialog** (= alert) | thick glass, radius `sheet` 16, width 300 [P], centred; optional `icon` 48 (default: the app icon if set); title Headline centred; text Callout `dim-on-glass` centred; buttons full width stacked when 3 or when a label exceeds 14 characters, else two side by side (Cancel leading, primary trailing); primary = prominent, `primary-danger` = destructive (red label, never the default); Return = primary unless destructive, Escape = Cancel | padding 20 | in: scale 0.96 → 1 + fade (spring); scrim fade | additive: `icon: image`; `panel-width` default 460 → **300** (**look break**). `@children` stays (accessory view, HIG) |
| **TitleBar** (unified bar) | height 48; no background over the content column (only its toolbar groups are glass), the sidebar-header region continues the sidebar's lite glass; no bottom line (the scroll edge below it); three regions: sidebar header (app icon 16 + app name Headline, over the sidebar width), toolbar (sidebar toggle, page title Headline, `@children` = toolbar groups and a SearchField), caption buttons | 48 | inactive window: title `dim` | additive: `sidebar-width: length` (0 = no sidebar header), `page-title: string`, `show-sidebar-toggle: bool`, `callback toggle-sidebar()`. Caption buttons, roles, P4 unchanged. Drag region = everything not covered by an interactive child (spike S3) |
| **Tabs** (tab view) | the tab row becomes a centred segmented-style control on the top edge of a `surface` box (radius `group`) that holds the panels [HIG *Tab views*]; selected = `thumb`; label `text` Bold / `dim` | 24 | – | API unchanged; `@children` trailing content moves to the app (TitleBar toolbar). Use for ≤ 6 in-content panes; app navigation goes to Sidebar |
| **Drawer** (inspector) | docked: lite glass, full height of the content area, leading hairline (`edges: leading`), header 48 aligned with the bar (title Headline + close), footer note + Done (prominent); overlay: thick glass sheet sliding from the trailing edge over a scrim | width 300 [P] (was 460) | slide with standard curve | `panel-width` default 460 → 300 (**look break**); `Inspector` exported as an alias name for new code |
| **Meter** | track 6 px `track`, radius 3, lit part zone colour, peak 2 px; label Footnote, value Footnote right-aligned in the value box | – | – | unchanged API; MeterScale labels Footnote `faint` |
| **ProgressBar** | 6 px rounded (determinate eases 200 ms); indeterminate unchanged | – | – | unchanged |
| **TextField** | rounded rect `radius.control`, `field` + 1 px `line-strong`, focus: ring only (no accent border); error: `danger` border + message Subheadline `danger` | regular 28 / small 24 | placeholder `faint` | `in property <ButtonSize> size` (reuses the Button enum: `normal` = 28, `small` = 24; imports `button.slint`, shared) |
| **ReorderList** | rows in a section; grip `dim` at the leading edge; drop line 2 px `accent` (indicator, allowed); ghost = regular-glass capsule | rows 28+ | – | unchanged |
| **Tooltip** | solid `thick`-tint bubble (no blur), radius 6, Footnote `text-on-glass` | – | – | unchanged |
| **ScrollArea** | overlay scroll bar 7 px, `scrollbar-thumb`; `ScrollEdge` at the top when `edge-top: true` | – | – | additive `edge-top: bool` |
| **ColorField** (color well) | trigger = bordered button with a 32 × 16 swatch (radius 4) and the hex; highlighted (`accent-soft`) while open [HIG *Color wells*] | 28 | – | unchanged |
| **ThemeEditor** | theme list = Sidebar-style list (selection fill, lock icon `faint`); actions in a toolbar row (Undo/Redo group, Revert, Save prominent, Preview mini switch); token groups = Segmented pane picker (not Tabs); rows = FormRows in FormSections per heading | wide ≥ 760, narrow as today | – | `.slint` only; `EditorTarget`, `KitThemeEditor` and the Rust model unchanged |
| **GlassSurface** | interface unchanged; `GlassEdges` gains `leading`, `trailing` | – | – | additive |
| **Icon** | unchanged | – | – | new `Icons` entries (6.8) |

### 7.2 New widgets

Each is a new family file (R9); none imports another family except as noted. **Shared files** (any family file may import them): `tokens`, `motion`, `type`, `focus`, `icon`, `glass`, `scroll`, `form` (`FormSection`, `FormRow`: `ToggleRow` in `switch.slint` is a `FormRow`) and `segment-item` (`SegmentItem`, used by `segmented.slint` and by `RadioGroup` in `checkbox.slint`; `segmented.slint` re-exports it). The named imports between families stay as the sections below note them (`search-field` imports `text-field`).

```slint
// sidebar.slint
export struct SidebarItem { id: string, label: string, icon: image, badge: string, section: string }
export component Sidebar inherits Rectangle {
    in property <[SidebarItem]> items;           // grouped by `section` in model order; "" = no header
    in-out property <string> current;
    in property <string> label: @tr("Sidebar");  // accessible name of the list
    in property <bool> overlay;                  // drawn over content with a scrim (narrow windows)
    out property <bool> has-focus;
    callback selected(string);
    @children                                    // under the list: app extras (rare; HIG: nothing critical at the bottom)
}
```

| Aspect | Contract |
|---|---|
| Look | lite glass, full height (under the TitleBar's sidebar header), trailing hairline; section header Footnote Bold `dim` 20 px above its first row; rows 28, radius 6, inset 8; icon 16 `accent`; label Body `text`; badge Caption in a `fill` capsule; selected: `selection` fill |
| Keyboard | one Tab stop (the current row); Up/Down move **and select** (source-list behaviour); Home/End; type-ahead not in v2 |
| A11y | `list` "Sidebar", rows `list-item` with `item-selected`, index, count; section headers `text` |
| Collapse | the app sets `width: 0` (docked hidden) or `overlay: true`; the template does it below 760 px (8.1). Motion: slide `motion.slow` standard curve |
| Pairs | T22 (text on selection over lite), U14 (accent icon on selection) |

```slint
// title-bar.slint (same file as TitleBar)
export component ToolbarGroup inherits Rectangle { in property <string> label; @children }   // lite glass capsule, padding 4, gap 2; children = Buttons with kind ghost + icon
export component ToolbarSpacer inherits Rectangle { horizontal-stretch: 1; }
```

Toolbar rules: items are borderless icon buttons (ghost, regular 28) with a `label` and a `tooltip`; at most one prominent action (`kind: primary`, capsule) [HIG *Toolbars › Actions*]; no switches or checkboxes [HIG *Toggles › macOS*]; groups by function (navigation leading, actions trailing) [HIG *Toolbars › Item groupings*]; every toolbar command also has a keyboard shortcut (the HIG asks for the menu bar [HIG *Toolbars › macOS*]; Windows has none, so the shortcut and the tooltip "Save (Ctrl+S)" stand in).

```slint
// form.slint
export component FormSection inherits Rectangle { in property <string> title; in property <string> footer; @children }
export component FormRow inherits Rectangle {
    in property <string> label;  in property <string> description;  in property <image> icon;
    in property <bool> first;                    // no separator above (Slint gives no child index: gap A14)
    in property <bool> stacked;                  // label above the control (narrow, long controls)
    @children                                    // the trailing control(s)
}
export component LinkRow inherits Rectangle {   // a row that navigates: label + trailing chevron-right; Enter/Space/click
    in property <string> label;  in property <string> value;  in property <string> focus-id;  callback activated();
}
```

FormSection: `surface`, radius `group`, header above / footer below outside the box. FormRow: min height `form-row`, padding 12 / 6, separator `line` inset 12 at the top unless `first`. A11y: section `groupbox` with the title; FormRow sets no role (its control carries the label: apps pass the same text to the control's `label`). LinkRow: role `button`, Tab stop.

```slint
// checkbox.slint
export enum CheckState { off, on, mixed }
export component Checkbox inherits Rectangle {
    in-out property <CheckState> state;  in property <string> text;  in property <string> label;
    in property <bool> enabled: true;  in property <string> focus-id;  in property <string> description;
    out property <bool> has-focus;  callback toggled(CheckState);
}
export component RadioGroup inherits Rectangle {   // vertical list of options, roving focus like Segmented
    in property <[SegmentItem]> items;  in-out property <string> value;  in property <string> label;
    in property <bool> horizontal;  in property <bool> enabled: true;  in property <string> focus-id;
    callback selected(string);
}
```

Checkbox: 14 × 14 box, radius 4, off `field` + 1 px `line-strong`, on/mixed `accent` fill with a `check`/`minus` glyph in `on-accent`; text trailing (Body), a click on the text toggles; Space toggles; mixed → on. Role `checkbox`, `checkable`, `checked` (mixed: checked false + description "mixed" [U]). RadioGroup: 14 px circles, selected = `accent` fill with a 6 px `on-accent` dot; arrows move and select (wrap); roles `radio-group` / `radio-button`; HIG 2–5 options [HIG *Toggles › Radio buttons*].

```slint
// search-field.slint (imports text-field.slint: a family import, like ColorField)
export component SearchField inherits Rectangle {
    in-out property <string> text;  in property <string> placeholder: @tr("Search");  in property <string> label;
    in property <bool> capsule: true;            // true in toolbars
    in property <string> focus-id;  out property <bool> has-focus;
    callback edited(string);  callback accepted(string);
}
```

Leading `search` icon, trailing `circle-x` clear button (only when non-empty; label "Clear"; not a Tab stop, Escape clears first) [HIG *Search fields*]; `edited` fires per keystroke ("start search immediately").

```slint
// sheet.slint
export component Sheet inherits Rectangle {      // fills the area it may cover (usually the window under the bar)
    in property <string> title;  in property <string> done-text: @tr("Done");  in property <string> cancel-text: @tr("Cancel");
    in property <bool> show-cancel: true;  in property <bool> busy;  in property <length> panel-width: 520px;  in property <length> panel-height: 0px; // 0 = content height, capped
    out property <bool> open;
    callback done();  callback cancelled();  callback opened();  callback closed();
    public function show();  public function close();
    @children                                    // the body (scrolls)
}
```

Built like Dialog (PopupWindow, `no-auto-close`, trap, Escape = Cancel, focus return); thick glass, radius 16; title Title 2 at the top leading; body ScrollArea; bottom trailing Cancel (bordered) + Done (prominent, Return). Not all three of Cancel/Done/Back [HIG *Sheets*]. `done()` does not close (the app validates, as Dialog's `accepted`).

```slint
// meter.slint (same file, additive)
export component Spinner inherits Rectangle { in property <length> size: 16px; in property <string> label; }   // 8 rotating ticks, `dim`; runs only while visible
// menu.slint (same file, additive)
export component MenuButton inherits Rectangle { // a bordered Button with a trailing chevron that opens a Menu (pull-down)
    in property <string> text;  in property <image> icon;  in property <[MenuEntry]> entries;  in property <string> label;
    in property <ButtonSize> size;  in property <bool> enabled: true;  callback activated(string);
}
```

MenuButton imports `button.slint` (shared, allowed by phase-3 §4.1). Spinner: role `progress-indicator` without a value; HIG "Avoid labeling a spinning progress indicator" [HIG *Progress indicators › macOS*], so `label` is accessible only.

Not in v2 (listed so nobody builds them by accident): Stepper (HIG suggests it beside sliders; apps use the Slider's value field), outline/table view with sortable columns, combo box, detachable popovers, sidebar resizing by drag (width is a token), circular slider.

---

## 8. Template and gallery

### 8.1 Generated app layout

```
┌ [■] App Name     │ [▥]  Home                         [ + ][ ⚙ ]   –  □  × ┐  TitleBar 48: sidebar header | toolbar | caption buttons
│ ─────────────────┤                                                             │
│ Home         ◉   │  ░░░░░░ scroll edge fade ░░░░░░░░░░░░░░░░░░░░░░░░░░░░       │
│                  │  Welcome                                     (Large Title)  │
│ App              │  ┌ Getting started ──────────────────────────────────────┐ │  FormSection
│ Settings     ⚙   │  │ Show a toast                          [ Show Toast ]  │ │
│                  │  │ Start here: ui/pages/home.slint                       │ │
│                  │  └──────────────────────────────────────────────────────┘ │
│                  │  ┌ HeroCard ─────────────────────────────────────────────┐ │
│  (lite glass)    │  └──────────────────────────────────────────────────────┘ │
└──────────────────┴─────────────────────────────────────────────────────────────┘
```

- `AppWindow` 960 × 640, min 560 × 400. Sidebar 220 (`size.sidebar`); below 760 px it hides and the toolbar's `panel-left` button opens it as an overlay (scrim, Escape closes).
- Sidebar sections: (no header) Home; "App": Settings. Apps add items to the first section. `Ctrl+,` opens Settings (unchanged).
- Toolbar: page title; trailing group on Home: none by default (the template shows the pattern with one example `ToolbarGroup` holding "Show Toast"); on Settings: the pane picker (8.2).
- Home: Large Title welcome, a FormSection with a LinkRow "Open Settings" and a row with a "Show Toast" bordered button; the HeroCard (now a `surface` section with the gradient band; it stays the example of an app widget, and no longer uses glass: content layer).
- `state.slint` gains `settings-pane: string` (persisted in `settings.json` as `"last-pane"`, HIG "Restore the most recently viewed pane").

### 8.2 Settings (HIG Settings pattern)

- Toolbar centre: `Segmented` (lite, small, icon + text not mixed: text only) "General · Appearance · About" — the HIG's "noncustomizable toolbar that remains visible and always indicates the active toolbar button" [HIG *Settings › macOS*]. The toolbar title shows the pane name ("Appearance"), not "Settings" ("Update the window's title to reflect the currently visible pane" [same]).
- **General** pane: FormSection "Startup": FormRow "Start with Windows" + description (mini Switch); FormRow "Keep running in the tray when the window closes" + description (mini Switch). Rows hidden by `has-*` as today.
- **Appearance** pane: FormSection "Theme": FormRow "Theme" (pop-up), the problem Banner inside the section when there is one, FormRow "Window material" (pop-up, disabled with its reason), LinkRow "Edit Themes…" (opens the editor page; only `has-editor`); footer "Theme files are read from C:\…\themes." FormSection "Theme Files": a row of bordered buttons "Open Folder", "Import…" (`has-dialogs`), borderless "Reload".
- **About** pane: centred app icon 64, name Title 1, version Footnote `dim`, licence text Callout (paragraph leading), "Built with Slint" credit, a bordered button "Third-Party Licenses…" opening a **Sheet** (not a Dialog: long text, HIG sheets).
- Theme editor page: toolbar Back (`arrow-left`, label "Back", Escape) + title "Themes"; the editor fills the content; leaving asks first (unchanged, phase-5 §5.4). The sidebar keeps "Settings" selected.
- Copy follows Q11 (Title Case for buttons, panes and section titles).

### 8.3 Gallery

- The nav column becomes a kit `Sidebar` with sections: Foundations (Themes, Tokens, Type, Glass, Icons), Controls (Button, Switch, Checkbox, Radio, Slider, Segmented, Select, TextField, SearchField, ColorField, Meter), Overlays (Popover, Menu, Toast, Tooltip, Dialog, Sheet), Structure (TitleBar, Sidebar, Form, Tabs, Drawer, Card, Banner, ReorderList), Patterns (Typical screen, Settings, Theme editor).
- Dark / Light / Compare move into the toolbar as a Segmented (lite); the status line leaves the window bottom (HIG *Layout › macOS*) and becomes a Footnote line on the Themes page.
- New pages: `type` (the ramp at 100 / 150 / 200 % text scale), `form`, `sidebar`, `checkbox`, `radio`, `search-field`, `sheet`; `typical` rebuilt as the v2 typical screen (the mockup's left window); new `settings` page = the template's Settings panes with demo data.
- Every page keeps its state matrix (skins) and live demo; the compare window shows Liquid Light.
- Shots go to `docs/design/phase-hig-shots/`; `docs/design/phase-4-shots/` stays as the v1 reference ("before").

---

## 9. Migration

Pre-v0.1, so breaking is allowed; **no git tag exists yet** ([V] `git tag --list` is empty on 2026-12-03; phase-5 Q1 left `v0.1.0` as the template's default), so **v2 ships as `v0.1.0`** and no app pins a v1 tag. Breaking changes, in order of how likely an app notices:

| # | Change | Kind | Shim |
|---|---|---|---|
| M1 | Theme files: `schema-version: 2`; `radius.pill` and `font.label-tracking` removed | theme file | The parser accepts version 1 and 2. For v1 files: `pill: true` → `capsule-from: 0`, `pill: false` → `capsule-from: 999`; `label-tracking` dropped; one info diagnostic per file ("schema-version 1: radius.pill mapped to radius.capsule-from"). The editor writes v2 (the next save of a user theme converts it). |
| M2 | `Theme.t.radius.pill`, `Theme.t.font.label-tracking` removed from `KitTokens` | Slint API | none (Slint has no deprecation). Only kit widgets read them [V grep target for WP1]; apps that do, read `capsule-from`. |
| M3 | Size values: `control` 32 → 28, `control-small` 28 → 24, `row` 32 → 28, `titlebar` 44 → 48, `space.xxl` 28 → 24, `font.display` 20 → 22, `motion.normal` 150 → 200 | values | none needed; layouts follow tokens. User themes that set them keep their values. |
| M4 | Default looks: Card chevron at the leading edge; Dialog 300 wide (alert); Drawer 300 wide; ToggleRow without row hover; Segmented checked label not accent; Select as a pop-up button | look | The old defaults stay reachable by property (`chevron-start: false`, `panel-width: 460px`) |
| M5 | Glass leaves the content layer (Button standard, Card, Segmented outside toolbars) | look | A theme cannot bring it back (by design, Q3). |
| M6 | Template: sidebar layout, Settings panes, Title Case copy | template | Generated apps are not updated in place; the template README gets a "v1 → v2" section listing the six files that changed (`ui/app.slint`, `ui/state.slint`, `ui/pages/{home,settings}.slint`, `src/settings.rs`, `src/app.rs`). |
| M7 | `SystemOverrides` gains `text_scale_percent` | Rust API | `SystemOverrides` (`resolve.rs:41-55` [V]: not `#[non_exhaustive]`, derives `Eq`) gets `text_scale_percent: u16` (100–225, default 100; an integer keeps `Eq`). A breaking change for code that builds the struct with a literal; WP1 updates its construction sites (gallery, template) and makes the struct `#[non_exhaustive]` so later fields are additive. |

Additive (no break): 22 leaves, new widgets and files, new enum values (`ButtonSize`, `ButtonKind`, `GlassEdges`), new struct fields (`MenuEntry`, `SegmentItem.icon`), new properties.

---

## 10. Contrast and checks

### 10.1 The C3 pair table

Every v1 pair (T1–T20, G1–G5, U1–U13, A1–A4) stays, with three re-pointings: T4–T6 stay as "on a lite surface" (now the sidebar and bar); U9 becomes `knob` on `track`; U6/U7 become the v2 switch pairs below. New pairs (computed, typical / worst over the three Mica references; all pass):

| Id | Pair | Kind | Dark | Light |
|---|---|---|---|---|
| T21 | `text` on `fill` over `surface` (bordered button label in a section) | Text | 9.57 / 8.86 | 17.96 / 17.96 |
| T22 | `text` on `selection` over `lite` (selected sidebar row) | Text | 10.64 / 9.87 | 13.49 / 12.86 |
| T23 | `success` on `surface` | Text | 8.84 / 8.20 | 5.29 / 5.21 |
| T24 | `text` on `surface` (form labels) | Text | 13.97 / 12.96 | 17.66 / 17.37 |
| T25 | `dim` on `surface` (descriptions, section headers inside) | Text | 6.24 / 5.79 | 7.74 / 7.61 |
| T26 | `faint` on `surface` (placeholders, footers) | Text | 4.99 / 4.63 | 5.80 / 5.70 |
| U14 | `accent` icon on `selection` over `lite` | UI | 7.84 / 7.27 | 4.48 / 4.27 |
| U15 | `accent` switch track (on) / checkbox fill on `surface` | UI | 10.29 / 9.54 | 5.87 / 5.77 |
| U16 | `line-strong` on `surface` (off-switch border, checkbox, field in a section) | UI | 3.29 / 3.24 | 3.22 / 3.21 |
| U17 | `focus` on `surface` | UI | 10.29 / 9.54 | 5.87 / 5.77 |
| U18 | `on-accent` check mark on `accent` (checkbox, radio dot) | UI | 12.12 | 5.97 |
| A5 | `fill` on `surface` (button body vs section) | Advisory | 1.46 | 1.02 (the light hairline `line` carries the edge) |
| A6 | `selection` on `lite` | Advisory | 1.36 | 1.25 (the accent icon, U14, marks the selection) |

Rules the table encodes (and the editor's Check tab shows):

- `accent` is never required body text on `selection` or `accent-soft` in Light (light `accent` on selection is 4.35 / 4.06, under 4.5; computed): selected rows keep `text` labels; the accent goes on the icon (U14).
- The switch knob on the dark accent track is 1.46:1 (computed): the on state is carried by the track against its surroundings (U15) and the knob's 1 px dark edge; the off state by the `line-strong` border (U16). No state relies on colour alone (track filled vs outlined).
- `dim` on `selection` over `lite` in Dark is 4.48 worst (computed), so selected sidebar rows show no `dim` text.

C3 asserts the numbers above within 0.01, both themes, and Mica Alt / Acrylic floors as today (phase-4 WP1c).

### 10.2 Floors

Unchanged: the glass legibility floor (regular, thick, clear), the page floors for Acrylic and Mica Alt, `enforce` / `warn`. Nothing in v2 lowers a glass tint. The lite level now hosts sidebar and bar text (T4–T6, T22, U14), already in the table.

### 10.3 Checks that carry over

| Check | v2 |
|---|---|
| Probe families (`nuk-tests`) | every phase-3/4 check id still passes (look changes do not change behaviour), plus the new ids of section 11 |
| `tokens_slint_literal_is_current`, P1, P2 drift tests | regenerated for the 22 leaves |
| C3 | 10.1 |
| Schema | `schema.json` v2; a v1 fixture loads with exactly the M1 diagnostics (test C6) |
| Glass grep rule | still `Theme.t.glass` only in `glass.slint`; plus **G-layer**: `glass.slint` is imported only by `glass, popup, select, menu, dialog, sheet, toast, drawer, title-bar, sidebar, slider, segmented, button, reorder, tooltip, theme-editor, color-field` |
| Screenshot runs | `shots-hig-*.ps1` per package write `phase-hig-shots/<page>-<state>.png` + `-compare.png` under `run-watched.ps1`, quiet, `--compare`; pass = every command ok, PNG > 10 KB, watcher exit 0 |
| Objective picture checks | (a) **no rim on content**: `profile` across a Card edge in Dark shows no gradient band (≤ 3 LSB step except the 1 px edge of `surface`); (b) **scroll edge**: `stats` of the 24 px under the bar with content scrolled vs at the top differ (fade present only when scrolled); (c) **arrow seam** (S1); (d) **light hairline**: `profile` across a light bordered button in a section shows the `line` step ≥ 8 LSB |
| Perf | `perf 300` on `typical` with `glass full` vs `off`: p95 difference ≤ 1.0 ms (R11); expected lower than v1 (fewer lite surfaces) |
| Owner checks | FastPass both themes on every page; Narrator script extended (Sidebar "Home, list item, selected, 1 of 2"; Checkbox "Mute, check box, not checked"; Sheet; SearchField "Search, edit"; Settings panes "Appearance, radio button, selected, 2 of 3"); text size 150 / 200 %; animation effects off; scaling 125 / 150 %; look against `hig-mockup.html` |

---

## 11. Work packages

Waves: **WP1 → (WP2 ∥ WP3 ∥ WP4) → (WP5 ∥ WP6) → WP7.** Each package owns exactly the files listed; a change to another package's file goes through the orchestrator. Scaffolding (stubs with final exported names, gallery page slots, probe stubs printing `SKIP`) is written by WP1, as in Phases 3 and 4.

**Every package's check** (common part; `<ids>` its check ids):

```powershell
# the standard sequence of docs/dev/build-and-check.md (two build worlds; never RUSTFLAGS, never a private target dir)
$env:CARGO_BUILD_WARNINGS = "deny"
cargo clippy --workspace --all-targets
cargo test --workspace > "$env:TEMP\nuk-test.log"; $code = $LASTEXITCODE
Select-String '^(PASS|FAIL|SKIP) (<ids>)' "$env:TEMP\nuk-test.log"                         # own checks: all PASS
Remove-Item Env:CARGO_BUILD_WARNINGS
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no hits
gallery\scripts\check-glass-imports.ps1                                                      # G-layer rule (10.3): exit 0
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script shots-hig-wp<N>.ps1   # exit 0
```

### WP1: foundation (wave 1)

| Owns | |
|---|---|
| `crates/nuk` | `themes/{liquid-dark,liquid-light,schema}.json`; `src/theme/{mod,tokens,parse,resolve,contrast}.rs` (leaves, v1 shim, `text_scale`, pairs); `ui/tokens.slint`; new `ui/{type,motion,form}.slint`; `ui/glass.slint` (`GlassEdges`, ScrollEdge colour source), `ui/scroll.slint` (ScrollEdge, `edge-top`), `ui/focus.slint`, `ui/icon.slint`, `ui/icons/*` (new icons, optical audit, NOTICE), `ui/button.slint` (sizes, kinds, fill look); stubs of every new family file (`sidebar`, `checkbox`, `search-field`, `sheet`) |
| `crates/nuk-shell` | `system-appearance`: text-scale factor (F8) → `set_system_overrides` |
| `tests/` | probes and checks for tokens, type, form, button, glass (new ids), stubs for new families |
| `gallery/` | `ui/gallery.slint` (Sidebar nav, toolbar segmented), `src/pages.rs` (registry of 8.3), page stubs, `scripts/common.ps1` (`$ShotsHig`), `scripts/check-glass-imports.ps1`, `scripts/shots-hig-wp1.ps1`, pages `type`, `form`, `tokens`, `glass`, `icon`, `button` |
| docs | `docs/design/phase-hig-notes-wp1.md` |

Steps: (1) **spikes first**, recorded in the notes: S1 popover arrow seam (C3; drawn in the glass page), S2 conditional easing (F4), S3 TitleBar hit-testing with a sidebar header and toolbar groups (caption buttons and snap flyout still work; drag works on the gaps), S4 text-scale factor read and event (F8), S5 `checkbox` role read by Narrator, S6 scroll edge fade over two wallpapers (Mica active: band visible or not, 6.6); (2) tokens: leaves, values, v1 shim, `tokens.slint` regenerated, C3 new pairs; (3) `type.slint`, `motion.slint`; (4) `form.slint`; (5) Button v2; (6) icons; (7) ScrollEdge; (8) gallery scaffolding and shots.

Check ids: `P0 P1 P2 C3 C6 TY1 TY2 FS1 FS2 FS3 B1–B7 G1–G4 I1 I2 SE1`. TY1: KitText sets size/weight/factor per style; TY2: `text_scale` 1.5 scales content styles, not chrome. FS1–3: FormRow separator (`first`), stacked mode, section a11y. B6: shape by height (`capsule-from`); B7: `mini`/`large`/`xl` heights. SE1: ScrollEdge visible only when scrolled.

### WP2: controls (wave 2)

| Owns | `crates/nuk/ui/{switch,checkbox,slider,segmented,text-field,search-field,meter,color-field}.slint`; their probes, checks, gallery pages and demos; `gallery/scripts/shots-hig-wp2.ps1`; `docs/design/phase-hig-notes-wp2.md` |
|---|---|

Widgets: Switch (sizes, look), ToggleRow (FormRow look), Checkbox, RadioGroup, Slider (lozenge, glass-on-drag, ticks), Segmented (equal width, toolbar variant), TextField (sizes), SearchField, Meter/ProgressBar restyle, Spinner, ColorField trigger. Check ids: `SW TR CB RA SL SG TF SR ME SP CF` (v1 ids unchanged plus: SW3 sizes; CB1–CB4 states, Space, label click, roles; RA1–RA3 arrows, wrap, roles; SL7 glass thumb only while pressed; SG5 equal widths; SR1–SR3 clear button, Escape, `edited` per key; SP1 no timer when hidden).

### WP3: overlays (wave 2)

| Owns | `crates/nuk/ui/{popup,menu,select,dialog,sheet,toast,tooltip}.slint`; probes, checks, pages, demos; `shots-hig-wp3.ps1`; notes |
|---|---|

Widgets: Popover (arrow per S1 outcome), Menu (rows, shortcut, checked, destructive), MenuButton, Select (pop-up look), Dialog (alert anatomy), Sheet, Toast, Tooltip. Check ids: `PO MN SE DI SH TO TT` (plus PO8 arrow points at the anchor centre within ±1 px and flips with placement; MN7 checked/shortcut/destructive rendering and roles; MB1–MB2 MenuButton opens and activates; DI10 Return = primary unless destructive, button stacking rule; SH1–SH5 open/trap/Escape/Done not closing/focus return).

### WP4: structure (wave 2)

| Owns | `crates/nuk/ui/{title-bar,sidebar,tabs,drawer,card,banner,reorder}.slint`; probes, checks, pages, demos; `shots-hig-wp4.ps1`; notes |
|---|---|

Widgets: TitleBar v2 + ToolbarGroup/Spacer, Sidebar, Tabs (tab view), Drawer (inspector), Card (disclosure), Banner (tone icons), ReorderList restyle. Check ids: `TB SB TA DR CA BA RL` (plus TB2 regions, TB3 `toggle-sidebar`, TB4 caption buttons and P4 unchanged; SB1–SB6 selection follows arrows, one Tab stop, sections, roles, overlay Escape, badge).

### WP5: theme editor and ColorField (wave 3)

| Owns | `crates/nuk/ui/theme-editor.slint`; `tests/ui/p-theme-editor.slint`, `tests/tests/checks/theme_editor.rs`; `gallery/ui/pages/w-theme-editor.slint`; `shots-hig-wp5.ps1`; notes |
|---|---|

The editor re-laid out with Sidebar-style list, toolbar row, Segmented panes, FormSections; new rows of 6.10 come from `LEAVES` automatically (WP1), the Type specimen row is new. Check ids: `TE1–TE10` (unchanged behaviour) + TE11 (Type specimen follows edits live).

### WP6: template (wave 3)

| Owns | `templates/app/**`; `templates/README.md`; `scripts/template-check.ps1` changes for the new pages; `docs/design/phase-hig-notes-wp6.md` |
|---|---|

Layout of 8.1, Settings panes of 8.2, `last-pane` in `settings.json` (T3 extended), README "v1 → v2", Title Case copy. Check: the phase-5 proof (`template-check.ps1`) passes for all variants; new shots `rf-*`/`full-*` of Home and each Settings pane, both themes.

### WP7: integration and acceptance (wave 4)

| Owns | `gallery/ui/pages/{typical,settings}.slint`, `gallery/src/demo/{typical,settings}.rs`, `gallery/scripts/check-hig.ps1`, `docs/design/phase-hig-owner-checks.md`, `docs/design/phase-hig-notes-wp7.md` |
|---|---|

Steps: the typical and settings pages (the mockup's screens), `check-hig.ps1` (runs every `shots-hig-wp*.ps1`, the objective checks of 10.3 and the perf A/B), review of all shots against `hig-mockup.html` with fixes filed to owners, exe-size record, owner checklist.

### Done check

```powershell
# the standard sequence of docs/dev/build-and-check.md
$env:CARGO_BUILD_WARNINGS = "deny"
cargo clippy --workspace --all-targets
cargo test --workspace > "$env:TEMP\nuk-test.log"; $code = $LASTEXITCODE
Select-String '^(FAIL|SKIP) |test result' "$env:TEMP\nuk-test.log"                         # no FAIL or SKIP line; every result ok
Remove-Item Env:CARGO_BUILD_WARNINGS
Get-ChildItem crates\nuk\ui\*.slint -Exclude glass.slint | Select-String "Theme\.t\.glass"   # no output
gallery\scripts\check-glass-imports.ps1                                                      # exit 0
cargo check -p nuk-gallery; cargo check -p nuk-tests                                  # done check only (builds the default feature sets)
powershell -NoProfile -ExecutionPolicy Bypass -File gallery\scripts\run-watched.ps1 -Script check-hig.ps1
#   exit 0; "0 check(s) failed"; perf p95(full) − p95(off) ≤ 1.0 ms on `typical`;
#   docs\design\phase-hig-shots\ holds every page-state of 8.3 (+ -compare)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\template-check.ps1               # phase-5 proof, all variants
```

Then the owner works through `phase-hig-owner-checks.md` (10.3 owner row) and signs it.

---

## 12. Risks

| # | Risk | Mitigation |
|---|---|---|
| H-R1 | Mono labels overflow 28 px controls and 220 px sidebars | Buttons size to content; sidebar labels elide with a tooltip; WP2/WP4 shoot every page at 560 px width |
| H-R2 | TitleBar hit-testing over the sidebar header and between toolbar groups breaks drag or snap (S3) | Spike first; fallback: the sidebar header is part of the bar's drag region only, toolbar groups keep explicit client rects |
| H-R3 | The popover arrow shows a seam (C3) | S1 measure; fallback no arrow (Q8 b) |
| H-R4 | Conditional easing unsupported (F4) | `motion.spring` dropped; one constant curve |
| H-R5 | Light theme buttons on white sections are nearly invisible (A5 1.02) | the `line` hairline; owner look check; a theme may raise `fill` contrast |
| H-R6 | Text scale 200 % breaks fixed-height widgets | rows hug content; controls keep their heights (chrome, HIG); WP1 `type` page at 200 % is a shot check |
| H-R7 | Title Case reads odd to Windows users | Q11; kit strings are `@tr`, an app can override |
| H-R8 | Fewer glass surfaces make the kit look less "liquid" than the owner expects | Q3; the mockup shows it before any build |
| H-R9 | `SystemOverrides` is not `#[non_exhaustive]` (M7) | additive field with a default; two call sites |

---

## 13. Owner questions (summary)

**Answered 2026-12-03 (these override sections 5–11 where they differ):**
- Q1 **Windows caption buttons on the right, restyled** in the v2 look (snap layouts / `HTMAXBUTTON` geometry kept; P4 and the hit-test contract unchanged).
- Q2 Sidebar + toolbar (as recommended).
- Q3 **Keep today's glass in the content layer** (cards, buttons, segmented tracks stay glass). Drop the G-layer import rule and `check-glass-imports.ps1` from the checks; glass levels and tuning are still retuned to v2 values.
- Q4 Rounded rects, capsules from 34 px (`capsule-from`).
- Q5 Sizes 20 / 24 / 28 / 34 / 44 px, 28 default.
- Q6 Accent on fills and indicators only; keep the `builtin:liquid-dark` / `builtin:liquid-light` ids, retune values.
- Q7 Slight spring on movement only; colour stays a fade; nothing runs at rest.
- Q8 Alert-style Dialog + new Sheet. **No popover arrow** (decided 2026-12-04 after spike S1, which measured a 10 to 12 LSB seam at best over an app-screen backdrop against a 6 LSB bar; see `phase-hig-notes-wp1.md`): Popover, Menu, Select list and MenuButton list have none. Section 7.1's Popover row loses its arrow (`arrow`, `edge`, the 14 × 7 arrow and its clamp are dropped; the gap to the anchor stays 6 px as in v1), and risk H-R3 is closed by taking the fallback. WP3 builds no arrow (check PO8 is dropped).
- Q9 Switch + Checkbox + Radio.
- Q10 macOS text styles 1:1 in JetBrains Mono **with SemiBold added**: bundle the Nerd Font SemiBold face too (+~2.6 MB per app), and use 600 where HIG uses semibold.
- Q11 Title Case for buttons, menu items and panes.
- Theme editor Live Preview (2026-12-04): **a toggle Button in the toolbar, not a switch** (HIG: no switches in toolbars); same behaviour and accessible name, `checked` state shows on/off.
- Q12 **Rename tokens to the HIG roles, with a compatibility layer**: v1 theme files (and v1 key names) still load through the schema-v1 → v2 mapping; editor and docs show the new names; the parity/sync tests cover the mapping.

Q1 window controls (rec. keep Windows caption buttons) · Q2 structure (rec. sidebar + unified bar, auto-hide under 760 px, Settings panes in the toolbar) · Q3 content-layer glass (rec. functional layer only) · Q4 shapes (rec. rounded rects to regular, capsules from large) · Q5 density (rec. 20/24/28/34/44) · Q6 accent and themes (rec. sparing accent; keep Liquid Dark/Light ids; system accent later) · Q7 motion (rec. springs on spatial moves only) · Q8 alert + sheet; popover arrow (rec. yes, subject to S1) · Q9 toggles (rec. switch + checkbox + radio) · Q10 type (rec. HIG sizes 1:1, no SemiBold face) · Q11 capitalisation (rec. Title Case for buttons, menus, panes) · Q12 token names (rec. keep v1 names).

---

## 14. Edits for the orchestrator (not made here)

- `liquid-glass.md` §2: the element table becomes section 6.1/6.6 of this file (glass leaves cards, buttons and segmented tracks; sidebar and toolbar groups join lite).
- `phase-3-widgets.md` §4.1 file map: new files `type`, `motion`, `form`, `sidebar`, `checkbox`, `search-field`, `sheet`; §4.9 shapes and motion conventions replaced by 6.4–6.7 here.
- `phase-4-themes-editor.md` §4.1: pairs T21–T26, U14–U18, A5–A6; §6.4 rows of 6.10.
- `phase-5-app-template.md` §5: layout and Settings of section 8 here.
- `DESIGN.md` §4a: the new files; §4c: `schema-version: 2`.

---

## 15. Sources

HIG pages (each `https://developer.apple.com/design/human-interface-guidelines/<slug>`, read as `https://developer.apple.com/tutorials/data/design/human-interface-guidelines/<slug>.json` on 2026-12-03): `layout`, `typography`, `color`, `materials`, `icons`, `motion`, `accessibility`, `dark-mode`, `designing-for-macos`, `buttons`, `toggles`, `sliders`, `segmented-controls`, `pop-up-buttons`, `pull-down-buttons`, `menus`, `popovers`, `sheets`, `alerts`, `tab-views`, `tab-bars`, `toolbars`, `sidebars`, `lists-and-tables`, `text-fields`, `search-fields`, `progress-indicators`, `gauges`, `disclosure-controls`, `windows`, `color-wells`, `scroll-views`, `focus-and-selection`, `keyboards`, `settings`, `feedback`, `modality`, `undo-and-redo`.

WWDC25: "Get to know the new design system", <https://developer.apple.com/videos/play/wwdc2025/356/> (shapes, concentricity, macOS control sizes, scroll edge effects); "Meet Liquid Glass", <https://developer.apple.com/videos/play/wwdc2025/219/> (concentricity with window corners, scroll edge effects).

Microsoft Learn: "Geometry in Windows 11", <https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry>; "Title bar design", <https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design>.

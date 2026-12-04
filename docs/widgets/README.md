# Widgets

One page per widget family. Each family is one file in `crates/nuk/ui/`; import only the files you use, and Slint
compiles only those. Import paths use the `@nuk` library that `nuk-build` sets up.

Every page gives the import line, a minimal example, properties, callbacks and functions, the keyboard map, the
accessible role and name, states, sizes, the theme tokens the widget reads, and the known gaps (most come from Slint
1.19.1). Names are checked against the `.slint` sources of v0.1.0.

## Families

| Page | Components | File |
|---|---|---|
| [Button](button.md) | `Button`, `ButtonSkin`, `ButtonKind`, `ButtonSize`, `ButtonMetrics` | `button.slint` |
| [Icon](icon.md) | `Icon`, `Icons` | `icon.slint` |
| [Switch and ToggleRow](switch.md) | `Switch`, `ToggleRow`, `SwitchSkin`, `SwitchSize` | `switch.slint` |
| [Checkbox and RadioGroup](checkbox.md) | `Checkbox`, `RadioGroup`, `CheckState`, `CheckboxSkin`, `RadioDotSkin` | `checkbox.slint` |
| [Slider](slider.md) | `Slider`, `SliderSkin` | `slider.slint` |
| [Segmented](segmented.md) | `Segmented`, `SegmentItem`, `SegmentedSkin` | `segmented.slint` |
| [TextField and SearchField](text-field.md) | `TextField`, `SearchField`, `TextFieldSkin` | `text-field.slint`, `search-field.slint` |
| [Meter, ProgressBar, Spinner](meter.md) | `Meter`, `MeterScale`, `MeterTick`, `ProgressBar`, `Spinner` | `meter.slint` |
| [ColorField](color-field.md) | `ColorField`, `ColorSwatch`, `ColorFieldSkin`, `ColorMath`, `KitColorText`, `KitColorParse` | `color-field.slint` |
| [Select](select.md) | `Select`, `SelectOption`, `SelectSkin` | `select.slint` |
| [Menu and MenuButton](menu.md) | `Menu`, `MenuButton`, `MenuEntry`, `MenuEntryKind`, `MenuRowSkin`, `MenuButtonSkin` | `menu.slint` |
| [Popover](popover.md) | `Popover`, `PopoverAlign`, `PopupPanel` | `popup.slint` |
| [Dialog](dialog.md) | `Dialog`, `DialogFocus` | `dialog.slint` |
| [Sheet](sheet.md) | `Sheet` | `sheet.slint` |
| [Toast](toast.md) | `Toast`, `KitToast`, Rust `nuk::toast` | `toast.slint`, `root.slint` |
| [Tooltip](tooltip.md) | `TooltipSource`, `KitTooltip`, `TooltipBubble`, `TooltipLayer` | `tooltip.slint` |
| [Banner](banner.md) | `Banner`, `BannerTone` | `banner.slint` |
| [Card](card.md) | `Card`, `CardAction`, `CardHeaderSkin` | `card.slint` |
| [Tabs](tabs.md) | `Tabs`, `TabPanel`, `TabItem`, `TabSkin` | `tabs.slint` |
| [Sidebar](sidebar.md) | `Sidebar`, `SidebarItem`, `SidebarRowSkin` | `sidebar.slint` |
| [TitleBar and toolbar](title-bar.md) | `TitleBar`, `ToolbarGroup`, `ToolbarSpacer`, `TitleDragArea`, `WindowChrome` | `title-bar.slint`, `chrome.slint` |
| [Drawer / Inspector](drawer.md) | `Drawer`, `Inspector`, `DrawerMode` | `drawer.slint` |
| [ReorderList](reorder-list.md) | `ReorderList`, `ReorderRow`, `ReorderState`, `ReorderMath`, Rust `nuk::reorder` | `reorder.slint` |
| [Form](form.md) | `FormSection`, `FormRow`, `LinkRow` | `form.slint` |
| [ScrollArea and ScrollEdge](scroll.md) | `ScrollArea`, `ScrollEdge` | `scroll.slint` |
| [GlassSurface](glass.md) | `GlassSurface`, `GlassScrim`, `GlassScrollEdge`, `Material`, `GlassTone`, `GlassEdges` | `glass.slint` |
| [KitRoot and focus](root-and-focus.md) | `KitRoot`, `KitWindow`, `KitFocus`, `Focusable`, `FocusRing`, Rust `nuk::focus` | `root.slint`, `focus.slint` |
| [Type and motion](type-and-motion.md) | `KitText`, `TextStyle`, `TypeStyle`, `Motion` | `type.slint`, `motion.slint` |
| [ThemeEditor](theme-editor.md) | `ThemeEditor`, `KitThemeEditor`, Rust `nuk::theme::edit` | `theme-editor.slint` |

Tokens are in `tokens.slint` (`Theme`, `KitTokens`); see [`../theming.md`](../theming.md).

## Conventions every widget follows

- **Property names.** `enabled` (default `true`), `label` (the accessible name; drawn only where the widget draws a
  label), `description` (accessible description), `tooltip` (the hover and focus bubble, also read as the description
  when `description` is empty), `focus-id` (a name for focus requests), `out has-focus`.
- **In-out values.** A widget that changes its own value (`checked`, `value`, `current`, `open`, `state`) writes it,
  which ends a one-way binding. Bind it two-way (`checked <=> Settings.mute`) or react in the callback.
- **Disabled.** Content at 45 % opacity, no hover, not focusable, `accessible-enabled: false`.
- **Skins.** Every interactive part has an exported `*Skin` that draws each state from plain flags (`hovered`,
  `pressed`, `focus-visible`, ...). The gallery uses them for its state matrices; an app may reuse a skin with its own
  behaviour.
- **Focus.** A 2 px `focus-indicator` ring 2 px outside the shape, shown for keyboard focus only (see
  [KitRoot and focus](root-and-focus.md)). Inside lists and popups the ring is inset.
- **Strings.** Every string the kit draws is `@tr(...)`, so an app can translate it.
- **Popups.** Widgets with a popup (Popover, Menu, MenuButton, Select, ColorField, Dialog, Sheet) have
  `show()` / `close()` functions. They need `KitRoot` around the window content (it tells them the window size).
- **Motion.** Colour changes take `motion.fast`; spatial moves (knobs, thumbs, sheets) use `Motion.spatial`. Nothing
  animates on a static screen. With Windows animation effects off, Slint skips animations.

## Slint 1.19.1 limits that affect several widgets

| Gap | Effect | Where the kit works around it |
|---|---|---|
| No `menu`, `menuitem`, `dialog`, `alertdialog`, `status`, `alert`, `toolbar` roles | Narrator reads the nearest role (list, button, group box, text) | Menu, Dialog, Sheet, Toast, Banner |
| No `aria-modal`; the window behind a modal stays in the accessibility tree | Narrator's scan mode can read behind a dialog | Dialog, Sheet, overlay Drawer |
| A press outside a popup only closes the popup | The press does not reach the control under the pointer | Popover, Menu, Select, ColorField |
| A popup's content is destroyed on `close()` | No exit animation for popups | Popover, Menu, Dialog, Sheet, Toast |
| One `@children` per component, not under `if` | Folded or closed bodies still exist; put heavy content behind your own `if` | Card, Drawer, Banner |
| No "focus next" from code | Tab in an open Select closes it and stays on the trigger | Select |
| No loops in code, no model length | Up to 16 options in Segmented and RadioGroup keyboard search | Segmented, RadioGroup |
| No font features (tabular figures) | Value boxes are sized to the widest value instead | Slider, Meter |

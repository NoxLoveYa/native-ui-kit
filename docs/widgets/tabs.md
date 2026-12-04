# Tabs

```slint
import { Tabs, TabPanel, TabItem } from "@nuk/tabs.slint";
```

A tab view: a centred segmented-style control on the top edge of the content it switches. Use it for up to six panes
inside a page. The top-level areas of an app belong in a [Sidebar](sidebar.md).

```slint
VerticalLayout {
    tabs := Tabs {
        label: @tr("Device sections");
        tabs: [
            { id: "general", label: @tr("General") },
            { id: "firmware", label: @tr("Firmware"), icon: Icons.firmware },
        ];
        current <=> Device.section;
    }
    if tabs.current == "general": TabPanel { label: @tr("General"); /* ... */ }
    if tabs.current == "firmware": TabPanel { label: @tr("Firmware"); /* ... */ }
}
```

## Tabs

| Property | Type | Default | Meaning |
|---|---|---|---|
| `tabs` | `[TabItem]` | `[]` | `{ id, label, icon }`. |
| `current` | in-out string | `""` | The current tab's `id`. The bar writes it. |
| `label` | string | `"Sections"` | Accessible name of the tab list. |
| `focus-id` | string | `""` | Names the Tab stop (the current tab). |
| `has-focus` | out bool | | |
| `focused-index` | out int | | |

Callback: `changed(string)`. Anything inside `Tabs { }` goes after the tabs, at the right edge.

## TabPanel

| Property | Type | Meaning |
|---|---|---|
| `label` | string | Accessible name; use the tab's label. |

A `grouped-background` box with radius `radius.group`. The app pads its content. Put each panel behind an `if`, so a
hidden panel costs nothing.

## Keyboard

| Key | Action |
|---|---|
| Right, Left | Next or previous tab, with wrap. The selection follows the focus at once. |
| Home, End | First, last tab. |
| Tab | Enters the bar at the current tab and leaves at the next control. |

## Accessibility

The bar is a `tab-list` named `label`; each tab a `tab` with `item-selectable`, `item-selected`, index and count; each
panel a `tab-panel` named by its `label`.

## Look

Bar 36 px; a `track` rounded rectangle (28 px) with 24 px tabs, centred; a `thumb` with a soft shadow slides under the
current tab with `Motion.spatial` (it does not slide when first shown). Labels Callout: the current one semibold in
`label` with an accent icon, the others `label-secondary`. Keyboard focus: inset ring. `TabSkin` draws one tab
(`item`, `selected`, `hovered`, `focus-visible`, `thumb-shown`).

## Tokens

`track`, `thumb`, `label`, `label-secondary`, `accent`, `grouped-background`, `focus-indicator`, `radius.group`,
`size.icon`, `font.callout`, `font.weight-semibold`, `motion.normal`, `motion.spring`.

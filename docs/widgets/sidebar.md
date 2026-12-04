# Sidebar

```slint
import { Sidebar, SidebarItem } from "@nuk/sidebar.slint";
```

The list of an app's top-level areas, in lite glass beside the content. It works with the [TitleBar](title-bar.md): the
bar's sidebar header sits above it, and both open and close together.

```slint
sb := Sidebar {
    items: [
        { id: "home", label: @tr("Home"), icon: Icons.house, badge: "", section: "" },
        { id: "devices", label: @tr("Devices"), icon: Icons.plug, badge: "2", section: "" },
        { id: "settings", label: @tr("Settings"), icon: Icons.settings, badge: "", section: @tr("App") },
    ];
    current <=> Nav.page;
    focus-id: "nav";
    selected(id) => { Nav.show(id); }
}
```

## SidebarItem

`{ id, label, icon, badge, section }`. Rows are grouped by `section` in model order; `section: ""` has no header. Keep
two levels at most (sections and rows) and nothing critical at the bottom.

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `items` | `[SidebarItem]` | `[]` | |
| `current` | in-out string | `""` | The selected row's `id`. The sidebar writes it. |
| `label` | string | `"Sidebar"` | Accessible name of the list. |
| `overlay` | bool | `false` | Drawn over the content with a scrim (narrow windows). |
| `open` | bool | `true` | Docked: `false` collapses it to 0 width. Overlay: shows it. |
| `panel-width` | length | `size.sidebar` (220) | |
| `focus-id` | string | `""` | A focus request lands on the Tab-stop row. |
| `opener-focus-id` | string | `""` | Overlay: the focus goes back there when it closes. |
| `docked-width` | out length | | The width the docked sidebar takes now (animates 0 ↔ 220; 0 for an overlay). |
| `has-focus` | out bool | | |
| `focused-index` | out int | | |

Callbacks: `selected(string)` (a row was chosen by the user; setting `current` from code calls nothing);
`dismissed()` (overlay: Escape or a press on the scrim; the app closes it). `@children` goes under the list (rare extras).

## Window layout

The TitleBar spans the window; under it a plain `Rectangle` stage (not a layout) holds the docked Sidebar, the content at
`x: sb.docked-width`, and an overlay Sidebar as its **last** child. Below 760 px the docked one closes and the toolbar's
toggle opens the overlay. This is the template's `ui/app.slint`:

```slint
private property <bool> narrow: root.width < 760px;
private property <bool> sidebar-open: true;
private property <bool> menu-open: false;
changed narrow => { root.menu-open = false; }

VerticalLayout {
    TitleBar {
        title: "My App";
        sidebar-width: sb.docked-width;           // the header follows the sidebar
        page-title: Nav.title;
        show-sidebar-toggle: true;
        sidebar-open: root.narrow ? root.menu-open : root.sidebar-open;
        toggle-sidebar => { if (root.narrow) { root.menu-open = !root.menu-open; } else { root.sidebar-open = !root.sidebar-open; } }
    }
    stage := Rectangle {
        sb := Sidebar { items: Nav.items; current <=> Nav.page; open: root.sidebar-open && !root.narrow; }
        Rectangle { x: sb.docked-width; width: parent.width - self.x; clip: true; /* the page */ }
        Sidebar {
            overlay: true; items: Nav.items; current <=> Nav.page; open: root.narrow && root.menu-open;
            selected(id) => { root.menu-open = false; }
            dismissed => { root.menu-open = false; }
        }
    }
}
```

## Keyboard

| Key | Action |
|---|---|
| Down, Up | Move **and select** (source-list behaviour). No wrap. |
| Home, End | First, last row. |
| Space, Enter | Select the focused row (it usually already is). |
| Tab | One Tab stop: the current row, or the first when `current` matches no row. |
| Escape | Overlay: `dismissed()`. |

The page follows the selection at once while the user arrows through the list; debounce in `selected` if a page is
expensive to open. Tab order in a window: toolbar controls, then the sidebar, then the page.

## Accessibility

The list is a `list` named `label`; rows are `list-item`s named by their label, described by their badge, with
`item-selected`, index and count over all rows (headers are not counted). Section headers are text. A collapsed docked
sidebar is `visible: false`: out of the Tab order and the accessibility tree.

## Look and motion

Lite glass with a trailing hairline. Section headers Footnote semibold in `label-secondary`, sentence case. Rows 28 px,
inset 8, radius 6; a 16 px icon in `accent`; label Body in `label`; badge Caption in a `fill` capsule; selection
`selected-content-background` (neutral: the accent icon marks it); hover `fill-hover`; inset focus ring. A label that
does not fit elides and shows the whole label as a tooltip.

Collapse: `docked-width` runs to 0 over `motion.slow` (with the spring when opening); labels never reflow. Overlay: thick
glass sliding in from the leading edge over a scrim; the focus goes to the current row; closing is immediate.

`SidebarRowSkin` draws one row (`item`, `selected`, `hovered`, `focus-visible`, `on-glass`; out `elided`).

## Tokens

`label`, `label-secondary`, `label-on-glass`, `accent`, `fill`, `fill-hover`, `selected-content-background`,
`separator`, `focus-indicator`, `size.sidebar`, `size.row`, `size.icon`, `radius.inner`, `radius.sheet`, `space.*`,
`font.body`, `font.footnote`, `motion.slow`, `motion.spring`; glass `lite` (docked) and `thick` (overlay),
`glass.scrim`.

## Limits

No type-ahead, no drag-to-resize (the width is a token), no Tab trap in the overlay (Escape and the scrim close it).
`page-title` of the TitleBar is a string: Slint cannot look a title up in a model, so keep it in step yourself.

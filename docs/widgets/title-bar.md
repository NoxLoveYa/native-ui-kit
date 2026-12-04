# TitleBar and the toolbar

```slint
import { TitleBar, ToolbarGroup, ToolbarSpacer } from "@nuk/title-bar.slint";
export { WindowChrome } from "@nuk/chrome.slint";    // in the main file, for nuk-shell's chrome
```

The unified bar of a frameless window, 48 px high, with three regions in one row: the sidebar header (app icon and name
over the sidebar's width), the toolbar (sidebar toggle, page title, the app's toolbar items) and the Windows caption
buttons flush at the right. It needs `nuk-shell` with `chrome` for the caption buttons, drag and snap layouts (see
[`../shell.md`](../shell.md)).

```slint
TitleBar {
    title: "My App";
    icon: @image-url("assets/app.png");
    sidebar-width: sb.docked-width;
    page-title: Nav.title;
    show-sidebar-toggle: true;
    sidebar-open: root.sidebar-open;
    toggle-sidebar => { root.sidebar-open = !root.sidebar-open; }

    HorizontalLayout {                                    // ONE root element in the slot
        spacing: Theme.t.space.s;
        padding-right: Theme.t.space.s;
        ToolbarSpacer { }
        ToolbarGroup {
            label: @tr("Edit");
            Button { kind: ButtonKind.ghost; icon: Icons.undo; label: @tr("Undo"); tooltip: @tr("Undo (Ctrl+Z)"); }
            Button { kind: ButtonKind.ghost; icon: Icons.plus; label: @tr("Add"); tooltip: @tr("Add (Ctrl+N)"); }
        }
        Button { kind: ButtonKind.primary; text: @tr("Start"); }   // at most one prominent action
    }
}
```

A window without a sidebar sets neither `sidebar-width` nor `page-title`: the icon and `title` are drawn at the left of
the bar.

## TitleBar

| Property | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | `""` | The app name in the sidebar header; the bar's accessible name. |
| `icon` | image | none | 16 px. |
| `show-minimize` | bool | `true` | |
| `sidebar-width` | length | `0px` | Width of the sidebar header; bind `sb.docked-width`. 0 = no header. |
| `page-title` | string | `""` | Headline after the toggle: the page or pane, not the app name. The bar's accessible description. |
| `show-sidebar-toggle` | bool | `false` | The `panel-left` button at the start of the toolbar. |
| `sidebar-open` | bool | `true` | The toggle's state (its tooltip says Hide or Show Sidebar). |
| `toolbar-x`, `toolbar-end` | out length | | Where the toolbar starts and where its slot ends (the first caption button). |

Callback: `toggle-sidebar()`. The maximize button shows while `WindowChrome.maximizable` is true.

The slot (`@children`) takes **one** root element: a `HorizontalLayout` of toolbar items. It sits between the page title
and the caption buttons, is clipped, and has no minimum width.

## ToolbarGroup and ToolbarSpacer

`ToolbarGroup { label; @children }`: a lite-glass capsule, padding 4, gap 2, centred in the bar; a `groupbox` named
`label`. Fill it with ghost icon Buttons that each have a `label` and a `tooltip`.

`ToolbarSpacer { }`: takes the free width (`horizontal-stretch: 1`). Two spacers centre what is between them (the
Settings pane picker).

Toolbar rules: items without bezels at rest (ghost buttons in a group), at most one prominent action, groups by function
(navigation leading, actions trailing), no switches or checkboxes (use a toggle Button), and a keyboard shortcut for every
toolbar command, named in its tooltip ("Save (Ctrl+S)"). Items that should not stretch need `horizontal-stretch: 0`.

## Caption buttons

Minimize, Maximize or Restore, Close: each 46 × 48 (`size.caption-button` × `size.titlebar`), flush top-right, in that
order. The hover fill is a pill of the control shape; Close turns `system-red` with an `on-system-red` glyph; glyphs are
`label` (`label-secondary` while the window is inactive). The geometry must stay as it is: `nuk-shell`'s hit test
answers `HTMAXBUTTON` over the maximize button so the snap layouts flyout appears on hover.

`TitleDragArea` (a `WindowMoveArea`) is the drag region: a drag moves the window (Aero Snap works), a double click
toggles maximize, a right click opens the system menu. Everything in the bar not covered by an interactive child drags
the window.

## Keyboard

Caption buttons are not Tab stops (as in native windows). Alt+Space, Alt+F4 and Win+arrows are native. Toolbar items
follow the normal rules and come first in the window's Tab order.

## Accessibility

The bar is a `window-title-bar` named `title`, described by `page-title`. Caption buttons are buttons "Minimize",
"Maximize" or "Restore", "Close". The toggle is a button "Toggle Sidebar". The title texts are not separate nodes.

## Look

No background over the content column and no line under the bar: the content's scroll edge fades in below it while the
content scrolls ([ScrollArea](scroll.md)). Only the sidebar header (lite glass, trailing hairline, continuing the
Sidebar) and each ToolbarGroup are glass. Title text Headline (bold).

## WindowChrome

The Rust ↔ Slint contract in `@nuk/chrome.slint`: `in` properties `maximized`, `active`, `maximizable`, `max-hover`,
`max-pressed`; callbacks `minimize()`, `toggle-maximize()`, `close()`, `system-menu(x, y)`. `nuk_shell::chrome_glue!` and
`Chrome::install` wire it; apps do not set it.

## Tokens

`label`, `label-secondary`, `fill-hover`, `fill-pressed`, `system-red`, `on-system-red`, `size.titlebar`,
`size.caption-button`, `size.control`, `size.icon`, `space.*`, `font.body`, `font.weight-bold`; glass `lite`.

## Limits

The bar must not size the window: an app that reads `root.width` for a narrow mode would get a binding loop, so the bar's
own layout ignores its parent's size. The kit does not move toolbar items into an overflow menu at narrow widths; keep
the toolbar short or hide items below a width.

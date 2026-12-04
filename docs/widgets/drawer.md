# Drawer (Inspector)

```slint
import { Drawer, Inspector, DrawerMode } from "@nuk/drawer.slint";
```

A side panel at the trailing edge, beside the content (docked) or over it (overlay). `Inspector` is the same component
under its HIG name. It has a 48 px header (title and close button), a scrolling body and a footer (a note and Done).

The Drawer fills the stage it may cover and is the **last** child there. Docked, it draws only its panel and the app gives
the content `stage.width - drawer.reserved-width`:

```slint
stage := Rectangle {
    content := Rectangle { width: parent.width - insp.reserved-width; /* the page */ }
    insp := Inspector {
        title: @tr("Advanced");
        open <=> State.advanced-open;
        footer-note: @tr("Saved as you go");
        opener-focus-id: "advanced-button";
        VerticalLayout { /* the body */ }
    }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | `""` | Header title (Headline); the accessible name. |
| `open` | in-out bool | `false` | The close button, Done, Escape and the scrim write it: bind two-way. |
| `mode` | `DrawerMode` | `auto` | `auto`: overlay below `overlay-below`, docked above. `docked`, `overlay` force one. |
| `overlay-below` | length | `980px` | Window width under which `auto` is an overlay. |
| `panel-width` | length | `300px` | At most the stage width in overlay. |
| `done-text` | string | `"Done"` | |
| `footer-note` | string | `""` | |
| `initial-focus-id` | string | `""` | Focus on open (any widget with that `focus-id`), else the close button. |
| `opener-focus-id` | string | `""` | Focus on close. |
| `is-overlay` | out bool | | |
| `reserved-width` | out length | | Docked and open: the panel's width; else 0. |
| `close-focus`, `done-focus` | out bool | | |

Callback: `closed()`.

## Keyboard

| Key | Action |
|---|---|
| Escape | Close, unless a widget inside used it first (a TextField with text, an open Select). |
| Tab | Docked: the normal order. Overlay: trapped between the close button and Done. |

## Accessibility

One role for both modes (Slint needs a constant role): the landmark `complementary`, named `title`. The close button is
"Close <title>" with the tooltip "Close (Esc)". Slint has no modal `dialog` role for the overlay.

## Look and motion

Docked: lite glass the height of the stage, a hairline and a 1 px `separator` on the leading edge. Overlay: a thick-glass
sheet with radius `radius.sheet` sliding in from the trailing edge over `motion.slow`, over a scrim that fades over
`motion.normal`; a press on the scrim closes it; the title bar stays usable. Header 48 px (the bar's height), footer Done
is the prominent button. `panel-width: 460px` gives the v1 width back.

## Tokens

`label`, `label-secondary`, `separator`, `size.titlebar`, `radius.sheet`, `space.*`, `font.body`, `font.subheadline`,
`font.weight-bold`, `motion.normal`, `motion.slow`; glass `lite`, `thick`, `glass.scrim`.

## Limits

The kit owns the header and footer (they carry the Tab trap's targets). `@children` exists while the drawer is closed
too: put heavy content behind your own `if drawer.open`. The drawer is not a popup, so it does not cover the title bar.

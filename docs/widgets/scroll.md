# ScrollArea and ScrollEdge

```slint
import { ScrollArea, ScrollEdge } from "@nuk/scroll.slint";
```

`ScrollArea` is a vertical `Flickable` with a themed overlay scroll bar. With `edge-top` it draws the scroll edge effect
under a bar instead of a divider line.

```slint
VerticalLayout {
    TitleBar { /* ... */ }
    ScrollArea {
        edge-top: true;                  // fade under the bar while the content is scrolled
        VerticalLayout {
            padding: Theme.t.space.xl;
            spacing: Theme.t.space.xl;
            FormSection { /* ... */ }
        }
    }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `content-padding` | length | `space.xs` | Padding around the content, so outside focus rings are not cut. |
| `content-spacing` | length | `0px` | |
| `interactive` | bool | `true` | `false`: a pointer drag does not pan the content (the wheel still scrolls). |
| `edge-top` | bool | `false` | Draw the scroll edge at the top. |
| `content-height`, `scroll-y`, `edge-height` | out length | | |
| `overflows`, `edge-shown` | out bool | | |

Functions: `reveal(y, h)` (move the least amount so the band `y`..`y + h` is visible), `scroll-by(d)`.

In a layout, give a ScrollArea a `max-height`: its preferred height is its content's, so it grows up to that and then
scrolls.

## Scroll bar

6 px wide, 3 px from the edge, drawn over the content in `scrollbar-thumb` (`scrollbar-thumb-hover` under the pointer).
It shows while the content scrolls or the pointer is over the area.

## Scroll edge

With `edge-top: true` the area draws a `glass.scroll-edge` (24 px) band at its top, from the page colour to transparent,
only while the content is scrolled. The area must start **below** the bar: content never scrolls behind it, because Slint
cannot sample the window material. When `glass.scroll-edge` is 0, and always on Acrylic, the edge is a 1 px `separator`
line instead. Use one scroll edge per view.

`ScrollEdge { active: bool }` is the band on its own, for a custom layout.

## Keyboard and accessibility

The area is not a Tab stop and has no role of its own. Wheel and touchpad scroll it. To bring a control into view from
code, call `reveal(y, h)` with its position in the content.

## Tokens

`scrollbar-thumb`, `scrollbar-thumb-hover`, `separator`, `space.xs`, `glass.scroll-edge`, `glass.page`.

## Limits

Vertical only. On an active window over a tinted wallpaper, the fade's first row can differ from the real page colour by
a few levels (the page colour is computed over Mica's typical colour).

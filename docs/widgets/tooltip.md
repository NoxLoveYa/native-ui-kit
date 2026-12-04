# Tooltip

```slint
import { TooltipSource, KitTooltip } from "@nuk/tooltip.slint";
```

A small solid bubble that appears 500 ms after the pointer rests on a control, or when the keyboard puts the focus on it.
It goes away on pointer-out, a press, focus-out and Escape. `KitRoot` draws the one bubble, last in the window, so it is
on top of everything but popups.

Kit controls with a `tooltip` property (Button, Switch, Slider, Segmented items, sidebar rows that elide) do this already:

```slint
Button { icon: Icons.undo; label: @tr("Undo"); tooltip: @tr("Undo (Ctrl+Z)"); kind: ButtonKind.ghost; }
```

## TooltipSource (for your own controls)

Put an invisible `TooltipSource` over the control and feed it the control's state:

```slint
Rectangle {
    touch := TouchArea { }
    fs := Focusable { }
    TooltipSource {
        text: @tr("Latency of the audio chain");
        hovered: touch.has-hover;
        focus-visible: fs.focus-visible;
        pressed: touch.pressed;
    }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `text` | string | `""` | Empty: no bubble. |
| `hovered`, `focus-visible`, `pressed` | bool | `false` | The control's state. |
| `enabled` | bool | `true` | |
| `delay` | duration | `500ms` | |
| `shown` | out bool | | |

Functions: `show-now()`, `hide-now()`. After a press or Escape the bubble stays down until the pointer has left and come
back.

## KitTooltip (global)

`KitTooltip.hide-all()` takes any bubble down at once (call it on a page change if you like). The other properties are
the layer's internals.

## Placement

Under the control with a 6 px gap, above it when there is no room below, kept 8 px inside the window, up to 280 px wide
then wrapping (`TooltipMath`). While a popup (Popover, Menu, Select, Dialog, Sheet) is open no bubble shows: a popup
draws above the layer. A bubble whose source is destroyed goes within about 300 ms.

## Accessibility

The bubble is not a separate node. The text is the control's accessible description (kit controls set it).

## Look

Solid `thick` tint (no blur), radius `radius.inner` (6), Footnote text in `label-on-glass`, padding 8 × 4.
`TooltipBubble { text; max-bubble-width; }` is the bubble on its own (Select draws disabled-option reasons with it).

## Tokens

`label-on-glass`, `radius.inner`, `font.footnote`, `space.xs`, `space.s`; the `thick` glass tint.

## Limits

Not Slint's own `Tooltip` element (hover only, follows the pointer, no keyboard). A control inside a popup shows no
tooltip.

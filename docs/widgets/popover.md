# Popover

```slint
import { Popover, PopoverAlign } from "@nuk/popup.slint";
```

A panel of regular glass under (or above) an anchor, for a few controls or details. It is a Slint `PopupWindow` drawn
inside the window, so its glass blurs the window content. It closes on an outside press, Escape, a window resize, or when
the anchor moves.

The Popover fills its anchor's box. Put the anchor and the Popover in one box:

```slint
Rectangle {
    settings := Button {
        text: @tr("Options");
        checked: pop.open;            // shows the open state; do not use `toggle: true` here
        clicked => { pop.toggle(); }
    }
    pop := Popover {
        align: PopoverAlign.end;
        label: @tr("Options");
        VerticalLayout {
            spacing: Theme.t.space.s;
            Switch { label: @tr("Preview"); checked <=> State.preview; }
            Slider { label: @tr("Gain"); value <=> State.gain; }
        }
    }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `align` | `PopoverAlign` | `start` | `start`: the panel's left edge on the anchor's; `end`: right edges aligned. |
| `match-width` | bool | `false` | Panel at least as wide as the anchor. |
| `flip` | bool | `false` | Open upward when there is more room above. |
| `min-panel-width` | length | `280px` | |
| `panel-padding` | length | `4px` | |
| `label` | string | `""` | Accessible name of the panel. |
| `material` | `Material` | `auto` | `auto` = regular. |
| `open` | out bool | | |
| `room` | out length | | The height the panel may take: max(120 px, room below or above less 14 px). |
| `panel-x`, `panel-y`, `panel-width`, `panel-height` | out length | | Where the panel is, relative to the anchor box. |

Callbacks: `opened()`, `closed()`. Functions: `show()`, `close()`, `toggle()`.

Placement: 6 px from the anchor; at most the window width less 16 px; content that does not fit scrolls.

## Keyboard and focus

At open the panel takes the focus (it is not a Tab stop itself), so the first Tab lands on its first control. Tab and
Shift+Tab cycle inside the panel. Escape closes it and the focus returns to the opener.

## Accessibility

The panel is a `groupbox` named `label`. The anchor shows its own state (a toggle-look Button with `checked: pop.open`,
or an expandable control). Slint has no `dialog` role.

## Look and motion

Regular glass, radius `radius.surface` (12), elevated. In: a fade over `motion.fast` and a scale from 98 % with
`Motion.spatial`. Out: instant. Tooltips are hidden while any popup is open.

`PopupPanel` is the panel on its own (glass, scroll area, focus root): `label`, `material`, `content-padding`; outs
`content-height`, `has-focus`; `focus-panel()`. Menu, Select and ColorField build on it.

## Tokens

`radius.surface`, `space.xs`, `motion.fast`, `motion.normal`, `motion.spring`, `label-on-glass`; glass `regular`.

## Limits

- No arrow pointing at the anchor (it cannot be blurred like the panel; measured seams were too visible).
- A press outside only closes the popover; it does not reach the control under the pointer.
- No exit fade: Slint destroys the content on `close()`.
- Elements inside a popover cannot be read from outside it while it is closed (they do not exist).
- Needs `KitRoot` around the window content (window size).

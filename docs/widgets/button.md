# Button

```slint
import { Button, ButtonKind, ButtonSize } from "@nuk/button.slint";
```

A push button in five sizes and five kinds, with an optional icon and an optional toggle state.

```slint
HorizontalLayout {
    spacing: Theme.t.space.s;
    Button { text: @tr("Cancel"); clicked => { root.cancel(); } }
    Button { text: @tr("Save"); kind: ButtonKind.primary; clicked => { root.save(); } }
    Button { icon: Icons.trash; label: @tr("Remove"); tooltip: @tr("Remove (Del)"); kind: ButtonKind.ghost; }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `text` | string | `""` | The label. |
| `icon` | image | none | Leading icon, tinted with the label colour (ghost: `label-secondary`). |
| `kind` | `ButtonKind` | `standard` | `standard`, `primary`, `ghost`, `danger`, `danger-prominent`. |
| `size` | `ButtonSize` | `normal` | `mini` 20, `small` 24, `normal` 28, `large` 34, `xl` 44 px. |
| `enabled` | bool | `true` | |
| `toggle` | bool | `false` | The button flips `checked` itself on each press. |
| `checked` | in-out bool | `false` | The on state of a toggle button (or a state the app shows, such as an open popover). |
| `label` | string | `""` | Accessible name. Required when `text` is empty (icon-only). |
| `tooltip` | string | `""` | Hover and focus bubble; also the accessible description. |
| `focus-id` | string | `""` | Name for `KitFocus` requests. |
| `has-focus` | out bool | | |
| `focus-visible` | out bool | | The keyboard focus ring shows. |
| `tooltip-shown` | out bool | | |
| `corner-radius` | out length | | The radius the button draws (follows its height). |

Callback: `clicked()`. Functions: `click()` (as if pressed), `show-tooltip()` (show the bubble now).

## Kinds

| Kind | Look | Use |
|---|---|---|
| `standard` | Lite glass body, `label` text, a 1 px `separator` hairline | Most buttons. |
| `primary` | `accent` glass, `on-accent` text | The prominent action. One or two per view, never on a destructive action. |
| `ghost` | No body (a hover fill only), `label` text, `label-secondary` icon; an icon-only ghost button is `label-secondary` until hovered | Toolbar items (inside a `ToolbarGroup`), inline actions. |
| `danger` | Standard body, `system-red` text | A destructive action. |
| `danger-prominent` | `system-red` glass, `on-system-red` text | The confirm button of a destructive alert only. |

Titles that open another view end with "…" (the ellipsis character).

## Sizes and shape

Height from `size.control-mini` / `-small` / `control` / `-large` / `-xl`; horizontal padding 10 / 12 / 12 / 16 / 20;
label size `font.footnote` / `subheadline` / `body` / `body` / `title3`; icon 12 / 16 / 16 / 16 / 20. Prominent kinds
use the semibold weight.
The shape follows the height (`Theme.radius-for`): a rounded rectangle up to the regular size, a capsule from
`radius.capsule-from` (34) up. An icon-only button is square (a circle from `large`). Buttons size to their content; do
not give them fixed widths (the font is a monospace, 0.6 em per character).

`ButtonMetrics` exposes the shared numbers for other controls: `height(size)`, `padding(size)`, `font-size(size)`,
`icon-size(size)`.

## Keyboard

| Key | Action |
|---|---|
| Enter | `clicked` on press. |
| Space | Pressed look on press, `clicked` on release. |
| Tab | The button is one Tab stop. |

With `toggle: true`, `checked` flips before `clicked`.

## Accessibility

Role `button`. Name: `label`, else `text`. Description: `tooltip`. A toggle button is `checkable` with `checked`. The
default action clicks.

## States

Rest, hover (`fill-hover`; the glass lights up), pressed (`fill-pressed`, scale 0.98 over `motion.fast`), checked
(`accent-soft` fill, `accent` icon, label stays `label`), keyboard focus (ring), disabled (45 %).

`ButtonSkin` draws any state from flags: `kind`, `size`, `text`, `icon`, `hovered`, `pressed`, `focus-visible`, `enabled`,
`checked`; `out radius`.

## Tokens

`label`, `label-secondary`, `accent`, `accent-soft`, `on-accent`, `system-red`, `on-system-red`, `fill-hover`,
`fill-pressed`, `separator`, `focus-indicator`, `size.control*`, `size.icon*`, `space.*`, `radius.control`,
`radius.capsule-from`, `font.footnote`, `font.subheadline`, `font.body`, `font.title3`, `font.weight-semibold`,
`motion.fast`; glass `lite` through `GlassSurface`.

## Binding a toggle

A toggle button writes `checked`, which ends a one-way binding. Bind it two-way (`checked <=> State.preview`). For a
button whose state the app owns (the anchor of a popover), leave `toggle` off and bind `checked: pop.open`.

# Icon

```slint
import { Icon, Icons } from "@nuk/icon.slint";
```

A 16 px stroke glyph, tinted with a colour. The glyphs are the kit's own SVG files (`crates/nuk/ui/icons/`); names are
the API.

```slint
Icon { source: Icons.undo; }
Icon { source: Icons.warn; tint: Theme.t.system-orange; label: @tr("Warning"); }
Icon { source: @image-url("assets/my-glyph.svg"); size: Theme.t.size.icon-large; }
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `source` | image | none | An `Icons.<name>` image, or the app's own `@image-url(...)`. |
| `size` | length | `size.icon` (16) | `size.icon-small` (12) and `size.icon-large` (20) render the same files. |
| `tint` | brush | `label` | The stroke colour. Pass `label-secondary`, `label-tertiary`, `accent`, `system-red`, `on-accent` per state. |
| `label` | string | `""` | Empty: decorative. Set: the icon is an image with this name. |

## The `Icons` set (51)

`chevron`, `check`, `close`, `plus`, `trash`, `up`, `down`, `undo`, `reset`, `reset-alt`, `grip`, `more`, `play`, `stop`,
`pause`, `camera`, `camera-alt`, `sliders`, `monitor`, `compare`, `eyedropper`, `crop`, `chevrons-left`,
`chevrons-right`, `dock`, `folder`, `record`, `info`, `warn`, `search`, `live`, `latency`, `firmware`, `log`, `gamepad`,
`console`, `link`, `touch`, `plug`, `app`, and from Lucide: `panel-left`, `chevron-right`, `chevrons-up-down`,
`circle-check`, `circle-x`, `house`, `settings`, `palette`, `power`, `arrow-left`, `minus`.

Only the `Icons` properties an app references end up in its binary.

## Drawing your own

16 × 16 grid, stroke 1.5, round caps and joins, no fill, a single colour (the kit tints with `colorize`). Asymmetric
glyphs carry their optical padding in the file. New kit icons come from Lucide (ISC) and keep an SPDX comment; see
`crates/nuk/ui/icons/NOTICE.md`.

## Keyboard and accessibility

Not focusable. Role `none` without a `label`, `image` with one. An icon inside a button is decorative: the button
carries the name.

## Tokens

`size.icon`, `size.icon-small`, `size.icon-large`, `label` (default tint).

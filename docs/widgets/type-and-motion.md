# Type and motion

```slint
import { KitText, TextStyle, TypeStyle } from "@nuk/type.slint";
import { Motion } from "@nuk/motion.slint";
```

## KitText

A `Text` that takes its size, weight and line height from one of the HIG macOS text styles, set in the bundled JetBrains
Mono.

```slint
KitText { text: @tr("Welcome"); style: TextStyle.large-title; }
KitText { text: Device.notes; style: TextStyle.body; paragraph: true; wrap: word-wrap; }
KitText { text: root.page-title; style: TextStyle.headline; chrome: true; }    // toolbar text: does not scale
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `style` | `TextStyle` | `body` | See the table below. |
| `emphasized` | bool | `false` | The style's emphasized weight. |
| `paragraph` | bool | `false` | Three or more lines: the looser `font.leading-loose`. |
| `chrome` | bool | `false` | Chrome text keeps its size when the system text size grows. |

Everything else is `Text`'s (`text`, `color`, `wrap`, `overflow`, alignment). The default colour is Slint's; set
`color: Theme.t.label` (or `label-secondary`, `label-on-glass`) as needed.

| `TextStyle` | Size token | px | Weight (emphasized) | Use |
|---|---|---|---|---|
| `large-title` | `font.large-title` | 26 | regular (bold) | About pane name, empty states |
| `title1` | `font.title1` | 22 | regular (bold) | Page headings in content |
| `title2` | `font.title2` | 17 | regular (bold) | Sheet titles |
| `title3` | `font.title3` | 15 | regular (semibold) | Section titles of big pages |
| `headline` | `font.body` | 13 | bold | Card, alert and toolbar titles |
| `body` | `font.body` | 13 | regular (semibold) | Everything else |
| `callout` | `font.callout` | 12 | regular (semibold) | Alert text, shortcuts |
| `subheadline` | `font.subheadline` | 11 | regular (semibold) | Row descriptions |
| `footnote` | `font.footnote` | 10 | regular (semibold) | Footers, scales, section headers |
| `caption` | `font.footnote` | 10 | regular (medium, which renders as regular) | Badges |

Letter spacing is 0 (a monospace keeps its grid). The line height is `font.leading` (0.93 of the font's natural height),
or `font.leading-loose` with `paragraph`.

**System text size.** The size is the style's size × `font.scale` (1.0 to 2.0, from `SystemOverrides::text_scale_percent`;
see [`../shell.md`](../shell.md#system-appearance-system-appearance)), except with `chrome: true`. Kit widgets read the
plain `Theme.t.font.*` sizes, so controls and bars keep their size; content text grows.

**Accessibility.** A KitText is a text node named by its text. With another `accessible-role` (for example `none`, for
decorative text next to a control that carries the same name) it is not named by its text.

`TypeStyle.size(style)` and `TypeStyle.weight(style, emphasized)` give the numbers for your own `Text`.

### The font

`font.family` is `JetBrainsMono Nerd Font`, embedded by `tokens.slint` (Regular 400, SemiBold 600, Bold 700). Every
window must set `default-font-family: Theme.t.font.family`, or text falls back to the system font. Each character is 0.6
em wide: let buttons and labels size to their content, and let labels wrap.

## Motion

The easing curves (Slint needs number literals in `cubic-bezier`, so they cannot be theme tokens):

| `Motion.` | Curve | Use |
|---|---|---|
| `standard` | `cubic-bezier(0.2, 0, 0, 1)` | Colour, opacity, fades, sidebar and inspector slides |
| `spring` | `cubic-bezier(0.3, 1.25, 0.5, 1)` | About 5 % overshoot |
| `exit` | `cubic-bezier(0.3, 0, 1, 1)` | Leaving |
| `spatial` | `spring` when the theme has `motion.spring`, else `standard` | Anything that moves to a place: knobs, thumbs, sheet and alert scale-in, popover scale-in |

```slint
animate x { duration: Theme.t.motion.normal; easing: Motion.spatial; }
animate background { duration: Theme.t.motion.fast; easing: Motion.standard; }
```

Durations come from the theme: `motion.fast` (120 ms), `motion.normal` (200 ms), `motion.slow` (300 ms). Hover and press
are colour-only; nothing animates at rest. With `SystemOverrides::animations` false the durations become 0 and
`spring` false. `nuk_shell::appearance::follow_system_appearance` sets it from the Windows Animation effects setting,
live (and Slint skips its own animations anyway).

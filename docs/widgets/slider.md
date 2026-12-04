# Slider

```slint
import { Slider } from "@nuk/slider.slint";
```

A horizontal slider: a 4 px track, an accent fill up to the value, a lozenge thumb, and the value text.

```slint
Slider {
    label: @tr("Intensity");
    show-label: true;
    minimum: 0; maximum: 1; step: 0.01;
    default-value: 0.5; has-default: true;
    value <=> Filter.intensity;
    changed(v) => { Filter.preview(v); }
    released(v) => { Filter.commit(v); }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `value` | in-out float | `0` | Snaps to `step`, clamps to `minimum`..`maximum`. |
| `minimum`, `maximum`, `step` | float | `0`, `100`, `1` | |
| `default-value` | float | `0` | A double-click resets to it when `has-default` is true. |
| `has-default` | bool | `false` | |
| `label` | string | `""` | Accessible name. Drawn above the track with `show-label`. |
| `show-label` | bool | `false` | "Label   12 dB" above the track; otherwise the value sits in a column at the right. |
| `value-text` | string | `""` | The shown value. Default: the value with 0, 1 or 2 decimals (from `step`) and the `unit`. |
| `value-sample` | string | `""` | The widest value text the range can show; the value box is that wide, so the track does not move. |
| `unit` | string | `""` | Appended to the default value text. |
| `show-value` | bool | `true` | |
| `description` | string | `""` | Accessible description. |
| `ticks` | int | `0` | Number of tick dots under the track (first at the minimum, last at the maximum). |
| `min-label`, `max-label` | string | `""` | Footnote labels under the ends. |
| `leading-icon`, `trailing-icon` | image | none | 16 px icons at the ends. |
| `tooltip` | string | `""` | Bubble over the track (not while dragging); the description when `description` is empty. |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | |
| `has-focus`, `focus-visible`, `pressed`, `thumb-glass`, `tooltip-shown` | out bool | | |
| `shown-text` | out string | | The value text as drawn. |
| `value-box-width`, `thumb-width`, `thumb-height` | out length | | |

Callbacks: `changed(float)` on every move; `released(float)` on pointer up and after each key step. Function:
`show-tooltip()`.

## Keyboard and pointer

| Input | Action |
|---|---|
| Left, Down | − `step` |
| Right, Up | + `step` |
| Page Down, Page Up | − / + max(`step`, range / 10) |
| Home, End | `minimum`, `maximum` |
| Press on the track | Jump there and drag. |
| Double-click | Reset to `default-value` when `has-default`. |

## Accessibility

Role `slider`, name `label`, value = the value text, minimum, maximum and step; increment, decrement and set-value
actions. Description: `description`, else `tooltip`. Gap: a text value may hide UI Automation's numeric RangeValue.

## Look and states

Thumb at rest: a 22 × 14 lozenge in `knob` with a 1 px `border` ring and a soft shadow. While the pointer holds it, the
thumb becomes a 30 × 20 lens of lite glass that grows with `Motion.spatial`; at rest there is no glass. The value maps to
the thumb's centre, 11 px in from each end. No hover change. Keyboard focus: ring around the thumb. Height 24 (plus
13 with end labels).

`SliderSkin` draws the track and thumb from `fraction`, `hovered`, `pressed`, `focus-visible`, `enabled`, `ticks`.

## Tokens

`track`, `accent`, `knob`, `border`, `label`, `label-secondary`, `label-tertiary`, `focus-indicator`, `font.body`,
`font.footnote`, `motion.normal`, `motion.spring`, `size.icon`; glass `lite` for the lens.

## Limits

Slint has no tabular figures: set `value-sample` to the widest text so the layout does not shift while the value changes.
No stepper next to the slider in v0.1.

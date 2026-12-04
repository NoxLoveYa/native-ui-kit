# Meter, ProgressBar and Spinner

```slint
import { Meter, MeterScale, MeterTick, ProgressBar, Spinner } from "@nuk/meter.slint";
```

Display-only parts: no focus, no pointer, flat (no glass).

## Meter

A level meter: label, a 6 px track with the lit part, an optional peak marker, and the value. Zones colour the lit part
and the peak.

```slint
Meter {
    label: @tr("In");
    value: Audio.rms;                 // 0..1
    peak: Audio.peak;                 // 0..1, below 0 hides it
    warn-at: 0.67; danger-at: 0.85;   // fractions; above 1 = never
    value-text: Audio.rms-text;       // "-16 dB"
    value-sample: "-60.0 dB";
}
MeterScale {
    value-sample: "-60.0 dB";
    ticks: [{ at: 0, label: "-60" }, { at: 0.5, label: "-30" }, { at: 1, label: "0" }];
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `value` | float | `0` | Lit part, fraction 0..1 (clamped). |
| `peak` | float | `-1` | Peak marker, fraction; below 0 hidden. |
| `warn-at`, `danger-at` | float | `2` | Zone starts, fractions; above 1 means never. |
| `normal-color`, `warn-color`, `danger-color` | color | `accent`, `system-orange`, `system-red` | Zone colours. Apps may pass their own (`AppTheme.t.meter-green`). |
| `label` | string | `""` | Drawn at the left (Footnote) and the accessible name. |
| `value-text` | string | `""` | Drawn at the right and the accessible value. Round it (whole dB): the accessibility tree follows every change of the text. |
| `label-width`, `value-width` | length | `36px`, `56px` | Column widths. |
| `value-sample` | string | `""` | The widest `value-text`; the value column is at least that wide. |
| `gap` | length | `12px` | |
| `value-box-width` | out length | | |
| `peak-color` | out color | | The zone colour of the peak. |

`MeterScale` draws the tick row under meters with the same columns: `ticks: [MeterTick]` (`{ at, label }`, `at` a
fraction), `label-width`, `value-width`, `value-sample`, `gap`.

Accessibility: role `progress-indicator`, name `label`, value `value-text` (else a whole percentage), minimum 0, maximum 1.
No live region: a meter updates at frame rate. MeterScale has no role.

## ProgressBar

```slint
ProgressBar { label: @tr("Flashing firmware"); value: Flash.progress; }   // 0..1
ProgressBar { label: @tr("Searching"); indeterminate: true; }
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `value` | float | `0` | 0..1; ignored while `indeterminate`. The fill eases over `motion.normal`. |
| `indeterminate` | bool | `false` | A sliding segment, while visible. |
| `label` | string | `""` | Accessible name. |
| `bar-height` | length | `6px` | |

Accessibility: role `progress-indicator`, value as a percentage 0–100, no value while indeterminate.

## Spinner

For work of unknown length. HIG: do not label a spinner on screen; `label` is the accessible name only.

```slint
if Devices.scanning: Spinner { label: @tr("Scanning for devices"); }
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `size` | length | `16px` | |
| `label` | string | `""` | Accessible name. Not drawn. |
| `running` | bool | `true` | `false` leaves a still frame. |
| `tint` | color | `label-secondary` | |
| `head` | out int | | The leading tick (for tests). |

Eight ticks, a turn in 800 ms. A hidden spinner (its own `visible`, an ancestor's, or behind an `if`) asks for no frames.
Role `progress-indicator`, no value.

## Motion and static screens

The indeterminate bar and the spinner are the only parts that animate on their own. Both stop (a still frame) when
`motion.fast` is 0, which happens when the app passes `animations: false` in `SystemOverrides`. Determinate meters and
bars move only when the app changes their value.

## Tokens

`track`, `accent`, `system-orange`, `system-red`, `label-secondary`, `label-tertiary`, `font.footnote`, `motion.fast`,
`motion.normal`.

## Limits

No tabular figures in Slint: give `value-sample` (and the same to `MeterScale`) so the track does not move with the value.

# Segmented

```slint
import { Segmented, SegmentItem } from "@nuk/segmented.slint";
import { ButtonSize } from "@nuk/button.slint";
```

A row of 2–7 exclusive segments on a lite-glass track, with a thumb under the chosen one. Use it in toolbars and
inspectors and for small choices in content. For switching the panes of a page, use [Tabs](tabs.md); for app areas, the
[Sidebar](sidebar.md).

```slint
Segmented {
    label: @tr("Latency");
    items: [
        { value: "low", label: @tr("Low") },
        { value: "balanced", label: @tr("Balanced") },
        { value: "safe", label: @tr("Safe") },
    ];
    value <=> Engine.latency;
    selected(v) => { Engine.apply(); }
}

// In a toolbar: a capsule, small
Segmented { toolbar: true; size: ButtonSize.small; label: @tr("Settings pane"); items: [...]; value <=> State.pane; }
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `items` | `[SegmentItem]` | `[]` | `{ value, label, tooltip, state-only, icon }`. |
| `value` | in-out string | `""` | The checked segment. |
| `label` | string | `""` | Accessible name of the group. |
| `description` | string | `""` | |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | Names the group's Tab stop (the checked segment). |
| `material` | `Material` | `auto` | The track's glass level (`auto` = lite). |
| `size` | `ButtonSize` | `normal` | Track height 28; `small` 24, `mini` 20, `large` 34, `xl` 44. |
| `toolbar` | bool | `false` | Always a capsule, padding 3. |
| `equal-width` | bool | `true` | Every segment as wide as the widest label. `false` sizes each to its label. |
| `has-focus` | out bool | | |
| `focused-index` | out int | | |

Callback: `selected(string)`.

`SegmentItem` fields: `value`, `label`, `tooltip` (bubble and description), `state-only` (shows a state, cannot be
chosen), `icon`. An item with an `icon` and an empty `label` is icon-only: its `tooltip` is then its accessible name and
is required. Do not mix text and icons in one control.

## Keyboard

| Key | Action |
|---|---|
| Right, Down | Next choosable segment, with wrap; it is selected at once. |
| Left, Up | Previous choosable segment, with wrap. |
| Tab | One Tab stop (the checked segment, else the first); Tab leaves the group. |

## Accessibility

The group is a `radio-group` named `label`; each segment a `radio-button` with `checked`, described by its tooltip.
`state-only` segments are not enabled. Gap: no UI Automation Focus action on radio buttons.

## Look and states

Lite-glass track over a `track` fill; a raised lite thumb under the checked segment that slides with `Motion.spatial`.
Checked label semibold in `label`, others `label-secondary` (no accent text). Hover: label colour. Keyboard focus: inset
ring on the checked segment. Disabled: 45 %. Shape from `Theme.radius-for` (a capsule from `radius.capsule-from`).

`SegmentedSkin` draws a state matrix from `items`, `value`, `hovered-index`, `focus-visible`, `enabled`, `material`,
`size`, `toolbar`, `equal-width`.

## Tokens

`track`, `thumb`, `label`, `label-secondary`, `focus-indicator`, `font.body`, `font.subheadline`, `font.weight-semibold`,
`motion.normal`, `motion.spring`, `radius.*`, `size.control*`; glass `lite`.

## Limits

The keyboard search covers up to 16 segments. Equal widths come from the widest label, so a long label widens every
segment.

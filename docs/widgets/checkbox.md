# Checkbox and RadioGroup

```slint
import { Checkbox, CheckState, RadioGroup } from "@nuk/checkbox.slint";
import { SegmentItem } from "@nuk/segmented.slint";   // the RadioGroup's option struct
```

## Checkbox

A 14 × 14 box with a trailing text, for independent choices and parent/child hierarchies. Three states: off, on and
mixed.

```slint
Checkbox {
    text: @tr("Show in the tray menu");
    state: Settings.tray-entry ? CheckState.on : CheckState.off;
    toggled(s) => { Settings.tray-entry = s == CheckState.on; }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `state` | in-out `CheckState` | `off` | `off`, `on`, `mixed`. The checkbox writes it. |
| `text` | string | `""` | The visible text (Body). A click on it toggles. |
| `label` | string | `""` | Accessible name; `text` when empty. |
| `description` | string | `""` | Second line (Subheadline) and accessible description. |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | |
| `has-focus`, `focus-visible`, `hovered` | out bool | | |

Callback: `toggled(CheckState)`. Functions: `toggle()`, `focus-by-pointer()`. Toggling goes off → on, on → off,
mixed → on. A parent checkbox in the mixed state is the app's logic: set `state: CheckState.mixed` from the children.

| Key | Action |
|---|---|
| Space | Toggle on release. |
| Enter | Nothing (a form's Enter belongs to the form). |
| Tab | One Tab stop. |

Accessibility: role `checkbox`, `checkable`, `checked` (true only for `on`); name `label` or `text`. A mixed checkbox
reads as not checked and its description ends with "mixed". Slint has no tri-state role.

Look: off = `text-background` fill with a 1 px `border`; on and mixed = `accent` fill with a `check` or `minus` glyph in
`on-accent`. Radius 4. Hover and pressed fills; ring on keyboard focus. `CheckboxSkin` draws any state (`state`,
`hovered`, `pressed`, `focus-visible`, `enabled`).

## RadioGroup

A vertical (or horizontal) list of 2–5 exclusive options. More options belong in a [Select](select.md).

```slint
RadioGroup {
    label: @tr("When the window closes");
    items: [
        { value: "quit", label: @tr("Quit") },
        { value: "tray", label: @tr("Keep running in the tray") },
    ];
    value <=> Settings.on-close;
    selected(v) => { Settings.save(); }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `items` | `[SegmentItem]` | `[]` | `{ value, label, tooltip, state-only, icon }`. `state-only` options show but cannot be chosen. |
| `value` | in-out string | `""` | The chosen option's `value`. |
| `label` | string | `""` | Accessible name of the group. |
| `description` | string | `""` | Accessible description. |
| `horizontal` | bool | `false` | Options in a row. Fixed per instance (Slint cannot switch a layout's direction). |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | A focus request lands on the group's Tab stop. |
| `focused-index` | out int | `-1` | |
| `has-focus` | out bool | | |

Callback: `selected(string)`.

| Key | Action |
|---|---|
| Down, Right | Next choosable option, with wrap; it becomes the value. |
| Up, Left | Previous choosable option, with wrap. |
| Space | Choose the focused option. |
| Tab | The group is one Tab stop: the checked option, else the first choosable one. |

Accessibility: the group is a `radio-group` named `label`; each option is a `radio-button` with `checked`, its index and
the count, described by its `tooltip`. Disabled and `state-only` options are not enabled.

Look: 14 px circles; off = `text-background` with a `border` ring; on = `accent` with a 6 px `on-accent` dot.
`RadioDotSkin` draws one dot (`checked`, `hovered`, `pressed`, `focus-visible`, `enabled`).

## Text size

Checkbox and radio texts are content text: they follow the system text size (`font.scale`). The box and the circle keep
their size.

## Tokens

`text-background`, `border`, `accent`, `on-accent`, `fill-hover`, `fill-pressed`, `label`, `label-secondary`,
`focus-indicator`, `font.body`, `font.subheadline`, `font.scale`, `space.*`.

## Limits

The arrow-key search covers up to 16 options. Slint has no tri-state checkbox role.

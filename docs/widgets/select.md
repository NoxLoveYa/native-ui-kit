# Select

```slint
import { Select, SelectOption } from "@nuk/select.slint";
```

A pop-up button: it shows the current choice, and opens a list of exclusive options. Use it for more than five options,
or where a [RadioGroup](checkbox.md#radiogroup) would take too much room.

```slint
Select {
    label: @tr("Theme");
    options: Themes.options;          // [SelectOption]
    value <=> Themes.selected;
    selected(v) => { Themes.select(v); }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `options` | `[SelectOption]` | `[]` | `{ value, label, disabled, reason }`. `reason` explains a disabled option. |
| `value` | in-out string | `""` | The chosen option's `value`. A pick writes it. |
| `placeholder` | string | `"Select…"` | Shown when `value` matches no option. |
| `label` | string | `""` | Accessible name. Required: the visible label is the app's (a FormRow's). |
| `enabled` | bool | `true` | |
| `size` | `ButtonSize` | `normal` | Trigger 28; `small` 24. |
| `focus-id` | string | `""` | |
| `open`, `has-focus`, `focus-visible` | out bool | | |
| `active-index`, `focused-row` | out int | | |
| `reason-tip` | out string | | The reason bubble shown now. |

Callback: `selected(string)`, only when the pick differs from `value`. Functions: `show()`, `close()`, `choose(value)`
(pick from code; ignored while disabled).

## Keyboard

| State | Key | Action |
|---|---|---|
| Closed | Down, Up, Enter, Space | Open, with the current option (or the first enabled one) active. |
| Open | Down, Up | Next or previous **enabled** option. No wrap. |
| Open | Home, End | First or last enabled option. |
| Open | Enter, Space | Pick the active option and close. A held key does not pick. |
| Open | Escape | Close; the focus returns to the trigger. |
| Open | Tab | Close; the focus stays on the trigger (Slint cannot move the focus to the next control). A second Tab moves on. |

Pointer: a click on the trigger toggles the list; hover makes an enabled option active; a click picks; a press outside
closes the list (and does not reach what is under it).

## Accessibility

The trigger is a `combobox` with name `label`, value = the current label (or placeholder), `expandable`, `expanded`. The
list is a `list` named `label`; options are `list-item`s with `item-selectable`, `item-selected`, index, count, enabled,
and `reason` as the description. The active option takes the real keyboard focus, so Narrator reads it (Slint has no
`aria-activedescendant`).

## Look and states

Trigger: the standard Button look (lite glass with a hairline), the label, and `chevrons-up-down` at the trailing edge;
`accent-soft` while open. List: a regular-glass panel, rows 24 px with radius 8, a check mark (`accent`) beside the
current option, the active row an `accent` highlight with an `on-accent` label. Disabled options at reduced opacity;
resting on one with a `reason` shows the reason in a bubble after 500 ms (pointer only: disabled options cannot take the
focus; the reason stays their description). An empty list says "Nothing to choose from."

`SelectSkin` draws the trigger (`text`, `placeholder`, `size`, `open`, `hovered`, `focus-visible`, `enabled`;
`out radius`).

## Tokens

`label`, `label-on-glass`, `accent`, `accent-soft`, `on-accent`, `separator`, `fill-hover`, `fill-pressed`,
`focus-indicator`, `size.control*`, `radius.surface`, `radius.inner`, `font.body`, `space.*`; glass `lite` (trigger) and
`regular` (list).

## Limits

Do not put a Select inside a Dialog or Sheet body: a popup inside a popup is untested. The list's position follows the
Popover rules (below the trigger, at least as wide, flips up when there is more room above).

# Switch and ToggleRow

```slint
import { Switch, ToggleRow, SwitchSize } from "@nuk/switch.slint";
```

`Switch` turns one setting on or off. `ToggleRow` is a form row with a label, a hint and a mini switch.

```slint
FormSection {
    title: @tr("Startup");
    ToggleRow {
        first: true;
        label: @tr("Start with Windows");
        hint: @tr("Launch in the tray when you sign in.");
        checked <=> Settings.autostart;
        toggled(on) => { Settings.set-autostart(on); }
    }
}

Switch { label: @tr("Denoise enabled"); size: SwitchSize.regular; checked <=> Filter.on; }
```

## Switch

| Property | Type | Default | Meaning |
|---|---|---|---|
| `checked` | in-out bool | `false` | On or off. The switch writes it: bind two-way or react in `toggled`. |
| `enabled` | bool | `true` | |
| `size` | `SwitchSize` | `mini` | `mini` 32 × 18 (knob 14), `regular` 40 × 24 (knob 20). |
| `dim-disabled` | bool | `true` | Fade to 45 % when disabled. ToggleRow turns it off because it fades the whole row. |
| `label` | string | `""` | Accessible name. Required: what it turns on ("Denoise enabled"). |
| `description` | string | `""` | Accessible description. |
| `tooltip` | string | `""` | Bubble; the description when `description` is empty. |
| `focus-id` | string | `""` | |
| `has-focus`, `focus-visible`, `hovered`, `tooltip-shown` | out bool | | |
| `knob-size`, `knob-x` | out length | | For checks and state matrices. |

Callback: `toggled(bool)` (after `checked` changed). Functions: `flip()`, `show-tooltip()`, `focus-by-pointer()`.

A 6 px invisible margin above and below the track widens the click target.

## ToggleRow

| Property | Type | Default | Meaning |
|---|---|---|---|
| `label` | string | `""` | Row label (Body); also the switch's accessible name. |
| `hint` | string | `""` | Second line (Subheadline, `label-secondary`); also the switch's description. |
| `checked` | in-out bool | `false` | |
| `enabled` | bool | `true` | Fades the whole row. |
| `first` | bool | `false` | First row of a section: no separator above. |
| `focus-id` | string | `""` | |
| `has-focus` | out bool | | |

Callback: `toggled(bool)`. Function: `flip()`. A click anywhere on the row flips the switch.

ToggleRow draws no background. **Put it in a `FormSection`**; outside one it is bare text and a switch.

## Keyboard

| Key | Action |
|---|---|
| Space, Enter | Flip (`checked = !checked`, then `toggled`). A held key does not repeat. |
| Tab | The switch is one Tab stop. In a ToggleRow only the switch is a Tab stop. |

## Accessibility

Role `switch`, `checkable`, `checked`; name `label`; description `description`, else `tooltip`. The default action flips.
ToggleRow's texts are not separate nodes.

Gap: AccessKit gives no UI Automation Focus action to the switch role; Tab works.

## Look and states

On: `accent` track, `knob` with a thin dark edge. Off: `track` with a 1 px `border` ring (3:1 without colour), `knob`
with a `border` ring. The knob slides with `Motion.spatial` over `motion.normal`; colours change over `motion.fast`.
Hover: `fill-hover` over the track. Keyboard focus: ring around the track. Disabled: 45 %.

`SwitchSkin` draws any state from flags: `checked`, `hovered`, `focus-visible`, `enabled`, `size`, `dim-disabled`.

## Tokens

`accent`, `track`, `knob`, `border`, `fill-hover`, `focus-indicator`, `label`, `label-secondary`, `size.form-row`,
`space.*`, `font.body`, `font.subheadline`, `motion.fast`, `motion.normal`, `motion.spring`.

## When to use what

A switch for a setting that takes effect at once; a [checkbox](checkbox.md) for a list of independent choices or a
parent with children; a [radio group](checkbox.md#radiogroup) for 2–5 exclusive options. No switches in toolbars: use a
toggle [Button](button.md).

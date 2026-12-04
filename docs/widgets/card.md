# Card

```slint
import { Card, CardAction } from "@nuk/card.slint";
```

A disclosure group: a header row (chevron, icon, title, badge, a summary while folded, an optional switch and icon
actions) over a body that folds away.

```slint
Card {
    title: @tr("Denoise");
    badge: Filter.bypassed ? @tr("Bypassed") : "";
    summary: Filter.summary;
    active: Filter.enabled;
    has-switch: true;
    switch-on <=> Filter.enabled;
    switch-label: @tr("Denoise enabled");
    actions: [
        { id: "up", label: @tr("Move Up"), icon: Icons.up },
        { id: "remove", label: @tr("Remove"), icon: Icons.close },
    ];
    action(id) => { Chain.act(id); }
    VerticalLayout { /* the parameters */ }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | `""` | Headline; the card's accessible name. |
| `icon` | image | none | |
| `badge` | string | `""` | Caption in a `fill` capsule ("Bypassed", "Advanced"). |
| `summary` | string | `""` | Shown in the header while folded. |
| `summary-warn` | bool | `false` | The summary is a warning (also said in words in the description). |
| `expanded` | in-out bool | `true` | The card writes it when the header is pressed. |
| `collapsible` | bool | `true` | |
| `locked` | bool | `false` | Cannot fold now (the header is disabled). |
| `active` | bool | `false` | A 2 px accent bar inside the leading edge (and the app's badge). |
| `has-switch` | bool | `false` | A mini switch in the header. |
| `switch-on` | in-out bool | `false` | |
| `switch-label` | string | `""` | The switch's accessible name ("Denoise enabled"). |
| `actions` | `[CardAction]` | `[]` | Trailing icon buttons: `{ id, label, icon, disabled }`. |
| `chevron-start` | bool | `true` | The chevron at the leading edge. `false` puts it at the end (the v1 look). |
| `focus-id` | string | `""` | |
| `has-focus`, `focus-visible` | out bool | | |

Callbacks: `toggled(bool)` (folded or unfolded), `switched(bool)`, `action(string)`. Function: `toggle()`.

## Keyboard

| Key | Action |
|---|---|
| Enter, Space on the header | Fold or unfold (when `collapsible` and not `locked`). |
| Tab | The header, then the switch, then each action, then the body's controls. |

## Accessibility

The card is a `groupbox` named `title`. The header is a `button` named `title` with `expandable` and `expanded`;
`enabled` is false while `locked`. Actions are buttons named by their `label`; the switch is named `switch-label`. A
folded body is invisible and 0 high, so it is out of the Tab order and the accessibility tree.

## Look and states

Lite glass, radius `radius.group` (10), no shadow. Header 36 px; the chevron points right when folded and down when open
(rotates over `motion.normal`). Title Headline in `label`; summary Subheadline in `label-tertiary`. Hover: a fill (never
accent text). The header switch has the mini Switch look. `CardHeaderSkin` draws the header states.

## Tokens

`label`, `label-tertiary`, `fill`, `fill-hover`, `accent`, `track`, `knob`, `border`, `system-orange`,
`focus-indicator`, `radius.group`, `size.icon`, `space.*`, `font.body`, `font.footnote`, `font.subheadline`,
`font.weight-bold`, `motion.normal`, `motion.spring`; glass `lite`.

## Limits

Slint cannot put `@children` under an `if`, so a folded body still exists. Put heavy content behind your own
`if card.expanded:`. The body opens and closes at once (no height animation).

# Form: FormSection, FormRow, LinkRow

```slint
import { FormSection, FormRow, LinkRow } from "@nuk/form.slint";
```

The inset grouped form of macOS settings: rounded sections of rows, each row a label at the leading edge and its control
at the trailing edge, hairlines between rows.

```slint
FormSection {
    title: @tr("Theme");
    footer: @tr("Theme files are read from the themes folder.");
    FormRow {
        first: true;
        label: @tr("Theme");
        Select { label: @tr("Theme"); options: Themes.options; value <=> Themes.selected; }
    }
    FormRow {
        label: @tr("Window material");
        description: @tr("Shows the desktop colour through the window.");
        Select { label: @tr("Window material"); options: Materials.options; value <=> Materials.selected; }
    }
    LinkRow { label: @tr("Edit Themes…"); value: Themes.user-count; activated => { Nav.show("themes"); } }
}
```

## FormSection

| Property | Type | Meaning |
|---|---|---|
| `title` | string | Footnote semibold above the box, in `label-secondary`. The section's accessible name. |
| `footer` | string | Footnote below the box, in `label-tertiary`. |

`@children`: FormRows, LinkRows, ToggleRows, or any content. A `grouped-background` box with radius `radius.group`,
clipped. Role `groupbox` named by the title.

## FormRow

| Property | Type | Default | Meaning |
|---|---|---|---|
| `label` | string | `""` | Body text at the leading edge. |
| `description` | string | `""` | Subheadline under the label, `label-secondary`. |
| `icon` | image | none | Leading icon. |
| `first` | bool | `false` | No separator above. Set it on the first row of each section. |
| `stacked` | bool | `false` | The control goes under the label (narrow windows, wide controls). |
| `separator` | out bool | | |

`@children`: the trailing control(s). Minimum height `size.form-row` (40); the row grows with wrapped text, and a
section grows with its rows. Padding 12 × 6; separators inset 12.

**Accessibility.** A FormRow has no role: the label is decorative text. Give the control the same text as its `label`
(as in the example), so the control carries the name.

## LinkRow

A row that navigates: label, an optional value, and a trailing `chevron-right`.

| Property | Type | Default | Meaning |
|---|---|---|---|
| `label` | string | `""` | Text and accessible name. |
| `value` | string | `""` | Trailing text before the chevron. |
| `first` | bool | `false` | |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | |
| `has-focus` | out bool | | |

Callback: `activated()`. Function: `activate()`. Keys: Enter, Space and a click activate; one Tab stop. Role `button`.

## ToggleRow

The form row with a mini switch is in [`switch.md`](switch.md#togglerow).

## Text size

Form text is content text: it follows the system text size (`font.scale`), and rows grow with it.

## Tokens

`grouped-background`, `separator`, `label`, `label-secondary`, `label-tertiary`, `fill-hover`, `focus-indicator`,
`radius.group`, `size.form-row`, `size.icon`, `space.*`, `font.body`, `font.subheadline`, `font.footnote`,
`font.scale`.

## Limits

Slint gives a child no index, so rows cannot find out they are first: set `first: true` yourself.

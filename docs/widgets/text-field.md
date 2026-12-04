# TextField and SearchField

```slint
import { TextField } from "@nuk/text-field.slint";
import { SearchField } from "@nuk/search-field.slint";
```

## TextField

A one-line text input with an optional label above, a leading icon, a hint or an error below.

```slint
TextField {
    label: @tr("Profile name");
    show-label: true;
    placeholder: @tr("My Profile");
    hint: @tr("Letters, digits and spaces.");
    error: Profile.name-error;
    text <=> Profile.name;
    accepted(t) => { Profile.rename(t); }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `text` | in-out string | `""` | |
| `placeholder` | string | `""` | Shown in `label-tertiary` while empty. |
| `label` | string | `""` | Accessible name; drawn above with `show-label`. |
| `show-label` | bool | `false` | |
| `icon` | image | none | Leading icon. |
| `hint` | string | `""` | Below the field; the accessible description. |
| `error` | string | `""` | Replaces the hint in `system-red`, red border. |
| `input-type` | `InputType` | `text` | Slint's `text`, `password`, `number`, `decimal`. |
| `read-only` | bool | `false` | |
| `enabled` | bool | `true` | |
| `size` | `ButtonSize` | `normal` | Height 28; `small` 24 (the Button sizes). |
| `capsule` | bool | `false` | Force a capsule shape. |
| `trailing-space` | length | `0px` | Room at the end for something drawn over the field. |
| `clear-on-escape` | bool | `false` | Escape clears non-empty text first. |
| `accept-on-save` | bool | `false` | Ctrl+S calls `accepted` for typed text first, then the key goes on. |
| `focus-id` | string | `""` | |
| `has-focus` | out bool | | |

Callbacks: `edited(string)` on every change; `accepted(string)` on Enter.

| Key | Action |
|---|---|
| Typing, arrows, Home, End, selection, Ctrl+A/C/V/X/Z | Slint's text editing. |
| Enter | `accepted`. |
| Escape | With `clear-on-escape` and text: clear (`edited("")`). Otherwise the key goes on to the parent (a Drawer or Sheet closes). |
| Ctrl+S | With `accept-on-save`: `accepted` first, then the key goes on. |

While a text field has the focus, Ctrl+Z belongs to it, not to the toast's Undo (`KitFocus.text-editing`).

Accessibility: the wrapper is a `text-input` with name `label`, placeholder, value, read-only and enabled; description
is the error, else the hint. The inner `TextInput` has no role of its own.

Look: `text-background` fill, 1 px `border` (hover `label-tertiary`, error `system-red`), shape from the height. Focus is
the ring only, no accent border. Text size follows `ButtonMetrics.font-size(size)`. `TextFieldSkin` draws the box for
state matrices.

## SearchField

A TextField with a leading search icon and a trailing Clear button, a capsule by default. Search as the person types.

```slint
SearchField {
    label: @tr("Search settings");
    text <=> Settings.query;
    edited(q) => { Settings.filter(q); }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `text` | in-out string | `""` | |
| `placeholder` | string | `"Search"` | |
| `label` | string | `""` | Accessible name; "Search" when empty. |
| `capsule` | bool | `true` | `false`: the rounded rectangle of a text field of that size. |
| `size` | `ButtonSize` | `normal` | |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | |
| `has-focus`, `clear-shown` | out bool | | |

Callbacks: `edited(string)` per keystroke (and `""` after Clear); `accepted(string)` on Enter. Function: `clear()`.

| Key | Action |
|---|---|
| Escape | Clears the text first; a second Escape goes on to the parent. |
| Enter | `accepted`. |

The Clear button (`circle-x`) shows only with text. It is not a Tab stop (Escape does the same) but is a `button` named
"Clear" for screen readers; a click clears and puts the focus back in the field.

## Tokens

`text-background`, `border`, `label`, `label-secondary`, `label-tertiary`, `system-red`, `focus-indicator`,
`size.control`, `size.control-small`, `size.icon`, `radius.control`, `radius.capsule-from`, `font.body`,
`font.subheadline`, `space.*`.

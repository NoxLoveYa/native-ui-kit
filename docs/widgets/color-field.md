# ColorField

```slint
import { ColorField, ColorSwatch } from "@nuk/color-field.slint";
```

A colour well: a bordered 28 px button with a swatch and the hex value that opens a picker in a popover. The picker has a
saturation/brightness area, hue and alpha sliders, a hex field, presets and a "was / now" pair. The kit draws the picker
itself (no system picker).

```slint
ColorField {
    label: @tr("Accent colour");
    value <=> Brand.accent;
    edited(c) => { Brand.preview(c); }      // live, every change
    committed(c) => { Brand.save(c); }      // when a change ends
}
```

## Typed hex needs a Rust hook

Slint cannot slice strings, so typed hex is parsed in Rust. Export the parser global from the main `.slint` file and wire
it once per window:

```slint
export { KitColorText, KitColorParse } from "@nuk/color-field.slint";
```

```rust
mod ui { slint::include_modules!(); nuk::glue!(AppWindow); nuk::color_glue!(AppWindow); }
use nuk::color::ColorTarget;
ui.wire_color();
```

Without it, the swatch, picker, presets and hex display work, and typed hex is refused ("Use #rrggbb"). `nuk::color` also
has `parse_hex`, `to_hex`, `from_obs_abgr`, `to_obs_abgr`.

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `value` | in-out color | | The colour. The field writes it. |
| `alpha` | bool | `true` | Show and edit alpha (`#rrggbbaa`). |
| `label` | string | `""` | Accessible name. |
| `description` | string | `""` | |
| `presets` | `[color]` | 12 basic colours | The preset chips. |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | |
| `open`, `has-focus`, `focus-visible`, `hex-invalid` | out bool | | |
| `hex-text` | out string | | The hex field's text. |

Callbacks: `edited(color)` on every change while the panel is open; `committed(color)` when a change ends (pointer up, a
key step, Enter in the hex field, a preset, "was", or closing with uncommitted edits). Functions: `show()`, `close()`,
`submit-hex(text)`.

## Keyboard

| Where | Key | Action |
|---|---|---|
| Trigger | Enter, Space | Open the picker. |
| Panel | Tab | The first Tab lands in the hex field. |
| Panel | Escape | Close; the focus returns to the trigger. |
| Saturation/brightness area | Left, Right | Saturation ± 1 % (Shift: 10 %). |
| | Up, Down | Brightness ± 1 % (Shift: 10 %). |
| | Home, End | Brightness 0 %, 100 %. |
| Hue and alpha sliders | Arrows | ± 1 (Shift: 10). |
| | Page Up, Page Down | ± 10 % of the range. |
| | Home, End | Ends of the range. |

Each key step is one `committed`.

## Accessibility

The trigger is a `button` named "`label`: `#rrggbb`" (plus ", alpha N %" when the colour is not opaque). In the panel,
the saturation/brightness area and the hue and alpha sliders are `slider`s, and the preset chips are `button`s. As with
every popup, Narrator's scan mode can still read the window behind.

## Look

Trigger: `fill` body with a 1 px `border`, a 32 × 16 swatch (radius 4, a checkerboard under transparent colours) and the
hex text; `accent-soft` over it while the panel is open; hover `fill-hover`, pressed `fill-pressed`. Panel: regular glass.
About 117 px wide with an alpha hex; a narrower column elides the hex. `ColorFieldSkin` draws the trigger states.

`ColorSwatch { value; size; swatch-width; corner; }` is the swatch on its own (the theme editor uses it).
`ColorMath.hex(c, with-alpha)` formats a colour in Slint.

## Tokens

`fill`, `border`, `accent-soft`, `fill-hover`, `fill-pressed`, `label`, `label-secondary-on-glass`, `focus-indicator`,
`size.control`, `radius.inner`, `font.body`; glass `regular`.

## Limits

The colour is kept as hue, saturation, brightness and alpha while the panel is open, so the hue survives a grey; once
closed, the value is RGB. A press outside the panel only closes it (Slint).

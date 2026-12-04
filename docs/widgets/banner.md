# Banner

```slint
import { Banner, BannerTone } from "@nuk/banner.slint";
```

A page-level message with a tone icon, a title, an optional detail, an optional action and an optional Dismiss button.
Flat, not glass, so its colours read.

```slint
if Bridge.error != "": Banner {
    tone: BannerTone.error;
    title: Bridge.error;
    detail: @tr("Check the cable and try again.");
    action-text: @tr("Retry");
    dismissible: true;
    action => { Bridge.retry(); }
    dismissed => { Bridge.dismiss(); }
}
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `tone` | `BannerTone` | `info` | `info`, `success`, `warn`, `error`, `busy`. |
| `title` | string | `""` | Headline. |
| `detail` | string | `""` | Subheadline in `label-secondary`. |
| `action-text` | string | `""` | A button at the trailing edge when set. |
| `action-primary` | bool | `false` | The action is the prominent kind. |
| `dismissible` | bool | `false` | A ghost "Dismiss" button. |

Callbacks: `action()`, `dismissed()`. Functions: `trigger-action()`, `dismiss()`. The banner does not hide itself: the
app removes it (usually with the `if` around it).

`@children` goes under the text (a progress bar of a running task).

## Tones

| Tone | Icon | Colour |
|---|---|---|
| `info` | `info` | `accent` |
| `success` | `circle-check` | `system-green` |
| `warn` | `warn` | `system-orange` |
| `error` | `circle-x` | `system-red` |
| `busy` | a turning arc | `accent` |

The tone is an icon shape and a colour, never colour alone. The busy arc turns only while the banner exists.

## Keyboard

The banner is not a Tab stop; its action and Dismiss buttons are.

## Accessibility

The title (with the detail) is a text node and a live region: assertive for `error`, polite for the rest. It speaks when
the banner appears or its text changes (whether Narrator speaks it is an owner check). The icons are decorative. Slint has
no `alert` or `status` role.

## Look

`grouped-background`, radius `radius.group` (10), no border, no coloured edge, padding 12 / 10 / 8. A one-line banner is
36 to 44 px high.

## Tokens

`grouped-background`, `label`, `label-secondary`, `accent`, `system-green`, `system-orange`, `system-red`,
`radius.group`, `size.icon`, `space.*`, `font.body`, `font.subheadline`, `font.weight-bold`.

# Dialog (alert)

```slint
import { Dialog, DialogFocus } from "@nuk/dialog.slint";
```

A modal alert: an optional icon, a title, informative text, up to three buttons, and an optional accessory view
(`@children`). For a task that needs room (a form, long text), use a [Sheet](sheet.md).

The Dialog covers the area you give it (usually the whole window or the stage under the bar). Everything outside its
panel is inert while it is open, including the title bar.

```slint
remove := Dialog {
    width: parent.width; height: parent.height;
    title: @tr("Remove Noise Gate?");
    text: @tr("Its settings are lost.");
    primary-text: @tr("Remove");
    primary-danger: true;
    accepted => { Chain.remove(); self.close(); }
}

Button { text: @tr("Remove…"); kind: ButtonKind.danger; clicked => { remove.show(); } }
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | `""` | Headline, centred. The accessible name. |
| `text` | string | `""` | Informative text (Callout), centred. The accessible description. |
| `primary-text` | string | `""` | The primary button. Avoid "OK" unless the alert only informs. |
| `cancel-text` | string | `"Cancel"` | |
| `alternate-text` | string | `""` | A third button. Three buttons always stack. |
| `primary-danger` | bool | `false` | The primary action destroys something: red label, never the default button. |
| `busy` | bool | `false` | Buttons disabled; Escape and the scrim do nothing. |
| `dismiss-on-scrim` | bool | `true` | A press on the dimmed area is Cancel. |
| `icon` | image | none | 48 px above the title. The kit has no default; pass the app icon if you want one. |
| `panel-width` | length | `300px` | At most the area less 48 px. |
| `initial-focus` | `DialogFocus` | `auto` | `auto`: the primary button, or Cancel when the primary is destructive. `cancel`, `primary` force one. |
| `open`, `stacked` | out bool | | `stacked`: the buttons are full width, one per line. |
| `cancel-focus`, `primary-focus`, `alternate-focus` | out bool | | Which button has the focus (for checks). |

Callbacks: `accepted()` (primary), `alternated()` (third button), `cancelled()`, `opened()`, `closed()`. Functions:
`show()`, `close()`.

## Closing rules

- **Cancel, Escape and the scrim** close the dialog themselves (the focus goes back to the opener) and then call
  `cancelled()` once. While `busy` they do nothing, so a running action cannot be abandoned halfway.
- **The primary button** calls `accepted()` and does **not** close. Validate, or set `busy` while the work runs, then
  call `close()`. Do not call `close()` in `cancelled`.
- `close()` is idempotent; `closed()` fires once per close, whoever closed it.

## Buttons

Side by side (Cancel leading, primary trailing, half the width each) when there are two and no label is longer than 14
characters. Otherwise stacked full width: primary on top, then the alternate, then Cancel. The primary button is
prominent (`primary` kind), or with `primary-danger` the `danger` kind (red label).

## Keyboard

| Key | Action |
|---|---|
| Return | The primary button, unless it is destructive (then Return is Cancel). An accessory control that uses Return keeps it. |
| Escape | Cancel (not while `busy`). |
| Tab, Shift+Tab | Cycle inside the dialog. |
| Enter, Space on a button | That button. |

The focus starts on the button `initial-focus` names and returns to the opener on close. A dialog opened from outside
the window (the tray) has no opener: use `nuk::focus::FocusReturn` (see [KitRoot and focus](root-and-focus.md)).

## Accessibility

The panel is a `groupbox` named `title`, described by `text`. Slint has no `dialog` or `alertdialog` role and no
`aria-modal`: Tab is trapped, but Narrator's scan mode can still read the window behind.

## Look and motion

Thick glass, radius `radius.sheet` (16), padding 20, over `glass.scrim`. In: a fade and a scale from 96 % with the spring
over `motion.slow`; the scrim fades over `motion.normal`. Out: instant.

## Accessory view

`@children` goes between the text and the buttons (a list, a progress bar, an error line). It is built when the dialog
opens, and its elements cannot be read from outside the dialog. Do not put a Select or another popup inside.

## Tokens

`label-on-glass`, `label-secondary-on-glass`, `radius.sheet`, `space.*`, `font.body`, `font.callout`,
`font.weight-bold`, `motion.normal`, `motion.slow`, `motion.spring`; glass `thick`, `glass.scrim`.

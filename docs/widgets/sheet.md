# Sheet

```slint
import { Sheet } from "@nuk/sheet.slint";
```

A card that floats over its dimmed parent, for a task that needs its own space: a title, a scrolling body, and Cancel
and Done at the bottom trailing. Built like [Dialog](dialog.md): everything outside the panel is inert while it is open.

```slint
profile := Sheet {
    width: parent.width; height: parent.height;
    title: @tr("New Profile");
    done => { if (Profile.valid) { Profile.create(); self.close(); } }
    VerticalLayout {
        spacing: Theme.t.space.m;
        TextField { label: @tr("Name"); show-label: true; text <=> Profile.name; }
        Checkbox { text: @tr("Start from the current settings"); }
    }
}

// A Done-only sheet for long text (the template's licences sheet):
Sheet { title: @tr("Third-Party Licenses"); show-cancel: false; panel-width: 640px; done => { self.close(); } KitText { text: Notices.text; wrap: word-wrap; } }
```

## Properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `title` | string | `""` | Title 2, top leading. The accessible name. |
| `done-text` | string | `"Done"` | The prominent button. |
| `cancel-text` | string | `"Cancel"` | |
| `show-cancel` | bool | `true` | `false`: a Done-only sheet. |
| `busy` | bool | `false` | Buttons disabled; Escape does nothing. |
| `panel-width` | length | `520px` | At most the area less 48 px. |
| `panel-height` | length | `0px` | 0: as tall as the body, up to the area less 48 px. |
| `dismiss-on-scrim` | bool | `false` | A press on the dimmed area is Cancel. Off by default: a stray click must not abandon a task. |
| `open` | out bool | | |
| `cancel-focus`, `done-focus` | out bool | | |
| `shown-width`, `shown-height` | out length | | The panel's size. |

Callbacks: `done()`, `cancelled()`, `opened()`, `closed()`. Functions: `show()`, `close()`.

## Closing rules

- **Cancel and Escape** close the sheet and then call `cancelled()`. Neither works while `busy`. Escape is Cancel also
  in a Done-only sheet.
- **Done** calls `done()` and does **not** close: validate (or set `busy`), then call `close()`.
- `close()` is idempotent; `closed()` fires once per close.

Do not put a third button (Back) in the footer: a sheet has Cancel and Done only.

## Keyboard

| Key | Action |
|---|---|
| Return | Done, when no control in the body used the key. |
| Escape | Cancel (not while `busy`). |
| Tab, Shift+Tab | Cycle: body controls, Cancel, Done. |

The focus starts on the panel, so the first Tab lands on the first body control and Return is Done at once. It returns
to the opener on close.

## Accessibility

The panel is a `groupbox` named `title`. Same gaps as Dialog: no `dialog` role, no `aria-modal`.

## Look and motion

Thick glass, radius `radius.sheet` (16), padding 20, centred over `glass.scrim`. The body scrolls in a `ScrollArea`.
In: a fade and a scale from 96 % with the spring. Out: instant.

## Body

`@children` is built when the sheet opens; its elements cannot be read from outside the sheet. Switches, checkboxes,
text fields and sliders work in a body. A Select (a popup inside a popup) is untested.

## Tokens

`label-on-glass`, `label-secondary-on-glass`, `radius.sheet`, `space.*`, `font.title2`, `motion.normal`, `motion.slow`,
`motion.spring`; glass `thick`, `glass.scrim`.

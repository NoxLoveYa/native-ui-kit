# Menu and MenuButton

```slint
import { Menu, MenuButton, MenuEntry, MenuEntryKind } from "@nuk/menu.slint";
import { PopoverAlign } from "@nuk/popup.slint";
```

`Menu` is a list of commands on regular glass under an anchor. `MenuButton` is a pull-down button: a bordered button with
a chevron that opens a Menu.

## MenuEntry

| Field | Type | Meaning |
|---|---|---|
| `id` | string | Reported by `activated`. |
| `label` | string | Title Case, no articles; end with "…" when the command asks for more input. |
| `detail` | string | Optional second line (Subheadline). |
| `icon` | image | Optional leading icon. Use icons sparingly and on every item of a group or none. |
| `badge` | string | Optional trailing pill ("New"). |
| `disabled` | bool | Shown dimmed, skipped by the keys. |
| `kind` | `MenuEntryKind` | `item`, `separator`, `heading` (a sentence-case group title). |
| `checked` | bool | A check mark in the leading column (a toggled attribute or the current choice). |
| `shortcut` | string | Trailing key chord, as the app writes it ("Ctrl+G"). |
| `destructive` | bool | The item removes something: `system-red`. |

Struct literals that leave fields out get their defaults.

## MenuButton

```slint
MenuButton {
    text: @tr("View");
    label: @tr("View options");
    entries: [
        { id: "grid", label: @tr("Show Grid"), checked: View.grid },
        { kind: MenuEntryKind.separator },
        { id: "reset", label: @tr("Reset Layout…"), destructive: true },
    ];
    check-column: true;
    activated(id) => { View.run(id); }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `text` | string | `""` | Button label. |
| `icon` | image | none | |
| `entries` | `[MenuEntry]` | `[]` | At least three items (HIG); fewer belong in buttons. |
| `label` | string | `""` | Accessible name (else `text`). |
| `size` | `ButtonSize` | `normal` | The Button sizes and shapes. |
| `enabled` | bool | `true` | |
| `focus-id` | string | `""` | |
| `align` | `PopoverAlign` | `start` | Menu aligned to the button's start or end. |
| `check-column` | bool | `false` | Reserve the check column on every row so labels line up. |
| `open`, `has-focus`, `focus-visible` | out bool | | |
| `active-index` | out int | | |

Callback: `activated(string)`. Functions: `show()`, `close()`, `activate(id)`.

Click, Enter, Space, Down and Up open it (a key opens it with the first item active). Role `button`, `expandable`,
`expanded`. Look: the standard Button body with a trailing down chevron; `accent-soft` while open. `MenuButtonSkin` draws
its states.

## Menu

A Menu fills its anchor's box, like a [Popover](popover.md). Put the anchor and the Menu in one box:

```slint
Rectangle {
    add := Button { text: @tr("Add Filter"); icon: Icons.plus; checked: menu.open; clicked => { menu.toggle(false); } }
    menu := Menu {
        label: @tr("Add filter");
        entries: Chain.addable;
        activated(id) => { Chain.add(id); }
    }
}
```

| Property | Type | Default | Meaning |
|---|---|---|---|
| `entries` | `[MenuEntry]` | `[]` | |
| `label` | string | `""` | Accessible name of the list. |
| `align` | `PopoverAlign` | `start` | |
| `flip` | bool | `true` | Open upward when there is more room above. |
| `min-panel-width` | length | `280px` | |
| `check-column` | bool | `false` | |
| `open` | out bool | | |
| `active-index`, `focused-row` | out int | | |

Callback: `activated(string)` (then the menu closes). Functions: `show(focus-first: bool)`, `close()`,
`toggle(focus-first: bool)`, `activate(id)`. Pass `true` to `show` when the menu was opened by keyboard: the first item
takes the focus. With `false` the list takes the focus and the first Down or Up goes to the first or last item.

## Keyboard (open menu)

| Key | Action |
|---|---|
| Down, Up | Next or previous item, **with wrap**; separators, headings and disabled items are skipped. |
| Home, End | First, last item. |
| Enter, Space | Activate, close, focus back to the anchor. |
| Escape | Close; the focus returns to the anchor. |
| Tab | Close (as native menus do). |

Pointer: hover makes a row active; a click activates; a press outside closes (and does not reach what is under it).

## Accessibility

Slint has no `menu` or `menuitem` role. The panel is a `list` named `label`; items are `button`s with their label, the
detail and the shortcut in the description, index and count (headings and separators are counted), enabled. A `checked`
item is a checkable, checked button. Headings are text; separators have no role.

## Look

Regular glass, radius 12, padding 4. Rows 24 px (39 with a detail), radius 8. Label Body, detail Subheadline, shortcut
Callout, badge Footnote in a pill. Headings Footnote semibold, sentence case. Separators inset 10. The active row is the
`accent` highlight with an `on-accent` label (a destructive item: `system-red` with `on-system-red`), with an inner ring
when it was reached by keyboard. Disabled rows at 45 %. `MenuRowSkin` draws a row (`entry`, `active`, `focus-visible`,
`check-column`; outs `label-color`, `fill-color`, `row-radius`).

## Tokens

`label-on-glass`, `label-secondary-on-glass`, `accent`, `on-accent`, `system-red`, `on-system-red`, `fill`,
`separator`, `radius.surface`, `radius.inner`, `size.control-small`, `space.xs`, `font.body`, `font.subheadline`,
`font.callout`, `font.footnote`, `font.weight-semibold`; glass `regular`.

## Limits

No submenus. No popover arrow. Closing is instant (Slint destroys a popup's content on close). Opening slides in with a
short spring; a check that clicks inside a fresh menu must let the 20 ms start timer fire first.

# ReorderList

```slint
import { ReorderList, ReorderRow } from "@nuk/reorder.slint";
```

A list whose rows can be moved by pointer drag (on a grip), by keyboard lift-and-drop, and by Alt+Up / Alt+Down. The
list never changes your model: it reports `moved(from, to)` and the app moves the row.

```slint
list := ReorderList {
    count: Chain.rows.length;
    label: @tr("Filters");
    moved(from, to) => { Chain.move(from, to); }
    for r[i] in Chain.rows: ReorderRow {
        state <=> list.state;
        index: i;
        label: r.label;
        Card { title: r.label; /* ... */ }
    }
}
```

```rust
// the one line the app writes in Rust (`to` is the final index):
ui.global::<Chain>().on_move(move |from, to| nuk::reorder::move_in(&rows, from as usize, to as usize));
```

## ReorderList

| Property | Type | Default | Meaning |
|---|---|---|---|
| `count` | int | `0` | Number of rows. |
| `label` | string | `""` | Accessible name ("Filters"). |
| `state` | in-out `ReorderState` | idle | The one drag session; every row binds `state <=> list.state`. |
| `row-spacing` | length | `space.s` | |
| `announcement` | out string | | The last live announcement. |

Callback: `moved(int from, int to)`, `to` being the row's final index. Nothing is written while a row is dragged or
lifted, so a cancel leaves the model untouched.

## ReorderRow

| Property | Type | Default | Meaning |
|---|---|---|---|
| `state` | in-out `ReorderState` | | Bind to the list's. |
| `index` | int | `0` | |
| `label` | string | `""` | Accessible name; the ghost and the announcements say it. |
| `key` | string | `label` | Identity of the row: after a move only the row with this key takes the focus. |
| `show-grip` | bool | `true` | |
| `grip-focusable` | bool | `true` | The grip is a Tab stop. |
| `can-move-up`, `can-move-down` | out bool | | For the app's own Move Up / Move Down buttons. |
| `grip-focus` | out bool | | |

Functions: `move-up()`, `move-down()`. `@children` is the row's content (a Card, a list row); rows may have any height.

## Pointer

Press the grip and move 4 px to start a drag. A 2 px `accent` drop line shows the gap (`label-tertiary` where the drop
would change nothing); the dragged row fades; a regular-glass capsule with the label follows the pointer. Near the top
or bottom 56 px the list scrolls by itself. Release drops; Escape cancels. A drag never pans the list (it scrolls with the
wheel and the edge auto-scroll).

## Keyboard

| Where | Key | Action |
|---|---|---|
| Grip | Space, Enter | Lift the row. |
| Lifted | Up, Down, Home, End | Move the gap. |
| Lifted | Space, Enter | Drop. |
| Lifted | Escape | Cancel. |
| Lifted | Tab, or the focus leaving | Cancel (Tab then moves on). |
| Anywhere in a row | Alt+Up, Alt+Down | Move the row one step. |

After a move the moved row's grip takes the focus.

## Accessibility

The list is a `list` named `label`; rows are `list-item`s with index and count. The grip is a button "Move {label}, step
{n} of {N}", enabled when there is more than one row. A hidden polite live region announces "Lifted …", "Step k of N.",
"… moved to step k.", "… stays at step n.", "Move cancelled."

## Look

Grip `label-secondary` in a 24 px box that fills on hover and turns accent while its row is held; drop line 2 px; ghost a
34 px regular-glass capsule with Body text.

## `ReorderMath` and `ReorderState`

`ReorderMath` holds the pure rules: `final-index(from, k)`, `gap-for(from, final)`, `snap-to-source(from, k)`,
`keyboard-gap(from, k, key, count)`, `edge-speed(y, top, bottom)`. A gap `k` is the place above row `k` (`k = count`:
under the last row); dropping row `from` into gap `k` leaves it at `final-index(from, k)`.

## Tokens

`accent`, `label-secondary`, `label-tertiary`, `fill-hover`, `focus-indicator`, `size.control-small`,
`size.control-large`, `space.s`, `font.body`; glass `regular` (ghost).

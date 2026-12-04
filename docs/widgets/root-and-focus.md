# KitRoot and focus

```slint
import { KitRoot, KitWindow, KitToast } from "@nuk/root.slint";
import { KitFocus, Focusable, FocusRing } from "@nuk/focus.slint";
```

## KitRoot

Every window puts its content inside one `KitRoot`:

```slint
export component AppWindow inherits Window {
    default-font-family: Theme.t.font.family;
    default-font-size: Theme.t.font.body;
    KitRoot {
        Rectangle { background: Theme.t.window-background; }
        VerticalLayout { TitleBar { title: "My App"; } /* ... */ }
        Toast { }
    }
}
```

What it does:

- fills the window and writes its size to the `KitWindow` global (`width`, `height`), which popups use to place and cap
  themselves and to close on a resize (Slint components cannot read the window size);
- owns **Ctrl+Z** → the toast's Undo, while an undo is offered and no text field has the focus;
- draws the tooltip layer last, on top of the content, and takes the bubble down on Escape when no control used the key;
- is never a Tab stop, but a click on empty space takes the focus away from a control.

Exports the main `.slint` file needs for Rust: `KitToast` (with `nuk::toast_glue!`), `KitFocus` (with
`nuk::focus_glue!`).

## The focus ring and focus-visible

Every focusable kit part is a `Focusable` (a `FocusScope` with the browsers' `:focus-visible` rule):

- the ring shows for Tab, programmatic, popup-return and window-activation focus;
- after a pointer click it stays hidden until the next key press.

`FocusRing { show; shape-radius; inset }` draws the 2 px ring (`focus-ring.width`) in `focus-indicator`,
`focus-ring.offset` outside the shape and following its radius. Inside lists, popups, segments and tabs the ring is
`inset`, so a parent's clip never cuts it. Containers keep at least `space.xs` of padding for the same reason.

Use them in your own controls:

```slint
fs := Focusable {
    focus-id: "my-control";
    key-pressed(e) => { if (e.text == " ") { root.activate(); return accept; } reject }
}
FocusRing { show: fs.focus-visible; shape-radius: Theme.t.radius.control; }
```

`Focusable`: `in focus-id`, `out focus-visible`, `focus-by-pointer()`. Put the accessible role, name and state on the
`Focusable` itself (the focus item), so Narrator reads what has the focus.

## KitFocus: focus requests by id

Widgets take a `focus-id`. `KitFocus.request(id)` asks the widget with that id to take the focus; it answers with
`KitFocus.ack(id)` when it is enabled and has the focus.

| Member | Meaning |
|---|---|
| `request(id)` | Ask for the focus. |
| `ack(id)`, `callback acked(string)`, `last-acked` | The answer. |
| `text-editing` | True while a text field has the focus (then Ctrl+Z belongs to it). |
| `editors`, `begin-edit()`, `end-edit()` | The text-field counter behind `text-editing`. |

## FocusReturn (Rust)

A Slint popup already gives the focus back to its opener. `nuk::focus::FocusReturn` covers the rest: a docked drawer, a
dialog opened from the tray (no opener), an opener that disappeared.

```rust
mod ui { slint::include_modules!(); nuk::glue!(AppWindow); nuk::focus_glue!(AppWindow); }

let focus = nuk::focus::FocusReturn::attach(&ui);
focus.push("settings-button");                 // when the overlay opens ("" = opened from outside the window)
focus.pop(&["search-field", "first-tab"]);     // when it closes: the opener, else the fallbacks in order
focus.request("search-field");                 // now, without fallbacks
```

`pop` tries each id in turn and moves on when no widget answered within 16 ms. UI thread only.

## Tokens

`focus-indicator`, `focus-ring.width`, `focus-ring.offset`, `space.xs`.

## Limits

Slint hands the focus to a `visible: false` widget too, so a hidden opener still answers a request. Slint has no "focus
the next control" call.

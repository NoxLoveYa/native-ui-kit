# Toast

```slint
import { Toast } from "@nuk/toast.slint";
```

A short message that says what just happened, with an optional Undo. It floats at the bottom of the window and goes away
by itself. The state lives in Rust (`nuk::toast::ToastQueue`); the widget only draws it.

## Setup

In the main `.slint` file, put the Toast **last** inside `KitRoot` (it draws on top and its buttons come last in the Tab
order), and export `KitToast`:

```slint
export { KitToast } from "@nuk/root.slint";

KitRoot {
    VerticalLayout { /* the app */ }
    Toast { }                                   // bottom centre, 48 px up
}
```

In Rust:

```rust
mod ui { slint::include_modules!(); nuk::glue!(AppWindow); nuk::toast_glue!(AppWindow); }

let toasts = nuk::toast::ToastQueue::new();
toasts.attach(&ui);                                       // every window that shows the toast
toasts.show("Preset saved");
toasts.show_with_undo("Removed Denoise", move || chain.restore(removed));
```

## Widget properties

| Property | Type | Default | Meaning |
|---|---|---|---|
| `limit-width` | length | `560px` | Maximum width. |
| `bottom-gap` | length | `48px` | Distance from the window's bottom edge (when not placed by `x`/`y`). |
| `held` | out bool | | The pointer or the focus is on the toast. |

A bare `Toast { }` places itself at the bottom centre of the window. Set `x` and `y` to place it elsewhere
(`Toast { x: 16px; y: parent.height - self.height - 16px; }`).

## `ToastQueue` (Rust)

| Method | What it does |
|---|---|
| `new()` | One queue per app, UI thread only. |
| `attach(&ui)` | A window that shows the toast (several are allowed). Needs `toast_glue!` for its type. |
| `show(text)` | Replaces the current toast (the latest wins) and restarts the timer. Forgets any undo. |
| `show_with_undo(text, f)` | The same, with an Undo that runs `f` once. |
| `dismiss()` | Hides the toast; an offered undo stays valid. |
| `undo() -> bool` | Runs the undo once, clears it, hides the toast. `false` if there was none. |
| `clear_undo()` | Drops the undo. |
| `view() -> ToastView` | `{ open, text, can_undo, seq }`. |
| `duration_for(text)` | 4000 ms + 40 ms per character. |
| `attach_with(set, wire)` | Lower-level attach without the macro. |

Rules: while the pointer is over the toast or the focus is inside it, the timer stops; when both leave, it starts over in
full. The undo stays valid after the toast hides, until the next `show*` or `clear_undo`.

## Keyboard

| Key | Action |
|---|---|
| Ctrl+Z | Runs the offered undo from anywhere in the window, except while a text field has the focus (`KitRoot`). |
| Tab | Undo and Dismiss are Tab stops, last in the window. The toast never takes the focus when it appears. |
| Enter, Space on Undo | Run the undo (Space on release; a held Enter does nothing). |

## Accessibility

The message is a text node and a polite live region, so a screen reader says it without the focus moving (whether
Narrator speaks it is an owner check). Undo is a button "Undo" described as "Undo (Ctrl+Z)"; Dismiss is a button
"Dismiss".

## Look and motion

A regular-glass capsule, 36 px high, a leading info icon, the message in Body (up to three lines, then elided), Undo as a
borderless link in the accent colour (the one accent text the kit draws), and a ghost Dismiss. In: a fade and a spring
rise of 8 px. Out: instant.

## Tokens

`label-on-glass`, `label-secondary-on-glass`, `accent`, `size.control`, `space.*`, `font.body`, `motion.normal`,
`motion.spring`; glass `regular`.

## Limits

One toast at a time. HIG prefers status inside the interface and explicit dismissal; keep toasts for confirmations with
an undo.

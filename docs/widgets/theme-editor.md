# ThemeEditor

```slint
import { ThemeEditor } from "@nuk/theme-editor.slint";
```

The theme editor as a kit widget. An app embeds it in a page (the template puts it behind "Edit Themes…" in Settings).
The UI is Slint; the model is Rust (`nuk::theme::edit::ThemeEditor`, feature `theme-edit`). An app that does not import
this file pays nothing for it.

## Wiring

`Cargo.toml`: `nuk` with `theme-edit` (it implies `theme-files`). The store needs a user theme folder
(`UserDir::AppData`, the default, or `Custom`).

Main `.slint` file:

```slint
export { KitThemeEditor } from "@nuk/theme-editor.slint";
export { KitColorText, KitColorParse } from "@nuk/color-field.slint";
export { SelectOption } from "@nuk/select.slint";
```

A page:

```slint
import { ThemeEditor } from "@nuk/theme-editor.slint";

export component ThemesPage inherits Rectangle {
    // Size it from the page, not from a layout: the editor switches between its wide and narrow layouts on its own width.
    ThemeEditor { x: 0px; y: 0px; width: root.width; height: root.height; }
}
```

Rust:

```rust
mod ui {
    slint::include_modules!();
    nuk::glue!(AppWindow);
    nuk::color_glue!(AppWindow);
    nuk::theme_editor_glue!(AppWindow);
}
use nuk::color::ColorTarget;
use nuk::theme::edit::{EditorEvent, ThemeEditor};

let editor = ThemeEditor::new(&store)?;      // EditError::NoUserDir without a theme folder
editor.attach(&ui);
ui.wire_color();                             // typed hex in the colour rows
editor.on_event(|ev| {
    if let EditorEvent::Reveal(path) = ev {
        let _ = nuk_shell::dialogs::reveal_in_explorer(path);   // "Open the File in Its Folder"
    }
});
```

Keep the `ThemeEditor` value alive as long as the page can show (the template keeps it in its `App`). Before leaving the
page with unsaved changes, ask first; the template's `page-changed` handler shows how.

`EditorEvent`: `Opened(id)`, `Saved { id, bytes }`, `Duplicated(id)`, `Renamed { from, to }`, `Deleted(id)`,
`ExternalChange(id)`, `Reloaded(id)`, `Reveal(path)`.

## Properties and functions

| Member | Meaning |
|---|---|
| `in property <length> narrow-below` (760px) | Below this width the theme list becomes a Select and the list actions a More menu. |
| `out property <bool> narrow` | |
| `show-tab(tab, level)` | Show a pane from code: `colours`, `glass`, `layout`, `type`, `motion`, `app`, `check`, `issues`; `level` is the glass level on the Glass pane (`shared`, `regular`, ...). |
| `show-colour(path)`, `hide-colour()` | Open or close the colour panel of a row (`"kit.accent"`). |

`KitThemeEditor` is the global Rust fills (`themes`, `rows`, `pairs`, `issues`, `state`, options) and whose callbacks the
model handles. Apps do not set it; `theme_editor_glue!` and `attach` do.

## What the user sees

- **Theme list** (left, lite glass): built-ins with a lock, user themes, a check on the theme in use, a warning icon on a
  theme with problems, a dot for unsaved changes. Duplicate and Delete under the list; a folder button opens the file in
  Explorer.
- **Toolbar row:** Undo and Redo, Revert, Save (the prominent button), the unsaved mark, the **Preview** toggle (live
  preview), Use This Theme.
- **Theme section:** name, Dark / Light, `extends`.
- **One banner** for the open theme's state (built-in, broken file, problems, changed on disk).
- **Pane picker:** Colours, Glass (with a level picker), Layout, Type (starts with a specimen of the ten text styles),
  Motion, App (when the app has tokens), Check (contrast pairs, with the failing count), Issues (diagnostics, with the
  count). A filter and Reset Group.
- **Rows:** colours are ColorFields, lengths and numbers a Slider and a number field, booleans a Switch, enums a
  Segmented, strings a TextField. Each row shows whether it is inherited or overridden, its contrast where it has one,
  and resets to the base.

## Keyboard

| Key | Action |
|---|---|
| Ctrl+S | Save. A name, number or text typed and not yet accepted is applied first. |
| Ctrl+Z | Undo (a focused text field keeps its own Ctrl+Z). |
| Ctrl+Y, Ctrl+Shift+Z | Redo. |
| Tab order | List, Duplicate, Delete, toolbar (Undo, Revert, Save, Live preview, Use This Theme), name, mode, extends, panes, filter, rows. |

## Accessibility

Every control is a kit widget with its own role and name; the Preview toggle is a checkable button "Live preview". The
pane picker is a radio group "Token groups". Save results and errors are announced through a live region.

## Behaviour

- Built-ins are read-only. **Duplicate** writes an editable copy that `extends` the original.
- **Live preview** shows the draft in every window that follows the selection (chrome included) without selecting or
  persisting it. Turning it off, or leaving the page, shows the selection again.
- **Save** writes only what differs from the base, as `schema-version: 2`, atomically. A rename renames the file and
  updates the `extends` of the themes that depend on it.
- **Delete** asks first. **Use This Theme** selects the open theme.
- When the open file changes on disk, a clean draft reloads; a dirty one asks (keep mine or reload).

## Tokens

Every kit token: the editor is built from kit widgets. Its own layout uses `size.sidebar`, `space.*`, `radius.group`;
glass `lite` for the list.

## Limits

Slint cannot build a section around "the rows with this heading" from a flat model, so each row draws its own piece of
the section. The wide layout needs 760 px.

//! `nuk::theme_editor_glue!` on the theme-editor probe window: the macro compiles against the contract of
//! phase-4-themes-editor.md §8.4 (`KitThemeEditor`, the `KitEditor*` structs, `SelectOption`), and the check GE1
//! (tests/tests/checks/glue_editor.rs) runs it against a real Slint window (the testing backend): the rows deserialize
//! into the generated structs (also `choices`, which is a `[string]`), the models are updated in place, and the
//! callbacks reach the edit model.

#![allow(unused_imports)]

use crate::ui::{KitColorParse, KitColorText, KitEditorIssue, KitEditorPair, KitEditorRow, KitEditorState, KitEditorTheme, KitThemeEditor, SelectOption, ThemeEditorProbe};

nuk::theme_editor_glue!(ThemeEditorProbe);
// The colour rows type hex through `KitColorText.parse` (TE10): `ThemeEditorProbe::wire_color()`.
nuk::color_glue!(ThemeEditorProbe);

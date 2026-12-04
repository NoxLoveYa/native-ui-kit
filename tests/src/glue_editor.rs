//! `nuk::theme_editor_glue!` on the theme-editor probe window: the macro compiles against the contract of
//! phase-4-themes-editor.md §8.4 (`KitThemeEditor`, the `KitEditor*` structs, `SelectOption`), and the test below runs it
//! against a real Slint window (the testing backend): the rows deserialize into the generated structs (also `choices`,
//! which is a `[string]`), the models are updated in place, and the callbacks reach the edit model.

#![allow(unused_imports)]

use crate::ui::{KitColorParse, KitColorText, KitEditorIssue, KitEditorPair, KitEditorRow, KitEditorState, KitEditorTheme, KitThemeEditor, SelectOption, ThemeEditorProbe};

nuk::theme_editor_glue!(ThemeEditorProbe);
// The colour rows type hex through `KitColorText.parse` (TE10): `ThemeEditorProbe::wire_color()`.
nuk::color_glue!(ThemeEditorProbe);

#[cfg(test)]
mod tests {
    use super::*;
    use nuk::theme::edit::{EditPhase, EditValue, ThemeEditor};
    use nuk::theme::{Persist, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
    use slint::{ComponentHandle, Model};

    /// The address of the `VecModel` behind a model: the same address after an update means the model was kept.
    fn identity<T: Clone + 'static>(m: &slint::ModelRc<T>) -> *const () {
        std::ptr::from_ref(m.as_any()).cast::<()>()
    }

    #[test]
    fn the_glue_fills_the_models_in_place_and_routes_the_callbacks() {
        i_slint_backend_testing::init_no_event_loop();
        let dir = std::env::temp_dir().join(format!("nuk-glue-editor-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()));
        let cfg = ThemeStoreConfig::new("dev.nuk.tests").user_dir(UserDir::Custom(dir.join("themes"))).persist(Persist::None);
        let store = ThemeStore::new(cfg).unwrap();
        let ui = ThemeEditorProbe::new().unwrap();
        nuk_attach(&store, &ui);
        let editor = ThemeEditor::new(&store).unwrap();
        editor.attach(&ui);
        let g = ui.global::<KitThemeEditor>();

        assert_eq!(g.get_themes().row_count(), 2, "the two built-ins");
        assert_eq!(g.get_state().open.as_str(), "");
        editor.duplicate(&ThemeId::builtin("liquid-dark")).unwrap();
        let state = g.get_state();
        assert_eq!((state.open.as_str(), state.name.as_str(), state.editable, state.dirty), ("user:liquid-dark-copy", "Liquid Dark copy", true, false));
        assert_eq!(state.extends.as_str(), "builtin:liquid-dark");
        assert_eq!(g.get_themes().row_count(), 3);
        assert!((0..3).any(|i| g.get_themes().row_data(i).is_some_and(|t| t.open && !t.builtin)));
        assert_eq!(g.get_pairs().row_count(), 57);
        assert_eq!(g.get_presets().row_count(), 12);
        assert_eq!(g.get_extends_options().row_count(), 2);
        assert_eq!(g.get_extends_options().row_data(0).unwrap().value.as_str(), "builtin:liquid-dark");

        // The colours tab, and its first row.
        let rows = g.get_rows();
        assert_eq!(rows.row_count(), 27);
        let first = rows.row_data(0).unwrap();
        assert_eq!((first.path.as_str(), first.kind.as_str(), first.editable), ("kit.window-background", "colour", true));
        assert_eq!(first.choices.row_count(), 0);

        // A tab change through the callback reaches the model: the glass tab's first row has `choices` (a `[string]`).
        g.set_tab("glass".into());
        g.set_level("shared".into());
        g.invoke_view_changed();
        let backdrop = g.get_rows().row_data(0).unwrap();
        assert_eq!((backdrop.path.as_str(), backdrop.kind.as_str()), ("kit.window-backdrop", "choice"));
        let choices: Vec<String> = (0..backdrop.choices.row_count()).map(|i| backdrop.choices.row_data(i).unwrap().to_string()).collect();
        assert_eq!(choices, ["none", "acrylic", "mica", "mica-alt"]);
        assert_eq!(backdrop.choice.as_str(), "mica");

        // Back on the colours tab; an edit keeps the model and changes only the row.
        g.set_tab("colours".into());
        g.invoke_view_changed();
        let before = identity(&g.get_rows());
        let accent = (0..23).find(|&i| g.get_rows().row_data(i).unwrap().path == "kit.accent").unwrap();
        assert!(!g.get_rows().row_data(accent).unwrap().overridden);
        g.invoke_set_colour("kit.accent".into(), slint::Color::from_rgb_u8(0x11, 0x22, 0x33), true);
        assert_eq!(identity(&g.get_rows()), before, "updated in place: a focused control would survive");
        let row = g.get_rows().row_data(accent).unwrap();
        assert!(row.overridden);
        assert_eq!(row.colour, slint::Color::from_rgb_u8(0x11, 0x22, 0x33));
        assert!(row.inherited_text.starts_with("Overridden; inherited value #2ee6d6 from Liquid Dark"), "{}", row.inherited_text);
        let state = g.get_state();
        assert!(state.dirty && state.can_undo && state.can_save);
        assert_eq!(state.overrides, 1);

        // Other callbacks: undo, set-number, open while dirty (the Unsaved dialog), the answer.
        g.invoke_undo();
        assert!(!g.get_rows().row_data(accent).unwrap().overridden);
        g.invoke_set_name("Sea".into());
        assert_eq!(g.get_state().name.as_str(), "Sea");
        g.invoke_open("builtin:liquid-light".into());
        assert_eq!(g.get_state().dialog.as_str(), "unsaved");
        g.invoke_dialog_answer("cancel".into());
        assert_eq!(g.get_state().dialog.as_str(), "");
        g.invoke_save();
        assert!(dir.join("themes").join("sea.json").exists(), "saved under the new name");
        g.invoke_jump("kit.glass.levels.thick.tint".into());
        assert_eq!((g.get_tab().as_str(), g.get_level().as_str()), ("glass", "thick"), "a jump moves the view");

        // Edits the editor makes itself reach the window too.
        editor.set("kit.accent", EditValue::Colour(nuk::theme::Rgba { r: 1, g: 2, b: 3, a: 255 }), EditPhase::Commit).unwrap();
        assert!(g.get_state().dirty);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn nuk_attach(store: &ThemeStore, ui: &ThemeEditorProbe) {
        // The probe window has no `nuk::glue!`: the store needs no window for this test.
        let _ = (store, ui);
    }
}

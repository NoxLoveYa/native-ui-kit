//! TE1 to TE11: the theme editor (phase-4-themes-editor.md section 10.2), on the testing backend. A real `ThemeStore` on a
//! scratch folder (`UserDir::Custom`, `Persist::None`: nothing of the user's is touched), the real edit model
//! (`nuk::theme::edit::ThemeEditor`, attached with `theme_editor_glue!`) and the `ThemeEditorProbe` window of
//! `ui/p-theme-editor.slint` (the ThemeEditor in a 880 px wide window, narrowed by `editor-width`).
//!
//! What a check cannot read: the testing backend has no focus query, so the Tab order (TE6) is checked as the order of the
//! focusable elements in the tree (Slint's Tab order is the tree order), plus `KitFocus.last-acked` where a focus request
//! must have landed (TE5, TE7).

use super::{Check, Entry, advance, chord, color, ensure, key, settle, type_text};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use nuk::color::ColorTarget;
use nuk::theme::edit::{EditPhase, EditValue, EditorEvent, ThemeEditor};
use nuk::theme::{Persist, Rgba, ThemeId, ThemeStore, ThemeStoreConfig, UserDir};
use nuk_tests::ui::{KitFocus, KitThemeEditor, ThemeEditorProbe};
use slint::platform::Key;
use slint::{ComponentHandle, Model};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

pub fn checks() -> Vec<Entry> {
    vec![
        ("TE1", "list: role list, row labels with status; a built-in has no controls, Duplicate is there, read-only rows are text", te1_list),
        ("TE2", "rows by kind: ColorField, Slider and number field, Switch, Segmented, TextField; the choices arrive", te2_kinds),
        ("TE3", "reset only on overridden rows with its label; the control's description says inherited or overridden", te3_reset),
        ("TE4", "Ctrl+S saves, Ctrl+Z / Ctrl+Y undo and redo; in the name field Ctrl+Z is the field's and Ctrl+S still saves", te4_keys),
        ("TE5", "Check tab: rows are text with pass or fail, the tab label counts the failures, a token link jumps to the row", te5_check),
        ("TE6", "tab order: list, Duplicate, Delete, name, mode, extends, preview, actions, tabs, filter, first row control", te6_order),
        ("TE7", "a focused Slider row keeps the focus after its own row and a sibling row change in place", te7_focus),
        ("TE8", "Unsaved dialog: opening another theme while dirty asks; Cancel, Discard and Save answer it", te8_unsaved),
        ("TE9", "narrow layout (below 760 px): the list is a Select labelled Theme, a More menu has Duplicate, Rename, Delete", te9_narrow),
        ("TE10", "end to end on a scratch folder: duplicate, set accent through the ColorField hex, save; the file is the minimal JSON", te10_end_to_end),
        ("TE11", "Open the file in its folder: fires reveal for a user theme (absolute path), disabled for a built-in; the More menu and the problem banner offer it", te11_reveal),
    ]
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A store on a scratch folder, the editor, and a probe window with both attached.
struct Rig {
    ui: ThemeEditorProbe,
    store: ThemeStore,
    editor: ThemeEditor,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.dir.parent().unwrap_or(&self.dir));
    }
}

impl Rig {
    fn global(&self) -> KitThemeEditor<'_> {
        self.ui.global::<KitThemeEditor>()
    }
    fn press(&self, k: Key) {
        key(&self.ui, k);
        settle();
    }
    /// A Tab press, run through the change handlers.
    fn tabs(&self, n: usize) {
        for _ in 0..n {
            self.press(Key::Tab);
        }
    }
    fn theme_file(&self, stem: &str) -> PathBuf {
        self.dir.join(format!("{stem}.json"))
    }
    fn set_colour(&self, path: &str, rgba: u32) -> Check {
        let c = Rgba { r: (rgba >> 24) as u8, g: (rgba >> 16) as u8, b: (rgba >> 8) as u8, a: rgba as u8 };
        self.editor.set(path, EditValue::Colour(c), EditPhase::Commit).map_err(|e| e.to_string())?;
        settle();
        Ok(())
    }
}

fn rig() -> Result<Rig, String> {
    let root = std::env::temp_dir().join(format!("nuk-te-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst)));
    let dir = root.join("themes");
    let cfg = ThemeStoreConfig::new("dev.nuk.tests")
        .user_dir(UserDir::Custom(dir.clone()))
        .persist(Persist::None)
        .app_defaults("dark", nuk_tests::APP_DARK)
        .app_defaults("light", nuk_tests::APP_LIGHT);
    let store = ThemeStore::new(cfg).map_err(|e| e.to_string())?;
    let ui = ThemeEditorProbe::new().map_err(|e| e.to_string())?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    let editor = ThemeEditor::new(&store).map_err(|e| e.to_string())?;
    editor.attach(&ui);
    ui.wire_color();
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(Rig { ui, store, editor, dir })
}

/// A rig with Liquid Dark duplicated: an editable draft ("Liquid Dark copy") is open.
fn rig_with_copy() -> Result<Rig, String> {
    let r = rig()?;
    r.editor.duplicate(&ThemeId::builtin("liquid-dark")).map_err(|e| e.to_string())?;
    settle();
    ensure(r.editor.state().editable, || "the copy is not editable".to_string())?;
    Ok(r)
}

fn with(ui: &ThemeEditorProbe, label: &str, role: AccessibleRole) -> Option<ElementHandle> {
    ElementQuery::from_root(ui).match_accessible_label(label).match_accessible_role(role).find_first()
}

fn need(ui: &ThemeEditorProbe, label: &str, role: AccessibleRole) -> Result<ElementHandle, String> {
    with(ui, label, role).ok_or_else(|| format!("no {role:?} labelled {label:?}"))
}

/// Every element with this role, in tree order.
fn all(ui: &ThemeEditorProbe, role: AccessibleRole) -> Vec<ElementHandle> {
    ElementQuery::from_root(ui).match_accessible_role(role).find_all()
}

fn labels(ui: &ThemeEditorProbe, role: AccessibleRole) -> Vec<String> {
    all(ui, role).iter().filter_map(|e| e.accessible_label().map(|l| l.to_string())).collect()
}

/// The Reset buttons of rows ("Reset accent to the inherited value"), not the group's "Reset group".
fn resets(ui: &ThemeEditorProbe) -> Vec<String> {
    labels(ui, AccessibleRole::Button).into_iter().filter(|l| l.starts_with("Reset ") && l.ends_with(" to the inherited value")).collect()
}

/// The row of the model by path.
fn row(g: &KitThemeEditor<'_>, path: &str) -> Result<nuk_tests::ui::KitEditorRow, String> {
    (0..g.get_rows().row_count())
        .filter_map(|i| g.get_rows().row_data(i))
        .find(|r| r.path == path)
        .ok_or_else(|| format!("no row {path:?} in the current tab ({} rows)", g.get_rows().row_count()))
}

/// TE1: the list is a `list` named "Themes"; its rows are list items with the status in the label; open a built-in and no
/// control is editable (no ColorField trigger, no Reset), Duplicate is there, and the rows are `text` elements.
fn te1_list() -> Check {
    let r = rig()?;
    let list = all(&r.ui, AccessibleRole::List).into_iter().next().ok_or("no list")?;
    ensure(list.accessible_label().as_deref() == Some("Themes"), || format!("list label {:?}", list.accessible_label()))?;
    let rows = labels(&r.ui, AccessibleRole::ListItem);
    ensure(
        rows == ["Liquid Dark, built-in theme, selected", "Liquid Light, built-in theme"],
        || format!("rows {rows:?}"),
    )?;

    r.global().invoke_open("builtin:liquid-dark".into());
    settle();
    ensure(r.global().get_state().open == "builtin:liquid-dark" && !r.global().get_state().editable, || "the built-in did not open read-only".to_string())?;
    let item = need(&r.ui, "Liquid Dark, built-in theme, selected", AccessibleRole::ListItem)?;
    ensure(item.accessible_item_selected() == Some(true), || "the open row is not item-selected".to_string())?;
    ensure(item.accessible_item_index() == Some(0) && item.accessible_item_count() == Some(2), || {
        format!("index {:?} count {:?}", item.accessible_item_index(), item.accessible_item_count())
    })?;
    let other = need(&r.ui, "Liquid Light, built-in theme", AccessibleRole::ListItem)?;
    ensure(other.accessible_item_selected() == Some(false), || "the other row is item-selected".to_string())?;

    // Read-only rows are text ("accent: #2ee6d6"), not controls; there is no Reset and no editable control.
    let t = need(&r.ui, "accent: #2ee6d6", AccessibleRole::Text)?;
    ensure(t.accessible_role() == Some(AccessibleRole::Text), || "not text".to_string())?;
    ensure(with(&r.ui, "accent: #2ee6d6", AccessibleRole::Button).is_none(), || "a built-in row has a ColorField".to_string())?;
    ensure(resets(&r.ui).is_empty(), || "a built-in row has a Reset button".to_string())?;
    ensure(all(&r.ui, AccessibleRole::Slider).is_empty(), || "a built-in has a slider".to_string())?;
    let dup = need(&r.ui, "Duplicate", AccessibleRole::Button)?;
    ensure(dup.accessible_enabled() == Some(true), || "Duplicate is disabled for a built-in".to_string())?;
    let del = need(&r.ui, "Delete", AccessibleRole::Button)?;
    ensure(del.accessible_enabled() == Some(false), || "Delete is enabled for a built-in".to_string())?;
    ensure(r.global().get_state().banner.starts_with("Built-in themes cannot be changed"), || format!("banner {:?}", r.global().get_state().banner))?;
    let name = need(&r.ui, "Theme name", AccessibleRole::TextInput)?;
    ensure(name.accessible_enabled() == Some(false), || "the name field of a built-in is enabled".to_string())?;

    // Duplicate through the button: the copy opens, editable.
    dup.invoke_accessible_default_action();
    settle();
    ensure(r.global().get_state().open == "user:liquid-dark-copy" && r.global().get_state().editable, || {
        format!("after Duplicate: open {:?}", r.global().get_state().open)
    })?;
    ensure(with(&r.ui, "accent: #2ee6d6", AccessibleRole::Button).is_some(), || "the copy has no ColorField for accent".to_string())
}

/// TE2: the control of each kind. Colours: a ColorField trigger (a button, expandable). Layout: a Slider and its number
/// field, a Switch. Glass (Shared): the window material as a Segmented with its four words, and the `choices` of the row.
/// Type: a TextField.
fn te2_kinds() -> Check {
    let r = rig_with_copy()?;
    let trigger = need(&r.ui, "accent: #2ee6d6", AccessibleRole::Button)?;
    ensure(trigger.accessible_expandable() == Some(true), || "the colour field is not expandable".to_string())?;

    r.ui.invoke_show_tab("layout".into(), "shared".into());
    settle();
    let slider = need(&r.ui, "radius.control", AccessibleRole::Slider)?;
    ensure(slider.accessible_value_step().is_some_and(|s| s > 0.0), || format!("slider step {:?}", slider.accessible_value_step()))?;
    ensure(slider.accessible_value_maximum().is_some_and(|m| m > 0.0), || "slider has no range".to_string())?;
    need(&r.ui, "radius.control (exact value)", AccessibleRole::TextInput)?;
    let pill = need(&r.ui, "radius.pill", AccessibleRole::Switch)?;
    ensure(pill.accessible_checkable() == Some(true), || "the switch is not checkable".to_string())?;

    r.ui.invoke_show_tab("glass".into(), "shared".into());
    settle();
    let g = r.global();
    let backdrop = row(&g, "kit.window-backdrop")?;
    let choices: Vec<String> = (0..backdrop.choices.row_count()).filter_map(|i| backdrop.choices.row_data(i)).map(|s| s.to_string()).collect();
    ensure(choices == ["none", "acrylic", "mica", "mica-alt"], || format!("choices {choices:?}"))?;
    ensure(backdrop.kind == "choice" && backdrop.choice == "mica", || format!("kind {} choice {}", backdrop.kind, backdrop.choice))?;
    let group = need(&r.ui, "Window material", AccessibleRole::RadioGroup)?;
    ensure(group.accessible_description().is_some_and(|d| d.starts_with("Inherited from")), || format!("description {:?}", group.accessible_description()))?;
    for word in ["Off", "Acrylic", "Mica", "Mica Alt"] {
        need(&r.ui, word, AccessibleRole::RadioButton)?;
    }
    // Choosing a segment reaches the model: Acrylic.
    need(&r.ui, "Acrylic", AccessibleRole::RadioButton)?.invoke_accessible_default_action();
    settle();
    ensure(row(&g, "kit.window-backdrop")?.choice == "acrylic", || "the window material did not change".to_string())?;

    r.ui.invoke_show_tab("type".into(), "shared".into());
    settle();
    let family = need(&r.ui, "font.family", AccessibleRole::TextInput)?;
    ensure(family.accessible_value().is_some_and(|v| v.contains("JetBrainsMono")), || format!("family {:?}", family.accessible_value()))
}

/// TE3: Reset exists only on an overridden row, with its label; the control describes where the value comes from.
fn te3_reset() -> Check {
    let r = rig_with_copy()?;
    ensure(resets(&r.ui).is_empty(), || "a Reset button before any override".to_string())?;
    let danger = need(&r.ui, "danger: #ff5c6c", AccessibleRole::Button)?;
    ensure(danger.accessible_description().as_deref() == Some("Inherited from Liquid Dark"), || format!("inherited: {:?}", danger.accessible_description()))?;

    r.set_colour("kit.accent", 0x3aa0ffff)?;
    let accent = need(&r.ui, "accent: #3aa0ff", AccessibleRole::Button)?;
    ensure(
        accent.accessible_description().as_deref() == Some("Overridden; inherited value #2ee6d6 from Liquid Dark"),
        || format!("overridden: {:?}", accent.accessible_description()),
    )?;
    let found = resets(&r.ui);
    ensure(found == ["Reset accent to the inherited value"], || format!("reset buttons {found:?}"))?;

    need(&r.ui, "Reset accent to the inherited value", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    ensure(!row(&r.global(), "kit.accent")?.overridden, || "Reset did not remove the override".to_string())?;
    ensure(need(&r.ui, "accent: #2ee6d6", AccessibleRole::Button).is_ok(), || "the field did not go back to the inherited value".to_string())?;
    ensure(resets(&r.ui).is_empty(), || "the Reset button stayed after the reset".to_string())
}

/// TE4: Ctrl+S saves, Ctrl+Z and Ctrl+Y undo and redo (also Ctrl+Shift+Z); with the focus in the name field Ctrl+Z is the
/// field's and does not reach the editor's undo, and Ctrl+S still saves.
fn te4_keys() -> Check {
    let r = rig_with_copy()?;
    r.set_colour("kit.accent", 0x3aa0ffff)?;
    ensure(r.editor.state().dirty, || "not dirty after an edit".to_string())?;
    // A focus inside the editor (the first Tab lands on the open row of the list).
    r.press(Key::Tab);

    chord(&r.ui, &[Key::Control], "z");
    settle();
    ensure(!row(&r.global(), "kit.accent")?.overridden, || "Ctrl+Z did not undo".to_string())?;
    chord(&r.ui, &[Key::Control], "y");
    settle();
    ensure(row(&r.global(), "kit.accent")?.overridden, || "Ctrl+Y did not redo".to_string())?;
    chord(&r.ui, &[Key::Control], "z");
    settle();
    chord(&r.ui, &[Key::Control, Key::Shift], "z");
    settle();
    ensure(row(&r.global(), "kit.accent")?.overridden, || "Ctrl+Shift+Z did not redo".to_string())?;

    chord(&r.ui, &[Key::Control], "s");
    settle();
    ensure(r.theme_file("liquid-dark-copy").exists() && !r.editor.state().dirty, || "Ctrl+S did not save".to_string())?;

    // In the name field: type, then Ctrl+Z (the field's), then Ctrl+S.
    r.set_colour("kit.danger", 0xff0000ff)?;
    r.ui.global::<KitFocus>().invoke_request("te-name".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te-name", || "the name field did not take the focus".to_string())?;
    chord(&r.ui, &[Key::Control], "z");
    settle();
    ensure(row(&r.global(), "kit.danger")?.overridden, || "Ctrl+Z in the name field reached the editor's undo".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    ensure(!r.editor.state().dirty, || "Ctrl+S in the name field did not save".to_string())?;
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| e.to_string())?;
    ensure(text.contains("\"danger\": \"#ff0000\"") && text.contains("\"accent\": \"#3aa0ff\""), || format!("saved file:\n{text}"))
}

/// TE5: with a failing pair the Check tab shows rows as text with "pass" or "fail" in the label, the tab label counts the
/// failures, and a failing row's token link jumps to the row (the view moves, and its control takes the focus).
fn te5_check() -> Check {
    let r = rig_with_copy()?;
    ensure(
        labels(&r.ui, AccessibleRole::Tab).iter().any(|l| l == "Check"),
        || format!("tabs {:?}", labels(&r.ui, AccessibleRole::Tab)),
    )?;
    r.set_colour("kit.faint", 0x202225ff)?;
    let fails = r.global().get_state().fails;
    ensure(fails >= 1, || format!("no failing pair after a faint of #202225 (fails {fails})"))?;
    let tab = labels(&r.ui, AccessibleRole::Tab).into_iter().find(|l| l.starts_with("Check")).ok_or("no Check tab")?;
    ensure(tab == format!("Check ({fails})"), || format!("tab label {tab:?}, fails {fails}"))?;

    r.ui.invoke_show_tab("check".into(), "shared".into());
    settle();
    let texts = labels(&r.ui, AccessibleRole::Text);
    let passing = texts.iter().filter(|l| l.ends_with(", pass")).count();
    let failing = texts.iter().filter(|l| l.ends_with(", fail")).count();
    ensure(passing > 0 && failing as i32 == fails, || format!("{passing} passing and {failing} failing rows, fails {fails}"))?;
    let row_text = texts.iter().find(|l| l.ends_with(", fail")).cloned().unwrap_or_default();
    ensure(row_text.contains(" to 1") && row_text.contains("needs "), || format!("a failing row reads {row_text:?}"))?;
    ensure(texts.iter().any(|l| l.ends_with(", advisory")), || "no advisory row".to_string())?;

    // The link of a failing pair: "Go to faint" jumps to the Colours tab, and the faint row's control is focused.
    let link = need(&r.ui, "Go to faint", AccessibleRole::Button)?;
    r.ui.global::<KitFocus>().set_last_acked("".into());
    link.invoke_accessible_default_action();
    settle();
    ensure(r.global().get_tab() == "colours", || format!("the tab after the jump: {:?}", r.global().get_tab()))?;
    advance(120);
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:kit.faint", || {
        format!("the faint row's control did not take the focus (acked {:?})", r.ui.global::<KitFocus>().get_last_acked())
    })
}

/// TE6: the focusable parts come in the order of the spec (Slint's Tab order is the tree order).
fn te6_order() -> Check {
    let r = rig_with_copy()?;
    let roles = [
        AccessibleRole::ListItem,
        AccessibleRole::Button,
        AccessibleRole::TextInput,
        AccessibleRole::RadioGroup,
        AccessibleRole::Combobox,
        AccessibleRole::Switch,
        AccessibleRole::Tab,
    ];
    let tree: Vec<(AccessibleRole, String)> = ElementQuery::from_root(&r.ui)
        .match_predicate(move |e| e.accessible_role().is_some_and(|x| roles.contains(&x)))
        .find_all()
        .into_iter()
        .filter_map(|e| Some((e.accessible_role()?, e.accessible_label()?.to_string())))
        .collect();
    let expected: [(AccessibleRole, &str); 15] = [
        (AccessibleRole::ListItem, "Liquid Dark, built-in theme, selected"),
        (AccessibleRole::Button, "Duplicate"),
        (AccessibleRole::Button, "Delete"),
        (AccessibleRole::TextInput, "Theme name"),
        (AccessibleRole::RadioGroup, "Mode"),
        (AccessibleRole::Combobox, "Extends"),
        (AccessibleRole::Switch, "Live preview"),
        (AccessibleRole::Button, "Undo"),
        (AccessibleRole::Button, "Redo"),
        (AccessibleRole::Button, "Revert"),
        (AccessibleRole::Button, "Save"),
        (AccessibleRole::Button, "Use this theme"),
        (AccessibleRole::Tab, "Colours"),
        (AccessibleRole::TextInput, "Filter tokens"),
        (AccessibleRole::Button, "bg: #090b0e80, alpha 50 %"),
    ];
    let mut at = 0;
    for (role, label) in expected {
        let found = tree.iter().skip(at).position(|(r2, l)| *r2 == role && l.as_str() == label);
        let Some(p) = found else {
            return Err(format!("{role:?} {label:?} is missing or out of order after position {at}; the tree: {:?}", tree.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>()));
        };
        at += p + 1;
    }
    // The real Tab key: the first Tab goes to the open row of the list (the list is one Tab stop).
    r.press(Key::Tab);
    r.press(Key::DownArrow);
    Ok(())
}

/// TE7: a focused slider keeps the focus when its own row changes in place (an edit made by the editor, not by the
/// slider) and when a sibling row changes; the model itself is kept (the same `VecModel`).
fn te7_focus() -> Check {
    let r = rig_with_copy()?;
    r.ui.invoke_show_tab("layout".into(), "shared".into());
    settle();
    let g = r.global();
    let before = std::ptr::from_ref(g.get_rows().as_any()).cast::<()>();
    r.ui.global::<KitFocus>().invoke_request("te:kit.radius.control".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:kit.radius.control", || "the slider did not take the focus".to_string())?;
    let start = row(&g, "kit.radius.control")?.number;

    // Its own row changes in place: the editor sets the value; a key then moves it from there.
    r.editor.set("kit.radius.control", EditValue::Number(f64::from(start) + 4.0), EditPhase::Live).map_err(|e| e.to_string())?;
    settle();
    let mid = row(&g, "kit.radius.control")?.number;
    ensure((mid - (start + 4.0)).abs() < 0.01, || format!("the row did not change: {start} -> {mid}"))?;
    ensure(std::ptr::from_ref(g.get_rows().as_any()).cast::<()>() == before, || "the rows model was replaced".to_string())?;
    key(&r.ui, Key::RightArrow);
    settle();
    let after_key = row(&g, "kit.radius.control")?.number;
    ensure(after_key > mid, || format!("the slider lost the focus after its own row changed ({mid} -> {after_key})"))?;

    // A sibling row changes: the focus stays.
    r.editor.set("kit.radius.surface", EditValue::Number(20.0), EditPhase::Commit).map_err(|e| e.to_string())?;
    settle();
    key(&r.ui, Key::RightArrow);
    settle();
    let after_sibling = row(&g, "kit.radius.control")?.number;
    ensure(after_sibling > after_key, || format!("the slider lost the focus after a sibling changed ({after_key} -> {after_sibling})"))?;
    ensure(std::ptr::from_ref(g.get_rows().as_any()).cast::<()>() == before, || "the rows model was replaced by a sibling edit".to_string())
}

/// TE8: with unsaved changes, opening another theme shows the Unsaved dialog; Cancel keeps everything, Discard opens the
/// other theme without saving, Save writes and opens it.
fn te8_unsaved() -> Check {
    // Cancel.
    let r = rig_with_copy()?;
    r.set_colour("kit.accent", 0x3aa0ffff)?;
    r.global().invoke_open("builtin:liquid-light".into());
    settle();
    advance(50);
    ensure(r.global().get_state().dialog == "unsaved", || format!("dialog {:?}", r.global().get_state().dialog))?;
    let group = ElementQuery::from_root(&r.ui).match_accessible_role(AccessibleRole::Groupbox).find_first().ok_or("the dialog is not on screen")?;
    ensure(group.accessible_label().as_deref() == Some("Unsaved changes"), || format!("dialog title {:?}", group.accessible_label()))?;
    ensure(group.accessible_description().is_some_and(|d| d.starts_with("Save changes to")), || format!("dialog text {:?}", group.accessible_description()))?;
    need(&r.ui, "Cancel", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    advance(50);
    ensure(r.global().get_state().dialog.is_empty(), || "Cancel did not end the dialog".to_string())?;
    ensure(r.global().get_state().open == "user:liquid-dark-copy" && r.editor.state().dirty, || "Cancel changed the draft".to_string())?;

    // Discard: the other theme opens, the file of the copy has no accent.
    r.global().invoke_open("builtin:liquid-light".into());
    settle();
    advance(50);
    need(&r.ui, "Discard changes", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    advance(50);
    ensure(r.global().get_state().open == "builtin:liquid-light", || format!("after Discard: open {:?}", r.global().get_state().open))?;
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| e.to_string())?;
    ensure(!text.contains("accent"), || format!("Discard saved the change:\n{text}"))?;

    // Save: back to the copy, edit, open the other, Save.
    r.global().invoke_open("user:liquid-dark-copy".into());
    settle();
    r.set_colour("kit.accent", 0x3aa0ffff)?;
    r.global().invoke_open("builtin:liquid-light".into());
    settle();
    advance(50);
    // The dialog's Save and the header's Save have the same name: the dialog's button comes last in the tree (a popup).
    let saves = ElementQuery::from_root(&r.ui).match_accessible_label("Save").match_accessible_role(AccessibleRole::Button).find_all();
    ensure(saves.len() >= 2, || format!("{} Save buttons with the dialog open", saves.len()))?;
    saves.last().ok_or("no Save")?.invoke_accessible_default_action();
    settle();
    advance(50);
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| e.to_string())?;
    ensure(text.contains("\"accent\": \"#3aa0ff\""), || format!("the dialog's Save did not write:\n{text}"))?;
    ensure(r.global().get_state().open == "builtin:liquid-light", || format!("after Save: open {:?}", r.global().get_state().open))
}

/// TE9: below 760 px the list is a Select labelled "Theme" and the list actions are a More menu with Duplicate, Rename and
/// Delete; widening brings the list back.
fn te9_narrow() -> Check {
    let r = rig_with_copy()?;
    ensure(!r.ui.get_narrow() && !all(&r.ui, AccessibleRole::List).is_empty(), || "the wide layout has no list".to_string())?;
    r.ui.set_editor_width(600.0);
    settle();
    ensure(r.ui.get_narrow(), || "600 px is not narrow".to_string())?;
    ensure(all(&r.ui, AccessibleRole::List).is_empty(), || "the list is still there when narrow".to_string())?;
    let select = need(&r.ui, "Theme", AccessibleRole::Combobox)?;
    ensure(select.accessible_value().is_some_and(|v| v.contains("Liquid Dark copy")), || format!("the Select shows {:?}", select.accessible_value()))?;

    let more = need(&r.ui, "More theme actions", AccessibleRole::Button)?;
    more.invoke_accessible_default_action();
    settle();
    advance(50);
    let list = need(&r.ui, "Theme actions", AccessibleRole::List)?;
    ensure(list.accessible_label().as_deref() == Some("Theme actions"), || "the menu list has no name".to_string())?;
    let entries = labels(&r.ui, AccessibleRole::Button);
    ensure(
        ["Duplicate", "Rename", "Delete"].iter().all(|e| entries.iter().any(|l| l == e)),
        || format!("the More menu has {entries:?}"),
    )?;
    key(&r.ui, Key::Escape);
    settle();
    advance(50);

    r.ui.set_editor_width(880.0);
    settle();
    ensure(!r.ui.get_narrow() && !all(&r.ui, AccessibleRole::List).is_empty(), || "widening did not bring the list back".to_string())
}

/// TE11: "Open the file in its folder". On a user theme the list's button is enabled, named, and raises `Reveal` with the
/// absolute path of the file; on a built-in (no file) the button is disabled and nothing is raised. Narrow, the More menu has
/// the entry. A file with problems (and a broken one) shows the action in its banner.
fn te11_reveal() -> Check {
    use std::cell::RefCell;
    use std::rc::Rc;
    const LABEL: &str = "Open the file in its folder";
    let r = rig()?;
    let seen: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    r.editor.on_event(move |ev| {
        if let EditorEvent::Reveal(p) = ev {
            sink.borrow_mut().push(p.clone());
        }
    });

    // A built-in: the button is there and disabled, a click raises nothing, and no banner offers it.
    let button = need(&r.ui, LABEL, AccessibleRole::Button)?;
    ensure(button.accessible_enabled() == Some(false), || "the button is enabled for a built-in".to_string())?;
    ensure(!r.global().get_state().has_file && !r.global().get_state().banner_file, || format!("state {:?}", r.global().get_state()))?;
    ensure(
        labels(&r.ui, AccessibleRole::Button).iter().filter(|l| l.as_str() == LABEL).count() == 1,
        || "the built-in banner offers the action".to_string(),
    )?;
    r.global().invoke_reveal_file();
    settle();
    ensure(seen.borrow().is_empty(), || format!("a built-in raised {:?}", seen.borrow()))?;

    // A user theme: enabled, one click, one event with the absolute path of the file.
    r.global().invoke_duplicate("builtin:liquid-dark".into());
    settle();
    let file = r.theme_file("liquid-dark-copy");
    ensure(r.global().get_state().has_file && !r.global().get_state().banner_file, || format!("state {:?}", r.global().get_state()))?;
    let button = need(&r.ui, LABEL, AccessibleRole::Button)?;
    ensure(button.accessible_enabled() == Some(true), || "the button is disabled for a user theme".to_string())?;
    button.invoke_accessible_default_action();
    settle();
    ensure(*seen.borrow() == [file.clone()], || format!("raised {:?}, wanted {:?}", seen.borrow(), file))?;
    ensure(seen.borrow()[0].is_absolute(), || "the path is not absolute".to_string())?;

    // Narrow: the More menu has the entry, enabled, and it raises the event too.
    r.ui.set_editor_width(600.0);
    settle();
    need(&r.ui, "More theme actions", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    advance(50);
    let entry = need(&r.ui, LABEL, AccessibleRole::Button)?;
    ensure(entry.accessible_enabled() != Some(false), || "the menu entry is disabled for a user theme".to_string())?;
    entry.invoke_accessible_default_action();
    settle();
    advance(50);
    ensure(seen.borrow().len() == 2 && seen.borrow()[1] == file, || format!("after the menu entry: {:?}", seen.borrow()))?;
    r.ui.set_editor_width(880.0);
    settle();

    // A file with problems, and a broken one: the banner has the action (a second button next to the list's).
    std::fs::write(r.theme_file("warn"), r##"{ "name": "Warn", "mode": "dark", "extends": "builtin:liquid-dark", "colour": 1 }"##).map_err(|e| e.to_string())?;
    std::fs::write(r.theme_file("broken"), "{ \"name\": ").map_err(|e| e.to_string())?;
    r.store.reload();
    settle();
    for (id, wants) in [("user:warn", "This file has"), ("user:broken", "This file cannot be read")] {
        r.global().invoke_open(id.into());
        settle();
        let s = r.global().get_state();
        ensure(s.banner.starts_with(wants) && s.banner_file && s.has_file, || format!("{id}: banner {:?} banner_file {} has_file {}", s.banner, s.banner_file, s.has_file))?;
        let n = labels(&r.ui, AccessibleRole::Button).iter().filter(|l| l.as_str() == LABEL).count();
        ensure(n == 2, || format!("{id}: {n} buttons named {LABEL:?}, wanted the list's and the banner's"))?;
    }
    let before = seen.borrow().len();
    let banner_button = ElementQuery::from_root(&r.ui).match_accessible_label(LABEL).match_accessible_role(AccessibleRole::Button).find_all();
    banner_button.last().ok_or("no banner button")?.invoke_accessible_default_action();
    settle();
    ensure(seen.borrow().len() == before + 1 && seen.borrow().last() == Some(&r.theme_file("broken")), || format!("after the banner button: {:?}", seen.borrow()))
}

/// TE10: end to end on a scratch folder: duplicate Liquid Dark, open the accent's ColorField, type a hex, Enter; the draft
/// previews (this window's accent changed, `selected()` did not), Ctrl+S saves, the file is the minimal JSON.
fn te10_end_to_end() -> Check {
    let r = rig()?;
    ensure(r.ui.get_accent() == color(0x2ee6d6ff), || format!("accent before: {:?}", r.ui.get_accent()))?;
    need(&r.ui, "Duplicate", AccessibleRole::Button)?;
    r.global().invoke_duplicate("builtin:liquid-dark".into());
    settle();
    ensure(r.global().get_state().open == "user:liquid-dark-copy", || format!("open {:?}", r.global().get_state().open))?;

    // By keyboard: the accent's field takes the focus (a focus request by id), Enter opens its panel.
    r.ui.global::<KitFocus>().invoke_request("te:kit.accent".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:kit.accent", || "the accent field did not take the focus".to_string())?;
    r.press(Key::Return);
    advance(50);
    // The first Tab lands in the hex field (the panel holds the focus); typing replaces its text.
    r.tabs(1);
    type_text(&r.ui, "#3aa0ff");
    settle();
    ensure(r.ui.get_accent() == color(0x3aa0ffff), || format!("no live preview while typing: {:?}", r.ui.get_accent()))?;
    r.press(Key::Return);
    advance(50);
    ensure(r.ui.get_accent() == color(0x3aa0ffff), || "the accent is not the typed one after Enter".to_string())?;
    ensure(r.store.selected() == ThemeId::builtin("liquid-dark"), || "the selection moved with the preview".to_string())?;
    ensure(r.global().get_state().dirty && r.global().get_state().overrides == 1, || format!("state {:?}", r.global().get_state()))?;

    // The focus is back on the field: Ctrl+S saves from there.
    chord(&r.ui, &[Key::Control], "s");
    settle();
    let expected = "{\n  \"$schema\": \"./schema.json\",\n  \"schema-version\": 1,\n  \"name\": \"Liquid Dark copy\",\n  \"mode\": \"dark\",\n  \"extends\": \"builtin:liquid-dark\",\n  \"kit\": {\n    \"accent\": \"#3aa0ff\"\n  }\n}\n";
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| format!("no file: {e}"))?;
    ensure(text == expected, || format!("the saved file is not the minimal JSON:\n{text}"))?;
    ensure(!r.global().get_state().dirty, || "still dirty after Ctrl+S".to_string())
}

//! TE1 to TE12: the theme editor (phase-4-themes-editor.md section 10.2; TE12, the Type specimen, is the HIG redesign's, WP5),
//! and AX1 to AX4 (the Phase 4 audit: Ctrl+S with
//! text still being typed, the focus after a Duplicate), on the testing backend. A real `ThemeStore` on a
//! scratch folder (`UserDir::Custom`, `Persist::None`: nothing of the user's is touched), the real edit model
//! (`nuk::theme::edit::ThemeEditor`, attached with `theme_editor_glue!`) and the `ThemeEditorProbe` window of
//! `ui/p-theme-editor.slint` (the ThemeEditor in a 880 px wide window, narrowed by `editor-width`).
//!
//! What has the focus: the testing backend has no focus query, but the window's focus item is public
//! (`i_slint_core::window::WindowInner::focus_item`), so [`focused`] names the smallest focusable-looking element that
//! contains it. TE1, TE6, TE8, TE9 and the AX checks press real keys and read where the focus lands; `KitFocus.last-acked`
//! still tells where a focus request landed (TE5, TE7). Not for the inside of a popup: positions there are popup-relative.

use super::{Check, Entry, advance, chord, click_at, color, ensure, key, settle, type_text};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::window::WindowInner;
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
        ("TE5", "Check pane: rows are text with pass or fail, the pane label counts the failures, a token link jumps to the row", te5_check),
        ("TE6", "tab order: list, Duplicate, Delete, toolbar (Undo, Revert, Save, preview), name, mode, extends, panes, filter, first row control", te6_order),
        ("TE7", "a focused Slider row keeps the focus after its own row and a sibling row change in place", te7_focus),
        ("TE8", "Unsaved dialog: opening another theme while dirty asks; Cancel, Discard and Save answer it", te8_unsaved),
        ("TE9", "narrow layout (below 760 px): the list is a Select labelled Theme, a More menu has Duplicate, Rename, Delete", te9_narrow),
        ("TE10", "end to end on a scratch folder: duplicate, set accent through the ColorField hex, save; the file is the minimal JSON", te10_end_to_end),
        ("TE11", "Open the file in its folder: fires reveal for a user theme (absolute path), disabled for a built-in; the More menu and the problem banner offer it", te11_reveal),
        ("TE12", "Type specimen: ten styles on the Type pane, in the open theme's sizes; an edit of font.body (and font.large-title) changes them live; the Live preview toggle button turns that off and on", te12_specimen),
        ("AX1", "audit: Ctrl+S applies a name that is still being typed, then saves", ax1_name_ctrl_s),
        ("AX2", "audit: Ctrl+S applies an exact value (slider's number field, free number) and a text row that is still being typed", ax2_number_ctrl_s),
        ("AX3", "audit: Ctrl+S applies a typed hex in the colour panel; the next Ctrl+S saves", ax3_hex_ctrl_s),
        ("AX4", "audit: every Duplicate path (list button, More menu, banner) puts the focus in the copy's name field", ax4_duplicate_focus),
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

/// What has the keyboard focus, as `Role: label` of the smallest focusable-looking element that contains the focus item of the
/// window, `nothing` when no item has it. Not for the inside of a popup (positions there are relative to the popup).
fn focused(ui: &ThemeEditorProbe) -> String {
    let Some(item) = WindowInner::from_pub(ui.window()).focus_item.borrow().upgrade() else { return "nothing".to_string() };
    let g = item.geometry();
    let c = item.map_to_window(LogicalPoint::new(g.origin.x + g.size.width / 2.0, g.origin.y + g.size.height / 2.0));
    let roles = [
        AccessibleRole::ListItem,
        AccessibleRole::Button,
        AccessibleRole::TextInput,
        AccessibleRole::RadioGroup,
        AccessibleRole::Combobox,
        AccessibleRole::Switch,
        AccessibleRole::Tab,
        AccessibleRole::Slider,
    ];
    let contains = |e: &ElementHandle| {
        let (p, s) = (e.absolute_position(), e.size());
        c.x >= p.x && c.x <= p.x + s.width && c.y >= p.y && c.y <= p.y + s.height
    };
    let area = |e: &ElementHandle| e.size().width * e.size().height;
    let found = ElementQuery::from_root(ui)
        .match_predicate(move |e| e.accessible_role().is_some_and(|r| roles.contains(&r)))
        .find_all()
        .into_iter()
        .filter(contains)
        .min_by(|a, b| area(a).total_cmp(&area(b)));
    match found {
        Some(e) => format!("{:?}: {}", e.accessible_role().unwrap_or(AccessibleRole::None), e.accessible_label().unwrap_or_default()),
        None => format!("an item at ({:.0}, {:.0}) that is no known control", c.x, c.y),
    }
}

/// The Reset buttons of rows ("Reset accent to the inherited value"), not the group's "Reset Group".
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
    ensure(with(&r.ui, "accent: #2ee6d6", AccessibleRole::Button).is_some(), || "the copy has no ColorField for accent".to_string())?;

    // The list by keyboard, on a fresh window (above, Duplicate moved the focus into the name field). The list is one Tab
    // stop, after the file button of its heading: the second Tab lands on the open row.
    let r = rig_with_copy()?;
    let (dark, light, copy) = ("ListItem: Liquid Dark, built-in theme, selected", "ListItem: Liquid Light, built-in theme", "ListItem: Liquid Dark copy, user theme");
    let at = |want: &str, after: &str| {
        let got = focused(&r.ui);
        ensure(got == want, || format!("after {after} the focus is on {got:?}, wanted {want:?}"))
    };
    r.tabs(2);
    at(copy, "two Tabs")?;
    r.press(Key::Home);
    at(dark, "Home")?;
    r.press(Key::UpArrow);
    at(dark, "Up on the first row")?;
    r.press(Key::DownArrow);
    at(light, "Down")?;
    r.press(Key::End);
    at(copy, "End")?;
    r.press(Key::DownArrow);
    at(copy, "Down on the last row")?;
    r.press(Key::UpArrow);
    at(light, "Up")?;
    // The Delete key: nothing on a built-in; on a user theme it asks (the Delete dialog), and Escape answers it.
    r.press(Key::Delete);
    ensure(r.global().get_state().dialog.is_empty(), || format!("Delete on a built-in row opened the dialog {:?}", r.global().get_state().dialog))?;
    ensure(r.theme_file("liquid-dark-copy").exists(), || "Delete on a built-in removed a file".to_string())?;
    r.press(Key::DownArrow);
    at(copy, "Down to the user theme")?;
    r.press(Key::Delete);
    advance(50);
    ensure(r.global().get_state().dialog == "delete", || format!("Delete on a user row: dialog {:?}", r.global().get_state().dialog))?;
    ensure(r.theme_file("liquid-dark-copy").exists(), || "the file went before the user said yes".to_string())?;
    key(&r.ui, Key::Escape);
    settle();
    advance(50);
    ensure(r.global().get_state().dialog.is_empty() && r.theme_file("liquid-dark-copy").exists(), || "Escape did not cancel the Delete dialog".to_string())?;
    at(copy, "Escape on the Delete dialog")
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
    r.ui.invoke_show_tab("motion".into(), "shared".into());
    settle();
    let spring = need(&r.ui, "motion.spring", AccessibleRole::Switch)?;
    ensure(spring.accessible_checkable() == Some(true), || "the switch is not checkable".to_string())?;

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
    let danger = need(&r.ui, "system-red: #ff5c6c", AccessibleRole::Button)?;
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
    r.set_colour("kit.system-red", 0xff0000ff)?;
    r.ui.global::<KitFocus>().invoke_request("te-name".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te-name", || "the name field did not take the focus".to_string())?;
    chord(&r.ui, &[Key::Control], "z");
    settle();
    ensure(row(&r.global(), "kit.system-red")?.overridden, || "Ctrl+Z in the name field reached the editor's undo".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    ensure(!r.editor.state().dirty, || "Ctrl+S in the name field did not save".to_string())?;
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| e.to_string())?;
    ensure(text.contains("\"system-red\": \"#ff0000\"") && text.contains("\"accent\": \"#3aa0ff\""), || format!("saved file:\n{text}"))
}

/// TE5: with a failing pair the Check tab shows rows as text with "pass" or "fail" in the label, the tab label counts the
/// failures, and a failing row's token link jumps to the row (the view moves, and its control takes the focus).
fn te5_check() -> Check {
    let r = rig_with_copy()?;
    // The panes are the segments of a radio group "Token groups" (WP5: a Segmented, not Tabs).
    let panes = need(&r.ui, "Token groups", AccessibleRole::RadioGroup)?;
    ensure(panes.accessible_label().as_deref() == Some("Token groups"), || "the pane picker has no name".to_string())?;
    ensure(
        labels(&r.ui, AccessibleRole::RadioButton).iter().any(|l| l == "Check"),
        || format!("panes {:?}", labels(&r.ui, AccessibleRole::RadioButton)),
    )?;
    r.set_colour("kit.label-tertiary", 0x202225ff)?;
    let fails = r.global().get_state().fails;
    ensure(fails >= 1, || format!("no failing pair after a label-tertiary of #202225 (fails {fails})"))?;
    let tab = labels(&r.ui, AccessibleRole::RadioButton).into_iter().find(|l| l.starts_with("Check")).ok_or("no Check pane")?;
    ensure(tab == format!("Check ({fails})"), || format!("pane label {tab:?}, fails {fails}"))?;

    r.ui.invoke_show_tab("check".into(), "shared".into());
    settle();
    let texts = labels(&r.ui, AccessibleRole::Text);
    let passing = texts.iter().filter(|l| l.ends_with(", pass")).count();
    let failing = texts.iter().filter(|l| l.ends_with(", fail")).count();
    ensure(passing > 0 && failing as i32 == fails, || format!("{passing} passing and {failing} failing rows, fails {fails}"))?;
    let row_text = texts.iter().find(|l| l.ends_with(", fail")).cloned().unwrap_or_default();
    ensure(row_text.contains(" to 1") && row_text.contains("needs "), || format!("a failing row reads {row_text:?}"))?;
    ensure(texts.iter().any(|l| l.ends_with(", advisory")), || "no advisory row".to_string())?;

    // The link of a failing pair: "Go to label-tertiary" jumps to the Colours tab, and the label-tertiary row's control is focused.
    let link = need(&r.ui, "Go to label-tertiary", AccessibleRole::Button)?;
    r.ui.global::<KitFocus>().set_last_acked("".into());
    link.invoke_accessible_default_action();
    settle();
    ensure(r.global().get_tab() == "colours", || format!("the tab after the jump: {:?}", r.global().get_tab()))?;
    advance(120);
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:kit.label-tertiary", || {
        format!("the label-tertiary row's control did not take the focus (acked {:?})", r.ui.global::<KitFocus>().get_last_acked())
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
    ];
    let tree: Vec<(AccessibleRole, String)> = ElementQuery::from_root(&r.ui)
        .match_predicate(move |e| e.accessible_role().is_some_and(|x| roles.contains(&x)))
        .find_all()
        .into_iter()
        .filter_map(|e| Some((e.accessible_role()?, e.accessible_label()?.to_string())))
        .collect();
    // The toolbar row comes first on the right (Undo, Redo, Revert, Save, Live Preview toggle button, Use This Theme), then the Theme section (name,
    // mode, extends), then the pane picker, the filter and the rows.
    let expected: [(AccessibleRole, &str); 15] = [
        (AccessibleRole::ListItem, "Liquid Dark, built-in theme, selected"),
        (AccessibleRole::Button, "Duplicate"),
        (AccessibleRole::Button, "Delete"),
        (AccessibleRole::Button, "Undo"),
        (AccessibleRole::Button, "Redo"),
        (AccessibleRole::Button, "Revert"),
        (AccessibleRole::Button, "Save"),
        (AccessibleRole::Button, "Live preview"),
        (AccessibleRole::Button, "Use This Theme"),
        (AccessibleRole::TextInput, "Theme name"),
        (AccessibleRole::RadioGroup, "Mode"),
        (AccessibleRole::Combobox, "Extends"),
        (AccessibleRole::RadioGroup, "Token groups"),
        (AccessibleRole::TextInput, "Filter tokens"),
        (AccessibleRole::Button, "window-background: #090b0e80, alpha 50 %"),
    ];
    let mut at = 0;
    for (role, label) in expected {
        let found = tree.iter().skip(at).position(|(r2, l)| *r2 == role && l.as_str() == label);
        let Some(p) = found else {
            return Err(format!("{role:?} {label:?} is missing or out of order after position {at}; the tree: {:?}", tree.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>()));
        };
        at += p + 1;
    }
    // The real Tab key. With unsaved changes Undo, Revert and Save are enabled, Redo and Use This Theme are not (a disabled
    // control is not a Tab stop); the list is one stop (its open row), and a Segmented (the Mode, the panes) is one stop each.
    r.set_colour("kit.accent", 0x3aa0ffff)?;
    let stops = [
        "Button: Open the File in Its Folder",
        "ListItem: Liquid Dark copy, user theme, unsaved changes",
        "Button: Duplicate",
        "Button: Delete",
        "Button: Undo",
        "Button: Revert",
        "Button: Save",
        "Button: Live preview",
        "TextInput: Theme name",
        "RadioGroup: Mode",
        "Combobox: Extends",
        "RadioGroup: Token groups",
        "TextInput: Filter tokens",
        "Button: Reset Group",
        "Button: window-background:",
    ];
    let mut seen = Vec::new();
    for _ in 0..stops.len() {
        r.press(Key::Tab);
        seen.push(focused(&r.ui));
    }
    let ok = seen.iter().zip(stops).all(|(got, want)| got.starts_with(want));
    ensure(ok, || format!("Tab walked through\n  {seen:#?}\nwanted\n  {stops:#?}"))?;
    // And back: Shift+Tab from the first row control lands on the stop before it.
    r.ui.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: Key::Shift.into() });
    key(&r.ui, Key::Tab);
    r.ui.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text: Key::Shift.into() });
    settle();
    let back = focused(&r.ui);
    ensure(back == "Button: Reset Group", || format!("Shift+Tab from the first row landed on {back:?}"))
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
    // By title as well: the Theme section and the Edit group of the toolbar are group boxes too, and come first in the tree.
    let group = ElementQuery::from_root(&r.ui)
        .match_accessible_label("Unsaved changes")
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_first()
        .ok_or("the dialog is not on screen")?;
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
    need(&r.ui, "Discard Changes", AccessibleRole::Button)?.invoke_accessible_default_action();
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
    ensure(r.global().get_state().open == "builtin:liquid-light", || format!("after Save: open {:?}", r.global().get_state().open))?;
    te8_focus_returns()
}

/// TE8, the focus: the dialog gives it back to the control that had it, whichever button answered. Here the list row of
/// Liquid Dark has it (Tab, Tab, Home) when Enter on it asks; and after Delete removes the focused row the focus is not lost.
fn te8_focus_returns() -> Check {
    const DARK: &str = "ListItem: Liquid Dark, built-in theme, selected";
    let r = rig_with_copy()?;
    r.set_colour("kit.accent", 0x3aa0ffff)?;
    // The first Tab is the file button of the list, the second the open row; Home moves to Liquid Dark; Enter asks.
    r.tabs(2);
    r.press(Key::Home);
    let on = focused(&r.ui);
    ensure(on == DARK, || format!("before the dialog the focus is on {on:?}"))?;
    let ask = |r: &Rig| -> Check {
        r.press(Key::Return);
        advance(50);
        ensure(r.global().get_state().dialog == "unsaved", || format!("Enter on a row of a dirty draft: dialog {:?}", r.global().get_state().dialog))
    };
    let answer = |r: &Rig, label: &str| -> Check {
        need(&r.ui, label, AccessibleRole::Button)?.invoke_accessible_default_action();
        settle();
        advance(50);
        Ok(())
    };

    ask(&r)?;
    answer(&r, "Cancel")?;
    let got = focused(&r.ui);
    ensure(got == DARK, || format!("after Cancel the focus is on {got:?}, wanted {DARK:?}"))?;
    ensure(r.global().get_state().open == "user:liquid-dark-copy", || "Cancel opened the other theme".to_string())?;

    ask(&r)?;
    key(&r.ui, Key::Escape);
    settle();
    advance(50);
    let got = focused(&r.ui);
    ensure(got == DARK, || format!("after Escape the focus is on {got:?}, wanted {DARK:?}"))?;

    ask(&r)?;
    answer(&r, "Discard Changes")?;
    let got = focused(&r.ui);
    ensure(r.global().get_state().open == "builtin:liquid-dark", || "Discard did not open the theme".to_string())?;
    ensure(got == DARK, || format!("after Discard the focus is on {got:?}, wanted {DARK:?}"))?;

    // Save: another dirty draft, the dialog's Save is the last "Save" in the tree (a popup).
    r.global().invoke_open("user:liquid-dark-copy".into());
    settle();
    r.set_colour("kit.accent", 0x3aa0ffff)?;
    ask(&r)?;
    let saves = ElementQuery::from_root(&r.ui).match_accessible_label("Save").match_accessible_role(AccessibleRole::Button).find_all();
    saves.last().ok_or("no Save in the dialog")?.invoke_accessible_default_action();
    settle();
    advance(50);
    let got = focused(&r.ui);
    ensure(r.theme_file("liquid-dark-copy").exists() && r.global().get_state().open == "builtin:liquid-dark", || {
        format!("Save: open {:?}", r.global().get_state().open)
    })?;
    ensure(got == DARK, || format!("after Save the focus is on {got:?}, wanted {DARK:?}"))?;

    // Delete: the focused row is the user theme; the dialog's Delete removes it, and the row is gone.
    r.global().invoke_open("user:liquid-dark-copy".into());
    settle();
    r.press(Key::End);
    let got = focused(&r.ui);
    ensure(got.starts_with("ListItem: Liquid Dark copy"), || format!("End did not reach the copy: {got:?}"))?;
    r.press(Key::Delete);
    advance(50);
    ensure(r.global().get_state().dialog == "delete", || format!("Delete key: dialog {:?}", r.global().get_state().dialog))?;
    let deletes = ElementQuery::from_root(&r.ui).match_accessible_label("Delete").match_accessible_role(AccessibleRole::Button).find_all();
    deletes.last().ok_or("no Delete in the dialog")?.invoke_accessible_default_action();
    settle();
    advance(50);
    ensure(!r.theme_file("liquid-dark-copy").exists(), || "the dialog's Delete did not remove the file".to_string())?;
    advance(150); // the list gives the focus to the row that took its place once the dialog has closed
    let got = focused(&r.ui);
    ensure(got == "ListItem: Liquid Light, built-in theme", || format!("after Delete removed the focused (last) row the focus is on {got:?}, wanted the row now last"))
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

    // Rename: the name field takes the focus (the focus was nowhere near it).
    ensure(focused(&r.ui) != "TextInput: Theme name", || "the name field already has the focus".to_string())?;
    r.ui.global::<KitFocus>().set_last_acked("".into());
    need(&r.ui, "More theme actions", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    advance(50);
    need(&r.ui, "Rename", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    advance(120);
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te-name", || {
        format!("Rename: the name field did not answer the focus request (acked {:?})", r.ui.global::<KitFocus>().get_last_acked())
    })?;
    let got = focused(&r.ui);
    ensure(got == "TextInput: Theme name", || format!("after Rename the focus is on {got:?}"))?;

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
    const LABEL: &str = "Open the File in Its Folder";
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
    let expected = "{\n  \"$schema\": \"./schema.json\",\n  \"schema-version\": 2,\n  \"name\": \"Liquid Dark copy\",\n  \"mode\": \"dark\",\n  \"extends\": \"builtin:liquid-dark\",\n  \"kit\": {\n    \"accent\": \"#3aa0ff\"\n  }\n}\n";
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| format!("no file: {e}"))?;
    ensure(text == expected, || format!("the saved file is not the minimal JSON:\n{text}"))?;
    ensure(!r.global().get_state().dirty, || "still dirty after Ctrl+S".to_string())
}

/// TE12: the Type pane starts with a specimen of the ten text styles (`text` elements "<Style> specimen"). They are drawn with the
/// open theme (Live preview is on): an edit of `font.body` makes Body and Headline (which share the size) taller and leaves
/// the others as they were, one of `font.large-title` only Large Title; an undo gives the heights back; with Live preview off the
/// specimen shows the app's theme again, not the draft. The toolbar's Live preview toggle button shows on and off (`checked`) and
/// turns the preview off when it is clicked. Other panes have no specimen.
fn te12_specimen() -> Check {
    const STYLES: [&str; 10] =
        ["Large Title", "Title 1", "Title 2", "Title 3", "Headline", "Body", "Callout", "Subheadline", "Footnote", "Caption"];
    let r = rig_with_copy()?;
    let specimens = |r: &Rig| -> Vec<String> {
        labels(&r.ui, AccessibleRole::Text).into_iter().filter(|l| l.ends_with(" specimen")).collect()
    };
    ensure(specimens(&r).is_empty(), || format!("the Colours pane has a specimen: {:?}", specimens(&r)))?;
    r.ui.invoke_show_tab("type".into(), "shared".into());
    settle();
    let want: Vec<String> = STYLES.iter().map(|s| format!("{s} specimen")).collect();
    ensure(specimens(&r) == want, || format!("specimens {:?}, wanted {want:?}", specimens(&r)))?;
    ensure(r.global().get_state().preview && r.global().get_state().editable, || "no live draft".to_string())?;

    let heights = |r: &Rig| -> Result<Vec<f32>, String> {
        STYLES.iter().map(|s| Ok(need(&r.ui, &format!("{s} specimen"), AccessibleRole::Text)?.size().height)).collect()
    };
    let before = heights(&r)?;
    // The ramp reads in order: larger styles are taller (Body and Headline share a size).
    ensure(before[0] > before[1] && before[1] > before[2] && before[2] > before[3] && before[3] > before[5], || format!("heights {before:?}"))?;

    // font.body 13 -> 24: Body and Headline grow; the specimen follows a Live edit as well as a finished one.
    r.editor.set("kit.font.body", EditValue::Number(24.0), EditPhase::Live).map_err(|e| e.to_string())?;
    settle();
    let live = heights(&r)?;
    ensure(live[5] > before[5] + 3.0 && live[4] > before[4] + 3.0, || format!("body {} -> {}, headline {} -> {}", before[5], live[5], before[4], live[4]))?;
    for i in [0, 1, 2, 3, 6, 7, 8, 9] {
        ensure((live[i] - before[i]).abs() < 0.5, || format!("{} changed with font.body: {} -> {}", STYLES[i], before[i], live[i]))?;
    }
    r.editor.set("kit.font.body", EditValue::Number(24.0), EditPhase::Commit).map_err(|e| e.to_string())?;
    settle();
    ensure((heights(&r)?[5] - live[5]).abs() < 0.5, || "finishing the edit changed the specimen".to_string())?;

    // font.large-title 26 -> 44: only Large Title.
    let mid = heights(&r)?;
    r.editor.set("kit.font.large-title", EditValue::Number(44.0), EditPhase::Commit).map_err(|e| e.to_string())?;
    settle();
    let big = heights(&r)?;
    ensure(big[0] > mid[0] + 5.0, || format!("large title {} -> {}", mid[0], big[0]))?;
    for i in 1..STYLES.len() {
        ensure((big[i] - mid[i]).abs() < 0.5, || format!("{} changed with font.large-title: {} -> {}", STYLES[i], mid[i], big[i]))?;
    }

    // Undo twice: back to the first heights.
    ensure(r.editor.undo() && r.editor.undo(), || "nothing to undo".to_string())?;
    settle();
    let back = heights(&r)?;
    ensure(back.iter().zip(&before).all(|(a, b)| (a - b).abs() < 0.5), || format!("after undo {back:?}, before {before:?}"))?;

    // Live preview off: the window shows the app's theme, so the specimen does not carry the draft's edit.
    r.editor.set("kit.font.body", EditValue::Number(24.0), EditPhase::Commit).map_err(|e| e.to_string())?;
    settle();
    ensure(heights(&r)?[5] > before[5] + 3.0, || "the edit did not reach the specimen".to_string())?;
    // The toolbar's toggle Button "Live preview" shows the state (checked) and flips it when it is clicked.
    let toggle = || need(&r.ui, "Live preview", AccessibleRole::Button);
    ensure(toggle()?.accessible_checkable() == Some(true) && toggle()?.accessible_checked() == Some(true), || "the Live preview button is not a checked toggle".to_string())?;
    toggle()?.invoke_accessible_default_action();
    settle();
    ensure(!r.global().get_state().preview, || "clicking the Live preview button did not turn the preview off".to_string())?;
    ensure(toggle()?.accessible_checked() == Some(false), || "the Live preview button still shows on".to_string())?;
    let off = heights(&r)?;
    ensure(off.iter().zip(&before).all(|(a, b)| (a - b).abs() < 0.5), || format!("preview off: {off:?}, the app's theme {before:?}"))?;
    // Turned on from code (the model's state): the button follows although it flipped its own `checked` before.
    r.editor.set_preview(true);
    settle();
    ensure(toggle()?.accessible_checked() == Some(true), || "the Live preview button did not follow the model back to on".to_string())?;
    ensure(heights(&r)?[5] > before[5] + 3.0, || "preview on again did not bring the draft back".to_string())?;

    // Another pane has none.
    r.ui.invoke_show_tab("layout".into(), "shared".into());
    settle();
    ensure(specimens(&r).is_empty(), || format!("the Layout pane has a specimen: {:?}", specimens(&r)))
}

// ---- the Phase 4 audit: Ctrl+S with text still being typed, and the focus after a Duplicate ----------------------------

/// The text a field shows (the accessible value of the named text input).
fn field_text(ui: &ThemeEditorProbe, label: &str) -> Result<String, String> {
    Ok(need(ui, label, AccessibleRole::TextInput)?.accessible_value().map(|v| v.to_string()).unwrap_or_default())
}

/// Replace the text of the field that has the focus (Ctrl+A, then the new text) and check that nothing has been applied yet.
fn retype(r: &Rig, label: &str, text: &str) -> Check {
    chord(&r.ui, &[Key::Control], "a");
    type_text(&r.ui, text);
    settle();
    let shown = field_text(&r.ui, label)?;
    ensure(shown == text, || format!("{label}: Ctrl+A and typing left {shown:?}, wanted {text:?}"))
}

/// AX1: the name is applied by Enter or by leaving the field; Ctrl+S while the name is still being typed must apply it first
/// (the file is then the renamed one), not save the old name and drop the typing.
fn ax1_name_ctrl_s() -> Check {
    let r = rig_with_copy()?;
    r.set_colour("kit.system-red", 0xff0000ff)?;
    r.ui.global::<KitFocus>().invoke_request("te-name".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te-name", || "the name field did not take the focus".to_string())?;
    retype(&r, "Theme name", "Ocean")?;
    ensure(r.editor.state().name == "Liquid Dark copy", || "the name was applied before Enter, Tab or Ctrl+S".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    let (old, new) = (r.theme_file("liquid-dark-copy"), r.theme_file("ocean"));
    ensure(new.exists() && !old.exists(), || format!("Ctrl+S did not save the renamed theme: ocean.json {}, liquid-dark-copy.json {}", new.exists(), old.exists()))?;
    let text = std::fs::read_to_string(&new).map_err(|e| e.to_string())?;
    ensure(text.contains("\"name\": \"Ocean\"") && text.contains("\"system-red\": \"#ff0000\""), || format!("the saved file:\n{text}"))?;
    ensure(!r.editor.state().dirty && r.editor.state().name == "Ocean", || format!("state after Ctrl+S: {:?}", r.editor.state()))
}

/// AX2: the exact-value field of a slider row (clicked into), a free number (the App tab) and a text row (the Type tab): the
/// value typed and not yet applied by Enter is applied by Ctrl+S, which then saves it.
fn ax2_number_ctrl_s() -> Check {
    // The number field of a slider row.
    let r = rig_with_copy()?;
    r.ui.invoke_show_tab("layout".into(), "shared".into());
    settle();
    let field = need(&r.ui, "radius.control (exact value)", AccessibleRole::TextInput)?;
    let (x, y) = super::centre(&field);
    click_at(&r.ui, x, y);
    settle();
    let on = focused(&r.ui);
    ensure(on == "TextInput: radius.control (exact value)", || format!("a click on the exact-value field put the focus on {on:?}"))?;
    retype(&r, "radius.control (exact value)", "14")?;
    ensure(!r.editor.state().dirty, || "typing in the number field applied the value before Enter".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| format!("no file after Ctrl+S: {e}"))?;
    ensure(text.contains("\"control\": 14") && !r.editor.state().dirty, || format!("the number typed in the field was not saved:\n{text}"))?;

    // A free number (an app value has no range, so the field stands alone and takes the focus by id).
    let r = rig_with_copy()?;
    r.ui.invoke_show_tab("app".into(), "shared".into());
    settle();
    r.ui.global::<KitFocus>().invoke_request("te:app.gap".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:app.gap", || "the app.gap field did not take the focus".to_string())?;
    retype(&r, "gap", "13")?;
    ensure(!r.editor.state().dirty, || "typing in app.gap applied the value before Enter".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| format!("no file after Ctrl+S: {e}"))?;
    ensure(text.contains("\"gap\": 13"), || format!("app.gap typed and saved with Ctrl+S:\n{text}"))?;

    // A text row.
    let r = rig_with_copy()?;
    r.ui.invoke_show_tab("type".into(), "shared".into());
    settle();
    r.ui.global::<KitFocus>().invoke_request("te:kit.font.family".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:kit.font.family", || "the font.family field did not take the focus".to_string())?;
    retype(&r, "font.family", "Arial")?;
    ensure(!r.editor.state().dirty, || "typing in font.family applied the value before Enter".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| format!("no file after Ctrl+S: {e}"))?;
    ensure(text.contains("\"family\": \"Arial\""), || format!("font.family typed and saved with Ctrl+S:\n{text}"))
}

/// AX3: a hex typed in the colour panel in a short form waits for Enter; Ctrl+S applies it as Enter does. The panel is a popup,
/// which keys do not leave, so the Save command above it may need the next Ctrl+S (from the field, where the focus is back).
fn ax3_hex_ctrl_s() -> Check {
    let r = rig_with_copy()?;
    r.ui.global::<KitFocus>().invoke_request("te:kit.accent".into());
    settle();
    ensure(r.ui.global::<KitFocus>().get_last_acked() == "te:kit.accent", || "the accent field did not take the focus".to_string())?;
    r.press(Key::Return);
    advance(50);
    r.tabs(1); // the hex field of the panel
    chord(&r.ui, &[Key::Control], "a");
    type_text(&r.ui, "f00");
    settle();
    ensure(!r.editor.state().dirty, || "a short hex was applied before Enter".to_string())?;
    chord(&r.ui, &[Key::Control], "s");
    settle();
    advance(50);
    let accent = row(&r.global(), "kit.accent")?.colour;
    ensure(accent == color(0xff0000ff), || format!("Ctrl+S did not apply the typed #f00: the accent is {accent:?}"))?;
    if !r.theme_file("liquid-dark-copy").exists() || r.editor.state().dirty {
        chord(&r.ui, &[Key::Control], "s");
        settle();
    }
    let text = std::fs::read_to_string(r.theme_file("liquid-dark-copy")).map_err(|e| format!("no file: {e}"))?;
    ensure(text.contains("\"accent\": \"#ff0000\"") && !r.editor.state().dirty, || format!("the colour typed in the panel was not saved:\n{text}"))
}

/// AX4: Duplicate from the list's button, from the More menu and from the banner of a built-in all open the copy with the name
/// field focused, so it can be renamed at once.
fn ax4_duplicate_focus() -> Check {
    let name = "TextInput: Theme name";
    let landed = |r: &Rig, how: &str| -> Check {
        advance(120);
        let (acked, on) = (r.ui.global::<KitFocus>().get_last_acked(), focused(&r.ui));
        ensure(acked == "te-name" && on == name, || format!("after Duplicate from {how}: the name field answered {acked:?}, the focus is on {on:?}"))
    };
    let reset = |r: &Rig| {
        r.ui.global::<KitFocus>().set_last_acked("".into());
    };

    // The list's button.
    let r = rig()?;
    r.global().invoke_open("builtin:liquid-dark".into());
    settle();
    reset(&r);
    need(&r.ui, "Duplicate", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    ensure(r.global().get_state().open == "user:liquid-dark-copy", || format!("open {:?}", r.global().get_state().open))?;
    landed(&r, "the list's button")?;

    // The More menu of the narrow layout (the focus is moved off the name field first).
    r.tabs(1);
    ensure(focused(&r.ui) != name, || "Tab did not leave the name field".to_string())?;
    r.ui.set_editor_width(600.0);
    settle();
    reset(&r);
    need(&r.ui, "More theme actions", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    advance(50);
    need(&r.ui, "Duplicate", AccessibleRole::Button)?.invoke_accessible_default_action();
    settle();
    ensure(r.global().get_state().open == "user:liquid-dark-copy-copy", || format!("open {:?}", r.global().get_state().open))?;
    landed(&r, "the More menu")?;

    // The banner of a built-in (the list's Duplicate comes first in the tree, the banner's last).
    r.ui.set_editor_width(880.0);
    settle();
    r.global().invoke_open("builtin:liquid-light".into());
    settle();
    r.tabs(1);
    reset(&r);
    let buttons = ElementQuery::from_root(&r.ui).match_accessible_label("Duplicate").match_accessible_role(AccessibleRole::Button).find_all();
    ensure(buttons.len() == 2, || format!("{} Duplicate buttons next to a built-in, wanted the list's and the banner's", buttons.len()))?;
    buttons.last().ok_or("no banner button")?.invoke_accessible_default_action();
    settle();
    ensure(r.global().get_state().open == "user:liquid-light-copy", || format!("open {:?}", r.global().get_state().open))?;
    landed(&r, "the banner")
}
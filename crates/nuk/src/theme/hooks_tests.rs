//! Tests of the store hooks of Phase 4 WP3 that need no editor: the preview slot, echo suppression, write-through, the
//! rename-aware selection and the effective window material. They run with and without the feature `theme-edit`.

use super::mock::{APP_DARK as MOCK_APP, Mock};
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

fn config() -> ThemeStoreConfig {
    ThemeStoreConfig::new("dev.nuk.tests").user_dir(UserDir::None).persist(Persist::None)
}

fn theme(name: &str, extends: Option<&str>, accent: &str) -> String {
    let ext = extends.map(|e| format!(r#""extends": "{e}","#)).unwrap_or_default();
    format!(r#"{{ "name": "{name}", "mode": "dark", {ext} "kit": {{ "accent": "{accent}" }} }}"#)
}

fn file(stem: &str, text: &str) -> UserFile {
    UserFile::new(stem, Some(format!("C:\\themes\\{stem}.json").into()), Ok(text.to_string()))
}

type Log = Rc<RefCell<Vec<ThemeEvent>>>;

fn log(s: &ThemeStore) -> Log {
    let l: Log = Rc::new(RefCell::new(Vec::new()));
    let c = l.clone();
    s.on_changed(move |e| c.borrow_mut().push(e.clone()));
    l
}

fn delta(upserts: Vec<UserFile>, removed: &[&str]) -> UserFilesChange {
    UserFilesChange::Delta { upserts, removed: removed.iter().map(|s| (*s).to_string()).collect() }
}

fn red(w: &Mock) -> u64 {
    w.red().unwrap()
}

// ---- echo suppression -----------------------------------------------------------------------

#[test]
fn a_delta_with_the_bytes_the_store_has_changes_nothing_and_says_nothing() {
    let s = ThemeStore::new(config()).unwrap();
    let a = file("ocean", &theme("Ocean", None, "#3aa0ff"));
    s.apply_user_files(delta(vec![a.clone()], &[]));
    s.select(&ThemeId::user("ocean")).unwrap();
    let events = log(&s);
    let generation = s.inner.borrow().build_cache["ocean"].built.generation;

    s.apply_user_files(delta(vec![a], &[]));
    assert!(events.borrow().is_empty(), "no event for bytes the store already has: {:?}", events.borrow());
    assert_eq!(s.inner.borrow().build_cache["ocean"].built.generation, generation, "no second compose");

    // Other bytes still go through.
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#112233"))], &[]));
    assert!(events.borrow().iter().any(|e| matches!(e, ThemeEvent::Applied { .. })));
    assert_eq!(s.kit().accent, Rgba::parse("#112233").unwrap());
}

#[test]
fn a_rescan_is_never_filtered() {
    let s = ThemeStore::new(config()).unwrap();
    let a = file("ocean", &theme("Ocean", None, "#3aa0ff"));
    s.apply_user_files(delta(vec![a.clone()], &[]));
    let events = log(&s);
    s.apply_user_files(UserFilesChange::Replace(vec![a]));
    assert!(events.borrow().contains(&ThemeEvent::ListChanged), "reload() always reports");
}

#[test]
fn a_removal_of_a_file_the_store_does_not_list_is_an_echo() {
    let s = ThemeStore::new(config()).unwrap();
    let events = log(&s);
    s.apply_user_files(delta(vec![], &["gone"]));
    assert!(events.borrow().is_empty());
}

#[test]
fn stale_echoes_of_the_editors_own_writes_are_dropped() {
    let s = ThemeStore::new(config()).unwrap();
    let window = Mock::new(false);
    s.attach_inner(None, window.clone()).unwrap();
    let (a, b) = (file("ocean", &theme("Ocean", None, "#010101")), file("ocean", &theme("Ocean", None, "#020202")));
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#000000"))], &[]));
    s.select(&ThemeId::user("ocean")).unwrap();

    s.write_through(vec![a.clone()], vec![], None);
    s.write_through(vec![b.clone()], vec![], None);
    assert_eq!(red(&window), 2);
    let applied = window.applied.borrow().len();
    let events = log(&s);

    // The watcher reports the first save, then the second (the debounce let both through).
    s.apply_user_files(delta(vec![a.clone()], &[]));
    assert_eq!(red(&window), 2, "the older bytes are not applied");
    s.apply_user_files(delta(vec![b.clone()], &[]));
    assert!(events.borrow().is_empty(), "no event at all: {:?}", events.borrow());
    assert_eq!(window.applied.borrow().len(), applied, "the window was applied to zero times");

    // The newest bytes have come back from the watcher: the ring is done. Older bytes that arrive now are written by
    // somebody else (Notepad's undo, git checkout, a sync tool): an outside edit, not a stale echo.
    s.apply_user_files(delta(vec![a.clone()], &[]));
    assert_eq!(red(&window), 1, "older bytes after the newest echo are an outside edit");

    // An edit from outside is taken, and it forgets the ring: going back to older bytes is an edit too.
    s.write_through(vec![a.clone()], vec![], None);
    s.write_through(vec![b.clone()], vec![], None);
    assert_eq!(red(&window), 2);
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#030303"))], &[]));
    assert_eq!(red(&window), 3);
    s.apply_user_files(delta(vec![a], &[]));
    assert_eq!(red(&window), 1, "an outside edit back to older bytes is not an echo");
}

#[test]
fn the_ring_is_kept_until_the_newest_echo_has_come() {
    // Save A, save B: the watcher may report A first (stale, dropped) and B after; only B ends the ring.
    let s = ThemeStore::new(config()).unwrap();
    let window = Mock::new(false);
    s.attach_inner(None, window.clone()).unwrap();
    let (a, b) = (file("ocean", &theme("Ocean", None, "#010101")), file("ocean", &theme("Ocean", None, "#020202")));
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#000000"))], &[]));
    s.select(&ThemeId::user("ocean")).unwrap();
    s.write_through(vec![a.clone()], vec![], None);
    s.write_through(vec![b.clone()], vec![], None);
    s.apply_user_files(delta(vec![a.clone()], &[]));
    assert_eq!(red(&window), 2, "A is stale while B has not come");
    s.apply_user_files(delta(vec![a.clone()], &[]));
    assert_eq!(red(&window), 2, "and still stale the second time");
    s.apply_user_files(delta(vec![b], &[]));
    s.apply_user_files(delta(vec![a], &[]));
    assert_eq!(red(&window), 1, "B came, so A is an outside edit now");
}

#[test]
fn write_through_takes_the_files_at_once_and_does_not_select_them() {
    let s = ThemeStore::new(config().new_file_policy(NewFilePolicy::Select)).unwrap();
    let events = log(&s);
    s.write_through(vec![file("fresh", &theme("Fresh", None, "#3aa0ff"))], vec![], None);
    assert!(s.themes().iter().any(|t| t.id == ThemeId::user("fresh")));
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark", "a theme the editor wrote is not a dropped file");
    assert!(events.borrow().contains(&ThemeEvent::ListChanged));
}

// ---- rename -----------------------------------------------------------------------------------

#[test]
fn a_rename_moves_the_selection_and_the_fixed_windows_without_a_fallback() {
    let s = ThemeStore::new(config()).unwrap();
    s.apply_user_files(delta(vec![file("old", &theme("Old", None, "#3aa0ff"))], &[]));
    let (old, new) = (ThemeId::user("old"), ThemeId::user("new"));
    s.select(&old).unwrap();
    let follower = Mock::new(false);
    let fixed = Mock::new(false);
    s.attach_inner(None, follower.clone()).unwrap();
    s.attach_inner(Some(old.clone()), fixed.clone()).unwrap();
    let events = log(&s);

    s.write_through(vec![file("new", &theme("New", None, "#3aa0ff"))], vec!["old".to_string()], Some((old.clone(), new.clone())));
    assert_eq!(s.selected(), new);
    assert!(s.themes().iter().all(|t| t.id != old));
    assert!(!events.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { .. })), "{:?}", events.borrow());
    assert_eq!(red(&follower), 0x3a);
    assert_eq!(red(&fixed), 0x3a, "the fixed window follows the rename and keeps its theme");
    assert!(s.inner.borrow().targets.iter().any(|t| t.fixed.as_ref() == Some(&new)));
}

// ---- the preview slot -------------------------------------------------------------------------

fn preview_of(s: &ThemeStore, id: &str, accent: &str) -> Preview {
    let mut kit = s.kit();
    kit.accent = Rgba::parse(accent).unwrap();
    Preview { id: ThemeId::user(id), kit, app: Value::Object(Map::new()), mode: Mode::Dark, root: "liquid-dark".into() }
}

#[test]
fn a_preview_is_shown_but_is_not_a_selection() {
    let s = ThemeStore::new(config()).unwrap();
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#3aa0ff"))], &[]));
    let follower = Mock::new(false);
    let fixed_dark = Mock::new(false);
    let fixed_draft = Mock::new(false);
    s.attach_inner(None, follower.clone()).unwrap();
    s.attach_inner(Some(ThemeId::builtin("liquid-dark")), fixed_dark.clone()).unwrap();
    s.attach_inner(Some(ThemeId::user("ocean")), fixed_draft.clone()).unwrap();
    assert_eq!(red(&fixed_draft), 0x3a);
    let events = log(&s);

    s.set_preview(Some(preview_of(&s, "ocean", "#112233"))).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark", "the selection is unchanged");
    assert_eq!(red(&follower), 0x11, "the windows that follow the selection show the draft");
    assert_eq!(red(&fixed_draft), 0x11, "a window fixed to the draft's theme too");
    assert_eq!(red(&fixed_dark), 0x2e, "another fixed window keeps its theme");
    assert_eq!(s.resolved().slint.accent.red(), 0x11, "resolved() is what is shown");
    assert!(matches!(events.borrow().as_slice(), [ThemeEvent::Previewed { id, .. }] if id.as_str() == "user:ocean"), "{:?}", events.borrow());

    // Something else re-applies the selection while the draft is shown: still the draft, still `Previewed`.
    events.borrow_mut().clear();
    s.set_system_overrides(SystemOverrides::default());
    assert_eq!(red(&follower), 0x11);
    assert!(matches!(events.borrow().as_slice(), [ThemeEvent::Previewed { .. }]));

    // The end of a preview shows the selection again and says `Applied`.
    events.borrow_mut().clear();
    s.set_preview(None).unwrap();
    assert_eq!(red(&follower), 0x2e);
    assert_eq!(red(&fixed_draft), 0x3a);
    assert!(matches!(events.borrow().as_slice(), [ThemeEvent::Applied { id, .. }] if id.as_str() == "builtin:liquid-dark"));
}

#[test]
fn an_explicit_selection_ends_the_preview() {
    let s = ThemeStore::new(config()).unwrap();
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#3aa0ff"))], &[]));
    let follower = Mock::new(false);
    s.attach_inner(None, follower.clone()).unwrap();
    s.set_preview(Some(preview_of(&s, "ocean", "#112233"))).unwrap();
    let events = log(&s);

    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:liquid-light");
    assert_eq!(red(&follower), 0x07, "the light accent, not the draft");
    assert!(s.inner.borrow().preview.is_none());
    assert!(matches!(events.borrow().as_slice(), [ThemeEvent::Applied { .. }]));
}

#[test]
fn a_failed_selection_keeps_the_preview() {
    let s = ThemeStore::new(config()).unwrap();
    let follower = Mock::new(false);
    s.attach_inner(None, follower.clone()).unwrap();
    s.set_preview(Some(preview_of(&s, "ocean", "#112233"))).unwrap();
    assert!(s.select(&ThemeId::user("nope")).is_err());
    assert!(s.inner.borrow().preview.is_some());
    assert_eq!(red(&follower), 0x11);
}

#[test]
fn a_new_window_starts_with_what_the_others_show() {
    let s = ThemeStore::new(config()).unwrap();
    s.set_preview(Some(preview_of(&s, "ocean", "#112233"))).unwrap();
    let late = Mock::new(false);
    s.attach_inner(None, late.clone()).unwrap();
    assert_eq!(red(&late), 0x11);
}

// ---- the effective window material (the Chrome fallback) --------------------------------------

fn bg_alpha(w: &Mock) -> u64 {
    w.applied.borrow().last().and_then(|(kit, _)| kit["window-background"]["alpha"].as_u64()).unwrap()
}

#[test]
fn a_window_without_a_backdrop_gets_an_opaque_page() {
    let s = ThemeStore::new(config()).unwrap();
    let window = Mock::new(false);
    s.attach_inner(None, window.clone()).unwrap();
    assert_eq!(s.resolved().backdrop, WindowBackdrop::Mica);
    assert_eq!(bg_alpha(&window), 0x80, "Mica: the page is see-through");
    let events = log(&s);

    // What `Chrome` says when the platform cannot do transparency.
    s.set_effective_backdrop(Some(WindowBackdrop::None));
    assert_eq!(s.effective_backdrop(), Some(WindowBackdrop::None));
    assert_eq!(s.resolved().backdrop, WindowBackdrop::None);
    assert_eq!(s.resolved().page.material, WindowBackdrop::None);
    assert_eq!(bg_alpha(&window), 255, "bg is composed opaque: no translucent page on an undefined window");
    assert!(events.borrow().iter().any(|e| matches!(e, ThemeEvent::Applied { .. })));

    // Every theme, also the next one, and a theme that asks for Acrylic.
    s.add_theme_json("acrylic", r##"{ "name": "A", "mode": "dark", "kit": { "window-backdrop": "acrylic", "window-background": "#090b0e40" } }"##);
    s.select(&ThemeId::user("acrylic")).unwrap();
    assert_eq!(s.resolved().backdrop, WindowBackdrop::None);
    assert_eq!(bg_alpha(&window), 255);
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert_eq!(bg_alpha(&window), 255);

    // Back to each theme's own material; the same value again is not a change.
    let n = events.borrow().len();
    s.set_effective_backdrop(Some(WindowBackdrop::None));
    assert_eq!(events.borrow().len(), n);
    s.set_effective_backdrop(None);
    assert_eq!(s.resolved().backdrop, WindowBackdrop::Mica);
    assert_eq!(bg_alpha(&window), 0x66);
}

#[test]
fn the_effective_backdrop_applies_to_a_preview_too() {
    let s = ThemeStore::new(config()).unwrap();
    let window = Mock::new(false);
    s.attach_inner(None, window.clone()).unwrap();
    s.set_effective_backdrop(Some(WindowBackdrop::None));
    s.set_preview(Some(preview_of(&s, "ocean", "#112233"))).unwrap();
    assert_eq!(bg_alpha(&window), 255);
    assert_eq!(s.resolved().backdrop, WindowBackdrop::None);
}

#[test]
fn preview_warnings_belong_to_the_preview_and_not_to_the_theme() {
    let s = ThemeStore::new(config().app_defaults("dark", MOCK_APP)).unwrap();
    s.apply_user_files(delta(vec![file("ocean", &theme("Ocean", None, "#3aa0ff"))], &[]));
    let window = Mock::new(true);
    s.attach_inner(None, window).unwrap();
    let mut p = preview_of(&s, "ocean", "#112233");
    p.app = serde_json::json!({ "meter-red": "not-a-colour", "label": "x" });
    s.set_preview(Some(p)).unwrap();
    let warnings = s.preview_diagnostics();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].path, "app.meter-red");
    assert!(s.diagnostics(&ThemeId::user("ocean")).is_empty(), "the file's diagnostics are not touched");
    s.set_preview(None).unwrap();
    assert!(s.preview_diagnostics().is_empty());
}

//! Tests of the user theme folder: discovery, caps, the schema copy, the persisted selection.
//! Each test runs on its own thread, so the thread-local `%APPDATA%` override never leaks between tests.

use super::*;
use crate::theme::{Mode, NewFilePolicy, Origin, Persist, ThemeEvent, ThemeStatus, ThemeStore, ThemeStoreConfig, UserDir};
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    /// Replaces `%APPDATA%` for this thread (the tests never touch the real one).
    pub(super) static APPDATA_OVERRIDE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A fake `%APPDATA%` for the current thread.
struct FakeAppData {
    dir: tempfile::TempDir,
}

impl FakeAppData {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        APPDATA_OVERRIDE.with(|o| *o.borrow_mut() = Some(dir.path().to_path_buf()));
        FakeAppData { dir }
    }
    fn root(&self) -> &Path {
        self.dir.path()
    }
}

impl Drop for FakeAppData {
    fn drop(&mut self) {
        APPDATA_OVERRIDE.with(|o| *o.borrow_mut() = None);
    }
}

const APP: &str = "dev.nuk.tests";

fn theme(name: &str, accent: &str) -> String {
    format!(r##"{{ "name": "{name}", "mode": "dark", "kit": {{ "accent": "{accent}" }} }}"##)
}

fn custom(dir: &Path) -> ThemeStoreConfig {
    ThemeStoreConfig::new(APP).user_dir(UserDir::Custom(dir.to_path_buf())).persist(Persist::None)
}

fn status(s: &ThemeStore, id: &str) -> Option<ThemeStatus> {
    s.themes().into_iter().find(|t| t.id.as_str() == id).map(|t| t.status)
}

fn events(s: &ThemeStore) -> Rc<RefCell<Vec<ThemeEvent>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    s.on_changed(move |e| l.borrow_mut().push(e.clone()));
    log
}

#[test]
fn discovery_ids_caps_reserved() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("Ocean.json"), theme("Ocean", "#3aa0ff")).unwrap();
    fs::write(dir.join("UPPER.JSON"), theme("Upper", "#010203")).unwrap();
    fs::write(dir.join("notes.txt"), "not a theme").unwrap();
    fs::write(dir.join("theme.json.bak"), "not a theme").unwrap();
    fs::write(dir.join("bad.json"), "{ \"name\": ").unwrap();
    fs::write(dir.join("utf.json"), [0xff, 0xfe, 0x00]).unwrap();
    fs::write(dir.join("big.json"), vec![b' '; (MAX_FILE_BYTES + 1) as usize]).unwrap();
    fs::create_dir(dir.join("folder.json")).unwrap();
    // A theme-looking file under the reserved name is not a theme: the store replaces it with the schema.
    fs::write(dir.join("schema.json"), theme("Sneaky", "#ffffff")).unwrap();

    let s = ThemeStore::new(custom(dir)).unwrap();
    let ids: Vec<String> = s.themes().into_iter().map(|t| t.id.to_string()).collect();
    for id in ["user:ocean", "user:upper", "user:bad", "user:utf", "user:big"] {
        assert!(ids.iter().any(|i| i == id), "{id} missing in {ids:?}");
    }
    assert_eq!(ids.len(), 2 + 5, "built-ins + 5 user themes only: {ids:?}");

    assert_eq!(status(&s, "user:ocean"), Some(ThemeStatus::Ok));
    assert_eq!(status(&s, "user:upper"), Some(ThemeStatus::Ok));
    assert!(matches!(status(&s, "user:bad"), Some(ThemeStatus::Broken(_))));
    assert!(matches!(status(&s, "user:utf"), Some(ThemeStatus::Broken(_))));
    assert!(matches!(status(&s, "user:big"), Some(ThemeStatus::Broken(1))));
    let big = s.diagnostics(&ThemeId::user("big"));
    assert!(big[0].message.contains("256 KiB"), "{}", big[0].message);
    assert_eq!(big[0].file.as_deref(), Some(dir.join("big.json").as_path()));
    assert!(s.diagnostics(&ThemeId::user("utf"))[0].message.contains("UTF-8"));

    let ocean = s.themes().into_iter().find(|t| t.id.as_str() == "user:ocean").unwrap();
    assert_eq!(ocean.name, "Ocean");
    assert_eq!(ocean.mode, Mode::Dark);
    assert_eq!(ocean.origin, Origin::User(dir.join("Ocean.json")));

    assert_eq!(fs::read_to_string(dir.join(SCHEMA_FILE)).unwrap(), crate::theme::SCHEMA_JSON, "schema copy written");
    assert_eq!(s.user_dir().as_deref(), Some(dir));
}

#[test]
fn scan_caps_the_file_count() {
    let tmp = tempfile::tempdir().unwrap();
    for n in 0..(MAX_FILES + 6) {
        fs::write(tmp.path().join(format!("t{n:03}.json")), theme("T", "#010203")).unwrap();
    }
    let found = scan(tmp.path());
    assert_eq!(found.len(), MAX_FILES);
    assert_eq!(found[0].stem, "t000", "sorted by name, so the cap is deterministic");
}

#[test]
fn missing_folder_is_created_with_the_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("deep").join("themes");
    let s = ThemeStore::new(custom(&dir)).unwrap();
    assert_eq!(s.themes().len(), 2);
    assert_eq!(fs::read_to_string(dir.join(SCHEMA_FILE)).unwrap(), crate::theme::SCHEMA_JSON);
}

#[test]
fn schema_copy_is_refreshed_by_content() {
    let tmp = tempfile::tempdir().unwrap();
    let s = ThemeStore::new(custom(tmp.path())).unwrap();
    let schema = tmp.path().join(SCHEMA_FILE);
    fs::write(&schema, "{}").unwrap();
    s.reload();
    assert_eq!(fs::read_to_string(&schema).unwrap(), crate::theme::SCHEMA_JSON, "an older copy is replaced");
}

#[test]
fn appdata_folder_layout() {
    let fake = FakeAppData::new();
    let cfg = ThemeStoreConfig::new(APP);
    assert_eq!(user_dir(&cfg), Some(fake.root().join(APP).join("themes")));
    assert_eq!(persist_path(&cfg), Some(fake.root().join(APP).join("nuk").join("theme.json")));
    assert_eq!(user_dir(&cfg.clone().user_dir(UserDir::None)), None);
}

#[test]
fn reload_rescans_and_reports() {
    let tmp = tempfile::tempdir().unwrap();
    let s = ThemeStore::new(custom(tmp.path())).unwrap();
    let log = events(&s);
    assert_eq!(s.themes().len(), 2);

    fs::write(tmp.path().join("late.json"), theme("Late", "#112233")).unwrap();
    s.reload();
    assert_eq!(status(&s, "user:late"), Some(ThemeStatus::Ok));
    assert!(log.borrow().contains(&ThemeEvent::ListChanged));
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark", "ListOnly: a new file is listed, not selected");

    fs::remove_file(tmp.path().join("late.json")).unwrap();
    s.reload();
    assert_eq!(status(&s, "user:late"), None);
}

/// A listener that reads `kit()` on `ListChanged` while the selected theme's file was just deleted.
#[test]
fn deleted_selected_theme_never_leaves_a_selection_without_tokens() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("gone.json"), theme("Gone", "#3aa0ff")).unwrap();
    let s = ThemeStore::new(custom(tmp.path())).unwrap();
    s.select(&ThemeId::user("gone")).unwrap();

    let seen = Rc::new(RefCell::new(Vec::new()));
    let (store, log) = (s.clone(), seen.clone());
    s.on_changed(move |e| log.borrow_mut().push((e.clone(), store.selected(), store.kit().accent)));
    fs::remove_file(tmp.path().join("gone.json")).unwrap();
    s.reload();

    let dark = crate::theme::Rgba::parse("#2ee6d6").unwrap();
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");
    let seen = seen.borrow();
    assert!(matches!(seen[0].0, ThemeEvent::ListChanged));
    assert!(seen.iter().all(|(_, sel, accent)| sel.as_str() == "builtin:liquid-dark" && *accent == dark), "{seen:?}");
    assert!(seen.iter().any(|(e, ..)| matches!(e, ThemeEvent::Applied { .. })));
    assert!(seen.iter().any(|(e, ..)| matches!(e, ThemeEvent::Fallback { .. })));
}

#[test]
fn reload_recreates_a_deleted_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("themes");
    let s = ThemeStore::new(custom(&dir)).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    s.reload();
    assert!(dir.join(SCHEMA_FILE).exists());
}

#[test]
fn select_policy_picks_a_reloaded_new_file() {
    let tmp = tempfile::tempdir().unwrap();
    let s = ThemeStore::new(custom(tmp.path()).new_file_policy(NewFilePolicy::Select)).unwrap();
    fs::write(tmp.path().join("fresh.json"), theme("Fresh", "#445566")).unwrap();
    s.reload();
    assert_eq!(s.selected().as_str(), "user:fresh");
    assert_eq!(s.kit().accent, crate::theme::Rgba::parse("#445566").unwrap());
}

#[test]
fn persist_select_and_fallback() {
    let fake = FakeAppData::new();
    let themes = fake.root().join(APP).join("themes");
    fs::create_dir_all(&themes).unwrap();
    fs::write(themes.join("ocean.json"), theme("Ocean", "#3aa0ff")).unwrap();
    let persisted = fake.root().join(APP).join("nuk").join("theme.json");
    let cfg = || ThemeStoreConfig::new(APP);

    // nothing persisted yet: the default
    let s = ThemeStore::new(cfg()).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");
    assert!(!persisted.exists(), "no write without an explicit select");

    // select writes the file, atomically (no temp file is left)
    let ocean = ThemeId::user("ocean");
    s.select(&ocean).unwrap();
    let body: serde_json::Value = serde_json::from_str(&fs::read_to_string(&persisted).unwrap()).unwrap();
    assert_eq!(body, serde_json::json!({ "version": 1, "selected": "user:ocean" }));
    let leftovers: Vec<_> = fs::read_dir(persisted.parent().unwrap()).unwrap().filter_map(Result::ok).collect();
    assert_eq!(leftovers.len(), 1, "only theme.json: {leftovers:?}");

    // "restart": the selection comes back
    let s2 = ThemeStore::new(cfg()).unwrap();
    assert_eq!(s2.selected(), ocean);
    assert_eq!(s2.kit().accent, crate::theme::Rgba::parse("#3aa0ff").unwrap());

    // the file is gone at the next start: Fallback to the first listener, and the persisted id stays
    fs::remove_file(themes.join("ocean.json")).unwrap();
    let s3 = ThemeStore::new(cfg()).unwrap();
    let log = events(&s3);
    assert_eq!(s3.selected().as_str(), "builtin:liquid-dark");
    assert!(
        log.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { wanted, used } if wanted == &ocean && used.as_str() == "builtin:liquid-dark")),
        "{:?}",
        log.borrow()
    );
    let after: serde_json::Value = serde_json::from_str(&fs::read_to_string(&persisted).unwrap()).unwrap();
    assert_eq!(after["selected"], "user:ocean", "a fallback is not persisted");

    // the file comes back: the persisted choice is honoured again
    fs::write(themes.join("ocean.json"), theme("Ocean", "#3aa0ff")).unwrap();
    assert_eq!(ThemeStore::new(cfg()).unwrap().selected(), ocean);

    // removal while running: fallback, persisted id still not overwritten
    let s4 = ThemeStore::new(cfg()).unwrap();
    let log = events(&s4);
    fs::remove_file(themes.join("ocean.json")).unwrap();
    s4.reload();
    assert_eq!(s4.selected().as_str(), "builtin:liquid-dark");
    assert!(log.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { .. })));
    let after: serde_json::Value = serde_json::from_str(&fs::read_to_string(&persisted).unwrap()).unwrap();
    assert_eq!(after["selected"], "user:ocean");

    // an explicit select of a built-in does persist
    s4.select(&ThemeId::builtin("liquid-light")).unwrap();
    let after: serde_json::Value = serde_json::from_str(&fs::read_to_string(&persisted).unwrap()).unwrap();
    assert_eq!(after["selected"], "builtin:liquid-light");
}

#[test]
fn persist_none_writes_nothing() {
    let fake = FakeAppData::new();
    let s = ThemeStore::new(ThemeStoreConfig::new(APP).persist(Persist::None)).unwrap();
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert!(!fake.root().join(APP).join("nuk").exists());
}

#[test]
fn persisted_file_is_untrusted() {
    assert_eq!(parse_persisted(r#"{"version":1,"selected":"user:Ocean"}"#), Some(ThemeId::user("ocean")));
    assert_eq!(parse_persisted(r#"{"version":1,"selected":"liquid-light"}"#), Some(ThemeId::builtin("liquid-light")));
    for bad in [
        "",
        "{",
        "[]",
        r#"{"selected":"user:a"}"#,
        r#"{"version":2,"selected":"user:a"}"#,
        r#"{"version":1,"selected":5}"#,
        r#"{"version":1,"selected":"other:a"}"#,
        r#"{"version":1,"selected":""}"#,
    ] {
        assert_eq!(parse_persisted(bad), None, "{bad}");
    }

    let fake = FakeAppData::new();
    let cfg = ThemeStoreConfig::new(APP);
    let path = persist_path(&cfg).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![b'x'; 10_000]).unwrap();
    assert_eq!(read_persisted(&cfg), None);
    let s = ThemeStore::new(cfg).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");
    drop(fake);
}

/// An editor that still holds the file open without sharing: a sharing violation, retried once.
#[cfg(windows)]
#[test]
fn locked_file_is_busy_not_broken() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("locked.json");
    fs::write(&path, theme("Locked", "#010203")).unwrap();

    let held = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&path).unwrap();
    assert!(matches!(read_file(&path), Err(ReadError::Busy)));
    assert_eq!(load_file(&path).unwrap_err(), Skip::Busy);
    drop(held);
    assert!(read_file(&path).is_ok());
    assert_eq!(load_file(&tmp.path().join("nothing.json")).unwrap_err(), Skip::Gone);
}

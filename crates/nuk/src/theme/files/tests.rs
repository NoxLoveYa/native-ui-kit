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

    // the file is gone at the next start: `startup_fallback()` says so (to every listener, not only the first),
    // and the persisted id stays
    fs::remove_file(themes.join("ocean.json")).unwrap();
    let s3 = ThemeStore::new(cfg()).unwrap();
    assert_eq!(s3.selected().as_str(), "builtin:liquid-dark");
    let expected = ThemeEvent::Fallback { wanted: ocean.clone(), used: ThemeId::builtin("liquid-dark") };
    assert_eq!(s3.startup_fallback(), Some(expected.clone()));
    let (first, second) = (events(&s3), events(&s3));
    assert!(first.borrow().is_empty() && second.borrow().is_empty(), "no replay: the getter is the way");
    assert_eq!(s3.startup_fallback(), Some(expected), "it stays until an explicit selection");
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

fn persisted_id(path: &Path) -> serde_json::Value {
    let body: serde_json::Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    body["selected"].clone()
}

/// M2: a select that fails while applying leaves the selection, the persisted file and the window as they were.
#[test]
fn failed_select_leaves_the_persisted_file_alone() {
    use crate::theme::mock::Mock;
    let fake = FakeAppData::new();
    let themes = fake.root().join(APP).join("themes");
    fs::create_dir_all(&themes).unwrap();
    fs::write(themes.join("ocean.json"), theme("Ocean", "#123456")).unwrap();
    let persisted = fake.root().join(APP).join("nuk").join("theme.json");

    let s = ThemeStore::new(ThemeStoreConfig::new(APP)).unwrap();
    let window = Mock::new(false);
    s.attach_inner(None, window.clone()).unwrap();
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    let before = fs::read_to_string(&persisted).unwrap();
    assert_eq!(persisted_id(&persisted), "builtin:liquid-light");

    window.fail_on_red.set(Some(0x12));
    let ocean = ThemeId::user("ocean");
    assert!(matches!(s.select(&ocean), Err(crate::theme::SelectError::Apply(_))));
    assert_eq!(s.selected().as_str(), "builtin:liquid-light");
    assert_eq!(fs::read_to_string(&persisted).unwrap(), before, "the persisted file is untouched");
    assert_eq!(window.red(), Some(0x07), "the window shows liquid-light again");

    // a restart still comes back to liquid-light
    assert_eq!(ThemeStore::new(ThemeStoreConfig::new(APP)).unwrap().selected().as_str(), "builtin:liquid-light");
}

/// M3: a fixed window whose file was deleted. `reload()` runs, and the next `select` still works.
#[test]
fn deleted_fixed_theme_file_does_not_break_select() {
    use crate::theme::mock::Mock;
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("f.json"), theme("F", "#778899")).unwrap();
    let s = ThemeStore::new(custom(tmp.path())).unwrap();
    let (main, compare) = (Mock::new(false), Mock::new(false));
    s.attach_inner(None, main.clone()).unwrap();
    s.attach_inner(Some(ThemeId::user("f")), compare.clone()).unwrap();
    assert_eq!(compare.red(), Some(0x77));

    fs::remove_file(tmp.path().join("f.json")).unwrap();
    s.reload();
    assert_eq!(status(&s, "user:f"), None);

    s.select(&ThemeId::builtin("liquid-light")).expect("select succeeds");
    assert_eq!(main.red(), Some(0x07), "the main window applied");
    assert_eq!(compare.red(), Some(0x2e), "the orphaned compare window shows the default");
}

/// L14: a theme added from a string has no file, so a selection of it is never written.
#[test]
fn memory_themes_are_never_persisted() {
    let fake = FakeAppData::new();
    let persisted = fake.root().join(APP).join("nuk").join("theme.json");
    let s = ThemeStore::new(ThemeStoreConfig::new(APP).new_file_policy(NewFilePolicy::Select)).unwrap();

    let id = s.add_theme_json("mem", &theme("Mem", "#010203"));
    assert_eq!(s.selected(), id, "Select policy selects it");
    assert!(!persisted.exists(), "but nothing is written for an id with no file");

    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert_eq!(persisted_id(&persisted), "builtin:liquid-light");
    s.select(&id).unwrap();
    assert_eq!(s.selected(), id);
    assert_eq!(persisted_id(&persisted), "builtin:liquid-light", "an explicit select of it does not overwrite the last real choice");

    // a restart is not confused by a stale `user:mem`
    let s2 = ThemeStore::new(ThemeStoreConfig::new(APP)).unwrap();
    assert_eq!(s2.selected().as_str(), "builtin:liquid-light");
    assert_eq!(s2.startup_fallback(), None);

    // a theme that has a file is persisted by the Select policy
    let themes = fake.root().join(APP).join("themes");
    fs::write(themes.join("real.json"), theme("Real", "#040506")).unwrap();
    s.reload();
    assert_eq!(s.selected().as_str(), "user:real");
    assert_eq!(persisted_id(&persisted), "user:real");
}

/// L1: the startup `Fallback` is a getter that any code can read; an explicit selection clears it.
#[test]
fn startup_fallback_is_cleared_by_an_explicit_select() {
    let fake = FakeAppData::new();
    let persisted = fake.root().join(APP).join("nuk").join("theme.json");
    fs::create_dir_all(persisted.parent().unwrap()).unwrap();
    fs::write(&persisted, r#"{"version":1,"selected":"user:gone"}"#).unwrap();

    let s = ThemeStore::new(ThemeStoreConfig::new(APP)).unwrap();
    assert!(matches!(s.startup_fallback(), Some(ThemeEvent::Fallback { wanted, used })
        if wanted == ThemeId::user("gone") && used.as_str() == "builtin:liquid-dark"));
    s.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert_eq!(s.startup_fallback(), None);

    let clean = ThemeStore::new(ThemeStoreConfig::new(APP)).unwrap();
    assert_eq!(clean.startup_fallback(), None, "nothing to report when the persisted theme loaded");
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

#[test]
fn a_scan_removes_stale_temp_files_of_any_theme_and_keeps_recent_ones() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("ocean.json"), theme("Ocean", "#3aa0ff")).unwrap();
    // A crash in the middle of a write leaves `<name>.json.tmp` behind; `write_atomic` only cleans the one of the theme it
    // writes, so the leftovers of other themes stayed for ever.
    let old = std::time::SystemTime::now() - Duration::from_secs(3600);
    let leftover = |name: &str, modified: std::time::SystemTime| {
        let p = dir.join(name);
        fs::write(&p, "half a theme").unwrap();
        fs::File::options().write(true).open(&p).unwrap().set_modified(modified).unwrap();
        p
    };
    let stale = leftover("crashed.json.tmp", old);
    let stale_upper = leftover("OTHER.JSON.TMP", old);
    let recent = leftover("writing.json.tmp", std::time::SystemTime::now());
    let unrelated = leftover("notes.tmp", old);

    let found = scan_dir(dir);
    assert_eq!(found.iter().map(|f| f.stem.as_str()).collect::<Vec<_>>(), ["ocean"], "a temp file is never a theme");
    assert!(!stale.exists() && !stale_upper.exists(), "the stale leftovers are gone");
    assert!(recent.exists(), "a recent one may be a write that is going on");
    assert!(unrelated.exists(), "only `.json.tmp` files are ours");
    assert!(dir.join("ocean.json").exists());
}
const BRAND: &str = r##"{ "name": "Brand Dark", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "accent": "#ff8a00" } }"##;

/// B2: an app built-in is persisted like a kit built-in, and a new store restores it. An app that stops shipping it
/// gets the default and a `Fallback`, and the saved id stays until the next explicit choice.
#[test]
fn b2_an_app_built_in_is_persisted_and_restored() {
    let fake = FakeAppData::new();
    let persisted = fake.root().join(APP).join("nuk").join("theme.json");
    let cfg = || ThemeStoreConfig::new(APP).builtin_theme("brand-dark", BRAND);
    let brand = ThemeId::builtin("brand-dark");

    let s = ThemeStore::new(cfg()).unwrap();
    assert_eq!(s.selected().as_str(), "builtin:liquid-dark");
    s.select(&brand).unwrap();
    assert_eq!(persisted_id(&persisted), "builtin:brand-dark");

    // "restart": the selection comes back, and so does the look.
    let s2 = ThemeStore::new(cfg()).unwrap();
    assert_eq!(s2.selected(), brand);
    assert_eq!(s2.kit().accent, crate::theme::Rgba::parse("#ff8a00").unwrap());
    assert_eq!(s2.startup_fallback(), None);

    // A build of the app that no longer ships it: the default is shown, the saved choice is kept.
    let s3 = ThemeStore::new(ThemeStoreConfig::new(APP)).unwrap();
    assert_eq!(s3.selected().as_str(), "builtin:liquid-dark");
    assert!(matches!(s3.startup_fallback(), Some(ThemeEvent::Fallback { wanted, .. }) if wanted == brand));
    assert_eq!(persisted_id(&persisted), "builtin:brand-dark", "a fallback is not persisted");
}
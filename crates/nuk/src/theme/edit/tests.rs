//! Tests E1 to E16 of the theme edit model (phase-4-themes-editor.md §10.1), and the actions the windows call.
//! No Slint window: the store has a mock window (`mock.rs`), and the editor's windows are fake targets.

use super::*;
use crate::theme::mock::{APP_DARK as MOCK_APP, Mock};
use crate::theme::{NewFilePolicy, Persist, ThemeStoreConfig, UserDir, UserFilesChange};
use i_slint_backend_testing as testing;
use std::fs;

const APP: &str = "dev.nuk.tests";

fn ocean_text() -> String {
    theme("Ocean", "builtin:liquid-dark", r##""accent": "#3aa0ff""##)
}

fn theme(name: &str, extends: &str, kit: &str) -> String {
    format!(r##"{{ "name": "{name}", "mode": "dark", "extends": "{extends}", "kit": {{ {kit} }} }}"##)
}

struct Rig {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    store: ThemeStore,
    ed: ThemeEditor,
    window: Rc<Mock>,
    events: Rc<RefCell<Vec<EditorEvent>>>,
    log: Rc<RefCell<Vec<ThemeEvent>>>,
}

fn rig(files: &[(&str, String)]) -> Rig {
    build(files, false, false)
}

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn build(files: &[(&str, String)], app: bool, persist: bool) -> Rig {
    build_with(files, app, persist, |cfg| cfg)
}

/// [`build`], with a last say on the store's config (the app's own built-in themes, for one).
fn build_with(files: &[(&str, String)], app: bool, persist: bool, tune: impl FnOnce(ThemeStoreConfig) -> ThemeStoreConfig) -> Rig {
    if !PLATFORM.with(|p| p.replace(true)) {
        testing::init_no_event_loop();
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("themes");
    fs::create_dir_all(&dir).unwrap();
    for (n, t) in files {
        fs::write(dir.join(format!("{n}.json")), t).unwrap();
    }
    let mut cfg = ThemeStoreConfig::new(APP).user_dir(UserDir::Custom(dir.clone()));
    cfg = if persist {
        files::override_appdata(Some(tmp.path().join("appdata")));
        cfg.persist(Persist::KitFile)
    } else {
        cfg.persist(Persist::None)
    };
    if app {
        cfg = cfg.app_defaults("dark", MOCK_APP).app_defaults("light", MOCK_APP);
    }
    let store = ThemeStore::new(tune(cfg)).unwrap();
    let window = Mock::new(app);
    store.attach_inner(None, window.clone()).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    store.on_changed(move |e| l.borrow_mut().push(e.clone()));
    let ed = ThemeEditor::new(&store).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let e = events.clone();
    ed.on_event(move |ev| e.borrow_mut().push(ev.clone()));
    Rig { _tmp: tmp, dir, store, ed, window, events, log }
}

fn id(s: &str) -> ThemeId {
    s.parse().unwrap()
}

fn colour(hex: &str) -> EditValue {
    EditValue::Colour(Rgba::parse(hex).unwrap())
}

fn row(ed: &ThemeEditor, path: &str) -> TokenRow {
    let rel = path.strip_prefix("kit.").unwrap_or(path);
    let view = if path.starts_with("app.") { View::App } else { kit_view(rel).0 };
    ed.rows(view, "").into_iter().find(|r| r.path == path).unwrap_or_else(|| panic!("no row {path}"))
}

fn hex(r: &TokenRow) -> String {
    match &r.value {
        EditValue::Colour(c) => short_hex(*c),
        other => panic!("{other:?} is not a colour"),
    }
}

fn number(r: &TokenRow) -> f64 {
    match &r.value {
        EditValue::Number(x) => *x,
        other => panic!("{other:?} is not a number"),
    }
}

fn skew(r: &Rig, ms: u64) {
    r.ed.0.borrow_mut().skew += Duration::from_millis(ms);
}

fn red(r: &Rig) -> u64 {
    r.window.red().unwrap()
}

fn applied_events(r: &Rig) -> usize {
    r.log.borrow().iter().filter(|e| matches!(e, ThemeEvent::Applied { .. })).count()
}

fn previewed_events(r: &Rig) -> usize {
    r.log.borrow().iter().filter(|e| matches!(e, ThemeEvent::Previewed { .. })).count()
}

fn on_disk(r: &Rig, stem: &str) -> String {
    fs::read_to_string(r.dir.join(format!("{stem}.json"))).unwrap()
}

fn json(s: &str) -> Value {
    Value::String(s.to_string())
}

// ---- E1, E2: names ----------------------------------------------------------------------------

#[test]
fn e1_slug() {
    assert_eq!(slug("Ocean Blue"), "ocean-blue");
    assert_eq!(slug("  A  b!!c "), "a-b-c");
    assert_eq!(slug("Ünïcode ñ"), "n-code", "non-ASCII letters are separators");
    assert_eq!(slug("Liquid Dark copy"), "liquid-dark-copy");
    assert_eq!(slug(&"a".repeat(60)), "a".repeat(48), "48 characters at most");
    assert_eq!(slug(&format!("{} b", "a".repeat(47))), "a".repeat(47), "a cut at a dash is trimmed");
    assert_eq!(slug(""), "theme");
    assert_eq!(slug("!!! ???"), "theme");
    assert_eq!(slug("日本語"), "theme");
    for (name, want) in [
        ("con", "con-theme"),
        ("PRN", "prn-theme"),
        ("Aux", "aux-theme"),
        ("nul", "nul-theme"),
        ("COM1", "com1-theme"),
        ("com9", "com9-theme"),
        ("LPT3", "lpt3-theme"),
        ("schema", "schema-theme"),
    ] {
        assert_eq!(slug(name), want, "{name}");
    }
    for (name, want) in [("com10", "com10"), ("com0", "com0"), ("console", "console"), ("schema 2", "schema-2")] {
        assert_eq!(slug(name), want, "{name}");
    }
    assert!(slug("..\\..\\x/y.json").chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "no path separator, no dot");
}

#[test]
fn e2_unique_stem() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert_eq!(unique_stem(dir, "ocean", &|_| false).unwrap(), "ocean");
    fs::write(dir.join("Ocean.JSON"), "{}").unwrap();
    assert_eq!(unique_stem(dir, "ocean", &|_| false).unwrap(), "ocean-2", "an existing file, in any letter case");
    fs::write(dir.join("ocean-2.json"), "{}").unwrap();
    assert_eq!(unique_stem(dir, "ocean", &|_| false).unwrap(), "ocean-3");
    assert_eq!(unique_stem(dir, "sea", &|s| s == "sea" || s == "sea-2").unwrap(), "sea-3", "a theme the store knows");
    assert_eq!(unique_stem(dir, "sea", &|s| s != "sea-99").unwrap(), "sea-99");
    assert_eq!(unique_stem(dir, "sea", &|_| true), Err(EditError::NameTaken("sea".into())), "-99 is the last");
}

// ---- E3, E4: the file --------------------------------------------------------------------------

fn sample_doc() -> ThemeDoc {
    let mut kit = Map::new();
    for (path, v) in [
        ("glass.levels.thick.blur", Value::from(10.0)),
        ("accent", json("#3aa0ffff")),
        ("glass.levels.regular.rim.inner", json("#ffffff40")),
        ("window-backdrop", json("acrylic")),
        ("radius.capsule-from", Value::from(0.0)),
        ("focus-indicator", json("#3aa0ff80")),
        ("glass.levels.regular.tint", json("#0d1a2acc")),
        ("radius.control", Value::from(12.0)),
        ("motion.fast", Value::from(150)),
        ("glass.noise", Value::from(0.05)),
        ("font.weight-medium", Value::from(500)),
    ] {
        set_in(&mut kit, path, v);
    }
    let app = serde_json::json!({
        "stripe-b": "#fff", "stripe-a": "#203040", "nested": { "z": 1, "a": 1.5 }, "arr": [1, 2], "flag": false,
    });
    ThemeDoc {
        name: "Ocean".into(),
        mode: Mode::Dark,
        extends: ThemeId::builtin("liquid-dark"),
        kit,
        app: app.as_object().unwrap().clone(),
    }
}

#[test]
fn e3_write_theme() {
    let doc = sample_doc();
    let text = write_theme(&doc);
    let want = r##"{
  "$schema": "./schema.json",
  "schema-version": 2,
  "name": "Ocean",
  "mode": "dark",
  "extends": "builtin:liquid-dark",
  "kit": {
    "accent": "#3aa0ff",
    "focus-indicator": "#3aa0ff80",
    "radius": {
      "control": 12,
      "capsule-from": 0
    },
    "font": {
      "weight-medium": 500
    },
    "motion": {
      "fast": 150
    },
    "window-backdrop": "acrylic",
    "glass": {
      "noise": 0.05,
      "levels": {
        "regular": {
          "tint": "#0d1a2acc",
          "rim": {
            "inner": "#ffffff40"
          }
        },
        "thick": {
          "blur": 10
        }
      }
    }
  },
  "app": {
    "arr": [
      1,
      2
    ],
    "flag": false,
    "nested": {
      "a": 1.5,
      "z": 1
    },
    "stripe-a": "#203040",
    "stripe-b": "#fff"
  }
}
"##;
    assert_eq!(text, want);
    assert!(!text.contains('\r') && text.ends_with("}\n"), "LF, a final newline");

    // The file reads back as the same overlay, with nothing to say about it.
    let h = parse::parse_header(&text).unwrap();
    assert!(h.issues.is_empty(), "{:?}", h.issues);
    assert_eq!(h.kit, doc.kit);
    assert_eq!(h.app, doc.app);
    assert_eq!((h.name.as_str(), h.mode, h.extends.as_deref()), ("Ocean", Mode::Dark, Some("builtin:liquid-dark")));
    assert_eq!(write_theme(&doc), text, "the same draft gives the same bytes");

    // No overrides: five keys, no `kit`, no `app`.
    let bare = ThemeDoc { kit: Map::new(), app: Map::new(), extends: ThemeId::user("base"), name: "Bare \"one\"".into(), mode: Mode::Light };
    assert_eq!(
        write_theme(&bare),
        "{\n  \"$schema\": \"./schema.json\",\n  \"schema-version\": 2,\n  \"name\": \"Bare \\\"one\\\"\",\n  \"mode\": \"light\",\n  \"extends\": \"user:base\"\n}\n"
    );
}

#[test]
fn e4_minimal() {
    let r = rig(&[]);
    let dark = r.store.base_view(&ThemeId::builtin("liquid-dark")).unwrap().kit_merged;
    let light = r.store.base_view(&ThemeId::builtin("liquid-light")).unwrap().kit_merged;
    let mut ov = Map::new();
    set_in(&mut ov, "accent", get_val(&dark, "accent").unwrap().clone());
    set_in(&mut ov, "system-red", json("#010203ff"));
    set_in(&mut ov, "radius.control", get_val(&dark, "radius.control").unwrap().clone());
    set_in(&mut ov, "glass.levels.thick.rim.inner", get_val(&dark, "glass.rim.inner").unwrap().clone());
    set_in(&mut ov, "glass.levels.regular.rim.mid", json("#12345678"));
    let m = minimal(&ov, &dark);
    assert!(get_in(&m, "accent").is_none(), "equal to the inherited value: dropped");
    assert!(get_in(&m, "radius.control").is_none());
    assert!(get_in(&m, "glass.levels.thick.rim.inner").is_none(), "a level key equal to its glass.<group> value: dropped");
    assert_eq!(get_in(&m, "system-red"), Some(&json("#010203ff")));
    assert_eq!(get_in(&m, "glass.levels.regular.rim.mid"), Some(&json("#12345678")), "a different one stays");

    // A level key equal to the overlay's own shared override is redundant too; the shared one stays.
    let mut ov = Map::new();
    set_in(&mut ov, "glass.rim.inner", json("#aabbccdd"));
    set_in(&mut ov, "glass.levels.thick.rim.inner", json("#aabbccdd"));
    let m = minimal(&ov, &dark);
    assert_eq!(get_in(&m, "glass.rim.inner"), Some(&json("#aabbccdd")));
    assert!(get_in(&m, "glass.levels.thick.rim.inner").is_none());

    // A level that the base sets itself keeps its own value apart from a shared override.
    let mut ov = Map::new();
    set_in(&mut ov, "glass.levels.lite.rim.outer", get_val(&dark, "glass.rim.outer").unwrap().clone());
    assert_eq!(get_in(&minimal(&ov, &dark), "glass.levels.lite.rim.outer"), Some(get_val(&dark, "glass.rim.outer").unwrap()), "lite's own outer is #00000000");

    // Another base drops the overrides that now match it.
    let mut ov = Map::new();
    set_in(&mut ov, "accent", get_val(&light, "accent").unwrap().clone());
    assert!(get_in(&minimal(&ov, &dark), "accent").is_some());
    assert!(get_in(&minimal(&ov, &light), "accent").is_none());
    assert_eq!(minimal(&Map::new(), &dark), Map::new());
}

// ---- E5: the atomic write -----------------------------------------------------------------------

#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn e5_atomic_write() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let p = dir.join("a.json");
    files::write_atomic(&p, "one\n").unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "one\n");
    assert!(!dir.join("a.json.tmp").exists(), "the temp file is gone");

    fs::write(dir.join("a.json.tmp"), "stale from a crash").unwrap();
    files::write_atomic(&p, "two\n").unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "two\n");
    assert!(!dir.join("a.json.tmp").exists(), "a stale temp file is replaced and gone");

    // The target is a directory: the rename fails, nothing is lost, the temp file is removed.
    let d = dir.join("d.json");
    fs::create_dir(&d).unwrap();
    fs::write(d.join("keep"), "x").unwrap();
    assert!(files::write_atomic(&d, "x").is_err());
    assert!(!dir.join("d.json.tmp").exists());
    assert!(d.join("keep").exists());

    // A read-only target is not replaced; the old bytes are untouched.
    let ro = dir.join("ro.json");
    fs::write(&ro, "old").unwrap();
    let mut perms = fs::metadata(&ro).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&ro, perms.clone()).unwrap();
    let r = files::write_atomic(&ro, "new");
    perms.set_readonly(false);
    fs::set_permissions(&ro, perms).unwrap();
    assert!(r.is_err());
    assert_eq!(fs::read_to_string(&ro).unwrap(), "old");
    assert!(!dir.join("ro.json.tmp").exists());

    // Over 256 KiB: refused before anything is written.
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("app.big", EditValue::Text("x".repeat(300 * 1024)), EditPhase::Commit).unwrap();
    assert!(r.ed.state().save_blocked.is_some());
    assert!(matches!(r.ed.save(), Err(EditError::TooBig(n)) if n > 256 * 1024));
    assert_eq!(on_disk(&r, "ocean"), ocean_text(), "the file is untouched");
}

// ---- E6: duplicate ------------------------------------------------------------------------------

#[test]
fn e6_duplicate() {
    let r = rig(&[("ocean", ocean_text())]);
    let copy = r.ed.duplicate(&ThemeId::builtin("liquid-dark")).unwrap();
    assert_eq!(copy.as_str(), "user:liquid-dark-copy");
    assert_eq!(
        on_disk(&r, "liquid-dark-copy"),
        "{\n  \"$schema\": \"./schema.json\",\n  \"schema-version\": 2,\n  \"name\": \"Liquid Dark copy\",\n  \"mode\": \"dark\",\n  \"extends\": \"builtin:liquid-dark\"\n}\n"
    );
    assert_eq!(r.store.selected().as_str(), "builtin:liquid-dark", "the selection does not change");
    assert_eq!(r.ed.state().open, Some(copy.clone()), "the copy is open");
    assert!(r.ed.state().editable && !r.ed.state().dirty);
    assert!(r.events.borrow().contains(&EditorEvent::Duplicated(copy)));

    // A built-in's light copy extends the light theme.
    let light = r.ed.duplicate(&ThemeId::builtin("liquid-light")).unwrap();
    assert!(on_disk(&r, light.stem()).contains("\"extends\": \"builtin:liquid-light\""));

    // A user theme: the same overrides, the same base; a second copy gets the next free name and file.
    let c1 = r.ed.duplicate(&id("user:ocean")).unwrap();
    assert_eq!(c1.as_str(), "user:ocean-copy");
    let h = parse::parse_header(&on_disk(&r, "ocean-copy")).unwrap();
    assert_eq!((h.name.as_str(), h.extends.as_deref()), ("Ocean copy", Some("builtin:liquid-dark")));
    assert_eq!(get_in(&h.kit, "accent"), Some(&json("#3aa0ffff")));
    let c2 = r.ed.duplicate(&id("user:ocean")).unwrap();
    assert_eq!(c2.as_str(), "user:ocean-copy-2");
    assert_eq!(r.store.themes().iter().find(|t| t.id == c2).unwrap().name, "Ocean copy 2");

    // The folder at 64 theme files: refused.
    let many: Vec<(String, String)> = (0..64).map(|i| (format!("f{i:02}"), theme(&format!("T{i}"), "builtin:liquid-dark", ""))).collect();
    let many: Vec<(&str, String)> = many.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    let full = rig(&many);
    assert_eq!(full.ed.duplicate(&ThemeId::builtin("liquid-dark")), Err(EditError::FolderFull));
    assert_eq!(files::count_theme_files(&full.dir), 64);
}

// ---- E7: undo and redo --------------------------------------------------------------------------

#[test]
fn e7_undo_redo() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    let danger = || row(&r.ed, "kit.system-red");
    let inherited_danger = hex(&danger());

    // A gesture is one step: Live values, then the Commit.
    for h in ["#101010", "#202020", "#303030"] {
        r.ed.set("kit.system-red", colour(h), EditPhase::Live).unwrap();
    }
    assert!(r.ed.state().can_undo, "a gesture in progress can be undone");
    r.ed.set("kit.system-red", colour("#404040"), EditPhase::Commit).unwrap();
    assert_eq!(hex(&danger()), "#404040");
    assert!(r.ed.undo());
    assert!(!danger().overridden, "back to the inherited value in one step");
    assert_eq!(hex(&danger()), inherited_danger);
    assert!(!r.ed.state().can_undo && r.ed.state().can_redo);
    assert!(r.ed.redo());
    assert_eq!(hex(&danger()), "#404040");
    assert!(r.ed.undo());

    // Key steps on one path within 600 ms are one step.
    let radius = || row(&r.ed, "kit.radius.control");
    let inherited = number(&radius());
    for v in [11.0, 12.0, 13.0] {
        r.ed.set("kit.radius.control", EditValue::Number(v), EditPhase::Commit).unwrap();
    }
    assert!(r.ed.undo());
    assert_eq!(number(&radius()), inherited, "three key steps, one undo");
    assert!(!r.ed.state().can_undo);
    assert!(r.ed.redo());
    assert_eq!(number(&radius()), 13.0);

    // Later than 600 ms: a step of its own.
    skew(&r, 700);
    r.ed.set("kit.radius.control", EditValue::Number(14.0), EditPhase::Commit).unwrap();
    assert!(r.ed.undo());
    assert_eq!(number(&radius()), 13.0);
    assert!(r.ed.undo());
    assert_eq!(number(&radius()), inherited);
    assert!(!r.ed.undo());
    assert!(!radius().overridden);

    // A reset is a step (the file's own override of the accent is a value like any other).
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#3aa0ff");
    r.ed.reset("kit.accent").unwrap();
    assert!(!row(&r.ed, "kit.accent").overridden);
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#2ee6d6");
    assert!(r.ed.undo());
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#3aa0ff");

    // Reset group: every override of the tab, in one step.
    r.ed.set("kit.system-red", colour("#aa0000"), EditPhase::Commit).unwrap();
    skew(&r, 700);
    r.ed.set("kit.system-orange", colour("#aaaa00"), EditPhase::Commit).unwrap();
    assert_eq!(r.ed.state().overrides, 3);
    r.ed.set("kit.radius.control", EditValue::Number(14.0), EditPhase::Commit).unwrap();
    r.ed.reset_view(View::Colours);
    assert_eq!(r.ed.state().overrides, 1, "only the radius is left: a different tab");
    assert!(r.ed.undo());
    assert_eq!(r.ed.state().overrides, 4, "one undo brings back all three colours");

    // A new edit clears redo.
    assert!(r.ed.undo() && r.ed.state().can_redo);
    r.ed.set("kit.space.m", EditValue::Number(9.0), EditPhase::Commit).unwrap();
    assert!(!r.ed.state().can_redo);

    // 200 steps at most.
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    for i in 0..205 {
        skew(&r, 700);
        r.ed.set("kit.radius.control", EditValue::Number(11.0 + f64::from(i % 2)), EditPhase::Commit).unwrap();
    }
    let mut n = 0;
    while r.ed.undo() {
        n += 1;
    }
    assert_eq!(n, 200);
}

#[test]
fn a_value_that_equals_the_inherited_one_is_a_reset() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.accent", colour("#2ee6d6"), EditPhase::Commit).unwrap();
    let a = row(&r.ed, "kit.accent");
    assert!(!a.overridden, "the dark accent is what Liquid Dark has");
    assert!(!r.ed.draft_json().unwrap().contains("accent"));
    // A level key equal to its shared value is not an override either.
    let shared = row(&r.ed, "kit.glass.rim.inner").value;
    r.ed.set("kit.glass.levels.regular.rim.inner", shared, EditPhase::Commit).unwrap();
    assert!(!row(&r.ed, "kit.glass.levels.regular.rim.inner").overridden);
}

#[test]
fn values_are_rounded_to_the_step_and_checked_against_the_range() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.glass.noise", EditValue::Number(0.0333333), EditPhase::Commit).unwrap();
    assert_eq!(number(&row(&r.ed, "kit.glass.noise")), 0.033);
    let e = r.ed.set("kit.radius.control", EditValue::Number(40.0), EditPhase::Commit).unwrap_err();
    assert_eq!(e, EditError::BadValue { path: "kit.radius.control".into(), message: "0 to 32".into() });
    assert_eq!(row(&r.ed, "kit.radius.control").issue.as_deref(), Some("0 to 32"), "the row says why");
    assert!(!row(&r.ed, "kit.radius.control").overridden, "nothing was set");
    r.ed.set("kit.radius.control", EditValue::Number(12.0), EditPhase::Commit).unwrap();
    assert_eq!(row(&r.ed, "kit.radius.control").issue, None, "a good value clears it");
    assert!(r.ed.set("kit.font.weight-medium", EditValue::Number(450.0), EditPhase::Commit).is_ok());
    assert_eq!(number(&row(&r.ed, "kit.font.weight-medium")), 450.0);
    assert!(matches!(r.ed.set("kit.window-backdrop", EditValue::Text("glass".into()), EditPhase::Commit), Err(EditError::BadValue { .. })));
    assert!(matches!(r.ed.set("kit.nope", EditValue::Bool(true), EditPhase::Commit), Err(EditError::BadValue { .. })));
    assert!(matches!(r.ed.set("kit.accent", EditValue::Bool(true), EditPhase::Commit), Err(EditError::BadValue { .. })));
    r.ed.set("kit.window-backdrop", EditValue::Text("acrylic".into()), EditPhase::Commit).unwrap();
    assert_eq!(row(&r.ed, "kit.window-backdrop").options, ["none", "acrylic", "mica", "mica-alt"]);
}

// ---- E8, E9: write-through and echoes -----------------------------------------------------------

const SAVED: &str = "{\n  \"$schema\": \"./schema.json\",\n  \"schema-version\": 2,\n  \"name\": \"Ocean\",\n  \"mode\": \"dark\",\n  \"extends\": \"builtin:liquid-dark\",\n  \"kit\": {\n    \"accent\": \"#112233\"\n  }\n}\n";

fn editing_ocean(r: &Rig) {
    r.store.select(&id("user:ocean")).unwrap();
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set_preview(false);
}

fn deliver(r: &Rig, stem: &str, text: &str) {
    let f = UserFile::new(stem, Some(r.dir.join(format!("{stem}.json"))), Ok(text.to_string()));
    r.store.apply_user_files(UserFilesChange::Delta { upserts: vec![f], removed: vec![] });
}

#[test]
fn e8_save_writes_through_and_the_echo_changes_nothing() {
    let r = rig(&[("ocean", ocean_text())]);
    editing_ocean(&r);
    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    assert_eq!(r.store.kit().accent.to_hex(), "#3aa0ffff", "nothing is written before the save");
    assert!(r.ed.state().dirty);

    r.ed.save().unwrap();
    assert_eq!(r.store.kit().accent.to_hex(), "#112233ff", "the new tokens are in the store before save returns");
    assert_eq!(red(&r), 0x11, "and on the window");
    assert_eq!(on_disk(&r, "ocean"), SAVED);
    assert_eq!(r.ed.draft_json().as_deref(), Some(SAVED), "draft_json is exactly what save writes");
    assert!(!r.ed.state().dirty && !r.ed.state().can_save);
    assert_eq!(r.events.borrow().iter().filter(|e| matches!(e, EditorEvent::Saved { .. })).count(), 1);
    assert!(r.events.borrow().contains(&EditorEvent::Saved { id: id("user:ocean"), bytes: SAVED.len() }));
    assert!(!r.dir.join("ocean.json.tmp").exists());

    // The watcher's batch for the same write, 150 ms later, changes nothing and says nothing.
    let log = r.log.borrow().len();
    let applied = r.window.applied.borrow().len();
    let generation = r.store.inner.borrow().build_cache["ocean"].built.generation;
    let echo = files::load_file(&r.dir.join("ocean.json")).unwrap().prepare();
    r.store.apply_user_files(UserFilesChange::Delta { upserts: vec![echo], removed: vec![] });
    assert_eq!(r.log.borrow().len(), log, "no ListChanged, no Applied: {:?}", &r.log.borrow()[log..]);
    assert_eq!(r.window.applied.borrow().len(), applied, "the window is not applied to again");
    assert_eq!(r.store.inner.borrow().build_cache["ocean"].built.generation, generation, "no second compose");

    // Saving an unchanged draft writes no bytes (the editor skips the write).
    let modified = fs::metadata(r.dir.join("ocean.json")).unwrap().modified().unwrap();
    r.ed.save().unwrap();
    assert_eq!(fs::metadata(r.dir.join("ocean.json")).unwrap().modified().unwrap(), modified);
}

#[cfg(feature = "theme-watch")]
#[test]
fn e8_the_echo_of_a_real_watcher_changes_nothing() {
    use crate::theme::watch;
    use std::sync::mpsc;
    let r = rig(&[("ocean", ocean_text())]);
    editing_ocean(&r);
    let known = files::scan(&r.dir).iter().map(|f| f.stem.to_lowercase()).collect();
    let (tx, rx) = mpsc::channel();
    let _guard = watch::start_with_sink(&r.dir, known, Box::new(move |c| drop(tx.send(c)))).unwrap();

    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    r.ed.save().unwrap();
    let log = r.log.borrow().len();
    let applied = r.window.applied.borrow().len();
    let mut batches = 0;
    while let Ok(batch) = rx.recv_timeout(Duration::from_millis(900)) {
        batches += 1;
        r.store.apply_user_files(batch);
    }
    assert!(batches >= 1, "the watcher did report the write");
    assert_eq!(r.log.borrow().len(), log, "{:?}", &r.log.borrow()[log..]);
    assert_eq!(r.window.applied.borrow().len(), applied);
}

#[test]
fn e9_a_stale_echo_is_dropped() {
    let r = rig(&[("ocean", ocean_text())]);
    editing_ocean(&r);
    r.ed.set("kit.accent", colour("#010101"), EditPhase::Commit).unwrap();
    let a = r.ed.draft_json().unwrap();
    r.ed.save().unwrap();
    r.ed.set("kit.accent", colour("#020202"), EditPhase::Commit).unwrap();
    let b = r.ed.draft_json().unwrap();
    r.ed.save().unwrap();
    assert_eq!(red(&r), 2);
    let applied = r.window.applied.borrow().len();
    let log = r.log.borrow().len();

    deliver(&r, "ocean", &a);
    assert_eq!(red(&r), 2, "the first save's bytes are not applied again");
    deliver(&r, "ocean", &b);
    assert_eq!(red(&r), 2);
    assert_eq!(r.window.applied.borrow().len(), applied, "A was applied zero times, B zero times more");
    assert_eq!(r.log.borrow().len(), log);
    assert_eq!(r.store.kit().accent.to_hex(), "#020202ff", "the store ends on B");

    // B was the newest write and its echo has come: the ring is done. Another program that now writes A's bytes back
    // (Notepad's undo, git checkout, a sync tool) is an outside edit and reaches the store; it is not a stale echo.
    fs::write(r.dir.join("ocean.json"), &a).unwrap();
    deliver(&r, "ocean", &a);
    assert_eq!(r.store.kit().accent.to_hex(), "#010101ff", "an outside edit back to the first save's bytes must be taken");
    assert_eq!(red(&r), 1);
}

// ---- E10: external changes ----------------------------------------------------------------------

#[test]
fn e10_external_changes() {
    let r = rig(&[("ocean", ocean_text())]);
    let path = r.dir.join("ocean.json");
    r.ed.open(&id("user:ocean")).unwrap();
    let feed = |text: &str| {
        fs::write(&path, text).unwrap();
        let f = files::load_file(&path).unwrap().prepare();
        r.store.apply_user_files(UserFilesChange::Delta { upserts: vec![f], removed: vec![] });
    };

    // A clean draft reloads by itself.
    feed(&theme("Ocean", "builtin:liquid-dark", r##""accent": "#445566""##));
    assert!(r.events.borrow().contains(&EditorEvent::Reloaded(id("user:ocean"))));
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#445566");
    assert_eq!(r.ed.state().external, ExternalState::None);

    // A dirty draft is kept, with a question.
    r.ed.set("kit.radius.control", EditValue::Number(12.0), EditPhase::Commit).unwrap();
    r.events.borrow_mut().clear();
    feed(&theme("Ocean", "builtin:liquid-dark", r##""accent": "#778899""##));
    assert_eq!(r.events.borrow().as_slice(), [EditorEvent::ExternalChange(id("user:ocean"))]);
    assert_eq!(r.ed.state().external, ExternalState::ChangedWhileDirty);
    assert_eq!(number(&row(&r.ed, "kit.radius.control")), 12.0, "the draft is kept");
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#445566");
    assert!(r.ed.state().dirty);

    // Until the user picks Keep mine or Reload, a save is refused and writes nothing (§7.3).
    let outside = on_disk(&r, "ocean");
    assert!(!r.ed.state().can_save, "Save is off while the file changed on disk");
    assert!(r.ed.state().save_blocked.is_some());
    assert_eq!(r.ed.save(), Err(EditError::ChangedOnDisk));
    assert_eq!(on_disk(&r, "ocean"), outside, "the outside edit is still there");
    assert_eq!(r.ed.state().external, ExternalState::ChangedWhileDirty);
    assert!(r.ed.state().dirty, "the draft is kept");

    // Keep mine, and the next save overwrites the file.
    r.ed.keep_mine();
    assert!(r.ed.state().can_save, "Keep mine gives Save back");
    assert_eq!(r.ed.state().external, ExternalState::None);
    r.ed.save().unwrap();
    let h = parse::parse_header(&on_disk(&r, "ocean")).unwrap();
    assert_eq!(get_in(&h.kit, "accent"), Some(&json("#445566ff")));
    assert_eq!(get_in(&h.kit, "radius.control"), Some(&Value::from(12.0)));

    // An external delete.
    fs::remove_file(&path).unwrap();
    r.store.apply_user_files(UserFilesChange::Delta { upserts: vec![], removed: vec!["ocean".into()] });
    assert_eq!(r.ed.state().external, ExternalState::Deleted);
    assert!(r.events.borrow().iter().filter(|e| matches!(e, EditorEvent::ExternalChange(_))).count() >= 2);
    assert!(r.ed.state().can_save, "Save again is possible");
    r.ed.save().unwrap();
    assert!(path.exists());
    assert_eq!(r.ed.state().external, ExternalState::None);
    assert!(r.store.themes().iter().any(|t| t.id == id("user:ocean")));
}

// ---- E11: the preview ---------------------------------------------------------------------------

#[test]
fn e11_preview() {
    let r = build(&[("ocean", ocean_text())], false, true);
    let cfg = r.store.inner.borrow().cfg.clone();
    let fixed = Mock::new(false);
    r.store.attach_inner(Some(ThemeId::builtin("liquid-dark")), fixed.clone()).unwrap();

    r.ed.open(&id("user:ocean")).unwrap();
    assert_eq!(previewed_events(&r), 1, "a draft is shown as soon as it is open");
    assert!(matches!(r.log.borrow().last(), Some(ThemeEvent::Previewed { id, .. }) if id.as_str() == "user:ocean"));
    assert_eq!(r.store.selected().as_str(), "builtin:liquid-dark", "the selection is unchanged");
    assert_eq!(files::read_persisted(&cfg), None, "nothing is persisted");
    assert_eq!(red(&r), 0x3a);
    assert_eq!(fixed.red(), Some(0x2e), "a fixed window keeps its theme");

    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    assert_eq!(red(&r), 0x11);
    assert_eq!(files::read_persisted(&cfg), None);

    // Live edits are coalesced to one apply per event-loop turn.
    let n = previewed_events(&r);
    for h in ["#121212", "#131313", "#141414", "#151515", "#161616"] {
        r.ed.set("kit.accent", colour(h), EditPhase::Live).unwrap();
    }
    assert_eq!(previewed_events(&r), n, "nothing is applied before the turn ends");
    testing::mock_elapsed_time(Duration::from_millis(1));
    assert_eq!(previewed_events(&r), n + 1, "one apply for five edits");
    assert_eq!(red(&r), 0x16);
    r.ed.set("kit.accent", colour("#171717"), EditPhase::Commit).unwrap();

    // Off: the selection is back, with `Applied`.
    let applied = applied_events(&r);
    r.ed.set_preview(false);
    assert_eq!(applied_events(&r), applied + 1);
    assert!(matches!(r.log.borrow().last(), Some(ThemeEvent::Applied { id, .. }) if id.as_str() == "builtin:liquid-dark"));
    assert_eq!(red(&r), 0x2e);
    assert!(!r.ed.state().preview);
    r.ed.set("kit.accent", colour("#181818"), EditPhase::Commit).unwrap();
    assert_eq!(red(&r), 0x2e, "off: edits are not shown");
    r.ed.set_preview(true);
    assert_eq!(red(&r), 0x18);

    // Closing the draft shows the selection again.
    r.ed.close();
    assert_eq!(red(&r), 0x2e);
    assert!(matches!(r.log.borrow().last(), Some(ThemeEvent::Applied { .. })));
    assert_eq!(r.ed.state().open, None);

    // A selection made while a draft is shown ends the preview.
    r.ed.open(&id("user:ocean")).unwrap();
    assert_eq!(red(&r), 0x3a);
    r.store.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert_eq!(red(&r), 0x07);
    assert!(!r.ed.state().preview, "the editor knows the preview is over");
    assert_eq!(files::read_persisted(&cfg), Some(ThemeId::builtin("liquid-light")));
    r.ed.set("kit.accent", colour("#191919"), EditPhase::Commit).unwrap();
    assert_eq!(red(&r), 0x07, "and does not fight the choice");
}

#[test]
fn dropping_the_editor_ends_the_preview() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    assert_eq!(red(&r), 0x3a);
    let Rig { ed, window, store, .. } = r;
    drop(ed);
    assert_eq!(window.red(), Some(0x2e));
    assert!(store.inner.borrow().preview.is_none());
}

#[test]
fn the_preview_follows_what_the_draft_looks_like_in_every_follower() {
    // A window fixed to the draft's own theme shows the draft; the compare window's other theme does not.
    let r = rig(&[("ocean", ocean_text())]);
    let draft_window = Mock::new(false);
    r.store.attach_inner(Some(id("user:ocean")), draft_window.clone()).unwrap();
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    assert_eq!(draft_window.red(), Some(0x11));
    let light = Mock::new(false);
    r.store.attach_inner(Some(ThemeId::builtin("liquid-light")), light.clone()).unwrap();
    assert_eq!(light.red(), Some(0x07));
}

// ---- E12, E13: rename and delete ----------------------------------------------------------------

#[test]
fn e12_rename_of_the_selected_theme() {
    let child = "{\n    \"name\" :  \"Child\",\n  \"mode\": \"dark\",\n \"extends\":   \"user:ocean\",\n  \"kit\": { \"system-red\": \"#ff0000\" }\n}\n".to_string();
    let r = build(&[("ocean", ocean_text()), ("child", child.clone())], false, true);
    let cfg = r.store.inner.borrow().cfg.clone();
    r.store.select(&id("user:ocean")).unwrap();
    assert_eq!(files::read_persisted(&cfg), Some(id("user:ocean")));
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set_meta(MetaEdit::Name("Sea Blue".into())).unwrap();
    assert!(r.dir.join("ocean.json").exists(), "nothing on disk before the save");
    r.log.borrow_mut().clear();

    r.ed.save().unwrap();
    assert!(!r.dir.join("ocean.json").exists(), "the old file is gone");
    assert!(r.dir.join("sea-blue.json").exists());
    assert!(on_disk(&r, "sea-blue").contains("\"name\": \"Sea Blue\""));
    assert_eq!(on_disk(&r, "child"), child.replace("user:ocean", "user:sea-blue"), "only the extends of the dependant changed");
    assert_eq!(r.store.selected().as_str(), "user:sea-blue");
    assert_eq!(files::read_persisted(&cfg), Some(id("user:sea-blue")), "the persisted selection follows");
    assert!(!r.log.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { .. })), "{:?}", r.log.borrow());
    assert_eq!(r.store.kit().accent.to_hex(), "#3aa0ffff");
    assert!(r.events.borrow().contains(&EditorEvent::Renamed { from: id("user:ocean"), to: id("user:sea-blue") }));
    assert_eq!(r.ed.state().open, Some(id("user:sea-blue")));
    assert!(!r.ed.state().dirty);
    let child_info = r.store.themes().into_iter().find(|t| t.id == id("user:child")).unwrap();
    assert_eq!(child_info.status, ThemeStatus::Ok, "the dependant still resolves its base");
    assert_eq!(r.store.diagnostics(&id("user:child")), vec![]);
    // The name edit is undoable before the save; a taken or bad name is refused.
    assert_eq!(r.ed.set_meta(MetaEdit::Name("liquid DARK".into())), Err(EditError::NameTaken("liquid DARK".into())));
    assert!(matches!(r.ed.set_meta(MetaEdit::Name("  ".into())), Err(EditError::NameInvalid(_))));
    assert!(matches!(r.ed.set_meta(MetaEdit::Name("x".repeat(65))), Err(EditError::NameInvalid(_))));
    assert_eq!(r.ed.state().name, "Sea Blue");
}

#[test]
fn a_rename_picks_a_free_file_name() {
    let r = rig(&[("ocean", ocean_text()), ("sea", theme("Sea", "builtin:liquid-dark", ""))]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set_meta(MetaEdit::Name("Sea!".into())).unwrap();
    r.ed.save().unwrap();
    assert!(r.dir.join("sea-2.json").exists(), "sea.json is taken");
    assert!(r.dir.join("sea.json").exists());
    assert!(!r.dir.join("ocean.json").exists());
}

#[test]
fn a_file_with_its_own_name_is_not_renamed_by_a_save() {
    let r = rig(&[("my_theme", ocean_text())]);
    r.ed.open(&id("user:my_theme")).unwrap();
    r.ed.set("kit.system-red", colour("#aa0000"), EditPhase::Commit).unwrap();
    r.ed.save().unwrap();
    assert!(r.dir.join("my_theme.json").exists() && !r.dir.join("ocean.json").exists());
}

#[test]
fn e13_delete_of_the_selected_theme() {
    let child = theme("Child", "user:ocean", r##""system-red": "#ff0000""##);
    let r = build(&[("ocean", ocean_text()), ("child", child)], false, true);
    let cfg = r.store.inner.borrow().cfg.clone();
    r.store.select(&id("user:ocean")).unwrap();
    r.ed.open(&id("user:ocean")).unwrap();
    r.log.borrow_mut().clear();

    r.ed.delete(&id("user:ocean")).unwrap();
    assert_eq!(r.store.selected().as_str(), "builtin:liquid-dark", "the base was selected first");
    assert_eq!(files::read_persisted(&cfg), Some(ThemeId::builtin("liquid-dark")));
    assert!(!r.dir.join("ocean.json").exists());
    assert!(!r.log.borrow().iter().any(|e| matches!(e, ThemeEvent::Fallback { .. })), "{:?}", r.log.borrow());
    assert!(r.events.borrow().contains(&EditorEvent::Deleted(id("user:ocean"))));
    assert_eq!(r.ed.state().open, None, "its draft is closed");
    assert_eq!(red(&r), 0x2e);
    let child = r.store.themes().into_iter().find(|t| t.id == id("user:child")).unwrap();
    assert!(matches!(child.status, ThemeStatus::Broken(_)), "what extended it is broken now");

    assert_eq!(r.ed.delete(&ThemeId::builtin("liquid-dark")), Err(EditError::ReadOnly));
    assert_eq!(r.ed.delete(&id("user:nope")), Err(EditError::Unknown(id("user:nope"))));
    // A theme that is not the selection goes without moving the selection.
    r.ed.delete(&id("user:child")).unwrap();
    assert_eq!(r.store.selected().as_str(), "builtin:liquid-dark");
    assert!(!r.dir.join("child.json").exists());
}

// ---- E14: the app section -----------------------------------------------------------------------

#[test]
fn e14_app_section() {
    let r = build(&[("ocean", ocean_text())], true, false);
    r.ed.open(&id("user:ocean")).unwrap();
    let paths: Vec<String> = r.ed.rows(View::App, "").into_iter().map(|x| x.path).collect();
    assert_eq!(paths, ["app.label", "app.meter-red"]);
    assert_eq!(row(&r.ed, "app.meter-red").kind, RowKind::Colour);
    assert_eq!(row(&r.ed, "app.label").kind, RowKind::Text);

    r.ed.set("app.meter-red", colour("#112233"), EditPhase::Commit).unwrap();
    let a = row(&r.ed, "app.meter-red");
    assert!(a.overridden);
    assert_eq!(hex(&a), "#112233");
    assert_eq!(a.inherited_from, "Liquid Dark");
    assert!(r.ed.draft_json().unwrap().contains("\"app\": {\n    \"meter-red\": \"#112233\"\n  }"));
    assert_eq!(r.window.last_app()["meter-red"]["red"], 0x11, "the window got it");

    // A value of another type is refused; so is a key the app does not know.
    assert!(matches!(r.ed.set("app.label", EditValue::Number(1.0), EditPhase::Commit), Err(EditError::BadValue { .. })));
    assert!(row(&r.ed, "app.label").issue.is_some());
    assert!(matches!(r.ed.set("app.nope", EditValue::Bool(true), EditPhase::Commit), Err(EditError::BadValue { .. })));
    // The inherited value is a reset.
    r.ed.set("app.label", EditValue::Text("changed".into()), EditPhase::Commit).unwrap();
    assert!(row(&r.ed, "app.label").overridden && row(&r.ed, "app.label").issue.is_none());
    r.ed.set("app.label", EditValue::Text("x".into()), EditPhase::Commit).unwrap();
    assert!(!row(&r.ed, "app.label").overridden);

    // The window's own check: a string that is not a colour reaches `issues()` after the preview apply.
    assert!(r.ed.issues().is_empty());
    r.ed.set("app.meter-red", EditValue::Text("nope".into()), EditPhase::Commit).unwrap();
    let issues = r.ed.issues();
    assert!(issues.iter().any(|i| i.path == "app.meter-red"), "{issues:?}");
    assert!(row(&r.ed, "app.meter-red").issue.is_some());
    assert_eq!(r.window.last_app()["meter-red"]["red"], 0xff, "the window got the app default for that key");
    r.ed.set("app.meter-red", colour("#223344"), EditPhase::Commit).unwrap();
    assert!(r.ed.issues().is_empty(), "and the warning goes with the bad value");
}

/// E17 (WP4): a built-in is previewed when it is opened. The app's own defaults must be in what the windows get (the
/// gallery's app struct has required fields, and its window refused a built-in's preview without them), and the App tab of
/// a built-in lists them.
#[test]
fn a_built_in_previews_with_the_app_defaults() {
    let r = build(&[], true, false);
    r.ed.open(&id("builtin:liquid-dark")).unwrap();
    assert!(r.ed.state().preview && r.ed.issues().is_empty());
    assert_eq!(r.window.last_app()["meter-red"]["red"], 0xff, "the preview carries the app defaults");
    assert!(r.ed.state().open.is_some_and(|i| i.is_builtin()));
    let paths: Vec<String> = r.ed.rows(View::App, "").into_iter().map(|x| x.path).collect();
    assert_eq!(paths, ["app.label", "app.meter-red"]);
    assert!(r.ed.rows(View::App, "").iter().all(|x| !x.editable), "read-only");
    // The counts Slint cannot make itself (WP4): the App tab shows, and the Check tab's number is the failing pairs.
    let state = r.ed.0.borrow().state_json();
    assert_eq!(state["has-app"], true);
    let failing = r.ed.contrast().iter().filter(|p| !p.pass && p.kind != PairKind::Advisory).count();
    assert_eq!(state["fails"], failing);
    assert_eq!(failing, 0, "the built-in themes pass every required pair");
}

#[test]
fn app_values_that_are_not_scalars_are_read_only_rows() {
    let t = r##"{ "name": "A", "mode": "dark", "extends": "builtin:liquid-dark", "app": { "list": [1, 2], "n": 3, "f": 1.5, "on": true, "deep": { "a": { "b": { "c": 1 } } } } }"##;
    let r = rig(&[("a", t.to_string())]);
    r.ed.open(&id("user:a")).unwrap();
    let rows = r.ed.rows(View::App, "");
    let kinds: Vec<(String, RowKind)> = rows.iter().map(|x| (x.path.clone(), x.kind)).collect();
    assert_eq!(
        kinds,
        [
            ("app.deep.a.b".to_string(), RowKind::ReadOnly),
            ("app.f".to_string(), RowKind::Number),
            ("app.list".to_string(), RowKind::ReadOnly),
            ("app.n".to_string(), RowKind::Number),
            ("app.on".to_string(), RowKind::Bool),
        ],
        "objects flatten to three segments"
    );
    assert!(!rows[0].editable);
    r.ed.set("app.n", EditValue::Number(4.0), EditPhase::Commit).unwrap();
    assert!(r.ed.draft_json().unwrap().contains("\"n\": 4"));
}

// ---- E15: rows ----------------------------------------------------------------------------------

#[test]
fn e15_rows_cover_every_leaf_once() {
    let r = rig(&[("ocean", ocean_text())]);
    for open in ["user:ocean", "builtin:liquid-light"] {
        r.ed.open(&id(open)).unwrap();
        let mut all = Vec::new();
        for view in [
            View::Colours,
            View::Glass(GlassView::Shared),
            View::Glass(GlassView::Regular),
            View::Glass(GlassView::Thick),
            View::Glass(GlassView::Lite),
            View::Glass(GlassView::Clear),
            View::Glass(GlassView::Solid),
            View::Layout,
            View::Type,
            View::Motion,
        ] {
            all.extend(r.ed.rows(view, "").into_iter().map(|x| x.path));
        }
        let want: Vec<String> = parse::expanded_leaves().into_iter().map(|(p, _)| format!("kit.{p}")).collect();
        let (mut got, mut want_sorted) = (all.clone(), want.clone());
        got.sort();
        want_sorted.sort();
        assert_eq!(got, want_sorted, "{open}: every leaf once");
        assert_eq!(all.len(), want.len());
    }
}

#[test]
fn e15_provenance_in_a_three_deep_chain() {
    let a = "{ \"name\": \"A\", \"mode\": \"dark\", \"extends\": \"builtin:liquid-dark\", \"kit\": { \"accent\": \"#111111\", \"radius\": { \"control\": 12 } } }";
    let b = theme("B", "user:a", r##""accent": "#222222""##);
    let c = theme("C", "user:b", "");
    let r = rig(&[("a", a.to_string()), ("b", b), ("c", c)]);
    r.ed.open(&id("user:c")).unwrap();
    let from = |p: &str| row(&r.ed, p).inherited_from;
    assert_eq!(from("kit.accent"), "B", "the nearest file that sets it");
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#222222");
    assert!(!row(&r.ed, "kit.accent").overridden);
    assert_eq!(from("kit.radius.control"), "A");
    assert_eq!(from("kit.font.body"), "Liquid Dark", "else the built-in");
    assert_eq!(from("kit.glass.levels.lite.rim.outer"), "Liquid Dark", "a level key the built-in sets itself");
    assert_eq!(from("kit.glass.levels.thick.specular.intensity"), "Liquid Dark");
    assert_eq!(from("kit.glass.levels.regular.rim.inner"), "Shared", "a level key that comes from glass.rim");

    r.ed.set("kit.accent", colour("#333333"), EditPhase::Commit).unwrap();
    let a = row(&r.ed, "kit.accent");
    assert!(a.overridden);
    assert_eq!((hex(&a), a.inherited_from.as_str()), ("#333333".to_string(), "B"));
    assert_eq!(a.inherited, colour("#222222"));

    // A shared override reaches the levels that do not set it themselves.
    r.ed.set("kit.glass.rim.inner", colour("#aabbcc"), EditPhase::Commit).unwrap();
    let lvl = row(&r.ed, "kit.glass.levels.regular.rim.inner");
    assert_eq!((hex(&lvl), lvl.inherited_from.as_str(), lvl.overridden), ("#aabbcc".to_string(), "Shared", false));
    r.ed.set("kit.glass.levels.regular.rim.inner", colour("#010203"), EditPhase::Commit).unwrap();
    let lvl = row(&r.ed, "kit.glass.levels.regular.rim.inner");
    assert!(lvl.overridden);
    assert_eq!(lvl.inherited, colour("#aabbcc"));
    assert_eq!(lvl.label, "rim.inner", "a level row is labelled without the level");

    // Extends: the rows re-read what they inherit, the overrides stay.
    r.ed.set_meta(MetaEdit::Extends(ThemeId::builtin("liquid-light"))).unwrap();
    assert_eq!(row(&r.ed, "kit.font.body").inherited_from, "Liquid Light");
    assert_eq!(row(&r.ed, "kit.radius.control").inherited_from, "Liquid Light");
    assert!(row(&r.ed, "kit.accent").overridden);
    assert_eq!(r.ed.state().extends, Some(ThemeId::builtin("liquid-light")));
    assert!(r.ed.undo());
    assert_eq!(r.ed.state().extends, Some(id("user:b")));
    assert_eq!(row(&r.ed, "kit.radius.control").inherited_from, "A");
    // No cycles, no broken bases.
    assert!(matches!(r.ed.set_meta(MetaEdit::Extends(id("user:c"))), Err(EditError::BadValue { .. })));
    let r2 = rig(&[("a", a_theme_extending("user:b")), ("b", a_theme_extending("user:a"))]);
    assert!(r2.ed.open(&id("user:a")).is_ok(), "a theme in a cycle opens read-only");
    assert!(!r2.ed.state().editable);
}

fn a_theme_extending(base: &str) -> String {
    theme("X", base, "")
}

#[test]
fn builtins_are_read_only() {
    let r = rig(&[]);
    r.ed.open(&ThemeId::builtin("liquid-light")).unwrap();
    let s = r.ed.state();
    assert!(!s.editable && !s.can_save && s.extends.is_none() && s.save_blocked.is_some());
    let accent = row(&r.ed, "kit.accent");
    assert!(!accent.editable && !accent.overridden);
    assert_eq!(hex(&accent), "#077066");
    assert_eq!(r.ed.set("kit.accent", colour("#ffffff"), EditPhase::Commit), Err(EditError::ReadOnly));
    assert_eq!(r.ed.reset("kit.accent"), Err(EditError::ReadOnly));
    assert_eq!(r.ed.save(), Err(EditError::ReadOnly));
    assert_eq!(r.ed.set_meta(MetaEdit::Name("x".into())), Err(EditError::ReadOnly));
    assert_eq!(r.ed.draft_json(), None);
    assert_eq!(r.ed.contrast().len(), 57, "the Check tab works on a built-in");
    assert!(r.ed.contrast().iter().filter(|p| p.kind != PairKind::Advisory).all(|p| p.pass));
    // Opening it shows it (the preview is on), and closing brings the selection back.
    assert_eq!(red(&r), 0x07);
    r.ed.close();
    assert_eq!(red(&r), 0x2e);
}

const BRAND: &str = r##"{ "name": "Brand Dark", "mode": "dark", "extends": "builtin:liquid-dark", "kit": { "accent": "#ffc83d" } }"##;

/// B3: a theme the app ships (`ThemeStoreConfig::builtin_theme`) opens read-only like a kit built-in, as one complete
/// theme (its own accent over what the kit built-in gives), and Duplicate writes `extends: builtin:<stem>`.
#[test]
fn b3_an_app_built_in_is_read_only_and_duplicates_as_an_extension() {
    let r = build_with(&[], false, false, |c| c.builtin_theme("brand-dark", BRAND));
    r.ed.open(&ThemeId::builtin("liquid-dark")).unwrap();
    let (danger, radius) = (hex(&row(&r.ed, "kit.system-red")), number(&row(&r.ed, "kit.radius.control")));

    let brand = ThemeId::builtin("brand-dark");
    r.ed.open(&brand).unwrap();
    let s = r.ed.state();
    assert!(!s.editable && !s.can_save && s.extends.is_none() && s.save_blocked.is_some(), "read-only: {s:?}");
    assert!(s.open.is_some_and(|i| i.is_builtin()));
    let accent = row(&r.ed, "kit.accent");
    assert!(!accent.editable && !accent.overridden);
    assert_eq!(hex(&accent), "#ffc83d", "its own value");
    assert_eq!((hex(&row(&r.ed, "kit.system-red")), number(&row(&r.ed, "kit.radius.control"))), (danger, radius), "the kit's, underneath");
    assert_eq!(r.ed.set("kit.accent", colour("#ffffff"), EditPhase::Commit), Err(EditError::ReadOnly));
    assert_eq!(r.ed.save(), Err(EditError::ReadOnly));
    assert_eq!(r.ed.delete(&brand), Err(EditError::ReadOnly));
    assert_eq!(r.ed.draft_json(), None);
    let failing: Vec<String> = r.ed.contrast().iter().filter(|p| p.kind != PairKind::Advisory && !p.pass).map(|p| format!("{} {} {:.2}", p.id, p.label, p.worst)).collect();
    assert_eq!((r.ed.contrast().len(), failing), (57, vec![]), "the Check tab works on it");
    // Opening it shows it (the preview is on), and closing brings the selection back.
    assert_eq!(red(&r), 0xff);
    r.ed.close();
    assert_eq!(red(&r), 0x2e);

    // Duplicate: a file that extends the app's theme, with no overrides of its own.
    let copy = r.ed.duplicate(&brand).unwrap();
    assert_eq!(copy.as_str(), "user:brand-dark-copy");
    assert_eq!(
        on_disk(&r, "brand-dark-copy"),
        "{\n  \"$schema\": \"./schema.json\",\n  \"schema-version\": 2,\n  \"name\": \"Brand Dark copy\",\n  \"mode\": \"dark\",\n  \"extends\": \"builtin:brand-dark\"\n}\n"
    );
    assert!(r.ed.state().editable, "the copy is open and editable");
    let accent = row(&r.ed, "kit.accent");
    assert_eq!((hex(&accent).as_str(), accent.overridden), ("#ffc83d", false), "inherited from the app's theme");
    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    r.ed.save().unwrap();
    assert!(on_disk(&r, "brand-dark-copy").contains("\"accent\": \"#112233\""));
    assert_eq!(r.store.themes().iter().find(|t| t.id == copy).map(|t| t.status), Some(ThemeStatus::Ok));
}

// ---- E16: files with warnings, broken files -----------------------------------------------------

#[test]
fn e16_a_file_with_warnings_and_a_broken_file() {
    let warn = r##"{ "name": "Warn", "mode": "dark", "extends": "builtin:liquid-dark", "colour": 1, "kit": { "acent": "#fff", "radius": { "control": 99 }, "system-red": "not-a-colour" } }"##;
    let r = rig(&[("warn", warn.to_string()), ("broken", "{ \"name\": ".to_string())]);

    r.ed.open(&id("user:warn")).unwrap();
    let issues = r.ed.issues();
    let paths: Vec<&str> = issues.iter().map(|i| i.path.as_str()).collect();
    assert!(paths.contains(&"kit.acent") && paths.contains(&"kit.radius.control") && paths.contains(&"kit.system-red") && paths.contains(&"colour"), "{paths:?}");
    assert_eq!(row(&r.ed, "kit.radius.control").issue.as_deref().map(|s| s.contains("clamped")), Some(true), "the row has its warning");
    assert!(!r.ed.state().dirty);
    assert!(r.ed.state().can_save, "a clean draft with problems can still be saved: it is rewritten without them");
    assert_eq!(number(&row(&r.ed, "kit.radius.control")), 32.0);

    r.ed.save().unwrap();
    let text = on_disk(&r, "warn");
    assert!(!text.contains("acent") && !text.contains("colour") && !text.contains("not-a-colour"), "{text}");
    assert!(text.contains("\"control\": 32"));
    assert!(r.ed.issues().is_empty());
    assert!(r.store.diagnostics(&id("user:warn")).is_empty());
    assert!(!r.ed.state().can_save);

    // A broken file opens read-only with the store's error, and is never rewritten.
    r.ed.open(&id("user:broken")).unwrap();
    let s = r.ed.state();
    assert!(!s.editable && !s.can_save);
    assert!(r.ed.issues().iter().any(|i| i.severity == Severity::Error && i.message.contains("invalid JSON")), "{:?}", r.ed.issues());
    assert!(r.ed.rows(View::Colours, "").is_empty());
    assert_eq!(r.ed.save(), Err(EditError::Broken(id("user:broken"))));
    assert_eq!(on_disk(&r, "broken"), "{ \"name\": ");
    r.ed.reveal();
    assert!(r.events.borrow().contains(&EditorEvent::Reveal(r.dir.join("broken.json"))));
}

// ---- "Open the file in its folder" ----------------------------------------------------------------

fn reveals(r: &Rig) -> Vec<PathBuf> {
    r.events.borrow().iter().filter_map(|e| if let EditorEvent::Reveal(p) = e { Some(p.clone()) } else { None }).collect()
}

/// The event carries the absolute path of the draft's file; a built-in has no file and raises nothing; the window's
/// `reveal-file` callback (the `EditorActions` method) does the same as `reveal()`.
#[test]
fn reveal_carries_the_absolute_path_of_the_draft_file() {
    let warn = r##"{ "name": "Warn", "mode": "dark", "extends": "builtin:liquid-dark", "colour": 1 }"##;
    let r = rig(&[("ocean", ocean_text()), ("warn", warn.to_string()), ("broken", "{ \"name\": ".to_string())]);

    // Nothing open, then a built-in: no file, no event, and the state says so.
    r.ed.reveal();
    assert!(reveals(&r).is_empty());
    r.ed.open(&ThemeId::builtin("liquid-dark")).unwrap();
    r.ed.reveal();
    assert!(reveals(&r).is_empty(), "a built-in has no file");
    let s = r.ed.0.borrow().state_json();
    assert_eq!((s["has-file"].as_bool(), s["banner-file"].as_bool()), (Some(false), Some(false)));

    // A user theme: the event holds the absolute path of its file.
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.reveal();
    let got = reveals(&r);
    assert_eq!(got, [r.dir.join("ocean.json")]);
    assert!(got[0].is_absolute(), "{:?}", got[0]);
    assert!(got[0].exists());
    let s = r.ed.0.borrow().state_json();
    assert_eq!((s["has-file"].as_bool(), s["banner-file"].as_bool()), (Some(true), Some(false)), "a clean file has no file banner");

    // The window's callback goes through the same method.
    let actions: Rc<dyn EditorActions> = Rc::new(Actions(Rc::downgrade(&r.ed.0)));
    actions.reveal_file();
    assert_eq!(reveals(&r), [r.dir.join("ocean.json"), r.dir.join("ocean.json")]);

    // A file with problems and a broken one: the banner is about the file and offers the action.
    r.ed.open(&id("user:warn")).unwrap();
    let s = r.ed.0.borrow().state_json();
    assert_eq!((s["has-file"].as_bool(), s["banner-file"].as_bool()), (Some(true), Some(true)));
    r.ed.open(&id("user:broken")).unwrap();
    let s = r.ed.0.borrow().state_json();
    assert_eq!((s["has-file"].as_bool(), s["banner-file"].as_bool()), (Some(true), Some(true)));
    r.ed.reveal();
    assert_eq!(reveals(&r).last(), Some(&r.dir.join("broken.json")));
}

// ---- the contrast readout -----------------------------------------------------------------------

#[test]
fn the_check_tab_follows_the_draft() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    assert_eq!(r.ed.contrast().len(), 57);
    let failing_before = r.ed.contrast().iter().filter(|p| !p.pass).count();
    assert_eq!(row(&r.ed, "kit.label-tertiary").contrast.map(|(_, pass)| pass), Some(true));
    // Text the colour of the page: the pairs say so, and so does the token's row.
    r.ed.set("kit.label-tertiary", colour("#090b0e"), EditPhase::Commit).unwrap();
    let failing: Vec<&str> = r.ed.contrast().iter().filter(|p| !p.pass).map(|p| p.id).collect();
    assert!(failing.contains(&"T3"), "{failing:?}");
    assert!(failing.len() > failing_before);
    let c = row(&r.ed, "kit.label-tertiary").contrast.unwrap();
    assert!(!c.1 && c.0 < 1.5, "{c:?}");
    // The links of a failing pair are rows.
    let t3 = r.ed.contrast().into_iter().find(|p| p.id == "T3").unwrap();
    assert!(t3.tokens.iter().all(|t| classify(t).is_ok()));
}

#[test]
fn the_page_is_judged_for_the_material_the_windows_have() {
    let r = rig(&[("ocean", ocean_text())]);
    r.store.set_effective_backdrop(Some(WindowBackdrop::None));
    r.ed.open(&id("user:ocean")).unwrap();
    let t1 = r.ed.contrast().into_iter().find(|p| p.id == "T1").unwrap();
    // An opaque page: the text/bg pair has one ground, so typical and worst agree.
    assert_eq!(t1.typical, t1.worst);
}

// ---- views, dialogs and the windows ---------------------------------------------------------------

type Parts = Rc<RefCell<Vec<(EditorPart, Value)>>>;
type Wired = Rc<RefCell<Option<Rc<dyn EditorActions>>>>;

fn attach_fake(ed: &ThemeEditor) -> (Parts, Wired) {
    let parts: Parts = Rc::new(RefCell::new(Vec::new()));
    let wired: Wired = Rc::new(RefCell::new(None));
    let (p, w) = (parts.clone(), wired.clone());
    ed.attach_with(
        move |part, v| {
            p.borrow_mut().push((part, v.clone()));
            true
        },
        move |a| *w.borrow_mut() = Some(a),
    );
    (parts, wired)
}

fn last(parts: &Parts, part: EditorPart) -> Value {
    parts.borrow().iter().rev().find(|(p, _)| *p == part).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("{part:?} was never sent"))
}

fn keys(v: &Value) -> Vec<String> {
    let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
    k.sort();
    k
}

fn sorted(list: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = list.iter().map(|s| (*s).to_string()).collect();
    v.sort();
    v
}

#[test]
fn the_json_has_every_field_of_the_slint_structs() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    let (parts, _) = attach_fake(&r.ed);
    assert_eq!(parts.borrow().len(), 8, "a new window gets every part at once");
    let theme = &last(&parts, EditorPart::Themes)[0];
    assert_eq!(keys(theme), sorted(&["id", "name", "builtin", "status", "broken", "open", "selected", "dirty"]));
    let rows = last(&parts, EditorPart::Rows);
    assert!(!rows.as_array().unwrap().is_empty());
    assert_eq!(
        keys(&rows[0]),
        sorted(&[
            "path", "label", "heading", "kind", "colour", "number", "flag", "text", "choices", "choice", "minimum", "maximum", "step",
            "unit", "overridden", "inherited-text", "editable", "issue", "contrast-text", "contrast-fail"
        ])
    );
    assert!(rows[0]["choices"].is_array() && rows[0]["colour"]["red"].is_number());
    let pairs = last(&parts, EditorPart::Pairs);
    assert_eq!(pairs.as_array().unwrap().len(), 57);
    assert_eq!(keys(&pairs[0]), sorted(&["id", "group", "label", "fg", "bg", "typical", "worst", "target", "kind", "pass", "tokens"]));
    assert_eq!(pairs[0]["group"], "Text");
    assert_eq!(pairs[0]["target"], "needs 4.5:1");
    assert!(pairs[0]["tokens"].is_array());
    let state = last(&parts, EditorPart::State);
    assert_eq!(
        keys(&state),
        sorted(&[
            "open", "name", "dark", "extends", "editable", "dirty", "can-undo", "can-redo", "can-save", "save-blocked", "preview",
            "external", "overrides", "banner", "banner-tone", "dialog", "dialog-text", "announce", "announce-seq", "floor-text",
            "fails", "has-app", "has-file", "banner-file"
        ])
    );
    assert_eq!(state["open"], "user:ocean");
    assert_eq!(state["extends"], "builtin:liquid-dark");
    let ext = last(&parts, EditorPart::ExtendsOptions);
    let values: Vec<&str> = ext.as_array().unwrap().iter().map(|o| o["value"].as_str().unwrap()).collect();
    assert_eq!(values, ["builtin:liquid-dark", "builtin:liquid-light"], "not itself");
    assert_eq!(keys(&ext[0]), sorted(&["value", "label", "disabled", "reason"]));
    assert_eq!(last(&parts, EditorPart::Presets).as_array().unwrap().len(), 12);
    assert!(last(&parts, EditorPart::Issues).as_array().unwrap().is_empty());

    // A change goes to the window as the part that changed.
    parts.borrow_mut().clear();
    r.ed.set("kit.system-red", colour("#aa0000"), EditPhase::Commit).unwrap();
    let sent: Vec<EditorPart> = parts.borrow().iter().map(|(p, _)| *p).collect();
    assert!(sent.contains(&EditorPart::Rows) && sent.contains(&EditorPart::State) && sent.contains(&EditorPart::Pairs));
    assert_eq!(last(&parts, EditorPart::State)["dirty"], true);
    let danger = last(&parts, EditorPart::Rows).as_array().unwrap().iter().find(|x| x["path"] == "kit.system-red").cloned().unwrap();
    assert_eq!(danger["overridden"], true);
    assert_eq!(danger["colour"]["red"], 0xaa);
    assert!(danger["inherited-text"].as_str().unwrap().starts_with("Overridden; inherited value #ff5c6c from Liquid Dark"));
    assert_eq!(danger["contrast-text"].as_str().map(|s| s.ends_with(":1")), Some(true));
}

#[test]
fn the_window_drives_the_editor_through_its_actions() {
    let r = rig(&[("ocean", ocean_text()), ("child", theme("Child", "user:ocean", ""))]);
    let (parts, wired) = attach_fake(&r.ed);
    let a = wired.borrow().clone().expect("wired");
    let state = || last(&parts, EditorPart::State);

    a.open("user:ocean");
    assert_eq!(state()["open"], "user:ocean");
    a.set_number("kit.radius.control", 12.0, true);
    assert_eq!(state()["dirty"], true);
    assert_eq!(state()["can-undo"], true);

    // Opening another theme while dirty asks first.
    a.open("builtin:liquid-light");
    assert_eq!(state()["dialog"], "unsaved");
    assert_eq!(state()["dialog-text"], "Save changes to Ocean?");
    assert_eq!(state()["open"], "user:ocean");
    a.dialog_answer("cancel");
    assert_eq!(state()["dialog"], "");
    assert_eq!(state()["open"], "user:ocean");
    a.open("builtin:liquid-light");
    a.dialog_answer("discard");
    assert_eq!(state()["open"], "builtin:liquid-light");
    assert_eq!(state()["editable"], false);
    assert_eq!(state()["banner-tone"], "info");

    // Duplicate while dirty: save first.
    a.open("user:ocean");
    a.set_colour("kit.system-red", slint::Color::from_rgb_u8(0xaa, 0, 0), true);
    a.duplicate("user:ocean");
    assert_eq!(state()["dialog"], "unsaved");
    a.dialog_answer("save");
    assert!(on_disk(&r, "ocean").contains("#aa0000"), "saved first");
    assert_eq!(state()["open"], "user:ocean-copy", "then duplicated and opened");

    // request_close: asks, then closes after the answer.
    a.set_flag("kit.motion.spring", false);
    let closed = Rc::new(RefCell::new(None));
    let c = closed.clone();
    r.ed.request_close(move |ok| *c.borrow_mut() = Some(ok));
    assert_eq!(state()["dialog"], "unsaved");
    assert_eq!(*closed.borrow(), None);
    a.dialog_answer("cancel");
    assert_eq!(*closed.borrow(), Some(false));
    assert_eq!(state()["open"], "user:ocean-copy");
    let c = closed.clone();
    r.ed.request_close(move |ok| *c.borrow_mut() = Some(ok));
    a.dialog_answer("discard");
    assert_eq!(*closed.borrow(), Some(true));
    assert_eq!(state()["open"], "");
    let c = closed.clone();
    r.ed.request_close(move |ok| *c.borrow_mut() = Some(ok));
    assert_eq!(*closed.borrow(), Some(true), "nothing to ask when there is no draft");

    // Delete asks, names what breaks, and then deletes.
    a.delete("builtin:liquid-dark");
    assert!(state()["banner"].as_str().unwrap().contains("cannot be changed"));
    a.delete("user:ocean");
    assert_eq!(state()["dialog"], "delete");
    let text = state()["dialog-text"].as_str().unwrap().to_string();
    assert!(text.starts_with("Delete Ocean?") && text.contains("Child"), "{text}");
    a.dialog_answer("cancel");
    assert!(r.dir.join("ocean.json").exists());
    a.delete("user:ocean");
    a.dialog_answer("delete");
    assert!(!r.dir.join("ocean.json").exists());
    let themes = last(&parts, EditorPart::Themes);
    assert!(themes.as_array().unwrap().iter().all(|t| t["id"] != "user:ocean"));
    assert!(themes.as_array().unwrap().iter().any(|t| t["id"] == "user:child" && t["broken"] == true && t["status"] == "Broken"));
}

#[test]
fn views_filters_and_jumps() {
    let r = rig(&[("ocean", ocean_text())]);
    let (parts, wired) = attach_fake(&r.ed);
    let a = wired.borrow().clone().unwrap();
    a.open("user:ocean");
    let paths = || -> Vec<String> { last(&parts, EditorPart::Rows).as_array().unwrap().iter().map(|x| x["path"].as_str().unwrap().to_string()).collect() };
    assert_eq!(paths().len(), 27, "the colours tab");
    assert_eq!(paths()[0], "kit.window-background");
    assert_eq!(&paths()[14..16], ["kit.label", "kit.label-secondary"]);
    a.view_changed("colours", "shared", "ACC");
    assert_eq!(paths(), ["kit.accent", "kit.accent-soft", "kit.on-accent"], "case-insensitive substring of the key path");
    a.view_changed("glass", "regular", "");
    assert!(paths().iter().all(|p| p.starts_with("kit.glass.levels.regular.")));
    assert_eq!(paths().len(), 21);
    a.view_changed("check", "shared", "");
    assert!(paths().is_empty(), "the Check tab has no token rows");
    // The floor line of a glass level.
    a.view_changed("glass", "regular", "");
    let text = last(&parts, EditorPart::State)["floor-text"].as_str().unwrap().to_string();
    assert!(text.starts_with("Tint alpha 0.78 meets the readability floor of 0.76"), "{text}");
    r.ed.set("kit.glass.levels.regular.tint", colour("#12182100"), EditPhase::Commit).unwrap();
    // 0.00 alpha: raised under `enforce`.
    let text = last(&parts, EditorPart::State)["floor-text"].as_str().unwrap().to_string();
    assert!(text.contains("is raised to 0.76") && text.ends_with("(enforce)."), "{text}");

    // A jump from the Check tab moves the view.
    a.jump("kit.glass.levels.thick.tint");
    assert_eq!(last(&parts, EditorPart::View), serde_json::json!({ "tab": "glass", "level": "thick", "filter": "" }));
    assert!(paths().contains(&"kit.glass.levels.thick.tint".to_string()));
    a.jump("kit.accent");
    assert_eq!(last(&parts, EditorPart::View)["tab"], "colours");
    a.jump("app.x");
    assert_eq!(last(&parts, EditorPart::View)["tab"], "app");
}

#[test]
fn announcements_count_up() {
    let r = rig(&[("ocean", ocean_text())]);
    let (parts, _) = attach_fake(&r.ed);
    r.ed.open(&id("user:ocean")).unwrap();
    let s1 = last(&parts, EditorPart::State);
    assert_eq!(s1["announce"], "Opened Ocean");
    r.ed.set("kit.system-red", colour("#aa0000"), EditPhase::Commit).unwrap();
    r.ed.undo();
    let s2 = last(&parts, EditorPart::State);
    assert_eq!(s2["announce"], "Undo: system-red");
    assert!(s2["announce-seq"].as_i64() > s1["announce-seq"].as_i64());
    r.ed.save().unwrap();
    assert_eq!(last(&parts, EditorPart::State)["announce"], "Saved Ocean");
}

#[test]
fn a_dead_window_is_dropped() {
    let r = rig(&[("ocean", ocean_text())]);
    let calls = Rc::new(std::cell::Cell::new(0));
    let c = calls.clone();
    r.ed.attach_with(
        move |_, _| {
            c.set(c.get() + 1);
            c.get() <= 8
        },
        |_| {},
    );
    r.ed.open(&id("user:ocean")).unwrap();
    let n = calls.get();
    r.ed.set("kit.system-red", colour("#aa0000"), EditPhase::Commit).unwrap();
    assert_eq!(calls.get(), n, "no call after the window said it was gone");
}

#[test]
fn use_this_theme_selects_the_draft_and_keeps_the_preview_switch() {
    let r = build(&[("ocean", ocean_text())], false, true);
    let cfg = r.store.inner.borrow().cfg.clone();
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.use_theme().unwrap();
    assert_eq!(r.store.selected().as_str(), "user:ocean");
    assert_eq!(files::read_persisted(&cfg), Some(id("user:ocean")));
    assert_eq!(red(&r), 0x3a);
    // The editor's own selection is not somebody else's: the switch the user set stays on, and the draft is shown again.
    assert!(r.ed.state().preview, "the editor's own Use this theme turned the preview switch off");
    assert!(r.store.inner.borrow().preview.is_some(), "the draft is in the preview slot again");
    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    assert_eq!(red(&r), 0x11, "and a later edit is still shown");
    assert!(r.ed.use_theme().is_ok());

    // A switch that was off stays off.
    r.ed.set_preview(false);
    r.ed.use_theme().unwrap();
    assert!(!r.ed.state().preview);
    assert!(r.store.inner.borrow().preview.is_none());
}

#[test]
fn deleting_the_selected_theme_keeps_the_preview_of_the_open_draft() {
    let r = rig(&[("ocean", ocean_text()), ("sea", theme("Sea", "builtin:liquid-dark", r##""accent": "#778899""##))]);
    r.store.select(&id("user:sea")).unwrap();
    r.ed.open(&id("user:ocean")).unwrap();
    assert!(r.ed.state().preview);
    assert_eq!(red(&r), 0x3a, "the draft is shown");
    r.ed.delete(&id("user:sea")).unwrap();
    assert!(r.ed.state().preview, "deleting the selected theme turned the preview of the open draft off");
    assert!(r.store.inner.borrow().preview.is_some());
    assert_eq!(red(&r), 0x3a, "the draft is still what the windows show");
    assert_eq!(r.store.selected().as_str(), "builtin:liquid-dark");
    r.ed.set("kit.accent", colour("#112233"), EditPhase::Commit).unwrap();
    assert_eq!(red(&r), 0x11, "an edit is still shown after the delete");
}

#[test]
fn a_selection_made_by_somebody_else_still_ends_the_preview() {
    // The rule that the two tests above must not break: only the editor's own selections keep the switch.
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.store.select(&ThemeId::builtin("liquid-light")).unwrap();
    assert!(!r.ed.state().preview);
}

#[test]
fn opening_nothing_is_an_error_and_a_new_theme_is_listed() {
    let r = rig(&[]);
    assert_eq!(r.ed.open(&id("user:nope")), Err(EditError::Unknown(id("user:nope"))));
    assert_eq!(r.ed.set("kit.accent", colour("#fff"), EditPhase::Commit), Err(no_draft()));
    assert!(!r.ed.undo() && !r.ed.redo());
    let store_without_dir = ThemeStore::new(ThemeStoreConfig::new(APP).user_dir(UserDir::None).persist(Persist::None)).unwrap();
    assert!(matches!(ThemeEditor::new(&store_without_dir), Err(EditError::NoUserDir)));
    // A file that is dropped into the folder shows up in the editor's list.
    let (parts, _) = attach_fake(&r.ed);
    let text = ocean_text();
    fs::write(r.dir.join("ocean.json"), &text).unwrap();
    r.store.reload();
    assert!(last(&parts, EditorPart::Themes).as_array().unwrap().iter().any(|t| t["id"] == "user:ocean"));
    let _ = NewFilePolicy::ListOnly;
}

// ---- the Phase 4 audit: saving over what changed on disk, rename and delete that fail, the base that moves ----------

/// What another program writes over `<stem>.json` (the watcher has not said so).
fn outside(r: &Rig, stem: &str, text: &str) {
    fs::write(r.dir.join(format!("{stem}.json")), text).unwrap();
}

fn state_json_of(parts: &Parts) -> Value {
    last(parts, EditorPart::State)
}

#[test]
fn a_save_does_not_overwrite_an_outside_edit_the_watcher_has_not_delivered() {
    let r = rig(&[("ocean", ocean_text())]);
    let (parts, _) = attach_fake(&r.ed);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.radius.control", EditValue::Number(12.0), EditPhase::Commit).unwrap();
    // Another program changes the file; nothing has told the store (the watcher is slow, or theme-watch is off).
    let theirs = theme("Ocean", "builtin:liquid-dark", r##""accent": "#778899""##);
    outside(&r, "ocean", &theirs);
    assert!(r.ed.state().can_save, "the editor cannot know yet");

    assert_eq!(r.ed.save(), Err(EditError::ChangedOnDisk));
    assert_eq!(on_disk(&r, "ocean"), theirs, "the outside edit is untouched");
    let s = r.ed.state();
    assert_eq!(s.external, ExternalState::ChangedWhileDirty, "the changed-on-disk state is set");
    assert!(!s.can_save, "and Save stays off until Keep mine or Reload");
    assert!(s.dirty, "the draft is kept");
    let state = state_json_of(&parts);
    assert_eq!(state["external"], "changed");
    assert_eq!(state["banner"], "Ocean changed on disk.", "the banner with Reload and Keep mine is shown, not an error notice");
    assert_eq!(r.events.borrow().iter().filter(|e| matches!(e, EditorEvent::ExternalChange(_))).count(), 1);
    assert_eq!(r.ed.save(), Err(EditError::ChangedOnDisk), "still refused");
    assert_eq!(r.events.borrow().iter().filter(|e| matches!(e, EditorEvent::ExternalChange(_))).count(), 1, "said once");

    // Keep mine reads the file as it is now, so the next save is the user's decision.
    r.ed.keep_mine();
    assert!(r.ed.state().can_save);
    r.ed.save().unwrap();
    let h = parse::parse_header(&on_disk(&r, "ocean")).unwrap();
    assert_eq!(get_in(&h.kit, "radius.control"), Some(&Value::from(12.0)));
    assert_eq!(get_in(&h.kit, "accent"), Some(&json("#3aa0ffff")), "the draft won, as the user chose");
}

#[test]
fn reload_after_a_refused_save_takes_the_outside_edit() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.radius.control", EditValue::Number(12.0), EditPhase::Commit).unwrap();
    outside(&r, "ocean", &theme("Ocean", "builtin:liquid-dark", r##""accent": "#778899""##));
    assert_eq!(r.ed.save(), Err(EditError::ChangedOnDisk));
    r.store.reload();
    r.ed.revert().unwrap();
    assert_eq!(r.ed.state().external, ExternalState::None);
    assert!(!r.ed.state().dirty);
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#778899");
}

#[test]
fn a_save_while_the_file_changed_on_disk_needs_keep_mine() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.radius.control", EditValue::Number(12.0), EditPhase::Commit).unwrap();
    let theirs = theme("Ocean", "builtin:liquid-dark", r##""accent": "#778899""##);
    outside(&r, "ocean", &theirs);
    let f = files::load_file(&r.dir.join("ocean.json")).unwrap().prepare();
    r.store.apply_user_files(UserFilesChange::Delta { upserts: vec![f], removed: vec![] });
    assert_eq!(r.ed.state().external, ExternalState::ChangedWhileDirty);
    assert!(!r.ed.state().can_save);
    assert!(r.ed.state().save_blocked.is_some_and(|m| m.contains("changed on disk")));
    assert_eq!(r.ed.save(), Err(EditError::ChangedOnDisk));
    assert_eq!(on_disk(&r, "ocean"), theirs, "a save without Keep mine writes nothing");
}

#[test]
fn a_rename_save_does_not_overwrite_an_outside_edit_either() {
    let child = theme("Child", "user:ocean", r##""system-red": "#ff0000""##);
    let r = rig(&[("ocean", ocean_text()), ("child", child.clone())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set_meta(MetaEdit::Name("Deep Sea".into())).unwrap();
    let theirs = theme("Ocean", "builtin:liquid-dark", r##""accent": "#778899""##);
    outside(&r, "ocean", &theirs);
    assert_eq!(r.ed.save(), Err(EditError::ChangedOnDisk));
    assert_eq!(on_disk(&r, "ocean"), theirs, "the old file is untouched");
    assert!(!r.dir.join("deep-sea.json").exists(), "no new file");
    assert_eq!(on_disk(&r, "child"), child, "the dependant is untouched");
    assert_eq!(r.ed.state().name, "Deep Sea", "the draft keeps its name");
    assert!(!r.ed.state().can_save);
}

#[test]
fn a_file_that_was_deleted_under_the_draft_can_still_be_saved_again() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set("kit.radius.control", EditValue::Number(12.0), EditPhase::Commit).unwrap();
    fs::remove_file(r.dir.join("ocean.json")).unwrap();
    r.ed.save().unwrap();
    assert!(r.dir.join("ocean.json").exists(), "saving recreates a file that is gone (the watcher may not have said so yet)");
}

#[test]
#[allow(clippy::permissions_set_readonly_false)]
fn a_failed_rename_leaves_nothing_behind() {
    let alpha = theme("Alpha", "user:ocean", r##""system-red": "#ff0000""##);
    let beta = theme("Beta", "user:ocean", r##""system-orange": "#ffaa00""##);
    let r = rig(&[("ocean", ocean_text()), ("alpha", alpha.clone()), ("beta", beta.clone())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set_meta(MetaEdit::Name("Deep Sea".into())).unwrap();
    // Alpha is rewritten first (the store lists by name); beta cannot be replaced (read-only).
    let bp = r.dir.join("beta.json");
    let mut p = fs::metadata(&bp).unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(&bp, p.clone()).unwrap();
    let res = r.ed.save();
    p.set_readonly(false);
    fs::set_permissions(&bp, p).unwrap();

    assert!(matches!(res, Err(EditError::Io(_) | EditError::Busy)), "{res:?}");
    assert!(!r.dir.join("deep-sea.json").exists(), "a failed rename left deep-sea.json behind");
    assert_eq!(on_disk(&r, "ocean"), ocean_text(), "the old file is as it was");
    assert_eq!(on_disk(&r, "alpha"), alpha, "the dependant that was already rewritten is restored");
    assert_eq!(on_disk(&r, "beta"), beta);
    let names: Vec<String> = fs::read_dir(&r.dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|n| n.ends_with(".tmp")), "temp files left: {names:?}");
    // The store and the draft agree with the folder.
    assert!(r.store.source_hash("deep-sea").is_none() && r.store.source_hash("ocean").is_some());
    assert!(r.store.themes().iter().all(|t| t.id != id("user:deep-sea")));
    assert_eq!(r.ed.state().open, Some(id("user:ocean")));
    assert_eq!(r.ed.state().name, "Deep Sea");
    assert!(r.ed.state().dirty);
    assert_eq!(r.store.diagnostics(&id("user:alpha")), vec![]);

    // The problem is gone, and the same save goes through.
    r.ed.save().unwrap();
    assert!(r.dir.join("deep-sea.json").exists() && !r.dir.join("ocean.json").exists());
    assert!(on_disk(&r, "alpha").contains("user:deep-sea") && on_disk(&r, "beta").contains("user:deep-sea"));
}

#[cfg(windows)]
#[test]
fn a_rename_with_a_dependant_that_another_program_holds_changes_nothing() {
    use std::os::windows::fs::OpenOptionsExt;
    let alpha = theme("Alpha", "user:ocean", r##""system-red": "#ff0000""##);
    let beta = theme("Beta", "user:ocean", r##""system-orange": "#ffaa00""##);
    let r = rig(&[("ocean", ocean_text()), ("alpha", alpha.clone()), ("beta", beta.clone())]);
    r.ed.open(&id("user:ocean")).unwrap();
    r.ed.set_meta(MetaEdit::Name("Deep Sea".into())).unwrap();
    // FILE_SHARE_READ: beta can be read but not replaced.
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(r.dir.join("beta.json")).unwrap();
    let res = r.ed.save();
    drop(held);
    assert!(matches!(res, Err(EditError::Busy | EditError::Io(_))), "{res:?}");
    assert!(!r.dir.join("deep-sea.json").exists(), "no orphan");
    assert_eq!(on_disk(&r, "ocean"), ocean_text());
    assert_eq!(on_disk(&r, "alpha"), alpha);
    assert_eq!(on_disk(&r, "beta"), beta);
    assert!(r.store.source_hash("deep-sea").is_none());
}

#[cfg(windows)]
#[test]
fn a_delete_that_cannot_remove_the_file_changes_nothing() {
    use std::os::windows::fs::OpenOptionsExt;
    let r = rig(&[("ocean", ocean_text())]);
    r.store.select(&id("user:ocean")).unwrap();
    r.ed.open(&id("user:ocean")).unwrap();
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(r.dir.join("ocean.json")).unwrap();
    let res = r.ed.delete(&id("user:ocean"));
    assert!(matches!(res, Err(EditError::Busy | EditError::Io(_))), "{res:?}");
    assert_eq!(r.store.selected().as_str(), "user:ocean", "the selection did not move");
    assert_eq!(r.ed.state().open, Some(id("user:ocean")), "the draft is still open");
    assert!(r.dir.join("ocean.json").exists());
    assert!(r.store.themes().iter().any(|t| t.id == id("user:ocean")));
    assert!(!r.events.borrow().iter().any(|e| matches!(e, EditorEvent::Deleted(_))));
    assert!(r.ed.state().preview, "and the preview is still on");
    drop(held);
    // Without the lock it goes.
    r.ed.delete(&id("user:ocean")).unwrap();
    assert!(!r.dir.join("ocean.json").exists());
}

#[test]
fn an_open_draft_follows_a_base_that_changes_on_disk() {
    let child = theme("Child", "user:ocean", r##""system-red": "#ff0000""##);
    let r = rig(&[("ocean", ocean_text()), ("child", child)]);
    r.ed.open(&id("user:child")).unwrap();
    assert_eq!(hex(&row(&r.ed, "kit.accent")), "#3aa0ff");
    assert_eq!(red(&r), 0x3a);
    // The base theme is edited in another program; the watcher delivers it.
    let text = theme("Ocean", "builtin:liquid-dark", r##""accent": "#445566""##);
    outside(&r, "ocean", &text);
    let f = files::load_file(&r.dir.join("ocean.json")).unwrap().prepare();
    r.store.apply_user_files(UserFilesChange::Delta { upserts: vec![f], removed: vec![] });
    let accent = row(&r.ed, "kit.accent");
    assert_eq!(hex(&accent), "#445566", "the draft's base is read again");
    assert!(!accent.overridden);
    assert_eq!(accent.inherited, colour("#445566"));
    assert_eq!(red(&r), 0x44, "and so is the preview");
    assert_eq!(hex(&row(&r.ed, "kit.system-red")), "#ff0000", "the draft's own override stays");
    assert!(!r.ed.state().dirty, "a base that moved is not an edit of the draft");
    // A save writes the minimal file over the new base.
    r.ed.set("kit.system-orange", colour("#ffaa00"), EditPhase::Commit).unwrap();
    assert!(!r.ed.draft_json().unwrap().contains("accent"));
}

#[test]
fn dropping_the_editor_takes_its_listener_off_the_store() {
    let r = rig(&[]);
    let n = r.store.inner.borrow().listeners.len();
    let Rig { ed, store, .. } = r;
    drop(ed);
    assert_eq!(store.inner.borrow().listeners.len(), n - 1, "the store still calls a dropped editor");
}

#[test]
fn a_drag_republishes_the_theme_list_only_when_the_unsaved_mark_flips() {
    let r = rig(&[("ocean", ocean_text())]);
    r.ed.open(&id("user:ocean")).unwrap();
    let (parts, _) = attach_fake(&r.ed);
    let themes = |p: &Parts| p.borrow().iter().filter(|(k, _)| *k == EditorPart::Themes).count();
    let before = themes(&parts);
    r.ed.set("kit.accent", colour("#121212"), EditPhase::Live).unwrap();
    assert_eq!(themes(&parts), before + 1, "the first live value makes the draft dirty: the list shows the mark");
    assert_eq!(last(&parts, EditorPart::Themes)[2]["dirty"], true, "(ocean is the third theme of the list)");
    r.ed.set("kit.accent", colour("#131313"), EditPhase::Live).unwrap();
    r.ed.set("kit.accent", colour("#141414"), EditPhase::Live).unwrap();
    assert_eq!(themes(&parts), before + 1, "a drag in progress does not rebuild the list");
    r.ed.set("kit.accent", colour("#151515"), EditPhase::Commit).unwrap();
    assert_eq!(themes(&parts), before + 2, "the finished change does");
}

// ---- Q12: the editor and schema version 1 files -------------------------------------------------------------------

/// A theme file of schema version 1 opens in the editor under the version 2 names (the rows and the overrides), and its
/// first save writes schema version 2 with every value kept and no version 1 key left.
#[test]
fn a_v1_file_opens_under_v2_names_and_saves_as_v2() {
    let v1 = r##"{ "schema-version": 1, "name": "Old", "mode": "dark", "extends": "builtin:liquid-dark",
        "kit": { "text": "#102030", "radius": { "pill": false }, "font": { "small": 12 } } }"##;
    let r = rig(&[("old", v1.to_string())]);
    r.ed.open(&id("user:old")).unwrap();
    let label = row(&r.ed, "kit.label");
    assert_eq!(hex(&label), "#102030");
    assert!(label.overridden, "the version 1 value is an override of the version 2 row");
    assert_eq!(number(&row(&r.ed, "kit.radius.capsule-from")), 999.0, "pill: false");
    assert_eq!(number(&row(&r.ed, "kit.font.subheadline")), 12.0);
    let paths: Vec<String> = r.ed.rows(View::Colours, "").into_iter().map(|x| x.path).collect();
    assert!(!paths.iter().any(|p| p == "kit.text"), "no row has a version 1 name: {paths:?}");
    assert!(r.ed.issues().iter().any(|i| i.severity == Severity::Info && i.message.contains("schema-version 2")), "{:?}", r.ed.issues());

    // The note is not a problem: the store counts the theme as healthy, the issue list says "info" (not "warning"), the
    // banner is an info note and not the problem banner, and the file can still be saved (that rewrites it as version 2).
    assert_eq!(r.store.themes().iter().find(|t| t.id == id("user:old")).map(|t| t.status), Some(ThemeStatus::Ok));
    let issues = r.ed.0.borrow().issues_json();
    let severities: Vec<&str> = issues.as_array().unwrap().iter().filter_map(|i| i["severity"].as_str()).collect();
    assert_eq!(severities, ["info"], "the v1 note is the only issue and it is an info: {issues}");
    let state = r.ed.0.borrow().state_json();
    assert_eq!(state["banner-tone"], "info", "{state}");
    let banner = state["banner"].as_str().unwrap();
    assert_eq!(banner, "This file uses schema-version 1 names; saving rewrites it as version 2.");
    assert!(!banner.contains("problem"), "the banner is not the problem banner: {banner}");
    assert_eq!(state["can-save"], true, "a v1 file can be saved to migrate it");
    assert_eq!(state["dirty"], false);

    r.ed.set("kit.accent", colour("#3aa0ff"), EditPhase::Commit).unwrap();
    r.ed.save().unwrap();
    let text = on_disk(&r, "old");
    assert!(text.contains("\"schema-version\": 2"), "{text}");
    assert!(text.contains("\"label\": \"#102030\"") && !text.contains("\"text\""), "{text}");
    assert!(text.contains("\"capsule-from\": 999") && !text.contains("pill"), "{text}");
    assert!(text.contains("\"subheadline\": 12") && !text.contains("\"small\""), "{text}");
    let h = parse::parse_header(&text).unwrap();
    assert!(h.issues.is_empty(), "a version 2 file reads back without a word: {:?}", h.issues);
}

/// The problem banner counts problems only: a version 1 file that also has a real one says "1 problem" (the note is not
/// counted), as a warning, and the issue list carries both severities by name.
#[test]
fn the_problem_banner_does_not_count_the_v1_note() {
    let v1 = r##"{ "schema-version": 1, "name": "Old", "mode": "dark", "extends": "builtin:liquid-dark",
        "kit": { "text": "#102030", "acent": "#fff" } }"##;
    let r = rig(&[("old", v1.to_string())]);
    r.ed.open(&id("user:old")).unwrap();
    let state = r.ed.0.borrow().state_json();
    assert_eq!(state["banner-tone"], "warn", "{state}");
    assert!(state["banner"].as_str().unwrap().starts_with("This file has 1 problem."), "{state}");
    let issues = r.ed.0.borrow().issues_json();
    let mut severities: Vec<&str> = issues.as_array().unwrap().iter().filter_map(|i| i["severity"].as_str()).collect();
    severities.sort_unstable();
    assert_eq!(severities, ["info", "warning"], "{issues}");
    assert_eq!(state["can-save"], true);
    assert_eq!((Severity::Error.as_str(), Severity::Warning.as_str(), Severity::Info.as_str()), ("error", "warning", "info"));
}
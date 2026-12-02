//! Tests of the watcher: the pure debounce, the flush logic, and a real `notify` watcher on a temp folder.

use super::*;
use std::fs;

const T: &str = r##"{ "name": "T", "mode": "dark", "kit": { "accent": "#010203" } }"##;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn debounce_batches() {
    let t0 = Instant::now();
    let mut d = Debounce::new(QUIET, MAX_WAIT);
    assert_eq!(d.deadline(), None, "nothing pending");
    assert_eq!(d.take_due(t0), None);

    // events at 0, 50 and 120 ms: one batch, due 150 ms after the last (270 ms)
    d.push(t0, "a.json".into());
    d.push(t0 + ms(50), "b.json".into());
    d.push(t0 + ms(120), "a.json".into());
    assert_eq!(d.deadline(), Some(t0 + ms(270)));
    assert_eq!(d.take_due(t0 + ms(269)), None);
    let due = d.take_due(t0 + ms(270)).expect("due at 270 ms");
    assert_eq!(due.paths, [PathBuf::from("a.json"), PathBuf::from("b.json")], "one batch, no duplicates");
    assert!(!due.rescan);
    assert_eq!(d.deadline(), None, "reset after a batch");

    // a steady stream (an event every 100 ms) is flushed 1 s after the first
    let t1 = t0 + ms(10_000);
    let mut at = 0;
    while at <= 900 {
        d.push(t1 + ms(at), format!("f{at}.json").into());
        at += 100;
    }
    assert_eq!(d.deadline(), Some(t1 + ms(1000)), "last + 150 ms would be 1050 ms; the 1 s cap wins");
    assert_eq!(d.take_due(t1 + ms(999)), None);
    let due = d.take_due(t1 + ms(1000)).expect("flushed at the cap");
    assert_eq!(due.paths.len(), 10);

    // a rescan request alone is a batch
    d.push_rescan(t1 + ms(2000));
    assert_eq!(d.take_due(t1 + ms(2150)), Some(Due { paths: vec![], rescan: true }));
}

#[test]
fn flush_reads_changed_files_and_reports_removals() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("Ocean.json"), T).unwrap();
    fs::write(dir.join("big.json"), vec![b' '; (files::MAX_FILE_BYTES + 1) as usize]).unwrap();
    let mut known = HashSet::from(["gone".to_string()]);
    let due = Due {
        paths: vec![
            dir.join("Ocean.json"),
            dir.join("ocean.json"), // same file under another case: one outcome
            dir.join("big.json"),
            dir.join("gone.json"),
            dir.join("notes.txt"),
            dir.join("schema.json"),
        ],
        rescan: false,
    };
    let f = flush(dir, due, &mut known);
    let Some(UserFilesChange::Delta { upserts, removed }) = f.change else { panic!("expected a delta") };
    assert!(f.busy.is_empty());
    assert_eq!(removed, ["gone"]);
    let mut stems: Vec<(String, bool)> = upserts.iter().map(|u| (u.stem.to_lowercase(), u.content.is_ok())).collect();
    stems.sort();
    assert_eq!(stems, [("big".into(), false), ("ocean".into(), true)], "oversize is an Err file; txt and schema are ignored");
    assert!(known.contains("ocean") && known.contains("big") && !known.contains("gone"));
}

#[test]
fn flush_enforces_the_file_cap() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("extra.json"), T).unwrap();
    fs::write(tmp.path().join("kept.json"), T).unwrap();
    let mut known: HashSet<String> = (0..files::MAX_FILES - 1).map(|n| format!("t{n}")).collect();
    known.insert("kept".into());
    let due = Due { paths: vec![tmp.path().join("extra.json"), tmp.path().join("kept.json")], rescan: false };
    let f = flush(tmp.path(), due, &mut known);
    let Some(UserFilesChange::Delta { upserts, .. }) = f.change else { panic!("expected a delta") };
    assert_eq!(upserts.len(), 1, "a known file may change; a 65th is ignored");
    assert_eq!(upserts[0].stem, "kept");
}

#[test]
fn flush_rescan_replaces_everything() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("a.json"), T).unwrap();
    let mut known = HashSet::from(["stale".to_string()]);
    let f = flush(tmp.path(), Due { paths: vec![], rescan: true }, &mut known);
    let Some(UserFilesChange::Replace(files)) = f.change else { panic!("expected a replace") };
    assert_eq!(files.len(), 1);
    assert_eq!(known, HashSet::from(["a".to_string()]));
}

// ---- a real watcher ----

fn start(dir: &Path) -> (WatchGuard, mpsc::Receiver<UserFilesChange>) {
    let (tx, rx) = mpsc::channel();
    let guard = start_with_sink(dir, Box::new(move |c| drop(tx.send(c)))).unwrap();
    (guard, rx)
}

/// The next batch that satisfies `want`, within 5 s. Other batches (an editor's save makes several events) are skipped.
fn wait_for(rx: &mpsc::Receiver<UserFilesChange>, what: &str, want: impl Fn(&UserFilesChange) -> bool) -> Duration {
    let t = Instant::now();
    loop {
        let left = ms(5000).saturating_sub(t.elapsed());
        match rx.recv_timeout(left) {
            Ok(c) if want(&c) => return t.elapsed(),
            Ok(_) => {}
            Err(_) => panic!("no batch for `{what}` within 5 s"),
        }
    }
}

fn has_upsert(c: &UserFilesChange, stem: &str, text: Option<&str>) -> bool {
    matches!(c, UserFilesChange::Delta { upserts, .. }
        if upserts.iter().any(|u| u.stem.eq_ignore_ascii_case(stem) && text.is_none_or(|t| u.content.as_deref() == Ok(t))))
}

fn has_removed(c: &UserFilesChange, stem: &str) -> bool {
    matches!(c, UserFilesChange::Delta { removed, .. } if removed.iter().any(|r| r == stem))
}

#[test]
fn watch_real_fs() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("themes");
    let (guard, rx) = start(&dir);
    assert!(dir.join("schema.json").exists(), "the folder and the schema copy exist before watching");

    // a written file arrives
    fs::write(dir.join("ocean.json"), T).unwrap();
    let t = wait_for(&rx, "new file", |c| has_upsert(c, "ocean", Some(T)));
    eprintln!("watch_real_fs: new file delivered after {t:?}");
    assert!(t < ms(1500));

    // an edit arrives
    let edited = T.replace("#010203", "#445566");
    fs::write(dir.join("ocean.json"), &edited).unwrap();
    wait_for(&rx, "edit", |c| has_upsert(c, "ocean", Some(&edited)));

    // an editor's atomic save: write a temp file, then rename it over the target
    let saved = T.replace("#010203", "#778899");
    fs::write(dir.join("ocean.json.tmp"), &saved).unwrap();
    fs::rename(dir.join("ocean.json.tmp"), dir.join("ocean.json")).unwrap();
    wait_for(&rx, "atomic save", |c| has_upsert(c, "ocean", Some(&saved)));

    // a rename is a removal plus an upsert, in one batch
    fs::rename(dir.join("ocean.json"), dir.join("sea.json")).unwrap();
    wait_for(&rx, "rename", |c| matches!(c, UserFilesChange::Delta { upserts, removed }
        if removed.iter().any(|r| r == "ocean") && upserts.iter().any(|u| u.stem == "sea")));

    // a removal arrives
    fs::remove_file(dir.join("sea.json")).unwrap();
    wait_for(&rx, "removal", |c| has_removed(c, "sea"));

    // schema.json and non-json files make no batch
    fs::write(dir.join("schema.json"), "{}").unwrap();
    fs::write(dir.join("readme.txt"), "x").unwrap();
    assert!(rx.recv_timeout(ms(700)).is_err(), "schema.json and *.txt are ignored");

    drop(guard);
    fs::write(dir.join("after.json"), T).unwrap();
    assert!(rx.recv_timeout(ms(700)).is_err(), "no batches after the guard is dropped");
}

#[test]
fn a_burst_of_writes_is_one_batch() {
    let tmp = tempfile::tempdir().unwrap();
    let (_guard, rx) = start(tmp.path());
    for n in 0..5 {
        fs::write(tmp.path().join("burst.json"), T.replace("#010203", &format!("#0{n}0{n}0{n}"))).unwrap();
        std::thread::sleep(ms(20));
    }
    let first = rx.recv_timeout(ms(3000)).expect("a batch");
    assert!(has_upsert(&first, "burst", Some(&T.replace("#010203", "#040404"))), "the batch carries the last content");
    assert!(rx.recv_timeout(ms(500)).is_err(), "and there is no second one");
}

#[test]
fn half_written_file_then_completed() {
    let tmp = tempfile::tempdir().unwrap();
    let (_guard, rx) = start(tmp.path());
    let half = &T[..T.len() / 2];
    fs::write(tmp.path().join("half.json"), half).unwrap();
    wait_for(&rx, "half file", |c| has_upsert(c, "half", Some(half)));
    fs::write(tmp.path().join("half.json"), T).unwrap();
    wait_for(&rx, "completed file", |c| has_upsert(c, "half", Some(T)));
}

#[test]
fn files_present_before_start_are_reported_when_touched() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("early.json"), T).unwrap();
    let (_guard, rx) = start(tmp.path());
    assert!(rx.recv_timeout(ms(500)).is_err(), "starting reports nothing by itself (the store scanned already)");
    fs::write(tmp.path().join("early.json"), T.replace("#010203", "#0a0b0c")).unwrap();
    wait_for(&rx, "touched", |c| has_upsert(c, "early", None));
}

#[test]
fn deleting_the_folder_stops_the_worker() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("themes");
    let (mut guard, _rx) = start(&dir);
    fs::remove_dir_all(&dir).unwrap();
    let t = Instant::now();
    while !guard.thread.as_ref().is_some_and(JoinHandle::is_finished) {
        assert!(t.elapsed() < ms(5000), "the worker did not stop after the folder was deleted");
        std::thread::sleep(ms(20));
    }
    guard.thread.take().unwrap().join().unwrap();
}

#[test]
fn start_creates_a_missing_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("a").join("b");
    let (_g, _rx) = start(&dir);
    assert!(dir.is_dir());
}

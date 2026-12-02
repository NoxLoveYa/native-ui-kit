//! End to end: the real watcher delivers through `slint::invoke_from_event_loop` into a store that lives on the
//! event-loop thread (Slint's testing backend provides the loop). This is the WP2 manual check, headless:
//! drop a theme file in, edit it, break it, fix it, delete it, and time each step.
//!
//! One `#[test]` only: the testing backend can be installed once per process.

#![cfg(feature = "theme-watch")]

use nuk::theme::{NewFilePolicy, Persist, Rgba, ThemeEvent, ThemeId, ThemeStatus, ThemeStore, ThemeStoreConfig, UserDir};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// The spec's target: a saved edit shows within one second.
const TARGET: Duration = Duration::from_secs(1);

fn theme(accent: &str) -> String {
    format!(
        r##"{{
  "$schema": "./schema.json",
  "name": "Ocean",
  "mode": "dark",
  "extends": "liquid-dark",
  "kit": {{ "accent": "{accent}" }}
}}"##
    )
}

fn accent(hex: &str) -> Rgba {
    Rgba::parse(hex).unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    DropIn,
    Edit,
    Break,
    Recover,
    Delete,
    Done,
}

struct Run {
    step: Step,
    started: Instant,
    latencies: Vec<(Step, Duration)>,
    fallback_seen: bool,
    failure: Option<String>,
}

struct Scenario {
    store: ThemeStore,
    file: PathBuf,
    run: RefCell<Run>,
}

impl Scenario {
    /// pplied: the event is Applied (the tokens reached the windows), not just a list change.
    fn check(&self, applied: bool) {
        let step = self.run.borrow().step;
        let ocean = ThemeId::user("ocean");
        let selected = self.store.selected();
        let status = self.store.themes().into_iter().find(|t| t.id == ocean).map(|t| t.status);
        let kit_accent = self.store.kit().accent;
        let ok = match step {
            Step::DropIn => applied && selected == ocean && kit_accent == accent("#3aa0ff") && status == Some(ThemeStatus::Ok),
            Step::Edit => applied && selected == ocean && kit_accent == accent("#ff8800"),
            // half a file: the look stays, the status shows Broken
            Step::Break => selected == ocean && kit_accent == accent("#ff8800") && matches!(status, Some(ThemeStatus::Broken(_))),
            Step::Recover => applied && selected == ocean && kit_accent == accent("#00ff00") && status == Some(ThemeStatus::Ok),
            Step::Delete => {
                selected.as_str() == "builtin:liquid-dark"
                    && self.run.borrow().fallback_seen
                    && status.is_none()
                    && kit_accent == accent("#2ee6d6")
            }
            Step::Done => return,
        };
        if ok {
            self.advance();
        }
    }

    fn advance(&self) {
        let mut run = self.run.borrow_mut();
        let took = run.started.elapsed();
        let finished = run.step;
        run.latencies.push((finished, took));
        if took > TARGET {
            run.failure.get_or_insert(format!("{finished:?} took {took:?} (target {TARGET:?})"));
        }
        run.started = Instant::now();
        let next = match finished {
            Step::DropIn => {
                std::fs::write(&self.file, theme("#ff8800")).unwrap();
                Step::Edit
            }
            Step::Edit => {
                let full = theme("#00ff00");
                std::fs::write(&self.file, &full[..full.len() / 2]).unwrap();
                Step::Break
            }
            Step::Break => {
                std::fs::write(&self.file, theme("#00ff00")).unwrap();
                Step::Recover
            }
            Step::Recover => {
                run.fallback_seen = false;
                std::fs::remove_file(&self.file).unwrap();
                Step::Delete
            }
            Step::Delete | Step::Done => Step::Done,
        };
        run.step = next;
        if next == Step::Done {
            drop(run);
            slint::quit_event_loop().unwrap();
        }
    }

    fn fail(&self, why: String) {
        self.run.borrow_mut().failure.get_or_insert(why);
        self.run.borrow_mut().step = Step::Done;
        let _ = slint::quit_event_loop();
    }
}

#[test]
fn drop_edit_break_recover_delete() {
    i_slint_backend_testing::init_integration_test_with_system_time();

    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("themes");
    let cfg = ThemeStoreConfig::new("dev.nuk.tests")
        .user_dir(UserDir::Custom(dir.clone()))
        .persist(Persist::None)
        .new_file_policy(NewFilePolicy::Select);
    let store = ThemeStore::new(cfg).unwrap();
    let guard = store.watch().expect("watch starts");

    let scenario = Rc::new(Scenario {
        store: store.clone(),
        file: dir.join("ocean.json"),
        run: RefCell::new(Run {
            step: Step::DropIn,
            started: Instant::now(),
            latencies: Vec::new(),
            fallback_seen: false,
            failure: None,
        }),
    });

    let s = scenario.clone();
    store.on_changed(move |ev| {
        match ev {
            ThemeEvent::Fallback { wanted, used } => {
                if wanted.as_str() == "user:ocean" && used.as_str() == "builtin:liquid-dark" {
                    s.run.borrow_mut().fallback_seen = true;
                }
            }
            ThemeEvent::Applied { elapsed, .. } => {
                let mut run = s.run.borrow_mut();
                if run.step == Step::Break {
                    run.failure.get_or_insert("the theme was re-applied while its file was broken".into());
                }
                if *elapsed > Duration::from_millis(100) {
                    run.failure.get_or_insert(format!("apply took {elapsed:?}"));
                }
            }
            ThemeEvent::ListChanged => {}
        }
        s.check(matches!(ev, ThemeEvent::Applied { .. }));
    });

    // A watchdog: no step may take longer than STEP_TIMEOUT.
    let s = scenario.clone();
    let watchdog = slint::Timer::default();
    watchdog.start(slint::TimerMode::Repeated, Duration::from_millis(50), move || {
        let (step, waited) = {
            let r = s.run.borrow();
            (r.step, r.started.elapsed())
        };
        if step != Step::Done && waited > STEP_TIMEOUT {
            s.fail(format!("no change for {step:?} within {STEP_TIMEOUT:?}"));
        }
    });

    // Step 1: copy a theme file in (the watcher is already running).
    scenario.run.borrow_mut().started = Instant::now();
    std::fs::write(&scenario.file, theme("#3aa0ff")).unwrap();

    slint::run_event_loop().unwrap();
    drop(watchdog);

    let run = scenario.run.borrow();
    for (step, took) in &run.latencies {
        eprintln!("theme_watch: {step:?} applied {took:?} after the file change");
    }
    assert!(run.failure.is_none(), "{:?} (latencies: {:?})", run.failure, run.latencies);
    assert_eq!(run.latencies.len(), 5, "all five steps finished: {:?}", run.latencies);
    drop(run);

    // After the guard is gone nothing more arrives.
    drop(guard);
    std::fs::write(&scenario.file, theme("#123456")).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    slint::Timer::single_shot(Duration::from_millis(1), || slint::quit_event_loop().unwrap());
    slint::run_event_loop().unwrap();
    assert!(store.themes().iter().all(|t| t.id.as_str() != "user:ocean"), "a dropped guard delivers nothing");
}

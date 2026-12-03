//! The Typical screen page: Rust owns the signal chain (a `VecModel<ChainRow>` per window, moved with
//! `nuk::reorder::move_in`) and decides what floats over the page: the toast of the demo state, the "Moved ..." and
//! "Added ..." toasts, and the "Removed ..." toast with an Undo that puts the filter back.
//!
//! The toast itself is the Toast page's queue (`demo/toast.rs`, attached to every window), reached through its
//! `demo-cmd`. Its Undo only reports a `toast`/`undone` event, so the page watches the events for it while an undo is
//! pending (a timer that runs only then). Events: `moved:<from>><to>`, `added:<kind>`, `removed:<kind>`, `undone:<kind>`.
//! Commands: `demo-cmd typical rows | move <from> <to> | remove <index> | add <gate|limiter|gain> | collapse | expand |
//! toast | undo | settings | advanced`.

use crate::app::App;
use crate::ui::{ChainRow, DemoTypical, Gallery, GalleryWindow};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The chain the page starts with.
const START: [&str; 3] = ["denoise", "gate", "limiter"];

/// A filter of the given kind, or `None` for a kind the page does not know.
fn filter(kind: &str) -> Option<ChainRow> {
    let (title, value, option, on, open) = match kind {
        "denoise" => ("Noise suppression", 1.0, "rnnoise", true, true),
        "gate" => ("Noise gate", -26.0, "", true, false),
        "limiter" => ("Limiter", -1.5, "", false, false),
        "gain" => ("Gain", 9.9, "", true, true),
        _ => return None,
    };
    Some(ChainRow { id: kind.into(), title: title.into(), kind: kind.into(), on, open, value, option: option.into() })
}

fn initial() -> Vec<ChainRow> {
    START.iter().filter_map(|k| filter(k)).collect()
}

/// A removed filter waiting for its Undo.
struct Pending {
    model: Rc<VecModel<ChainRow>>,
    index: usize,
    row: ChainRow,
    /// The toast text the Undo belongs to, and how many `toast`/`undone` events it had when the toast was shown.
    text: String,
    seen: usize,
    /// Polls left before the undo is given up (the toast is gone after about 5 s).
    left: u32,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static POLL: Timer = Timer::default();
}

fn undone_count(app: &App, text: &str) -> usize {
    app.take_events(false).iter().filter(|e| e.page == "toast" && e.name == "undone" && e.value == text).count()
}

/// Watch for the Undo of the toast just shown (100 ms; stops itself).
fn watch(app: &Rc<App>) {
    let app = Rc::downgrade(app);
    POLL.with(|t| {
        t.start(TimerMode::Repeated, Duration::from_millis(100), move || {
            let Some(app) = app.upgrade() else { return };
            let done = PENDING.with(|p| {
                let mut slot = p.borrow_mut();
                let Some(pending) = slot.as_mut() else { return true };
                let now = undone_count(&app, &pending.text);
                if now > pending.seen {
                    let pending = slot.take().expect("checked above");
                    let at = pending.index.min(pending.model.row_count());
                    let kind = pending.row.kind.to_string();
                    pending.model.insert(at, pending.row);
                    app.demo_event("typical", "undone", &kind);
                    return true;
                }
                pending.seen = now; // events cleared by a script: count again
                pending.left = pending.left.saturating_sub(1);
                if pending.left == 0 {
                    slot.take();
                    return true;
                }
                false
            });
            if done {
                POLL.with(Timer::stop);
            }
        });
    });
}

/// The toast, through the Toast page's `demo-cmd` (its queue is attached to every window).
fn toast(app: &Rc<App>, args: &[&str]) {
    let _ = super::toast::command(app, args);
}

/// Wire the page's callbacks into one window; each window has its own chain.
pub(crate) fn wire(app: &Rc<App>, ui: &GalleryWindow) {
    let model = Rc::new(VecModel::from(initial()));
    let d = ui.global::<DemoTypical>();
    d.set_rows(ModelRc::from(model.clone()));

    d.on_moved({
        let (app, model) = (Rc::downgrade(app), model.clone());
        move |from, to| {
            let (Ok(f), Ok(t)) = (usize::try_from(from), usize::try_from(to)) else { return };
            let title = model.row_data(f).map(|r| r.title.to_string()).unwrap_or_default();
            nuk::reorder::move_in(&model, f, t);
            if let Some(app) = app.upgrade() {
                app.demo_event("typical", "moved", &format!("{from}>{to}"));
                toast(&app, &["show", &format!("Moved {title} to step {}", to + 1)]);
            }
        }
    });
    d.on_fold_all({
        let model = model.clone();
        move |fold| {
            for i in 0..model.row_count() {
                if let Some(mut r) = model.row_data(i) {
                    r.open = !fold;
                    model.set_row_data(i, r);
                }
            }
        }
    });
    d.on_add({
        let (app, model) = (Rc::downgrade(app), model.clone());
        move |kind| {
            let Some(app) = app.upgrade() else { return };
            let Some(row) = filter(&kind) else { return };
            if model.iter().any(|r| r.kind == row.kind) {
                toast(&app, &["show", &format!("{} is already in the chain", row.title)]);
                return;
            }
            let title = row.title.to_string();
            model.push(row);
            app.demo_event("typical", "added", &kind);
            toast(&app, &["show", &format!("Added {title} to the chain")]);
        }
    });
    d.on_remove({
        let (app, model) = (Rc::downgrade(app), model.clone());
        move |index| {
            let Some(app) = app.upgrade() else { return };
            let Ok(i) = usize::try_from(index) else { return };
            if i >= model.row_count() {
                return;
            }
            let row = model.remove(i);
            let text = format!("Removed {} from the chain", row.title);
            app.demo_event("typical", "removed", &row.kind);
            let seen = undone_count(&app, &text);
            PENDING.with(|p| *p.borrow_mut() = Some(Pending { model: model.clone(), index: i, row, text: text.clone(), seen, left: 100 }));
            toast(&app, &["show-undo", &text]);
            watch(&app);
        }
    });
    // Only the main window asks for the toast of a demo state (the compare window shows the same one).
    if !ui.global::<Gallery>().get_fixed_theme() {
        let app = Rc::downgrade(app);
        d.on_request(move |state| {
            let Some(app) = app.upgrade() else { return };
            match state.as_str() {
                "default" => toast(&app, &["show-undo", "Removed Compressor from the chain"]),
                _ => toast(&app, &["dismiss"]),
            }
        });
    }
}

fn rows(ui: &GalleryWindow) -> Value {
    let rows: Vec<Value> = ui
        .global::<DemoTypical>()
        .get_rows()
        .iter()
        .map(|r| json!({ "kind": r.kind, "title": r.title, "on": r.on, "open": r.open, "value": r.value, "option": r.option }))
        .collect();
    json!({ "rows": rows })
}

/// `demo-cmd typical ...`, see the module comment.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoTypical>();
    let usage = || "typical: demo-cmd typical rows | move <from> <to> | remove <index> | add <gate|limiter|gain> | collapse | expand | toast | undo | settings | advanced".to_string();
    let page = |cmd: &str| {
        d.set_cmd(cmd.into());
        d.set_seq(d.get_seq() + 1);
    };
    match args {
        ["rows"] => Ok(rows(&ui)),
        ["move", from, to] => {
            let (f, t): (i32, i32) = (from.parse().map_err(|_| usage())?, to.parse().map_err(|_| usage())?);
            d.invoke_moved(f, t);
            Ok(rows(&ui))
        }
        ["remove", i] => {
            d.invoke_remove(i.parse().map_err(|_| usage())?);
            Ok(rows(&ui))
        }
        ["add", kind] if filter(kind).is_some() => {
            d.invoke_add((*kind).into());
            Ok(rows(&ui))
        }
        ["collapse"] | ["expand"] => {
            d.invoke_fold_all(args[0] == "collapse");
            Ok(rows(&ui))
        }
        ["toast"] => {
            d.invoke_request("default".into());
            Ok(json!({ "ran": "toast" }))
        }
        ["undo"] => super::toast::command(app, &["undo"]),
        ["settings"] | ["advanced"] => {
            page(args[0]);
            Ok(json!({ "ran": args[0] }))
        }
        _ => Err(usage()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_chain_is_three_known_filters() {
        let rows = initial();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].kind, "denoise");
        assert!(rows[0].open && rows[0].on);
        assert!(!rows[2].on, "the limiter starts bypassed");
    }

    #[test]
    fn unknown_kinds_are_refused() {
        assert!(filter("gate").is_some());
        assert!(filter("nope").is_none());
    }
}

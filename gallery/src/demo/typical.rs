//! The Typical screen page: Rust owns the signal chain (a `VecModel<ChainRow>` per window, moved with
//! `nuk::reorder::move_in`) and decides what floats over the page: the toast of the demo state, the "Moved ..." and
//! "Added ..." toasts, and the "Removed ..." toast with an Undo that puts the filter back.
//!
//! The toast itself is the Toast page's queue (`demo/toast.rs`, attached to every window): plain toasts go through its
//! `demo-cmd`, the "Removed ..." toast through `toast::show_with_undo`, whose closure puts the filter back.
//! Events: `moved:<from>><to>`, `added:<kind>`, `removed:<kind>`, `undone:<kind>`.
//! Commands: `demo-cmd typical rows | move <from> <to> | remove <index> | add <gate|limiter|gain> | collapse | expand |
//! toast | undo | pane <chain|devices|log|settings>`.

use crate::app::App;
use crate::ui::{ChainRow, DemoTypical, Gallery, GalleryWindow};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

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
            // The Undo puts the row back at its place (or at the end, if the chain got shorter).
            let (model, weak) = (model.clone(), Rc::downgrade(&app));
            super::toast::show_with_undo(&app, &text, move || {
                let kind = row.kind.to_string();
                model.insert(i.min(model.row_count()), row);
                if let Some(app) = weak.upgrade() {
                    app.demo_event("typical", "undone", &kind);
                }
            });
            app.demo_event("toast", "shown", &text);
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
    let usage = || "typical: demo-cmd typical rows | move <from> <to> | remove <index> | add <gate|limiter|gain> | collapse | expand | toast | undo | pane <chain|devices|log|settings>".to_string();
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
        ["pane", id @ ("chain" | "devices" | "log" | "settings")] => {
            page(id);
            Ok(json!({ "pane": id }))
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

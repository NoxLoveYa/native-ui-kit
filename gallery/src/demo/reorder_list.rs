//! The ReorderList page: Rust owns the rows' model and moves it with `nuk::reorder::move_in` when the list reports
//! `moved`. The page logs `moved:<from>><to>` events. Commands: `demo-cmd reorder-list move <from> <to>` (as if the row had
//! been dropped there), `reset`, `rows` (the current order).

use crate::app::App;
use crate::ui::{DemoReorderList, GalleryWindow};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;

const ROWS: [&str; 5] = ["Denoise", "Gate", "Compressor", "Equalizer", "Limiter"];

fn initial() -> Vec<SharedString> {
    ROWS.iter().map(|s| SharedString::from(*s)).collect()
}

/// Moves a row of the model the list reports on; an index that does not fit is ignored.
fn apply(model: &VecModel<SharedString>, from: i32, to: i32) {
    if let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) {
        nuk::reorder::move_in(model, from, to);
    }
}

/// Every window gets its own model (the compare window is a second gallery window with its own state).
pub(crate) fn wire(_app: &Rc<App>, ui: &GalleryWindow) {
    let model = Rc::new(VecModel::from(initial()));
    let d = ui.global::<DemoReorderList>();
    d.set_rows(ModelRc::from(model.clone()));
    d.on_moved(move |from, to| apply(&model, from, to));
}

fn names(ui: &GalleryWindow) -> Result<Vec<String>, String> {
    Ok(ui.global::<DemoReorderList>().get_rows().iter().map(|s| s.to_string()).collect())
}

/// `demo-cmd reorder-list move <from> <to> | reset | rows`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoReorderList>();
    let usage = || "reorder-list: demo-cmd reorder-list move <from> <to> | reset | rows".to_string();
    match args {
        ["rows"] => Ok(json!({ "rows": names(&ui)? })),
        ["reset"] => {
            let rows = d.get_rows();
            let model = rows.as_any().downcast_ref::<VecModel<SharedString>>().ok_or("the rows are not a VecModel")?;
            model.set_vec(initial());
            Ok(json!({ "rows": names(&ui)? }))
        }
        ["move", from, to] => {
            let (from, to): (i32, i32) = (from.parse().map_err(|_| usage())?, to.parse().map_err(|_| usage())?);
            let rows = d.get_rows();
            let model = rows.as_any().downcast_ref::<VecModel<SharedString>>().ok_or("the rows are not a VecModel")?;
            apply(model, from, to);
            app.demo_event("reorder-list", "moved", &format!("{from}>{to}"));
            Ok(json!({ "rows": names(&ui)? }))
        }
        _ => Err(usage()),
    }
}

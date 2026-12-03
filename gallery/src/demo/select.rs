//! The Select page: `selected` / `opened` / `closed` events of the live selects (`std`, `long`, `empty`);
//! `demo-cmd select pick <std|long> <value>` picks an option of one from code.

use crate::app::App;
use crate::ui::{DemoSelect, GalleryWindow, SelectOption};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

/// The 40 options of the long select, in every window.
pub(crate) fn wire(_app: &Rc<App>, ui: &GalleryWindow) {
    let options: Vec<SelectOption> = (1..=40)
        .map(|i| SelectOption {
            value: format!("item-{i}").into(),
            label: format!("Item {i}").into(),
            disabled: i % 13 == 0,
            reason: if i % 13 == 0 { "Not in this build".into() } else { "".into() },
        })
        .collect();
    ui.global::<DemoSelect>().set_long_options(ModelRc::new(VecModel::from(options)));
}

/// `demo-cmd select pick <std|long> <value>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["pick", which @ ("std" | "long"), value] => {
            let ui = app.main_window().ok_or("no main window")?;
            let d = ui.global::<DemoSelect>();
            d.set_pick_which((*which).into());
            d.set_pick_value((*value).into());
            d.set_pick_seq(d.get_pick_seq() + 1);
            Ok(json!({ "pick": value, "select": which }))
        }
        _ => Err("select: demo-cmd select pick <std|long> <value>".into()),
    }
}

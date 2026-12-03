//! The ColorField page: the two live fields' `edited` / `committed` / `opened` / `closed` events; `demo-cmd color-field
//! set <hex>` and `set-alpha <hex>` type a hex into a field and press Enter; `value` answers both values.
//!
//! `nuk::color_glue!` is called here, on the gallery window, so that `KitColorText` (exported by `gallery.slint`) parses
//! typed hex in every window; `wire` calls `wire_color()` for each one (the main window and the compare window).

use crate::app::App;
use crate::ui::{DemoColorField, GalleryWindow, KitColorParse, KitColorText};
use nuk::color::ColorTarget;
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

nuk::color_glue!(GalleryWindow);

/// `KitColorText.parse` of this window gets `nuk::color::parse_hex`.
pub(crate) fn wire(_app: &Rc<App>, ui: &GalleryWindow) {
    ui.wire_color();
}

/// `demo-cmd color-field set <hex> | set-alpha <hex> | value`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    let ui = app.main_window().ok_or("no main window")?;
    let d = ui.global::<DemoColorField>();
    match args {
        [which @ ("set" | "set-alpha"), hex] => {
            d.set_set_which(if *which == "set" { "plain" } else { "alpha" }.into());
            d.set_set_value((*hex).into());
            d.set_set_seq(d.get_set_seq() + 1);
            Ok(json!({ "field": d.get_set_which().as_str(), "hex": hex }))
        }
        ["value"] => Ok(json!({ "plain": d.get_plain_hex().as_str(), "alpha": d.get_alpha_hex().as_str() })),
        _ => Err("color-field: demo-cmd color-field set <hex> | set-alpha <hex> | value".into()),
    }
}

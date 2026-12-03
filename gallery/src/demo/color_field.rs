//! The ColorField page. STUB (Phase 4 WP1): WP2 fills it. `wire` calls `ui.wire_color()` for each window (`nuk::color_glue!`
//! on the gallery window, in `app.rs`'s generated module); `command` answers `demo-cmd color-field set <hex>`.

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::Value;
use std::rc::Rc;

/// Nothing yet.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// Not built yet.
pub(crate) fn command(_app: &Rc<App>, _args: &[&str]) -> Result<Value, String> {
    Err("color-field: not built yet (Phase 4 WP2)".into())
}

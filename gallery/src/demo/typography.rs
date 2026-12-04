//! The Type page: the HIG text ramp in JetBrains Mono, with the weights and the system text size. Demo state: `default`.
//! `demo-cmd type scale <percent>` sets the system text size the way Windows' "Text size" does (100 to 225; content text scales
//! up to 200 %, chrome text never) and answers with the factor the render form got.

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::{Value, json};
use std::rc::Rc;

/// Nothing to wire: the page has no callbacks.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// `demo-cmd type scale <percent>`.
pub(crate) fn command(app: &Rc<App>, args: &[&str]) -> Result<Value, String> {
    match args {
        ["scale", percent] => {
            let percent: u16 = percent.parse().map_err(|_| format!("type scale: '{percent}' is not a percentage"))?;
            if !(100..=225).contains(&percent) {
                return Err("type scale: 100 to 225".into());
            }
            let store = app.store();
            let mut overrides = store.system_overrides();
            overrides.text_scale_percent = percent;
            store.set_system_overrides(overrides);
            Ok(json!({ "text_scale_percent": percent, "font_scale": store.resolved().slint.font.scale }))
        }
        _ => Err("type: demo-cmd type scale <100..225>".into()),
    }
}

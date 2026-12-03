//! The theme editor page. STUB (Phase 4 WP1): WP4 fills it. `wire` attaches the editor to each window; `command` answers
//! `demo-cmd theme-editor <open|dup|set|live|reset|undo|redo|save|revert|rename|delete|use|preview|tab|level|state|contrast|
//! file|bench> ...` (phase-4-themes-editor.md 10.3).

use crate::app::App;
use crate::ui::GalleryWindow;
use serde_json::Value;
use std::rc::Rc;

/// Nothing yet.
pub(crate) fn wire(_app: &Rc<App>, _ui: &GalleryWindow) {}

/// Not built yet.
pub(crate) fn command(_app: &Rc<App>, _args: &[&str]) -> Result<Value, String> {
    Err("theme-editor: not built yet (Phase 4 WP4)".into())
}

//! TE1 to TE10: the theme editor (phase-4-themes-editor.md section 10.2). STUB (Phase 4 WP1): WP4 fills it.

use super::{Check, Entry};

pub fn checks() -> Vec<Entry> {
    vec![("TE1", "ThemeEditor", skip)]
}

fn skip() -> Check {
    Err("SKIP: phase 4 WP4".into())
}

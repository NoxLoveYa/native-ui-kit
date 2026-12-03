//! CF1 to CF8: the ColorField (phase-4-themes-editor.md section 10.2). STUB (Phase 4 WP1): WP2 fills it.

use super::{Check, Entry};

pub fn checks() -> Vec<Entry> {
    vec![("CF1", "ColorField", skip)]
}

fn skip() -> Check {
    Err("SKIP: phase 4 WP2".into())
}

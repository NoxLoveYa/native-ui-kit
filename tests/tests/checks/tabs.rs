//! STUB (WP5): the checks of TA. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP5 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("TA", "TA: not built yet (WP5)", || Err("SKIP: WP5".into()))]
}
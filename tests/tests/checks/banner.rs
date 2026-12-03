//! STUB (WP4): the checks of BA. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP4 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("BA", "BA: not built yet (WP4)", || Err("SKIP: WP4".into()))]
}
//! STUB (WP4): the checks of CA. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP4 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("CA", "CA: not built yet (WP4)", || Err("SKIP: WP4".into()))]
}
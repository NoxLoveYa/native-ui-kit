//! STUB (WP2): the checks of SW TR. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP2 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("SW", "SW TR: not built yet (WP2)", || Err("SKIP: WP2".into()))]
}
//! STUB (WP2): the checks of ME. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP2 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("ME", "ME: not built yet (WP2)", || Err("SKIP: WP2".into()))]
}
//! STUB (WP3): the checks of DI. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP3 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("DI", "DI: not built yet (WP3)", || Err("SKIP: WP3".into()))]
}
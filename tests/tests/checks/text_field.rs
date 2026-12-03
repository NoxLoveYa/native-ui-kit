//! STUB (WP2): the checks of TF. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP2 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("TF", "TF: not built yet (WP2)", || Err("SKIP: WP2".into()))]
}
//! STUB (WP5): the checks of RL. Replace this file; keep `checks()`.

use super::Entry;

/// Prints `SKIP` until WP5 builds the family.
pub fn checks() -> Vec<Entry> {
    vec![("RL", "RL: not built yet (WP5)", || Err("SKIP: WP5".into()))]
}
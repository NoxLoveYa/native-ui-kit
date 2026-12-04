//! The families that WP1 of the HIG redesign only stubs: `ST0` proves they compile and can be placed; each family's own
//! check ids print `SKIP` until its wave-2 package builds it (and replaces this entry).

use super::{Check, Entry, ensure};
use nuk_tests::ui::StubsProbe;
use slint::{ComponentHandle, Model};

pub fn checks() -> Vec<Entry> {
    vec![
        ("ST0", "the stubbed families (Sidebar, Checkbox, RadioGroup, SearchField, Sheet) compile and instantiate", st0_instantiate),
    ]
}

fn st0_instantiate() -> Check {
    let ui = StubsProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    ensure(ui.get_items().row_count() == 0, || "the probe has no items".into())
}


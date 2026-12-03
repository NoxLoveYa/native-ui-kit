//! `nuk::color_glue!` on the color-field probe window: `ColorFieldProbe::wire_color()` (the trait `nuk::color::ColorTarget`)
//! connects `KitColorText.parse` to `nuk::color::parse_hex`. The checks CF2 and CF3 use the window with and without it.

use crate::ui::{ColorFieldProbe, KitColorParse, KitColorText};

nuk::color_glue!(ColorFieldProbe);

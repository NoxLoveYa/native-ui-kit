//! The look of the kit without a window, for what an app draws itself: colours, sizes, weights, motion, the font and
//! the icons. Written from the `.slint` files at build time, with their names. What depends on the size of the window is
//! not here. [`system_dark`](crate::system_dark) says which colours to take.

/// Red, green, blue and alpha, not premultiplied.
pub type Colour = [u8; 4];

/// The file of the font, [`FONT_FAMILY`]: one variable font for every weight.
pub const FONT: &[u8] = include_bytes!("../ui/fonts/HankenGrotesk.ttf");

include!(concat!(env!("OUT_DIR"), "/look.rs"));

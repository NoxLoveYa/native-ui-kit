//! Pure geometry of the maximize-button hit test (unit-tested; no Win32 here).
//!
//! The `TitleBar` of `title-bar.slint` puts three caption buttons, each `caption_button_w` wide and
//! `titlebar_h` high, flush at the top-right in the order minimize, maximize, close. So the maximize button
//! is the second one from the right.

/// Width in logical px of the in-client resize band (`resize-border-width: 6px` in the window pattern).
pub(crate) const RESIZE_BAND: f32 = 6.0;

/// Where the maximize button is, and what is around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geometry {
    /// Client width in physical px.
    pub client_w: i32,
    /// `Theme.t.size.caption-button` in logical px.
    pub caption_button_w: f32,
    /// `Theme.t.size.titlebar` in logical px.
    pub titlebar_h: f32,
    /// `GetDpiForWindow / 96`.
    pub scale: f32,
    pub maximized: bool,
    /// `ChromeOptions::maximizable`.
    pub maximizable: bool,
}

/// Is the client-area point (physical px) over the maximize button?
///
/// The rectangle is `x in [W - 2*cw, W - cw)`, `y in [0, th)`. While not maximized the top resize band
/// (6 px x scale) is excluded, so the top edge keeps resizing. Never true when the window is not maximizable.
pub(crate) fn is_max_button(x: i32, y: i32, g: &Geometry) -> bool {
    if !g.maximizable {
        return false;
    }
    let cw = (g.caption_button_w * g.scale).round() as i32;
    let th = (g.titlebar_h * g.scale).round() as i32;
    let band = if g.maximized { 0 } else { (RESIZE_BAND * g.scale).round() as i32 };
    x >= g.client_w - 2 * cw && x < g.client_w - cw && y >= band && y < th
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometry(scale: f32, maximized: bool, maximizable: bool) -> Geometry {
        Geometry { client_w: (800.0 * scale) as i32, caption_button_w: 46.0, titlebar_h: 44.0, scale, maximized, maximizable }
    }

    #[test]
    fn hit_test_max_button() {
        for scale in [1.0_f32, 1.5, 2.0] {
            let g = geometry(scale, false, true);
            let (w, cw, th, band) = (g.client_w, (46.0 * scale).round() as i32, (44.0 * scale).round() as i32, (6.0 * scale).round() as i32);
            let y_mid = (band + th) / 2;
            // Inside: first and last pixel column, the first row below the resize band and the last row.
            assert!(is_max_button(w - 2 * cw, y_mid, &g), "left edge at {scale}");
            assert!(is_max_button(w - cw - 1, y_mid, &g), "right edge at {scale}");
            assert!(is_max_button(w - cw - cw / 2, band, &g), "first row below the band at {scale}");
            assert!(is_max_button(w - cw - cw / 2, th - 1, &g), "last row at {scale}");
            // Outside: the minimize and close buttons, below the title bar, and the resize band.
            assert!(!is_max_button(w - 2 * cw - 1, y_mid, &g), "minimize button at {scale}");
            assert!(!is_max_button(w - cw, y_mid, &g), "close button at {scale}");
            assert!(!is_max_button(w - 1, y_mid, &g), "right edge of the window at {scale}");
            assert!(!is_max_button(w - cw - cw / 2, th, &g), "below the title bar at {scale}");
            assert!(!is_max_button(w - cw - cw / 2, band - 1, &g), "resize band at {scale}");
            assert!(!is_max_button(w - cw - cw / 2, 0, &g), "top edge at {scale}");
            assert!(!is_max_button(w - cw - cw / 2, -1, &g), "above the client area at {scale}");
            assert!(!is_max_button(10, y_mid, &g), "far left at {scale}");

            // Maximized: the resize band no longer applies, the top row counts.
            let m = geometry(scale, true, true);
            assert!(is_max_button(m.client_w - cw - cw / 2, 0, &m), "top row while maximized at {scale}");
            assert!(!is_max_button(m.client_w - cw - cw / 2, th, &m), "below the title bar while maximized at {scale}");

            // Not maximizable: never.
            let n = geometry(scale, false, false);
            assert!(!is_max_button(w - cw - cw / 2, y_mid, &n), "not maximizable at {scale}");
            let nm = geometry(scale, true, false);
            assert!(!is_max_button(nm.client_w - cw - cw / 2, y_mid, &nm), "not maximizable, maximized at {scale}");
        }
    }

    #[test]
    fn follows_the_metrics() {
        // Other caption metrics move the rectangle (the theme can change size.caption-button).
        let g = Geometry { client_w: 500, caption_button_w: 40.0, titlebar_h: 36.0, scale: 1.0, maximized: true, maximizable: true };
        assert!(is_max_button(500 - 80, 0, &g));
        assert!(is_max_button(500 - 41, 35, &g));
        assert!(!is_max_button(500 - 40, 10, &g));
        assert!(!is_max_button(500 - 81, 10, &g));
        assert!(!is_max_button(500 - 41, 36, &g));
    }
}

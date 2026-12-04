//! SX1: the scroll edge (HIG redesign): visible only while the content is scrolled; a band `glass.scroll-edge` tall, or a 1 px
//! line when that is 0.
//!
//! (The spec calls this check SE1; that id is Select's, so it is SX1.)

use super::{Check, Entry, ensure, settle};
use nuk_tests::ui::ScrollProbe;
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![("SX1", "ScrollEdge: shown only while scrolled and `edge-top` is on; 24 px, or a 1 px line at scroll-edge 0", sx1_edge)]
}

fn probe(store: &nuk::theme::ThemeStore) -> Result<ScrollProbe, String> {
    let ui = ScrollProbe::new().map_err(|e| e.to_string())?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

fn sx1_edge() -> Check {
    let store = crate::store()?;
    let ui = probe(&store)?;
    ensure(!ui.get_shown() && ui.get_scrolled() == 0.0, || format!("at the top: shown {}, scrolled {}", ui.get_shown(), ui.get_scrolled()))?;
    ensure(ui.get_edge_height() == 24.0, || format!("the fade is {} px, expected glass.scroll-edge = 24", ui.get_edge_height()))?;
    ui.invoke_scroll_by(40.0);
    settle();
    ensure(ui.get_shown() && ui.get_scrolled() == 40.0, || format!("after a scroll: shown {}, scrolled {}", ui.get_shown(), ui.get_scrolled()))?;
    ui.invoke_scroll_by(-40.0);
    settle();
    ensure(!ui.get_shown(), || "back at the top the edge is still shown".into())?;

    // `edge-top: false`: never.
    ui.set_edge(false);
    ui.invoke_scroll_by(60.0);
    settle();
    ensure(!ui.get_shown(), || "edge-top is off but the edge shows".into())?;

    // A theme with `glass.scroll-edge: 0` gets the hard line.
    let id = store.add_theme_json("flat-edge", r#"{ "name": "Flat edge", "mode": "dark", "kit": { "glass": { "scroll-edge": 0 } } }"#);
    store.select(&id).map_err(|e| e.to_string())?;
    settle();
    ensure(ui.get_edge_height() == 1.0, || format!("scroll-edge 0: the line is {} px", ui.get_edge_height()))?;

    // Acrylic has no stable colour to fade from: the hard line, whatever the theme says.
    let acrylic = store.add_theme_json("acrylic-edge", r#"{ "name": "Acrylic edge", "mode": "dark", "kit": { "window-backdrop": "acrylic" } }"#);
    store.select(&acrylic).map_err(|e| e.to_string())?;
    settle();
    ensure(ui.get_edge_height() == 1.0, || format!("Acrylic: the line is {} px", ui.get_edge_height()))
}

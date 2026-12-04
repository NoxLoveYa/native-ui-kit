//! MO1: the kit's `spatial` easing follows `motion.spring` (spike S2 of the HIG redesign: an `easing` property and a conditional
//! between two easings compile, and drive a real animation).

use super::{Check, Entry, advance, ensure, settle};
use nuk::theme::ThemeStore;
use nuk_tests::ui::MotionProbe;
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![("MO1", "Motion.spatial: overshoot with motion.spring, none without; ends on the target either way", mo1_spatial)]
}

/// The x of the probe's box every 10 ms of a 200 ms move from 0 to 100 px, under a theme with `motion.spring` = `spring`.
fn samples(spring: bool) -> Result<Vec<f32>, String> {
    let store: ThemeStore = crate::store()?;
    let id = store.add_theme_json(
        "motion",
        &format!(r#"{{ "name": "Motion", "mode": "dark", "kit": {{ "motion": {{ "spring": {spring}, "normal": 200 }} }} }}"#),
    );
    let ui = MotionProbe::new().map_err(|e| e.to_string())?;
    store.attach(&ui).map_err(|e| e.to_string())?;
    store.select(&id).map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    ensure(ui.get_box_x() == 0.0, || format!("the box starts at {}", ui.get_box_x()))?;
    ui.set_go(true);
    settle();
    let mut xs = Vec::new();
    for _ in 0..24 {
        advance(10);
        xs.push(ui.get_box_x());
    }
    Ok(xs)
}

/// MO1: with the spring the box overshoots the target (the curve peaks at about 5 %) and settles on it; without it the box
/// never passes the target. Both arrive exactly.
fn mo1_spatial() -> Check {
    let spring = samples(true)?;
    let flat = samples(false)?;
    let top = |xs: &[f32]| xs.iter().copied().fold(f32::MIN, f32::max);
    ensure(top(&spring) > 101.0, || format!("the spring does not overshoot: peak {} of {spring:?}", top(&spring)))?;
    ensure(top(&spring) < 112.0, || format!("the spring overshoots too much: peak {}", top(&spring)))?;
    ensure(top(&flat) <= 100.001, || format!("the standard curve overshoots: peak {} of {flat:?}", top(&flat)))?;
    ensure(flat.windows(2).all(|w| w[1] >= w[0] - 0.001), || format!("the standard curve is not monotone: {flat:?}"))?;
    ensure(*spring.last().unwrap() == 100.0 && *flat.last().unwrap() == 100.0, || {
        format!("the box does not end on the target: {} and {}", spring.last().unwrap(), flat.last().unwrap())
    })
}

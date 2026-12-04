//! ME1 to ME5: Meter, MeterScale and ProgressBar. SP1: Spinner.

use super::{Check, Entry, advance, color, ensure, find, settle};
use i_slint_backend_testing as testing;
use nuk_tests::ui::{MeterProbe, SpinnerProbe};
use slint::ComponentHandle;

pub fn checks() -> Vec<Entry> {
    vec![
        ("ME1", "role progress-indicator, value text, 0..1; the peak marker takes its zone's colour", me1_meter),
        ("ME2", "ProgressBar: percentage value; none while indeterminate", me2_progress),
        ("ME3", "the indeterminate segment slides and comes back", me3_sweep),
        ("ME4", "the tick row is not an accessible node", me4_scale),
        ("ME5", "a progress bar is a 6 px track", me5_bar_height),
        ("SP1", "a spinner steps its head while it runs and holds no animation when stopped or hidden; progress-indicator without a value", sp1_spinner),
        ("SP2", "the spinner and the banner's busy mark are driven by a 100 ms timer, not by the animation clock (no redraw at the display's rate)", sp2_no_animation_clock),
    ]
}

/// SP2: nothing of the Spinner (the `SpinnerTicks` component) and nothing of banner.slint reads `animation-tick()`: a read of it keeps
/// the window redrawing every frame while the element is shown (the indeterminate bar's `Sweep` still does, by design). The slint files
/// are read as text: the property a clock read would feed is not observable from the test backend.
fn sp2_no_animation_clock() -> Check {
    let meter = include_str!("../../../crates/nuk/ui/meter.slint");
    let banner = include_str!("../../../crates/nuk/ui/banner.slint");
    let ticks = meter.split("component SpinnerTicks").nth(1).and_then(|s| s.split("export component Spinner").next()).ok_or("meter.slint has no SpinnerTicks")?;
    let spinner = meter.split("export component Spinner inherits").nth(1).and_then(|s| s.split("export component ProgressBar").next()).ok_or("meter.slint has no Spinner")?;
    ensure(!ticks.contains("animation-tick") && !spinner.contains("animation-tick"), || "the Spinner reads animation-tick()".into())?;
    ensure(ticks.contains("Timer {") && ticks.contains("interval: 100ms") && ticks.contains("running: root.turning"), || "the Spinner has no 100 ms timer that runs only while it turns".into())?;
    ensure(!banner.contains("animation-tick"), || "banner.slint reads animation-tick()".into())?;
    ensure(banner.contains("interval: 100ms") && banner.contains("running: root.turning"), || "the Banner has no 100 ms timer that runs only while its busy mark turns".into())
}

/// ME5: the bar is 6 px high (the capacity track of the Meter), determinate or not.
fn me5_bar_height() -> Check {
    let ui = probe()?;
    for name in ["Download", "Working"] {
        let bar = find(&ui, name).ok_or_else(|| format!("no progress bar named {name}"))?;
        ensure(bar.size().height == 6.0, || format!("{name} is {} px high", bar.size().height))?;
    }
    Ok(())
}

/// SP1: a running spinner steps its head one tick every 100 ms (eight steps a revolution); `running: false` leaves a still frame whose
/// head never moves; stopping it stops the head; it has the role and the name of a progress indicator and no value.
fn sp1_spinner() -> Check {
    let ui = SpinnerProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    let spinner = find(&ui, "Loading").ok_or("no spinner named Loading")?;
    ensure(spinner.accessible_role() == Some(testing::AccessibleRole::ProgressIndicator), || format!("role {:?}", spinner.accessible_role()))?;
    let v = spinner.accessible_value();
    ensure(v.is_none() || v.as_deref() == Some(""), || format!("a spinner has a value: {v:?}"))?;
    ensure(ui.get_turning_size() == 16.0, || format!("the default size is {}", ui.get_turning_size()))?;

    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..16 {
        advance(50);
        seen.insert(ui.get_head());
        ensure(ui.get_still_head() == 0, || format!("a stopped spinner turned: head {}", ui.get_still_head()))?;
    }
    ensure(seen.len() >= 7, || format!("the head visited only {seen:?} in 800 ms"))?;

    // stopped: the head holds
    ui.set_running(false);
    settle();
    let held = ui.get_head();
    advance(300);
    ensure(ui.get_head() == held && held == 0, || format!("a stopped spinner moved: {held} -> {}", ui.get_head()))?;
    // and starts again
    ui.set_running(true);
    let mut moved = std::collections::BTreeSet::new();
    for _ in 0..8 {
        advance(50);
        moved.insert(ui.get_head());
    }
    ensure(moved.len() >= 3, || format!("a spinner did not start again: the head stayed in {moved:?}"))?;
    // hidden by its own `visible`: no timer, the head holds at the top; shown again, it turns
    ui.set_hidden(true);
    settle();
    advance(300);
    ensure(ui.get_head() == 0, || format!("a hidden spinner kept turning: head {}", ui.get_head()))?;
    advance(500);
    ensure(ui.get_head() == 0, || format!("a hidden spinner kept turning: head {}", ui.get_head()))?;
    ui.set_hidden(false);
    let mut again = std::collections::BTreeSet::new();
    for _ in 0..8 {
        advance(50);
        again.insert(ui.get_head());
    }
    ensure(again.len() >= 3, || format!("a spinner shown again did not turn: the head stayed in {again:?}"))?;
    // a spinner under an `if` is gone with it (no element, so nothing to animate)
    ensure(find(&ui, "Conditional").is_some(), || "no conditional spinner".into())?;
    ui.set_shown(false);
    settle();
    ensure(find(&ui, "Conditional").is_none(), || "the spinner stayed after its `if` went false".into())
}

fn probe() -> Result<MeterProbe, String> {
    let ui = MeterProbe::new().map_err(|e| e.to_string())?;
    ui.show().map_err(|e| e.to_string())?;
    settle();
    Ok(ui)
}

/// ME1.
fn me1_meter() -> Check {
    let ui = probe()?;
    let m = find(&ui, "In").ok_or("no meter named In")?;
    ensure(m.accessible_role() == Some(testing::AccessibleRole::ProgressIndicator), || format!("role {:?}", m.accessible_role()))?;
    ensure(m.accessible_value().as_deref() == Some("-12 dB"), || format!("value {:?}", m.accessible_value()))?;
    ensure(m.accessible_value_minimum() == Some(0.0) && m.accessible_value_maximum() == Some(1.0), || "min/max".into())?;
    ensure(m.accessible_live_region().is_none() || m.accessible_live_region() == Some(testing::AccessibleLiveness::Off), || {
        format!("a 30 Hz meter must not be a live region: {:?}", m.accessible_live_region())
    })?;
    ensure(ui.get_peak_normal() == color(0x2ee6d6ff), || format!("normal peak {:?}", ui.get_peak_normal()))?;
    ensure(ui.get_peak_warn() == color(0xffb84dff), || format!("warn peak {:?}", ui.get_peak_warn()))?;
    ensure(ui.get_peak_danger() == color(0xff5c6cff), || format!("danger peak {:?}", ui.get_peak_danger()))?;
    ensure(ui.get_peak_custom() == color(0x123456ff), || format!("a custom danger colour: {:?}", ui.get_peak_custom()))?;
    // no value text given: the fraction as a percentage
    let own = find(&ui, "Own").ok_or("no meter named Own")?;
    ensure(own.accessible_value().as_deref() == Some("50%"), || format!("fallback value {:?}", own.accessible_value()))?;
    // it follows the value in whole percents (the tree is rewritten when the text changes, not at every frame)
    ui.set_own_value(0.502);
    settle();
    ensure(own.accessible_value().as_deref() == Some("50%"), || format!("a change inside the percent: {:?}", own.accessible_value()))?;
    ui.set_own_value(0.61);
    settle();
    ensure(own.accessible_value().as_deref() == Some("61%"), || format!("after 0.61: {:?}", own.accessible_value()))
}

/// ME2.
fn me2_progress() -> Check {
    let ui = probe()?;
    let p = find(&ui, "Download").ok_or("no progress bar named Download")?;
    ensure(p.accessible_role() == Some(testing::AccessibleRole::ProgressIndicator), || format!("role {:?}", p.accessible_role()))?;
    ensure(p.accessible_value().as_deref() == Some("45"), || format!("value {:?}", p.accessible_value()))?;
    ensure(p.accessible_value_maximum() == Some(100.0), || "max 100".into())?;
    let busy = find(&ui, "Working").ok_or("no progress bar named Working")?;
    ensure(busy.accessible_role() == Some(testing::AccessibleRole::ProgressIndicator), || "indeterminate role".into())?;
    let v = busy.accessible_value();
    ensure(v.is_none() || v.as_deref() == Some(""), || format!("an indeterminate bar has a value: {v:?}"))
}

/// ME3: the segment goes from 0 to 70 % of the bar and back (a period of 2200 ms), staying inside; it moves between
/// samples, so it is animated. Read from the geometry of the segment element (the bar keeps no `changed` handler on it:
/// one would redraw a hidden bar at every frame).
fn me3_sweep() -> Check {
    let ui = probe()?;
    let w = ui.get_busy_width();
    ensure(w > 100.0, || format!("the bar is {w} px wide"))?;
    settle();
    let bar_x = find(&ui, "Working").ok_or("no progress bar named Working")?.absolute_position().x;
    let segment = || {
        testing::ElementQuery::from_root(&ui)
            .match_inherits("Sweep")
            .find_first()
            .map(|e| (e.absolute_position().x - bar_x, e.size().width))
            .ok_or_else(|| "no segment element (Sweep) in the indeterminate bar".to_string())
    };
    let (x0, sw) = segment()?;
    ensure((sw - w * 0.3).abs() < 1.0, || format!("the segment is {sw} px wide, expected 30 % of {w}"))?;
    let (mut lo, mut hi, mut moved) = (f32::MAX, f32::MIN, false);
    let mut last = x0;
    // two periods, sampled every 50 ms
    for _ in 0..44 {
        advance(50);
        let (x, _) = segment()?;
        ensure(x >= -0.5 && x <= w * 0.7 + 0.5, || format!("the segment left its range: {x} (bar {w})"))?;
        moved |= (x - last).abs() > 0.01;
        lo = lo.min(x);
        hi = hi.max(x);
        last = x;
    }
    ensure(moved, || "the segment did not move".into())?;
    ensure(lo < 3.0 && hi > w * 0.7 - 3.0, || format!("the segment covered {lo}..{hi}, expected 0..{}", w * 0.7))
}

/// ME4: the tick labels are decorative.
fn me4_scale() -> Check {
    let ui = probe()?;
    ensure(find(&ui, "-60").is_none() && find(&ui, "-30").is_none(), || "a tick label is an accessible node".into())
}

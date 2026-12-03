//! Measurements of the control channel (`stats`, `profile`, `perf`; phase-3-widgets.md section 8.4). Like the channel
//! itself it exists only in a build with the cargo feature `test-control`.
//!
//! `stats` and `profile` read the window picture that `PrintWindow` gave (see `control.rs`); `perf` times the
//! UI-thread cost of forced frames with Slint's rendering notifier. None of them calls a focus API, moves the cursor
//! or sends input.

use crate::app::App;
use crate::ui::{Gallery, GalleryWindow};
use serde_json::{Value, json};
use slint::{ComponentHandle, RenderingState};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

/// A window picture: BGRA, top-down, `width * height * 4` bytes.
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bgra: Vec<u8>,
}

impl Picture {
    /// `[r, g, b]` of one pixel; the caller checks the bounds.
    fn rgb(&self, x: u32, y: u32) -> [f64; 3] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [f64::from(self.bgra[i + 2]), f64::from(self.bgra[i + 1]), f64::from(self.bgra[i])]
    }

    fn luma(&self, x: u32, y: u32) -> f64 {
        let [r, g, b] = self.rgb(x, y);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}

/// `stats <x> <y> <w> <h>`: mean and variance per channel of a region (physical px from the picture's top-left),
/// and the variance of the Laplacian of the luminance (a measure of how much fine detail the region has: stripes
/// under glass lose it when the backdrop is blurred).
pub(crate) fn stats(pic: &Picture, x: i32, y: i32, w: i32, h: i32) -> Result<Value, String> {
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w).min(pic.width as i32), (y + h).min(pic.height as i32));
    if w <= 0 || h <= 0 || x1 <= x0 || y1 <= y0 {
        return Err(format!("the region {x},{y} {w}x{h} is empty or outside the {} x {} picture", pic.width, pic.height));
    }
    let (x0, y0, x1, y1) = (x0 as u32, y0 as u32, x1 as u32, y1 as u32);
    let n = f64::from((x1 - x0) * (y1 - y0));
    let mut sum = [0.0f64; 3];
    let mut sq = [0.0f64; 3];
    for yy in y0..y1 {
        for xx in x0..x1 {
            let p = pic.rgb(xx, yy);
            for c in 0..3 {
                sum[c] += p[c];
                sq[c] += p[c] * p[c];
            }
        }
    }
    let mean = [sum[0] / n, sum[1] / n, sum[2] / n];
    let var = [0, 1, 2].map(|c| (sq[c] / n - mean[c] * mean[c]).max(0.0));

    // the Laplacian needs the four neighbours: the interior of the region
    let mut lap_n = 0.0f64;
    let (mut lap_sum, mut lap_sq) = (0.0f64, 0.0f64);
    for yy in (y0 + 1)..y1.saturating_sub(1) {
        for xx in (x0 + 1)..x1.saturating_sub(1) {
            let l = 4.0 * pic.luma(xx, yy) - pic.luma(xx - 1, yy) - pic.luma(xx + 1, yy) - pic.luma(xx, yy - 1) - pic.luma(xx, yy + 1);
            lap_sum += l;
            lap_sq += l * l;
            lap_n += 1.0;
        }
    }
    let laplacian_var = if lap_n > 0.0 { (lap_sq / lap_n - (lap_sum / lap_n).powi(2)).max(0.0) } else { 0.0 };
    Ok(json!({ "mean": mean, "var": var, "laplacian_var": laplacian_var, "pixels": n }))
}

/// `profile <x0> <y0> <x1> <y1> <n>`: `n` samples along a line, the end points included (nearest pixel).
pub(crate) fn profile(pic: &Picture, x0: i32, y0: i32, x1: i32, y1: i32, n: usize) -> Result<Value, String> {
    if !(2..=4096).contains(&n) {
        return Err("profile: n is 2 to 4096".into());
    }
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / (n - 1) as f64;
        let x = (f64::from(x0) + t * f64::from(x1 - x0)).round() as i32;
        let y = (f64::from(y0) + t * f64::from(y1 - y0)).round() as i32;
        if x < 0 || y < 0 || x >= pic.width as i32 || y >= pic.height as i32 {
            return Err(format!("sample {i} ({x}, {y}) is outside the {} x {} picture", pic.width, pic.height));
        }
        samples.push(pic.rgb(x as u32, y as u32));
    }
    Ok(json!({ "samples": samples }))
}

// -- perf ---------------------------------------------------------------------------------------------------------

/// Frames at the start of a run that are not counted (the first frames build caches and textures).
const WARM_UP: u32 = 8;

/// What a perf run answers with, once.
pub(crate) type Done = Box<dyn FnOnce(Result<Value, String>)>;

struct Run {
    /// Frames still to count.
    left: u32,
    warm_up: u32,
    started: Option<Instant>,
    samples_ms: Vec<f64>,
    ui: slint::Weak<GalleryWindow>,
    done: Option<Done>,
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
}

/// `perf <frames>`: forces `frames` redraws of the main window, one after the other, and times each from the
/// rendering notifier's `BeforeRendering` to `AfterRendering` (the UI thread's cost of a frame: the item tree walk and
/// the renderer's drawing calls, not the wait for the display). `done` gets `{p50_ms, p95_ms, frames, ...}`.
pub(crate) fn perf(app: &Rc<App>, frames: u32, done: Done) -> Result<(), String> {
    if frames == 0 || frames > 100_000 {
        return Err("perf: frames is 1 to 100000".into());
    }
    if RUN.with(|r| r.borrow().is_some()) {
        return Err("perf: a run is still going".into());
    }
    let ui = app.main_window().ok_or("no main window")?;
    if !INSTALLED.with(Cell::get) {
        ui.window().set_rendering_notifier(on_render).map_err(|e| format!("perf: no rendering notifier: {e}"))?;
        INSTALLED.with(|i| i.set(true));
    }
    RUN.with(|r| {
        *r.borrow_mut() = Some(Run {
            left: frames,
            warm_up: WARM_UP,
            started: None,
            samples_ms: Vec::with_capacity(frames as usize),
            ui: ui.as_weak(),
            done: Some(done),
        });
    });
    kick(&ui);
    Ok(())
}

/// Make the next frame dirty and ask for it.
fn kick(ui: &GalleryWindow) {
    let g = ui.global::<Gallery>();
    g.set_perf_tick(!g.get_perf_tick());
    ui.window().request_redraw();
}

fn on_render(state: RenderingState, _api: &slint::GraphicsAPI<'_>) {
    match state {
        RenderingState::BeforeRendering => RUN.with(|r| {
            if let Some(run) = r.borrow_mut().as_mut() {
                run.started = Some(Instant::now());
            }
        }),
        RenderingState::AfterRendering => {
            let mut finished = None;
            let mut again = None;
            RUN.with(|r| {
                let mut slot = r.borrow_mut();
                let Some(run) = slot.as_mut() else { return };
                let Some(t0) = run.started.take() else { return };
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if run.warm_up > 0 {
                    run.warm_up -= 1;
                } else {
                    run.samples_ms.push(ms);
                    run.left -= 1;
                }
                if run.left == 0 {
                    finished = slot.take();
                } else {
                    again = run.ui.upgrade();
                }
            });
            if let Some(ui) = again {
                kick(&ui);
            }
            if let Some(mut run) = finished {
                let result = summary(&run.samples_ms);
                if let Some(done) = run.done.take() {
                    done(result);
                }
            }
        }
        _ => {}
    }
}

/// The p50, the p95, the mean and the extremes of the frame times.
fn summary(samples_ms: &[f64]) -> Result<Value, String> {
    if samples_ms.is_empty() {
        return Err("perf: no frame was rendered".into());
    }
    let mut s = samples_ms.to_vec();
    s.sort_by(f64::total_cmp);
    let at = |q: f64| s[(((s.len() - 1) as f64) * q).round() as usize];
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    Ok(json!({
        "p50_ms": at(0.5), "p95_ms": at(0.95), "mean_ms": mean, "min_ms": s[0], "max_ms": s[s.len() - 1], "frames": s.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose pixel (x, y) is `f(x, y)` grey.
    fn grey(w: u32, h: u32, f: impl Fn(u32, u32) -> u8) -> Picture {
        let mut bgra = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let v = f(x, y);
                bgra.extend_from_slice(&[v, v, v, 255]);
            }
        }
        Picture { width: w, height: h, bgra }
    }

    fn arr(v: &Value, key: &str) -> Vec<f64> {
        v[key].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
    }

    #[test]
    fn stats_of_a_flat_region() {
        let p = grey(8, 8, |_, _| 100);
        let s = stats(&p, 1, 1, 4, 4).unwrap();
        assert_eq!(arr(&s, "mean"), [100.0; 3]);
        assert_eq!(arr(&s, "var"), [0.0; 3]);
        assert_eq!(s["laplacian_var"], 0.0);
    }

    #[test]
    fn stats_of_stripes_has_variance_and_detail() {
        let p = grey(16, 4, |x, _| if x % 2 == 0 { 0 } else { 200 });
        let s = stats(&p, 0, 0, 16, 4).unwrap();
        assert_eq!(arr(&s, "mean"), [100.0; 3]);
        assert_eq!(arr(&s, "var"), [10_000.0; 3]);
        assert!(s["laplacian_var"].as_f64().unwrap() > 1000.0);
        // a smooth ramp has variance but no detail
        let ramp = grey(16, 4, |x, _| (x * 10) as u8);
        let r = stats(&ramp, 0, 0, 16, 4).unwrap();
        assert!(r["var"][0].as_f64().unwrap() > 100.0);
        assert!(r["laplacian_var"].as_f64().unwrap() < 1e-6);
    }

    #[test]
    fn stats_clips_and_rejects_an_empty_region() {
        let p = grey(8, 8, |_, _| 50);
        assert_eq!(stats(&p, -4, -4, 8, 8).unwrap()["pixels"], 16.0, "clipped to the picture");
        assert!(stats(&p, 20, 20, 4, 4).is_err());
        assert!(stats(&p, 0, 0, 0, 4).is_err());
    }

    #[test]
    fn profile_samples_the_line_end_points_included() {
        let p = grey(10, 10, |x, _| (x * 10) as u8);
        let pr = profile(&p, 0, 5, 9, 5, 4).unwrap();
        let s: Vec<f64> = pr["samples"].as_array().unwrap().iter().map(|c| c[0].as_f64().unwrap()).collect();
        assert_eq!(s, [0.0, 30.0, 60.0, 90.0]);
        assert!(profile(&p, 0, 0, 20, 0, 4).is_err(), "outside the picture");
        assert!(profile(&p, 0, 0, 5, 0, 1).is_err());
    }

    #[test]
    fn summary_has_the_percentiles() {
        let s = summary(&(1..=100).map(f64::from).collect::<Vec<_>>()).unwrap();
        assert_eq!(s["frames"], 100);
        assert_eq!(s["min_ms"], 1.0);
        assert_eq!(s["max_ms"], 100.0);
        assert!((s["p50_ms"].as_f64().unwrap() - 50.0).abs() <= 1.0);
        assert!((s["p95_ms"].as_f64().unwrap() - 95.0).abs() <= 1.0);
        assert!(summary(&[]).is_err());
    }
}

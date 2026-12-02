//! Pure image analysis for the glass checks (design doc 6.5). No windows, no processes: unit-tested at the bottom.

pub struct Img {
    pub w: usize,
    pub h: usize,
    /// RGB, row-major
    pub rgb: Vec<u8>,
}

impl Img {
    pub fn px(&self, x: i64, y: i64) -> [u8; 3] {
        let (x, y) = (x.clamp(0, self.w as i64 - 1) as usize, y.clamp(0, self.h as i64 - 1) as usize);
        let o = (y * self.w + x) * 3;
        [self.rgb[o], self.rgb[o + 1], self.rgb[o + 2]]
    }
    pub fn lum(&self, x: i64, y: i64) -> f32 {
        let p = self.px(x, y);
        0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
    }
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> Img {
        let mut rgb = Vec::with_capacity(w * h * 3);
        for p in rgba.chunks_exact(4) {
            rgb.extend_from_slice(&[p[0], p[1], p[2]]);
        }
        Img { w, h, rgb }
    }
    pub fn crop(&self, x: i64, y: i64, w: usize, h: usize) -> Img {
        let mut rgb = Vec::with_capacity(w * h * 3);
        for r in 0..h as i64 {
            for c in 0..w as i64 {
                rgb.extend_from_slice(&self.px(x + c, y + r));
            }
        }
        Img { w, h, rgb }
    }
    /// Nearest-neighbour upscale.
    pub fn zoom(&self, k: usize) -> Img {
        let mut rgb = Vec::with_capacity(self.w * self.h * k * k * 3);
        for y in 0..self.h * k {
            for x in 0..self.w * k {
                rgb.extend_from_slice(&self.px((x / k) as i64, (y / k) as i64));
            }
        }
        Img { w: self.w * k, h: self.h * k, rgb }
    }
}

/// Signed distance to a rounded rectangle `[x, y, w, h]` with corner radius `rad` (pixel centres), negative inside.
pub fn sdf_rr(px: f32, py: f32, r: [f32; 4], rad: f32) -> f32 {
    let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let (hx, hy) = (r[2] / 2.0 - rad, r[3] / 2.0 - rad);
    let (qx, qy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad
}

/// Luminance along one normal at the middle of a side: 12 samples at inward distance -4..=7 px.
/// `side`: 0 top, 1 right, 2 bottom, 3 left.
pub fn rim_profile(img: &Img, r: [i32; 4], side: usize) -> Vec<f32> {
    let (x0, y0, w, h) = (r[0] as i64, r[1] as i64, r[2] as i64, r[3] as i64);
    let (cx, cy) = (x0 + w / 2, y0 + h / 2);
    (-4i64..8)
        .map(|i| match side {
            0 => img.lum(cx, y0 + i),
            1 => img.lum(x0 + w - 1 - i, cy),
            2 => img.lum(cx, y0 + h - 1 - i),
            _ => img.lum(x0 + i, cy),
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct G1Result {
    /// samples of the monotonically decreasing run, peak included
    pub run: usize,
    /// largest single step as a share of the run's total change
    pub share: f32,
    /// peak minus the end of the run, LSB
    pub total: f32,
    pub peak_k: usize,
    pub pass: bool,
}

/// `profile` has 12 samples (inward -4..=7). The peak is searched over inward 0..=band, the run goes inwards from it.
pub fn g1_eval(profile: &[f32], band: usize, need_run: usize) -> G1Result {
    let s = &profile[4..]; // inward 0..=7
    let hi = band.min(s.len() - 1);
    let mut k = 0;
    for i in 0..=hi {
        if s[i] > s[k] + 0.25 {
            k = i;
        }
    }
    let mut n = 1;
    while k + n < s.len() && s[k + n] < s[k + n - 1] - 0.5 {
        n += 1;
    }
    let end = s[k + n - 1];
    let total = s[k] - end;
    let mut max_step = 0.0f32;
    for j in 0..n - 1 {
        max_step = max_step.max(s[k + j] - s[k + j + 1]);
    }
    let share = if total > 0.0 { max_step / total } else { 1.0 };
    let pass = n >= need_run && share <= 0.60 && (6.0..=40.0).contains(&total);
    G1Result { run: n, share, total, peak_k: k, pass }
}

/// Like `g1_eval`, for a rim that may be darker than the surface (light glass: white cannot go above near-white): the gradient is
/// judged in the direction that gives the larger total change. Returns (result, brighter_inward).
pub fn g1_eval_any(profile: &[f32], band: usize, need_run: usize) -> (G1Result, bool) {
    let bright = g1_eval(profile, band, need_run);
    let neg: Vec<f32> = profile.iter().map(|v| -v).collect();
    let dark = g1_eval(&neg, band, need_run);
    if dark.total > bright.total {
        (dark, true)
    } else {
        (bright, false)
    }
}

/// Mean luminance of the rim band in 36 bins of 10 degrees about the centre (CSS angle: 0 = up, clockwise).
/// Pixels with inward distance in `[0, band]` (by the rounded-rectangle distance) count.
pub fn polar_bins(img: &Img, r: [i32; 4], rad: f32, band: f32) -> [f32; 36] {
    let rf = [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32];
    let (cx, cy) = (rf[0] + rf[2] / 2.0, rf[1] + rf[3] / 2.0);
    let mut sum = [0.0f32; 36];
    let mut cnt = [0.0f32; 36];
    for y in r[1] - 1..r[1] + r[3] + 1 {
        for x in r[0] - 1..r[0] + r[2] + 1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = -sdf_rr(px, py, rf, rad);
            if d < 0.0 || d > band {
                continue;
            }
            let a = (px - cx).atan2(-(py - cy)).to_degrees();
            let a = if a < 0.0 { a + 360.0 } else { a };
            let b = ((a / 10.0) as usize).min(35);
            sum[b] += img.lum(x as i64, y as i64);
            cnt[b] += 1.0;
        }
    }
    let mut out = [0.0f32; 36];
    for i in 0..36 {
        out[i] = if cnt[i] > 0.0 { sum[i] / cnt[i] } else { f32::NAN };
    }
    out
}

fn bin_of(angle: f32) -> usize {
    (((angle % 360.0 + 360.0) % 360.0) / 10.0) as usize % 36
}

/// Largest value within +-`win` degrees of `angle` (NaN bins skipped), with the bin centre angle where it sits.
pub fn max_near(d: &[f32; 36], angle: f32, win: f32) -> (f32, f32) {
    let mut best = (f32::MIN, angle);
    let n = (win / 10.0).round() as i32;
    for k in -n..=n {
        let a = angle + k as f32 * 10.0;
        let v = d[bin_of(a)];
        if v.is_finite() && v > best.0 {
            best = (v, (bin_of(a) as f32) * 10.0 + 5.0);
        }
    }
    best
}

pub fn median(v: &[f32]) -> f32 {
    let mut s: Vec<f32> = v.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if s.is_empty() {
        0.0
    } else {
        s[s.len() / 2]
    }
}

pub fn delta_bins(a: &[f32; 36], base: &[f32; 36]) -> [f32; 36] {
    let mut o = [f32::NAN; 36];
    for i in 0..36 {
        if a[i].is_finite() && base[i].is_finite() {
            o[i] = a[i] - base[i];
        }
    }
    o
}

/// Variance of the 4-neighbour Laplacian of the luma over a rectangle (as blur-check).
pub fn laplacian_variance(img: &Img, x0: i64, y0: i64, w: i64, h: i64) -> f64 {
    let (mut sum, mut sum2, mut n) = (0.0f64, 0.0f64, 0.0f64);
    for y in y0 + 1..y0 + h - 1 {
        for x in x0 + 1..x0 + w - 1 {
            let l = img.lum(x - 1, y) + img.lum(x + 1, y) + img.lum(x, y - 1) + img.lum(x, y + 1) - 4.0 * img.lum(x, y);
            sum += l as f64;
            sum2 += (l * l) as f64;
            n += 1.0;
        }
    }
    let mean = sum / n;
    sum2 / n - mean * mean
}

// ---------------------------------------------------------------------------------------------------------------
// Edges

/// Sub-pixel x where `row[from..to]` first crosses `level` in the given direction, scanning left to right.
pub fn crossing(row: &[f32], from: usize, to: usize, level: f32, rising: bool) -> Option<f32> {
    for x in from..to.min(row.len() - 1) {
        let (a, b) = (row[x], row[x + 1]);
        let hit = if rising { a < level && b >= level } else { a > level && b <= level };
        if hit {
            return Some(x as f32 + (level - a) / (b - a));
        }
    }
    None
}

/// 10-90% width and the 50% position of an edge between luma levels `lo` and `hi`.
pub fn edge_width(row: &[f32], from: usize, to: usize, lo: f32, hi: f32, rising: bool) -> Option<(f32, f32)> {
    let t = |f: f32| lo + f * (hi - lo);
    let (x10, x90, x50) = (crossing(row, from, to, t(0.1), rising)?, crossing(row, from, to, t(0.9), rising)?, crossing(row, from, to, t(0.5), rising)?);
    Some(((x90 - x10).abs(), x50))
}

// ---------------------------------------------------------------------------------------------------------------
// Contrast (WCAG 2.x)

fn lin(c: f32) -> f32 {
    let c = c / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn rel_lum(p: [f32; 3]) -> f32 {
    0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2])
}

pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (la, lb) = (rel_lum(a), rel_lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[derive(Debug, Clone, Copy)]
pub struct Probe {
    pub core: [f32; 3],
    pub surround: [f32; 3],
    pub ratio: f32,
}

/// A glyph box: the surround is the per-channel median, the core is the pixel farthest from it in luma.
pub fn probe(img: &Img, x0: i64, y0: i64, w: i64, h: i64) -> Probe {
    let mut chans: [Vec<f32>; 3] = [vec![], vec![], vec![]];
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let p = img.px(x, y);
            for c in 0..3 {
                chans[c].push(p[c] as f32);
            }
        }
    }
    let surround = [median(&chans[0]), median(&chans[1]), median(&chans[2])];
    let sl = 0.299 * surround[0] + 0.587 * surround[1] + 0.114 * surround[2];
    let mut best = (-1.0f32, [0.0f32; 3]);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let d = (img.lum(x, y) - sl).abs();
            if d > best.0 {
                let p = img.px(x, y);
                best = (d, [p[0] as f32, p[1] as f32, p[2] as f32]);
            }
        }
    }
    Probe { core: best.1, surround, ratio: contrast(best.1, surround) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img_from(f: impl Fn(i64, i64) -> u8, w: usize, h: usize) -> Img {
        let mut rgb = Vec::new();
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let v = f(x, y);
                rgb.extend_from_slice(&[v, v, v]);
            }
        }
        Img { w, h, rgb }
    }

    #[test]
    fn sdf_is_signed() {
        let r = [10.0, 10.0, 100.0, 40.0];
        assert!(sdf_rr(60.0, 30.0, r, 14.0) < -19.0);
        assert!((sdf_rr(10.0, 30.0, r, 14.0)).abs() < 1e-3);
        assert!(sdf_rr(0.0, 30.0, r, 14.0) > 9.0);
    }

    #[test]
    fn gradient_rim_passes_and_line_fails() {
        // outside 4 px at 60, then edge to inside: 90, 80, 70, 64, 60, 60...
        let grad = vec![60.0, 60.0, 60.0, 60.0, 90.0, 80.0, 70.0, 64.0, 60.0, 60.0, 60.0, 60.0];
        let g = g1_eval(&grad, 3, 3);
        assert!(g.pass, "{g:?}");
        assert_eq!(g.run, 5);
        assert!(g.share <= 0.34 + 1e-3, "{g:?}");
        // a solid 1 px line: 90 then flat 60
        let line = vec![60.0, 60.0, 60.0, 60.0, 90.0, 60.0, 60.0, 60.0, 60.0, 60.0, 60.0, 60.0];
        let l = g1_eval(&line, 3, 2);
        assert!(!l.pass, "{l:?}");
        assert!(l.share > 0.99, "{l:?}");
    }

    #[test]
    fn a_dark_rim_on_light_glass_passes_in_the_other_direction() {
        // light surface 230 with a dark edge: 200, 214, 224, 229, 230, 230 ...
        let p = vec![235.0, 235.0, 235.0, 235.0, 200.0, 214.0, 224.0, 229.0, 230.0, 230.0, 230.0, 230.0];
        assert!(!g1_eval(&p, 3, 3).pass);
        let (r, flipped) = g1_eval_any(&p, 3, 3);
        assert!(flipped && r.pass, "{r:?}");
    }

    #[test]
    fn rim_that_is_too_strong_or_too_weak_fails() {
        let strong = vec![60.0, 60.0, 60.0, 60.0, 200.0, 150.0, 100.0, 60.0, 60.0, 60.0, 60.0, 60.0];
        assert!(!g1_eval(&strong, 3, 3).pass);
        let weak = vec![60.0, 60.0, 60.0, 60.0, 62.0, 61.0, 60.0, 60.0, 60.0, 60.0, 60.0, 60.0];
        assert!(!g1_eval(&weak, 3, 2).pass);
    }

    #[test]
    fn polar_peak_is_found_where_the_light_is() {
        // a 200x100 rect at (20,20), rim brighter in the top-left (angles 270..360)
        let r = [20, 20, 200, 100];
        let img = img_from(
            |x, y| {
                let rf = [20.0, 20.0, 200.0, 100.0];
                let d = -sdf_rr(x as f32 + 0.5, y as f32 + 0.5, rf, 14.0);
                if d >= 0.0 && d <= 2.0 {
                    let a = (x as f32 + 0.5 - 120.0).atan2(-(y as f32 + 0.5 - 70.0)).to_degrees();
                    let a = if a < 0.0 { a + 360.0 } else { a };
                    if (290.0..340.0).contains(&a) { 150 } else { 100 }
                } else {
                    50
                }
            },
            260,
            160,
        );
        let bins = polar_bins(&img, r, 14.0, 2.0);
        let (v, at) = max_near(&bins, 315.0, 20.0);
        assert!(v > 140.0, "{v}");
        assert!((at - 315.0).abs() <= 25.0, "{at}");
        let (b, _) = max_near(&bins, 135.0, 20.0);
        assert!(b < 110.0, "{b}");
    }

    #[test]
    fn edge_width_of_a_ramp() {
        // a linear ramp from 40 to 220 over 10 px: 10-90% is 8 px
        let row: Vec<f32> = (0..60).map(|x| (40.0 + (x as f32 - 20.0).clamp(0.0, 10.0) * 18.0)).collect();
        let (w, pos) = edge_width(&row, 0, 59, 40.0, 220.0, true).unwrap();
        assert!((w - 8.0).abs() < 0.1, "{w}");
        assert!((pos - 25.0).abs() < 0.1, "{pos}");
        let falling: Vec<f32> = row.iter().map(|v| 260.0 - v).collect();
        let (w2, _) = edge_width(&falling, 0, 59, 40.0, 220.0, false).unwrap();
        assert!((w2 - 8.0).abs() < 0.1);
    }

    #[test]
    fn contrast_of_black_on_white() {
        assert!((contrast([0.0; 3], [255.0; 3]) - 21.0).abs() < 0.01);
        let img = img_from(|x, _| if (3..6).contains(&(x % 10)) { 0 } else { 255 }, 20, 20);
        let p = probe(&img, 0, 0, 20, 20);
        assert!(p.ratio > 20.0, "{p:?}");
    }

    #[test]
    fn laplacian_variance_drops_for_flat_content() {
        let stripes = img_from(|x, _| if x % 8 < 4 { 0 } else { 255 }, 64, 32);
        let flat = img_from(|_, _| 128, 64, 32);
        assert!(laplacian_variance(&stripes, 0, 0, 64, 32) > 1000.0);
        assert!(laplacian_variance(&flat, 0, 0, 64, 32) < 1e-6);
    }
}

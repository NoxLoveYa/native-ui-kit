//! Synthetic NV12 pair-frame source for the preview spikes (DESIGN.md 6.0).
//!
//! * A producer thread paces frames at 60.000 fps with a high-resolution waitable timer on an absolute QPC grid
//!   (no drift: frame `n` is due at `t0 + n * freq / 60`).
//! * Every [`PairFrame`] holds two pictures, "before" and "after". "After" is "before" with inverted chroma
//!   (`c -> 256 - c`, mirrored around 128).
//! * Content (all coordinates scale with `block = width / 30`, 64 px at 1920 wide):
//!   * rows `0..block`: 30 blocks that encode the frame number in luma (bit `i` = block `i`, 235 = 1, 16 = 0);
//!   * rows `block..2*block`: the complement bits (a decode checks both rows agree);
//!   * rows `2*block..height-3*block`: seven moving SMPTE-like bars and a 1-pixel diagonal luma sweep;
//!   * rows `height-3*block..height-block`: four flat colour patches ([`PATCHES`]) for the colour check.
//! * Encoder: BT.709, limited range, 8 bit, the same arithmetic as `rgbToNv12` in `yuv.ts`.
//! * Hand-off: `triple_buffer`; the ring of 3 pair buffers (about 18.7 MB at 1080p) is allocated once.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;

use triple_buffer::{triple_buffer, Output};

pub const FPS: u32 = 60;
/// Number of bits (blocks) in the frame-number header.
pub const FRAME_BITS: usize = 30;

// ---------------------------------------------------------------------------------------------------------------
// QPC

#[cfg(windows)]
pub fn qpc_now() -> i64 {
    use windows::Win32::System::Performance::QueryPerformanceCounter;
    let mut v = 0i64;
    // Cannot fail on Windows XP and later.
    unsafe {
        let _ = QueryPerformanceCounter(&mut v);
    }
    v
}

#[cfg(windows)]
pub fn qpc_freq() -> i64 {
    static F: OnceLock<i64> = OnceLock::new();
    *F.get_or_init(|| {
        use windows::Win32::System::Performance::QueryPerformanceFrequency;
        let mut v = 0i64;
        unsafe {
            let _ = QueryPerformanceFrequency(&mut v);
        }
        v.max(1)
    })
}

/// QPC ticks to microseconds.
pub fn qpc_to_us(ticks: i64) -> f64 {
    ticks as f64 * 1e6 / qpc_freq() as f64
}

// ---------------------------------------------------------------------------------------------------------------
// Colour: BT.709, limited range, 8 bit (the arithmetic of `yuv.ts`)

const KR: f64 = 0.2126;
const KB: f64 = 0.0722;

/// Rows `[y, cb, cr, 1]` from normalised (byte / 255) samples to normalised RGB: `yuvToRgbRows()` of `yuv.ts`.
pub fn yuv_to_rgb_rows() -> [[f64; 4]; 3] {
    let kg = 1.0 - KR - KB;
    let y_span = 219.0 / 255.0;
    let y_off = 16.0 / 255.0;
    let c_span = 224.0 / 255.0;
    let c_zero = 128.0 / 255.0;
    let cr = 2.0 * (1.0 - KR);
    let cb = 2.0 * (1.0 - KB);
    let g_pb = (-cb * KB) / kg;
    let g_pr = (-cr * KR) / kg;
    let ay = 1.0 / y_span;
    let a = 1.0 / c_span;
    let oy = -y_off / y_span;
    let oc = -c_zero / c_span;
    [
        [ay, 0.0, cr * a, oy + cr * oc],
        [ay, g_pb * a, g_pr * a, oy + g_pb * oc + g_pr * oc],
        [ay, cb * a, 0.0, oy + cb * oc],
    ]
}

/// The matrix rows as `a, b, c, d` text (7 decimals, like `YUV_TO_RGB_GLSL`), for pasting into a shader's `vec4(...)`.
pub fn nv12_to_rgb_rows_wgsl() -> [String; 3] {
    yuv_to_rgb_rows().map(|r| r.iter().map(|v| format!("{v:.7}")).collect::<Vec<_>>().join(", "))
}

/// One NV12 pixel to RGB, 0..255, clamped, not rounded (`nv12ToRgb` of `yuv.ts`).
pub fn nv12_to_rgb(y: u8, cb: u8, cr: u8) -> [f64; 3] {
    let rows = yuv_to_rgb_rows();
    let v = [y as f64 / 255.0, cb as f64 / 255.0, cr as f64 / 255.0];
    let mut out = [0.0; 3];
    for (o, r) in out.iter_mut().zip(rows.iter()) {
        *o = (r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3]).clamp(0.0, 1.0) * 255.0;
    }
    out
}

/// RGB bytes to the NV12 bytes `[y, cb, cr]`, rounded (`rgbToNv12` of `yuv.ts`).
pub fn rgb_to_nv12(r: u8, g: u8, b: u8) -> [u8; 3] {
    let kg = 1.0 - KR - KB;
    let (rn, gn, bn) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let y = KR * rn + kg * gn + KB * bn;
    let cb = (bn - y) / (2.0 * (1.0 - KB));
    let cr = (rn - y) / (2.0 * (1.0 - KR));
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte((16.0 + 219.0 * y) / 255.0), byte((128.0 + 224.0 * cb) / 255.0), byte((128.0 + 224.0 * cr) / 255.0)]
}

/// The "after" picture's chroma: mirrored around 128 (16..240 maps onto itself).
pub fn invert_chroma(c: u8) -> u8 {
    (256 - c as i32).clamp(16, 240) as u8
}

/// A colour patch: nominal RGB (the reference for "before") and where it sits, in block units.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub name: &'static str,
    pub rgb: [u8; 3],
}

pub const PATCHES: [Patch; 4] = [
    Patch { name: "white", rgb: [255, 255, 255] },
    Patch { name: "red", rgb: [200, 60, 40] },
    Patch { name: "green", rgb: [30, 160, 90] },
    Patch { name: "blue", rgb: [60, 90, 230] },
];

impl Patch {
    /// RGB the shader should produce for "before": the nominal colour.
    pub fn reference_before(&self) -> [u8; 3] {
        self.rgb
    }
    /// RGB the shader should produce for "after": the encoded patch with inverted chroma, decoded with the page matrix.
    pub fn reference_after(&self) -> [u8; 3] {
        let [y, cb, cr] = rgb_to_nv12(self.rgb[0], self.rgb[1], self.rgb[2]);
        let rgb = nv12_to_rgb(y, invert_chroma(cb), invert_chroma(cr));
        [rgb[0].round() as u8, rgb[1].round() as u8, rgb[2].round() as u8]
    }
}

const BARS: [[u8; 3]; 7] = [
    [191, 191, 191],
    [191, 191, 0],
    [0, 191, 191],
    [0, 191, 0],
    [191, 0, 191],
    [191, 0, 0],
    [0, 0, 191],
];

// ---------------------------------------------------------------------------------------------------------------
// Frames

#[derive(Clone)]
pub struct Picture {
    /// `width * height` bytes.
    pub y: Vec<u8>,
    /// `width * height / 2` bytes: `width / 2` interleaved `Cb Cr` pairs per row, `height / 2` rows.
    pub uv: Vec<u8>,
}

#[derive(Clone)]
pub struct PairFrame {
    pub frame: u64,
    /// QPC at the moment the producer published this frame (the frame "arrives" at the app).
    pub t_publish: i64,
    pub before: Picture,
    pub after: Picture,
}

impl PairFrame {
    pub fn new(width: usize, height: usize) -> Self {
        let pic = || Picture { y: vec![16; width * height], uv: vec![128; width * height / 2] };
        PairFrame { frame: 0, t_publish: 0, before: pic(), after: pic() }
    }
}

/// Geometry in pixels, derived from the picture size.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub width: usize,
    pub height: usize,
    /// 64 at 1920 wide.
    pub block: usize,
}

impl Layout {
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width % (FRAME_BITS * 2) == 0, "width must be a multiple of 60");
        let block = width / FRAME_BITS;
        assert!(height >= 6 * block && height % 2 == 0, "height too small");
        Layout { width, height, block }
    }
    /// Rows of the moving bars: `[start, end)`.
    pub fn bar_rows(&self) -> (usize, usize) {
        (2 * self.block, self.height - 3 * self.block)
    }
    /// Pixel rectangle `(x, y, w, h)` of patch `i`.
    pub fn patch_rect(&self, i: usize) -> (usize, usize, usize, usize) {
        let b = self.block;
        (b + i * 3 * b, self.height - 3 * b, 2 * b, 2 * b)
    }
    /// A pixel at the centre of patch `i`, where no sweep line passes.
    pub fn patch_center(&self, i: usize) -> (usize, usize) {
        let (x, y, w, h) = self.patch_rect(i);
        (x + w / 2, y + h / 2)
    }
}

/// Reads the frame number out of a Y plane (checks the two header rows agree). Samples the block centres only.
pub fn decode_frame_number(y: &[u8], width: usize) -> Option<u32> {
    let block = width / FRAME_BITS;
    let mut n = 0u32;
    for i in 0..FRAME_BITS {
        let x = i * block + block / 2;
        let a = y[(block / 2) * width + x] >= 128;
        let b = y[(block + block / 2) * width + x] >= 128;
        if a == b {
            return None;
        }
        n |= (a as u32) << i;
    }
    Some(n)
}

/// Builds frames. Templates are computed once; [`Generator::render`] is mostly row copies.
pub struct Generator {
    pub layout: Layout,
    y_row2: Vec<u8>,
    uv_row2_before: Vec<u8>,
    uv_row2_after: Vec<u8>,
    base_y: Vec<u8>,
    base_uv_before: Vec<u8>,
    base_uv_after: Vec<u8>,
}

impl Generator {
    pub fn new(width: usize, height: usize) -> Self {
        let layout = Layout::new(width, height);
        let (w, h, b) = (width, height, layout.block);
        let bars: Vec<[u8; 3]> = BARS.iter().map(|c| rgb_to_nv12(c[0], c[1], c[2])).collect();
        let bar_of = |x: usize| (x % w) * 7 / w;
        let y_row2: Vec<u8> = (0..2 * w).map(|x| bars[bar_of(x)][0]).collect();
        let mut uv_row2_before = vec![0u8; 2 * w];
        let mut uv_row2_after = vec![0u8; 2 * w];
        for p in 0..w {
            let t = bars[bar_of(2 * p)];
            uv_row2_before[2 * p] = t[1];
            uv_row2_before[2 * p + 1] = t[2];
            uv_row2_after[2 * p] = invert_chroma(t[1]);
            uv_row2_after[2 * p + 1] = invert_chroma(t[2]);
        }
        // Static picture: grey background and the patches.
        let mut base_y = vec![40u8; w * h];
        let mut base_uv_before = vec![128u8; w * h / 2];
        let mut base_uv_after = vec![128u8; w * h / 2];
        for (i, p) in PATCHES.iter().enumerate() {
            let (px, py, pw, ph) = layout.patch_rect(i);
            let [yy, cb, cr] = rgb_to_nv12(p.rgb[0], p.rgb[1], p.rgb[2]);
            for r in py..py + ph {
                base_y[r * w + px..r * w + px + pw].fill(yy);
            }
            for r in py / 2..(py + ph) / 2 {
                for c in px / 2..(px + pw) / 2 {
                    base_uv_before[r * w + 2 * c] = cb;
                    base_uv_before[r * w + 2 * c + 1] = cr;
                    base_uv_after[r * w + 2 * c] = invert_chroma(cb);
                    base_uv_after[r * w + 2 * c + 1] = invert_chroma(cr);
                }
            }
        }
        let _ = b;
        Generator { layout, y_row2, uv_row2_before, uv_row2_after, base_y, base_uv_before, base_uv_after }
    }

    pub fn new_frame(&self) -> PairFrame {
        PairFrame::new(self.layout.width, self.layout.height)
    }

    /// Horizontal bar offset in pixels for a frame: even (chroma is 2:1), 6 px per frame at 1920 wide.
    pub fn scroll(&self, frame: u64) -> usize {
        let step = 2 * (self.layout.width / 640).max(1) as u64;
        ((frame * step) % self.layout.width as u64) as usize & !1
    }

    /// Column of the 1-pixel diagonal on row `row` for `frame`.
    pub fn sweep_x(&self, frame: u64, row: usize) -> usize {
        let w = self.layout.width;
        ((frame * 16) as usize + row) % w
    }

    pub fn render(&self, frame: u64, out: &mut PairFrame) {
        let Layout { width: w, height: h, block: b } = self.layout;
        let (r0, r1) = self.layout.bar_rows();
        let off = self.scroll(frame);
        out.frame = frame;
        let (before, after) = (&mut out.before, &mut out.after);

        // Luma: header rows. Bit i is block i of row 0; row `block` holds the complement.
        for (row0, invert) in [(0usize, false), (b, true)] {
            for i in 0..FRAME_BITS {
                let bit = (frame >> i) & 1 == 1;
                let v = if bit != invert { 235 } else { 16 };
                before.y[row0 * w + i * b..row0 * w + (i + 1) * b].fill(v);
            }
            for r in 1..b {
                before.y.copy_within(row0 * w..row0 * w + w, (row0 + r) * w);
            }
        }
        for r in r0..r1 {
            before.y[r * w..(r + 1) * w].copy_from_slice(&self.y_row2[off..off + w]);
            before.y[r * w + self.sweep_x(frame, r)] = 235;
        }
        before.y[r1 * w..].copy_from_slice(&self.base_y[r1 * w..]);
        after.y.copy_from_slice(&before.y);

        // Chroma: header (b chroma rows) and the bottom come from the static pictures, the bars scroll.
        let (c0, c1) = (r0 / 2, r1 / 2);
        for (pic, base, row2) in [
            (&mut before.uv, &self.base_uv_before, &self.uv_row2_before),
            (&mut after.uv, &self.base_uv_after, &self.uv_row2_after),
        ] {
            pic[..c0 * w].copy_from_slice(&base[..c0 * w]);
            for r in c0..c1 {
                pic[r * w..(r + 1) * w].copy_from_slice(&row2[off..off + w]);
            }
            pic[c1 * w..].copy_from_slice(&base[c1 * w..]);
        }
        let _ = h;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Producer

/// Counters the producer keeps; read them from any thread.
#[derive(Default)]
pub struct SourceStats {
    pub produced: AtomicU64,
    /// Total CPU time spent in `Generator::render`, nanoseconds (the cost of the fake camera, not of the app).
    pub render_ns: AtomicU64,
    /// Frames published more than 2 ms after their slot.
    pub late: AtomicU64,
    /// Worst lateness, microseconds.
    pub max_late_us: AtomicU64,
}

pub struct Source {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub stats: Arc<SourceStats>,
}

impl Source {
    /// Starts the producer. `on_frame(frame, t_publish_qpc)` runs on the producer thread after each publish.
    pub fn start(
        width: usize,
        height: usize,
        on_frame: impl Fn(u64, i64) + Send + 'static,
    ) -> (Source, Output<PairFrame>) {
        let generator = Generator::new(width, height);
        let initial = generator.new_frame();
        let (mut input, output) = triple_buffer(&initial);
        drop(initial);
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(SourceStats::default());
        let (stop2, stats2) = (stop.clone(), stats.clone());
        let thread = std::thread::Builder::new()
            .name("nv12-source".into())
            .spawn(move || {
                let timer = Timer::new();
                timer.raise_priority();
                let freq = qpc_freq();
                let t0 = qpc_now() + freq / 20; // first frame in 50 ms
                let mut n: u64 = 0;
                while !stop2.load(Ordering::Relaxed) {
                    let target = t0 + (n as i128 * freq as i128 / FPS as i128) as i64;
                    let started = qpc_now();
                    generator.render(n, input.input_buffer_mut());
                    stats2.render_ns.fetch_add(((qpc_now() - started) as f64 * 1e9 / freq as f64) as u64, Ordering::Relaxed);
                    // Sleep until the slot (re-armed if the timer fires early).
                    loop {
                        let left = target - qpc_now();
                        if left <= 0 || stop2.load(Ordering::Relaxed) {
                            break;
                        }
                        timer.sleep_ticks(left, freq);
                    }
                    let now = qpc_now();
                    let late_us = qpc_to_us(now - target).max(0.0) as u64;
                    if late_us > 2000 {
                        stats2.late.fetch_add(1, Ordering::Relaxed);
                    }
                    stats2.max_late_us.fetch_max(late_us, Ordering::Relaxed);
                    input.input_buffer_mut().t_publish = now;
                    input.publish();
                    stats2.produced.fetch_add(1, Ordering::Relaxed);
                    on_frame(n, now);
                    n += 1;
                }
            })
            .expect("spawn nv12-source");
        (Source { stop, thread: Some(thread), stats }, output)
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
struct Timer(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Timer {
    fn new() -> Self {
        use windows::Win32::System::Threading::{
            CreateWaitableTimerExW, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS,
        };
        let h = unsafe {
            CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)
        }
        .expect("CreateWaitableTimerExW(HIGH_RESOLUTION)");
        Timer(h)
    }

    fn raise_priority(&self) {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
    }

    /// Waits `ticks` QPC ticks (relative due time in 100 ns units, negative = relative).
    fn sleep_ticks(&self, ticks: i64, freq: i64) {
        use windows::Win32::Foundation::WAIT_OBJECT_0;
        use windows::Win32::System::Threading::{SetWaitableTimer, WaitForSingleObject};
        let hns = (ticks as i128 * 10_000_000 / freq as i128) as i64;
        let due = -hns.max(1);
        unsafe {
            if SetWaitableTimer(self.0, &due, 0, None, None, false).is_ok() {
                let r = WaitForSingleObject(self.0, 1000);
                let _ = r == WAIT_OBJECT_0;
            }
        }
    }
}

#[cfg(windows)]
impl Drop for Timer {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_matches_yuv_ts() {
        assert_eq!(rgb_to_nv12(255, 255, 255), [235, 128, 128]);
        assert_eq!(rgb_to_nv12(0, 0, 0), [16, 128, 128]);
        // pure red: y = 16 + 219*0.2126 = 62.6, cr = 128 + 224*0.5 = 240
        assert_eq!(rgb_to_nv12(255, 0, 0), [63, 102, 240]);
        let rows = yuv_to_rgb_rows();
        // The constants printed in the doc comment of yuv.ts.
        let want = [[1.164384, 0.0, 1.792741, -0.972945], [1.164384, -0.213249, -0.532909, 0.301483], [1.164384, 2.112402, 0.0, -1.133402]];
        for r in 0..3 {
            for c in 0..4 {
                assert!((rows[r][c] - want[r][c]).abs() < 1e-5, "row {r} col {c}: {} vs {}", rows[r][c], want[r][c]);
            }
        }
    }

    #[test]
    fn encode_decode_round_trip_within_two() {
        for p in PATCHES {
            let [y, cb, cr] = rgb_to_nv12(p.rgb[0], p.rgb[1], p.rgb[2]);
            let rgb = nv12_to_rgb(y, cb, cr);
            for c in 0..3 {
                assert!((rgb[c] - p.rgb[c] as f64).abs() <= 2.0, "{}: {:?} vs {:?}", p.name, rgb, p.rgb);
            }
        }
        // limits decode to full-range black and white
        let w = nv12_to_rgb(235, 128, 128);
        let k = nv12_to_rgb(16, 128, 128);
        assert!((w[0] - 255.0).abs() < 0.01 && k[0].abs() < 0.01);
    }

    #[test]
    fn chroma_inversion_is_an_involution_in_range() {
        for c in 16..=240u8 {
            assert_eq!(invert_chroma(invert_chroma(c)), c);
        }
        assert_eq!(invert_chroma(128), 128);
        assert_eq!(invert_chroma(16), 240);
    }

    #[test]
    fn frame_number_decodes_in_both_pictures_and_sizes() {
        for (w, h) in [(1920usize, 1080usize), (960, 540)] {
            let g = Generator::new(w, h);
            let mut f = g.new_frame();
            for n in [0u64, 1, 2, 59, 60, 1000, 123_456, (1 << 30) - 1] {
                g.render(n, &mut f);
                assert_eq!(decode_frame_number(&f.before.y, w), Some(n as u32), "before {w}x{h} frame {n}");
                assert_eq!(decode_frame_number(&f.after.y, w), Some(n as u32), "after {w}x{h} frame {n}");
            }
        }
    }

    #[test]
    fn decode_rejects_a_torn_header() {
        let g = Generator::new(1920, 1080);
        let mut f = g.new_frame();
        g.render(77, &mut f);
        // Flip one bit in the first header row only.
        let b = g.layout.block;
        f.before.y[(b / 2) * 1920 + b / 2] ^= 0xFF;
        assert_eq!(decode_frame_number(&f.before.y, 1920), None);
    }

    #[test]
    fn after_is_before_with_inverted_chroma() {
        let g = Generator::new(1920, 1080);
        let mut f = g.new_frame();
        g.render(5, &mut f);
        assert_eq!(f.before.y, f.after.y);
        assert_eq!(f.before.uv.len(), 1920 * 1080 / 2);
        for (a, b) in f.before.uv.iter().zip(f.after.uv.iter()) {
            assert_eq!(*b, invert_chroma(*a));
        }
        assert_ne!(f.before.uv, f.after.uv);
    }

    #[test]
    fn patches_decode_to_their_reference() {
        let g = Generator::new(1920, 1080);
        let mut f = g.new_frame();
        g.render(3, &mut f);
        for (i, p) in PATCHES.iter().enumerate() {
            let (x, y) = g.layout.patch_center(i);
            for (pic, reference) in [(&f.before, p.reference_before()), (&f.after, p.reference_after())] {
                let yy = pic.y[y * 1920 + x];
                let uv = (y / 2) * 1920 + (x / 2) * 2;
                let rgb = nv12_to_rgb(yy, pic.uv[uv], pic.uv[uv + 1]);
                for c in 0..3 {
                    assert!((rgb[c] - reference[c] as f64).abs() <= 2.0, "{} {:?} vs {:?}", p.name, rgb, reference);
                }
            }
        }
        // Reference for "after" differs from "before" for every coloured patch.
        assert_ne!(PATCHES[1].reference_before(), PATCHES[1].reference_after());
    }

    #[test]
    fn bars_scroll_by_even_steps_and_the_sweep_is_one_pixel() {
        let g = Generator::new(1920, 1080);
        for n in 0..400 {
            assert_eq!(g.scroll(n) % 2, 0);
        }
        assert_eq!(g.scroll(1), 6);
        let mut f = g.new_frame();
        g.render(10, &mut f);
        let (r0, _) = g.layout.bar_rows();
        let r = r0 + 100;
        let x = g.sweep_x(10, r);
        assert_eq!(f.before.y[r * 1920 + x], 235);
        let neighbours = [f.before.y[r * 1920 + (x + 1) % 1920], f.before.y[r * 1920 + (x + 1919) % 1920]];
        // bars include 191-grey (luma 180) so the line stands out only by its luma 235; check the line pixel is the lone 235
        let count = f.before.y[r * 1920..(r + 1) * 1920].iter().filter(|v| **v == 235).count();
        assert_eq!(count, 1, "neighbours {neighbours:?}");
    }

    #[cfg(windows)]
    #[test]
    fn producer_runs_at_60_fps() {
        use std::sync::atomic::AtomicU64;
        let count = Arc::new(AtomicU64::new(0));
        let c2 = count.clone();
        let (mut src, mut out) = Source::start(960, 540, move |_, _| {
            c2.fetch_add(1, Ordering::Relaxed);
        });
        std::thread::sleep(std::time::Duration::from_millis(1050));
        src.stop();
        let n = count.load(Ordering::Relaxed);
        assert!((50..=62).contains(&n), "{n} frames in ~1 s");
        assert!(out.update());
        let f = out.output_buffer();
        assert_eq!(decode_frame_number(&f.before.y, 960), Some(f.frame as u32));
    }
}

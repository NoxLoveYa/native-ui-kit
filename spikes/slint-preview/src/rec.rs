//! Per-frame records (QPC ticks), the CSV, and the end-of-run summary.

use nv12_source::{qpc_freq, qpc_to_us};
use std::fmt::Write as _;

#[derive(Clone, Copy, Default)]
pub struct Row {
    pub seq: u32,
    /// Frame number decoded from the luma header of the picture that was uploaded, -1 for a redraw without a new frame.
    pub frame: i64,
    pub new: u8,
    /// 1 on the frame that ran the colour read-back (excluded from the statistics).
    pub flag: u8,
    pub t_arrive: i64,
    pub t_before: i64,
    pub t_upload_done: i64,
    pub t_after_render: i64,
    /// After the `write_texture` calls only (before the pass is encoded and submitted); 0 on a redraw without a new frame.
    pub t_planes_done: i64,
}

impl Row {
    pub fn planes_us(&self) -> f64 {
        qpc_to_us(self.t_planes_done - self.t_before)
    }
    pub fn busy_us(&self) -> f64 {
        qpc_to_us(self.t_after_render - self.t_before)
    }
    pub fn upload_us(&self) -> f64 {
        qpc_to_us(self.t_upload_done - self.t_before)
    }
    pub fn latency_us(&self) -> f64 {
        qpc_to_us(self.t_after_render - self.t_arrive)
    }
}

#[derive(Default)]
pub struct Recorder {
    pub rows: Vec<Row>,
    pub pending: Option<Row>,
    pub seq: u32,
    /// Frames whose decoded number differs from the published one (a torn or wrong upload).
    pub mismatches: u32,
}

pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

impl Recorder {
    pub fn new(capacity: usize) -> Self {
        Recorder { rows: Vec::with_capacity(capacity), ..Default::default() }
    }

    pub fn begin(&mut self, t_before: i64, frame: i64, new: bool, t_arrive: i64) {
        self.seq += 1;
        self.pending = Some(Row { seq: self.seq, frame, new: new as u8, flag: 0, t_arrive, t_before, ..Default::default() });
    }

    /// One line for the toolbar: the last ~1 s.
    pub fn live(&self) -> String {
        let new: Vec<&Row> = self.rows.iter().rev().filter(|r| r.new == 1).take(60).collect();
        if new.len() < 2 {
            return "waiting for frames".into();
        }
        let span = qpc_to_us(new[0].t_after_render - new[new.len() - 1].t_after_render) / 1e6;
        let fps = (new.len() - 1) as f64 / span.max(1e-6);
        let busy = sorted(new.iter().map(|r| r.busy_us() / 1000.0).collect());
        let last = new[0].frame;
        format!("frame {last}  {fps:.1} fps  ui {:.2} ms (p95 {:.2})", percentile(&busy, 0.5), percentile(&busy, 0.95))
    }

    pub fn write_csv(&self, path: &str) -> std::io::Result<()> {
        let mut s = String::with_capacity(self.rows.len() * 96);
        s.push_str("seq,frame,new,flag,t_arrive,t_before,t_upload_done,t_after_render,ui_busy_us,upload_us,latency_us,planes_us\n");
        for r in &self.rows {
            let _ = writeln!(
                s,
                "{},{},{},{},{},{},{},{},{:.1},{:.1},{:.1},{:.1}",
                r.seq, r.frame, r.new, r.flag, r.t_arrive, r.t_before, r.t_upload_done, r.t_after_render,
                r.busy_us(), r.upload_us(), if r.new == 1 { r.latency_us() } else { 0.0 },
                if r.new == 1 { r.planes_us() } else { 0.0 }
            );
        }
        std::fs::write(path, s)
    }

    /// Statistics over frames shown after `warmup_s`, excluding flagged rows.
    pub fn summary(&self, warmup_s: f64) -> String {
        let mut out = String::new();
        let Some(first) = self.rows.first() else { return "no rows".into() };
        let cut = first.t_before + (warmup_s * qpc_freq() as f64) as i64;
        let used: Vec<&Row> = self.rows.iter().filter(|r| r.t_before >= cut && r.flag == 0).collect();
        let new: Vec<&Row> = used.iter().copied().filter(|r| r.new == 1).collect();
        let extra = used.len() - new.len();
        let _ = writeln!(out, "rows total {}  after warm-up {}  new-frame rows {}  extra redraws {}", self.rows.len(), used.len(), new.len(), extra);
        if new.len() < 2 {
            return out;
        }
        let (f0, f1) = (new[0].frame, new[new.len() - 1].frame);
        let expected = (f1 - f0 + 1) as usize;
        let dropped = expected.saturating_sub(new.len());
        let _ = writeln!(
            out,
            "frames {f0}..{f1}: shown {} of {expected} ({:.2}% shown, {dropped} dropped = {:.2}%)  decode mismatches {}",
            new.len(),
            100.0 * new.len() as f64 / expected as f64,
            100.0 * dropped as f64 / expected as f64,
            self.mismatches
        );
        let busy = sorted(new.iter().map(|r| r.busy_us() / 1000.0).collect());
        let upload = sorted(new.iter().map(|r| r.upload_us() / 1000.0).collect());
        let lat = sorted(new.iter().map(|r| r.latency_us() / 1000.0).collect());
        let wake = sorted(new.iter().map(|r| qpc_to_us(r.t_before - r.t_arrive) / 1000.0).collect());
        let ivl = sorted(new.windows(2).map(|w| qpc_to_us(w[1].t_after_render - w[0].t_after_render) / 1000.0).collect());
        let line = |name: &str, v: &[f64]| {
            format!(
                "{name:28} median {:7.3}  p95 {:7.3}  p99 {:7.3}  max {:7.3}  (ms)\n",
                percentile(v, 0.5), percentile(v, 0.95), percentile(v, 0.99), percentile(v, 1.0)
            )
        };
        out.push_str(&line("ui busy (before..after)", &busy));
        let planes = sorted(new.iter().map(|r| r.planes_us() / 1000.0).collect());
        out.push_str(&line("  upload+submit (before..up)", &upload));
        out.push_str(&line("    write_texture x4 only", &planes));
        out.push_str(&line("latency (arrive..after)", &lat));
        out.push_str(&line("  wake (arrive..before)", &wake));
        out.push_str(&line("after-render interval", &ivl));
        out
    }
}

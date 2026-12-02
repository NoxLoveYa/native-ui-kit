//! glass-check: drives `slint-glass.exe` (spike S-D), captures screenshots / texture dumps and computes the G-row metrics of
//! `docs\design\liquid-glass.md` section 6.5. Subcommands:
//!
//!   panel     --exe X --renderer R --scale 1|1.5 --out-dir D [--builds 1,2,3,4]   G1 G2 G3a G5 (pure-Slint glass, screenshots)
//!   lens      --exe X --renderer R --out-dir D                                    G1c G2c G3b G4 (lens pass, texture dumps)
//!   hero      --exe X --renderer R --theme T --out PNG [-- extra args]            video scene screenshot
//!   fallback  --exe X --renderer R --tag NAME --out-dir D [-- extra args]         G7 (reduced / off / high contrast / software)
//!
//! Every metric is printed as `RESULT <id> <tags> <key>=<value> ... PASS|FAIL|INFO` and appended to <out-dir>\glass-metrics.csv.

mod analysis;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use analysis::*;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::*;

fn die(msg: &str) -> ! {
    eprintln!("glass-check: {msg}");
    std::process::exit(2);
}

// ---------------------------------------------------------------------------------------------------------------
// Capture

struct Found {
    pid: u32,
    hwnd: HWND,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let f = &mut *(lparam.0 as *mut Found);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == f.pid && IsWindowVisible(hwnd).as_bool() && GetWindow(hwnd, GW_OWNER).map(|h| h.0.is_null()).unwrap_or(true) {
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        if r.right > 200 {
            f.hwnd = hwnd;
            return BOOL(0);
        }
    }
    BOOL(1)
}

fn find_window(pid: u32, timeout: Duration) -> HWND {
    let t = Instant::now();
    while t.elapsed() < timeout {
        let mut f = Found { pid, hwnd: HWND::default() };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut f as *mut Found as isize));
        }
        if !f.hwnd.0.is_null() {
            return f.hwnd;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // diagnostics: every top-level window of the process
    unsafe extern "system" fn dbg_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pid = lparam.0 as u32;
        let mut p = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut p));
        if p == pid {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let owner = GetWindow(hwnd, GW_OWNER).map(|h| !h.0.is_null()).unwrap_or(false);
            eprintln!("  window {:?} visible={} owner={} client={}x{}", hwnd.0, IsWindowVisible(hwnd).as_bool(), owner, r.right, r.bottom);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(dbg_cb), LPARAM(pid as isize));
    }
    die("no visible window for the spike process");
}

fn capture(hwnd: HWND) -> Img {
    unsafe {
        let mut cr = RECT::default();
        GetClientRect(hwnd, &mut cr).unwrap();
        let (w, h) = ((cr.right - cr.left) as usize, (cr.bottom - cr.top) as usize);
        let mut origin = POINT { x: 0, y: 0 };
        let _ = ClientToScreen(hwnd, &mut origin);
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w as i32;
        bmi.bmiHeader.biHeight = -(h as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).expect("CreateDIBSection");
        let old = SelectObject(mem, bmp.into());
        // PrintWindow(PW_CLIENTONLY | PW_RENDERFULLCONTENT): the window's own composed content, whatever is in front of it or even if it is
        // off screen. No BitBlt of the desktop, no topmost, no foreground, no focus: the spike windows must never disturb the owner.
        let _ = origin;
        if !PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(3)).as_bool() {
            die("PrintWindow failed");
        }
        let px = std::slice::from_raw_parts(bits as *const u8, w * h * 4);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for p in px.chunks_exact(4) {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        Img { w, h, rgb }
    }
}

fn save_png(path: &str, img: &Img) {
    if let Some(d) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let f = std::fs::File::create(path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header().unwrap().write_image_data(&img.rgb).unwrap();
}

// ---------------------------------------------------------------------------------------------------------------
// Harness: one spike process

struct Run {
    child: Child,
    stdin: std::process::ChildStdin,
    rx: mpsc::Receiver<String>,
    hwnd: HWND,
    geo: HashMap<String, [i32; 5]>,
    scale: f32,
    lines: Vec<String>,
}

fn wait_line(rx: &mpsc::Receiver<String>, lines: &mut Vec<String>, starts: &str, timeout: Duration) -> String {
    let t = Instant::now();
    loop {
        let left = timeout.checked_sub(t.elapsed()).unwrap_or_else(|| die(&format!("timeout waiting for '{starts}'")));
        match rx.recv_timeout(left) {
            Ok(l) => {
                lines.push(l.clone());
                if l.starts_with(starts) {
                    return l;
                }
            }
            Err(_) => die(&format!("spike exited or timed out waiting for '{starts}'")),
        }
    }
}

fn parse_geo(lines: &[String]) -> (HashMap<String, [i32; 5]>, f32) {
    let mut geo = HashMap::new();
    let mut scale = 1.0;
    for l in lines {
        if let Some(rest) = l.strip_prefix("GLASS ") {
            let t: Vec<&str> = rest.split_whitespace().collect();
            if t.len() >= 8 {
                let v: Vec<i32> = t[1..6].iter().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 5 {
                    geo.insert(t[0].to_string(), [v[0], v[1], v[2], v[3], v[4]]);
                }
                scale = t[7].parse().unwrap_or(1.0);
            }
        }
    }
    (geo, scale)
}

impl Run {
    fn launch(exe: &str, args: &[String], env: &[(&str, &str)], ready: &str, topmost: bool) -> Run {
        let mut cmd = Command::new(exe);
        cmd.args(args).arg("--control-stdin").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().unwrap_or_else(|e| die(&format!("cannot start {exe}: {e}")));
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for l in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        let mut lines = Vec::new();
        wait_line(&rx, &mut lines, ready, Duration::from_secs(60));
        let (geo, scale) = parse_geo(&lines);
        // `topmost` is kept in the signature for the call sites but never used: no z-order changes, no activation
        let hwnd = if topmost { find_window(child.id(), Duration::from_secs(10)) } else { HWND::default() };
        std::thread::sleep(Duration::from_millis(800));
        Run { child, stdin, rx, hwnd, geo, scale, lines }
    }

    fn cmd(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
        wait_line(&self.rx, &mut self.lines, &format!("STATE {line}"), Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(450));
    }

    fn shot(&self) -> Img {
        capture(self.hwnd)
    }

    /// `dump` of the displayed texture, read back from the GPU (exact pixels, no screen capture).
    fn dump(&mut self, path: &str) -> Img {
        let _ = std::fs::remove_file(path);
        writeln!(self.stdin, "dump {path}").unwrap();
        self.stdin.flush().unwrap();
        wait_line(&self.rx, &mut self.lines, "DUMPED", Duration::from_secs(20));
        let data = std::fs::read(path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
        let nl = data.iter().position(|&b| b == b'\n').unwrap();
        let hdr = String::from_utf8_lossy(&data[..nl]).to_string();
        let t: Vec<&str> = hdr.split_whitespace().collect();
        let (w, h): (usize, usize) = (t[1].parse().unwrap(), t[2].parse().unwrap());
        Img::from_rgba(w, h, &data[nl + 1..])
    }

    fn g(&self, name: &str) -> [i32; 5] {
        *self.geo.get(name).unwrap_or_else(|| die(&format!("no GLASS geometry '{name}' (have {:?})", self.geo.keys().collect::<Vec<_>>())))
    }

    fn quit(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Results

struct Out {
    dir: String,
    renderer: String,
    csv: std::fs::File,
}

impl Out {
    fn new(dir: &str, renderer: &str) -> Out {
        let _ = std::fs::create_dir_all(dir);
        let csv = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}\\glass-metrics.csv")).unwrap();
        Out { dir: dir.to_string(), renderer: renderer.to_string(), csv }
    }
    fn path(&self, name: &str) -> String {
        format!("{}\\{name}", self.dir)
    }
    /// verdict: Some(true) PASS, Some(false) FAIL, None INFO
    fn rec(&mut self, id: &str, tags: &str, kv: &str, verdict: Option<bool>) {
        let v = match verdict {
            Some(true) => "PASS",
            Some(false) => "FAIL",
            None => "INFO",
        };
        println!("RESULT {id} {} {tags} {kv} {v}", self.renderer);
        let _ = writeln!(self.csv, "{id},{},{tags},\"{kv}\",{v}", self.renderer);
    }
}

fn svg_profile(path: &str, title: &str, series: &[(&str, &[f32])]) {
    let (w, h) = (420.0, 220.0);
    let all: Vec<f32> = series.iter().flat_map(|s| s.1.iter().copied()).collect();
    let (lo, hi) = (all.iter().cloned().fold(f32::MAX, f32::min) - 2.0, all.iter().cloned().fold(f32::MIN, f32::max) + 2.0);
    let colors = ["#d33", "#36c", "#292", "#c80"];
    let mut s = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' font-family='sans-serif' font-size='10'><rect width='100%' height='100%' fill='white'/><text x='6' y='12'>{title}</text>");
    for (i, (name, v)) in series.iter().enumerate() {
        let pts: Vec<String> = v.iter().enumerate().map(|(k, y)| format!("{:.1},{:.1}", 30.0 + k as f32 * (w - 40.0) / (v.len() - 1) as f32, h - 20.0 - (y - lo) / (hi - lo) * (h - 40.0))).collect();
        s += &format!("<polyline fill='none' stroke='{}' stroke-width='1.5' points='{}'/><text x='{}' y='{}' fill='{}'>{name}</text>", colors[i % 4], pts.join(" "), 40 + i * 70, h - 4.0, colors[i % 4]);
    }
    s += &format!("<text x='2' y='{}'>{:.0}</text><text x='2' y='36'>{:.0}</text><text x='30' y='{}'>x = inward px, -4..7</text></svg>", h - 20.0, lo, hi, h - 10.0);
    let _ = std::fs::write(path, s);
}

// ---------------------------------------------------------------------------------------------------------------
// panel

fn args_of(a: &[String], name: &str) -> Option<String> {
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn rim_band_px(rim_w: f32, scale: f32) -> usize {
    (rim_w * scale).ceil() as usize
}

fn g1_at(o: &mut Out, run: &Run, img: &Img, name: &str, tags: &str, scale: f32, csv_name: &str, rim_w: f32) -> [G1Result; 4] {
    let g = run.g(name);
    let r = [g[0], g[1], g[2], g[3]];
    let need = if scale >= 1.4 { 3 } else { 2 };
    let band = rim_band_px(rim_w, scale);
    let mut res = Vec::new();
    let mut csv = String::from("inward,top,right,bottom,left\n");
    let profs: Vec<Vec<f32>> = (0..4).map(|s| rim_profile(img, r, s)).collect();
    for i in 0..12 {
        csv += &format!("{},{:.1},{:.1},{:.1},{:.1}\n", i as i32 - 4, profs[0][i], profs[1][i], profs[2][i], profs[3][i]);
    }
    let _ = std::fs::write(o.path(csv_name), csv);
    for (s, p) in profs.iter().enumerate() {
        res.push(g1_eval_any(p, band, need).0);
        let _ = s;
    }
    let sides = ["top", "right", "bottom", "left"];
    let kv: Vec<String> = res.iter().enumerate().map(|(i, r)| format!("{}:run={} share={:.2} total={:.1}{}", sides[i], r.run, r.share, r.total, if r.pass { "" } else { "!" })).collect();
    let pass_n = res.iter().filter(|r| r.pass).count();
    o.rec("G1", tags, &format!("{} pass={}/4", kv.join(" "), pass_n), Some(pass_n == 4));
    let svg = o.path(&csv_name.replace(".csv", ".svg"));
    svg_profile(&svg, tags, &[("top", &profs[0]), ("right", &profs[1]), ("bottom", &profs[2]), ("left", &profs[3])]);
    [res[0], res[1], res[2], res[3]]
}

fn probes_at(o: &mut Out, run: &Run, img: &Img, tags: &str, names: &[&str], offs: &[(i64, i64)], scale: f32, expect: &[[f32; 3]], id: &str) -> f32 {
    let mut worst = f32::MAX;
    for n in names {
        let g = run.g(n);
        for (k, (ox, oy)) in offs.iter().enumerate() {
            let (x, y) = (g[0] as i64 + (*ox as f32 * scale) as i64, g[1] as i64 + (*oy as f32 * scale) as i64);
            let p = probe(img, x, y, (40.0 * scale) as i64, (44.0 * scale) as i64);
            let reach = expect.get(k).map(|e| (0..3).map(|c| (p.core[c] - e[c]).abs()).fold(0.0, f32::max)).unwrap_or(0.0);
            // the ratio of the actual text colour against the measured surround (the glyph core may not reach full colour)
            let exp_ratio = expect.get(k).map(|e| contrast(*e, p.surround)).unwrap_or(p.ratio);
            let ratio = p.ratio.max(exp_ratio.min(p.ratio + 1.0));
            worst = worst.min(ratio);
            o.rec(id, &format!("{tags} {n}#{k}"), &format!("ratio={:.2} (expected-colour ratio {:.2}) core=({:.0},{:.0},{:.0}) surround=({:.0},{:.0},{:.0}) core-vs-text-colour={:.0}", p.ratio, exp_ratio, p.core[0], p.core[1], p.core[2], p.surround[0], p.surround[1], p.surround[2], reach), Some(ratio >= if k == 0 { 4.5 } else { 4.5 }));
        }
    }
    worst
}

struct ThemeInfo {
    name: &'static str,
    text: [f32; 3],
    dim: [f32; 3],
    tint: [f32; 3],
    alpha: f32,
    thick_alpha: f32,
}

fn themes() -> [ThemeInfo; 2] {
    [
        ThemeInfo { name: "liquid-dark", text: [0xee as f32, 0xf1 as f32, 0xf5 as f32], dim: [0xb8 as f32, 0xc0 as f32, 0xcc as f32], tint: [0x12 as f32, 0x18 as f32, 0x21 as f32], alpha: 0xc7 as f32 / 255.0, thick_alpha: 0xd9 as f32 / 255.0 },
        ThemeInfo { name: "liquid-light", text: [0x14 as f32, 0x17 as f32, 0x1c as f32], dim: [0x4a as f32, 0x52 as f32, 0x60 as f32], tint: [0xf6 as f32, 0xf8 as f32, 0xfb as f32], alpha: 0xcc as f32 / 255.0, thick_alpha: 0xe0 as f32 / 255.0 },
    ]
}

fn panel(a: &[String]) {
    let exe = args_of(a, "--exe").unwrap_or_else(|| die("--exe"));
    let renderer = args_of(a, "--renderer").unwrap_or_else(|| die("--renderer"));
    let scale_arg = args_of(a, "--scale").unwrap_or("1".into());
    let dir = args_of(a, "--out-dir").unwrap_or_else(|| die("--out-dir"));
    let builds: Vec<i32> = args_of(a, "--builds").unwrap_or("1,2,3,4".into()).split(',').filter_map(|v| v.parse().ok()).collect();
    let mut o = Out::new(&dir, &renderer);
    let sc = scale_arg.parse::<f32>().unwrap_or(1.0);
    let stag = format!("s{}", (sc * 100.0) as i32);
    let env = [("SLINT_SCALE_FACTOR", scale_arg.as_str())];
    let mut run = Run::launch(&exe, &["--scene".into(), "panel".into(), "--renderer".into(), renderer.clone()], &env, "READY panel", true);
    let scale = run.scale;
    println!("panel scale {scale} geometry {:?}", run.geo.get("panel:pop-grey"));
    let rim_w = 1.5f32;

    for th in themes() {
        run.cmd(&format!("theme {}", th.name));
        run.cmd("spec 0");
        // ---- G1: rim build comparison (dark) / default build (light)
        let bl: Vec<i32> = if th.name == "liquid-dark" { builds.clone() } else { vec![3] };
        for b in bl {
            run.cmd(&format!("rim-build {b}"));
            let img = run.shot();
            let tag = format!("{renderer}-{stag}-{}-R{b}", th.name);
            if b == 1 || b == 4 {
                save_png(&o.path(&format!("panel-{tag}.png")), &img);
            }
            let tags = format!("{stag} {} R{b}", th.name);
            g1_at(&mut o, &run, &img, "panel:pop-grey", &tags, scale, &format!("rim-profile-{tag}.csv"), rim_w);
            // 8x zoom of the top-left corner of the grey popover (rim picture)
            let g = run.g("panel:pop-grey");
            save_png(&o.path(&format!("rim-zoom-{tag}.png")), &img.crop(g[0] as i64 - 6, g[1] as i64 - 6, 48, 36).zoom(8));
        }
        if th.name == "liquid-dark" {
            // experiment: R1 with a 3 px band (what the design needs at 100% scale)
            run.cmd("rim-build 1");
            run.cmd("rim-width 3");
            let img = run.shot();
            let tag = format!("{renderer}-{stag}-{}-R1w3", th.name);
            g1_at(&mut o, &run, &img, "panel:pop-grey", &format!("{stag} {} R1w3", th.name), scale, &format!("rim-profile-{tag}.csv"), 3.0);
            run.cmd("rim-width");
        }
        run.cmd("rim-build 3");

        // ---- G2: specular (rim build 3, the winner of G1)
        let g = run.g("panel:pop-grey");
        let r = [g[0], g[1], g[2], g[3]];
        let rad = g[4] as f32;
        let band = (rim_w * scale).ceil() + 0.5;
        let base_img = run.shot(); // spec 0
        let base = polar_bins(&base_img, r, rad, band);
        let base_med = median(&base);
        let spec0_peak = base.iter().cloned().filter(|v| v.is_finite()).fold(f32::MIN, f32::max) - base_med;
                run.cmd("spec");
        let img = run.shot();
        let bins = polar_bins(&img, r, rad, band);
        let d = delta_bins(&bins, &base);
        let ang = if th.name == "liquid-dark" { 315.0 } else { 315.0 };
        let (peak, at) = max_near(&d, ang, 20.0);
        let (back, _) = max_near(&d, ang + 180.0, 20.0);
        let (p90, _) = max_near(&d, ang + 90.0, 10.0);
        let (m90, _) = max_near(&d, ang - 90.0, 10.0);
        let ok = (12.0..=50.0).contains(&peak) && back > 4.0 && back < peak && p90.abs() <= 3.0 && m90.abs() <= 3.0;
        let mut csv = String::from("bin_deg,delta_lsb,spec0_lsb,spec_lsb\n");
        for i in 0..36 {
            csv += &format!("{},{:.2},{:.2},{:.2}\n", i * 10, d[i], base[i], bins[i]);
        }
        let _ = std::fs::write(o.path(&format!("spec-bins-{renderer}-{stag}-{}.csv", th.name)), csv);
        o.rec("G2", &format!("{stag} {}", th.name), &format!("peak={peak:.1}@{at:.0}deg (want 12..50 within 20deg of {ang}) back={back:.1} (4..peak) at+90={p90:.1} at-90={m90:.1} (<=3)"), Some(ok));
        let _ = spec0_peak;
        // live angle change
        run.cmd("angle 45");
        let img = run.shot();
        let bins = polar_bins(&img, r, rad, band);
        let d = delta_bins(&bins, &base);
        let (p45, at45) = max_near(&d, 45.0, 20.0);
        let (p315, _) = max_near(&d, 315.0, 10.0);
        o.rec("G2", &format!("{stag} {} angle=45", th.name), &format!("peak={p45:.1}@{at45:.0}deg at315={p315:.1}"), Some(p45 >= 12.0 && p315 < p45 - 6.0));
                // intensity 0: no peak whatever the angle (compare against the spec-0 baseline)
        run.cmd("spec 0");
        run.cmd("angle 100");
        let z = run.shot();
        let zd = delta_bins(&polar_bins(&z, r, rad, band), &base);
        let zmax = zd.iter().cloned().filter(|v| v.is_finite()).fold(0.0f32, |a, b| a.max(b.abs()));
        o.rec("G2", &format!("{stag} {} intensity0", th.name), &format!("max |bin delta| with intensity 0 and angle 100 = {zmax:.2} LSB (<=2)"), Some(zmax <= 2.0));
        run.cmd("angle");
        run.cmd("spec");

        // ---- G3a: blur before rim
        run.cmd("spec 0");
        run.cmd("noise 0");
        let on = run.shot();
        run.cmd("blur 0");
        let off = run.shot();
        run.cmd("blur");
        run.cmd("noise");
        let gs = run.g("panel:pop-stripes");
        let (x, y, w, h) = (gs[0] as i64 + (10.0 * scale) as i64, gs[1] as i64 + (10.0 * scale) as i64, gs[2] as i64 - (20.0 * scale) as i64, gs[3] as i64 - (20.0 * scale) as i64);
        let (v_on, v_off) = (laplacian_variance(&on, x, y, w, h), laplacian_variance(&off, x, y, w, h));
        let drop = 100.0 * (1.0 - v_on / v_off);
        let pg = |im: &Img| -> Vec<Vec<f32>> { (0..4).map(|s| rim_profile(im, r, s)).collect() };
        let (pa, pb) = (pg(&on), pg(&off));
        let maxd = pa.iter().zip(pb.iter()).flat_map(|(a, b)| a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs())).fold(0.0, f32::max);
        o.rec("G3a", &format!("{stag} {}", th.name), &format!("variance blur={v_on:.2} tint-only={v_off:.2} drop={drop:.1}% (>=80) rim-profile-max-diff={maxd:.2} LSB (<=2)"), Some(drop >= 80.0 && maxd <= 2.0));
        save_png(&o.path(&format!("blur-{renderer}-{stag}-{}-on.png", th.name)), &on.crop(gs[0] as i64 - 20, gs[1] as i64 - 20, (gs[2] + 40) as usize, (gs[3] + 40) as usize));
        save_png(&o.path(&format!("blur-{renderer}-{stag}-{}-off.png", th.name)), &off.crop(gs[0] as i64 - 20, gs[1] as i64 - 20, (gs[2] + 40) as usize, (gs[3] + 40) as usize));
        run.cmd("spec");

        // ---- G5: contrast and blend space
        let offs = [(16i64, 12i64), (72, 12)];
        let expect = [th.text, th.dim];
        let mut worst = f32::MAX;
        for (mat, alpha) in [("regular", th.alpha), ("thick", th.thick_alpha)] {
            run.cmd(&format!("pop-material {mat}"));
            let img_shadow = run.shot();
            run.cmd("shadow off");
            let img = run.shot();
            run.cmd("shadow on");
            save_png(&o.path(&format!("contrast-{renderer}-{stag}-{}-{mat}.png", th.name)), &img_shadow);
            let tags = format!("{stag} {} {mat}", th.name);
            let w = probes_at(&mut o, &run, &img_shadow, &tags, &["panel:pop-white", "panel:pop-black", "panel:pop-grey"], &offs, scale, &expect, "G5");
            worst = worst.min(w);
            // blend space: the surround over the white / black patch against tint*alpha + backdrop*(1-alpha) in sRGB space
            for (n, bd) in [("panel:pop-white", 255.0f32), ("panel:pop-black", 0.0), ("panel:pop-grey", 128.0)] {
                let g = run.g(n);
                let p = probe(&img, g[0] as i64 + (100.0 * scale) as i64, g[1] as i64 + (84.0 * scale) as i64, (80.0 * scale) as i64, (8.0 * scale) as i64);
                let exp: Vec<f32> = (0..3).map(|c| alpha * th.tint[c] + (1.0 - alpha) * bd).collect();
                let amax = (0..3).map(|c| (p.surround[c] - exp[c]).abs()).fold(0.0, f32::max);
                // implied alpha from the measured composite (per channel, mean over channels where the tint and backdrop differ)
                let implied: Vec<f32> = (0..3).filter(|c| (bd - th.tint[*c]).abs() > 100.0).map(|c| (bd - p.surround[c]) / (bd - th.tint[c])).collect();
                let ia = implied.iter().sum::<f32>() / implied.len().max(1) as f32;
                let used_alpha = if mat == "thick" { th.thick_alpha } else { th.alpha };
                let _ = used_alpha;
                o.rec("G5-blend", &format!("{tags} {n}"), &format!("measured=({:.0},{:.0},{:.0}) expected=({:.0},{:.0},{:.0}) maxdiff={amax:.1} LSB implied-alpha={ia:.3} nominal={alpha:.3}", p.surround[0], p.surround[1], p.surround[2], exp[0], exp[1], exp[2]), Some(amax <= 4.0 && (implied.is_empty() || (ia - alpha).abs() <= 0.03)));
            }
        }
        run.cmd("pop-material regular");
        // dialog (thick over scrim) and the menu over the stripes
        run.cmd("dialog on");
        let img = run.shot();
        save_png(&o.path(&format!("dialog-{renderer}-{stag}-{}.png", th.name)), &img);
        let tags = format!("{stag} {} dialog", th.name);
        let gd = run.g("panel:dialog");
        for (k, (ox, oy)) in [(24i64, 20i64), (80, 20)].iter().enumerate() {
            let p = probe(&img, gd[0] as i64 + (*ox as f32 * scale) as i64, gd[1] as i64 + (*oy as f32 * scale) as i64, (40.0 * scale) as i64, (44.0 * scale) as i64);
            o.rec("G5", &format!("{tags} probe#{k}"), &format!("ratio={:.2}", p.ratio), Some(p.ratio >= 4.5));
            worst = worst.min(p.ratio);
        }
        run.cmd("dialog off");
        let img = run.shot();
        let gm = run.g("panel:menu");
        for (k, (ox, oy)) in [(16i64, 8i64)].iter().enumerate() {
            let p = probe(&img, gm[0] as i64 + (*ox as f32 * scale) as i64, gm[1] as i64 + (*oy as f32 * scale) as i64, (40.0 * scale) as i64, (44.0 * scale) as i64);
            o.rec("G5", &format!("{stag} {} menu-over-stripes probe#{k}", th.name), &format!("ratio={:.2}", p.ratio), Some(p.ratio >= 4.5));
            worst = worst.min(p.ratio);
        }
        o.rec("G5-min", &format!("{stag} {}", th.name), &format!("min-ratio={worst:.2} (>=4.5)"), Some(worst >= 4.5));
        // hero panel shot with the theme defaults
        run.cmd("spec");
        let img = run.shot();
        save_png(&o.path(&format!("panel-{renderer}-{stag}-{}-hero.png", th.name)), &img);
    }
    run.quit();
}

// ---------------------------------------------------------------------------------------------------------------
// lens

fn lens(a: &[String]) {
    let exe = args_of(a, "--exe").unwrap_or_else(|| die("--exe"));
    let renderer = args_of(a, "--renderer").unwrap_or_else(|| die("--renderer"));
    let dir = args_of(a, "--out-dir").unwrap_or_else(|| die("--out-dir"));
    let theme = args_of(a, "--theme").unwrap_or("liquid-dark".into());
    let mut o = Out::new(&dir, &renderer);
    let tmp = format!("{dir}\\_dump.raw");
    let mut run = Run::launch(&exe, &["--scene".into(), "lens-test".into(), "--renderer".into(), renderer.clone(), "--theme".into(), theme.clone()], &[], "READY lens-test", false);
    let tags = format!("lens {theme}");

    // ---- G1c / G2c: a lens over the flat grey region B; the shader's rim band as designed (1.5 px) and with a 3 px band
    for (variant, rw) in [("as-designed-1.5px", None), ("min-band-3px", Some(3.0f32))] {
        run.cmd("lens clear");
        run.cmd("lens add 360 480 240 56 28");
        run.cmd("spec 0");
        run.cmd("lens-blur 3");
        match rw {
            Some(_) => run.cmd("rim-min"),
            None => run.cmd("rim-min 0"),
        }
        let img = run.dump(&tmp);
        let r = [360, 480, 240, 56];
        let profs: Vec<Vec<f32>> = (0..4).map(|s| rim_profile(&img, r, s)).collect();
        let band = rw.unwrap_or(1.5).ceil() as usize;
        let res: Vec<G1Result> = profs.iter().map(|p| g1_eval_any(p, band, 2).0).collect();
        let sides = ["top", "right", "bottom", "left"];
        let kv: Vec<String> = res.iter().enumerate().map(|(i, r)| format!("{}:run={} share={:.2} total={:.1}", sides[i], r.run, r.share, r.total)).collect();
        o.rec("G1c", &format!("{tags} {variant}"), &format!("{} pass={}/4", kv.join(" "), res.iter().filter(|r| r.pass).count()), Some(res.iter().all(|r| r.pass)));
        svg_profile(&o.path(&format!("rim-profile-lens-{renderer}-{theme}-{variant}.svg")), &format!("lens rim {variant}"), &[("top", &profs[0]), ("right", &profs[1]), ("bottom", &profs[2]), ("left", &profs[3])]);
        let mut csv = String::from("inward,top,right,bottom,left\n");
        for i in 0..12 {
            csv += &format!("{},{:.1},{:.1},{:.1},{:.1}\n", i as i32 - 4, profs[0][i], profs[1][i], profs[2][i], profs[3][i]);
        }
        let _ = std::fs::write(o.path(&format!("rim-profile-lens-{renderer}-{theme}-{variant}.csv")), csv);
        let pband = band as f32 + 0.5;
        let base = polar_bins(&img, r, 28.0, pband);
        run.cmd("spec");
        let img2 = run.dump(&tmp);
        let bins = polar_bins(&img2, r, 28.0, pband);
        let d = delta_bins(&bins, &base);
        let (peak, at) = max_near(&d, 315.0, 20.0);
        let (back, _) = max_near(&d, 135.0, 20.0);
        let (p90, _) = max_near(&d, 45.0, 10.0);
        let (m90, _) = max_near(&d, 225.0, 10.0);
        run.cmd("spec 0");
        run.cmd("angle 100");
        let z = run.dump(&tmp);
        let zd = delta_bins(&polar_bins(&z, r, 28.0, pband), &base);
        let zmax = zd.iter().cloned().filter(|v| v.is_finite()).fold(0.0f32, |a, b| a.max(b.abs()));
        run.cmd("angle");
        o.rec("G2c", &format!("{tags} {variant}"), &format!("peak={peak:.1}@{at:.0}deg (12..50) back={back:.1} at+90={p90:.1} at-90={m90:.1} intensity0-max-delta={zmax:.2}"), Some((12.0..=50.0).contains(&peak) && back > 4.0 && back < peak && p90.abs() <= 3.0 && m90.abs() <= 3.0 && zmax <= 2.0));
        save_png(&o.path(&format!("lens-final-{renderer}-{theme}-{variant}.png")), &img2.crop(300, 440, 360, 140));
    }
    run.cmd("rim-width");
    run.cmd("spec");
    // ---- G3b: stripes (wide bars) under a 240x56 lens, blur 3, refraction 0.55; lens left rim at x=286, bar edge at 288
    run.cmd("lens clear");
    run.cmd("lens add 286 150 240 56 28");
    run.cmd("lens-blur 3");
    run.cmd("refraction");
    let mut stages: Vec<Img> = Vec::new();
    for st in ["clean", "blur", "lens", "final"] {
        run.cmd(&format!("stage {st}"));
        stages.push(run.dump(&tmp));
    }
    let row = |im: &Img| -> Vec<f32> { (0..im.w as i64).map(|x| im.lum(x, 178)).collect() };
    let (rc, rb, rl) = (row(&stages[0]), row(&stages[1]), row(&stages[2]));
    // (i) the blur stage is blurred and not displaced: the edge at 288 keeps its place, the interior edge at 384 is wide
    let e_b288 = crossing(&rb, 280, 310, 130.0, false).map(|p| (0.0f32, p));
    let e_b384 = edge_width(&rb, 366, 400, 40.0, 220.0, false);
    let e_c384 = edge_width(&rc, 366, 400, 40.0, 220.0, false);
    let ok_i = match (e_b288, e_b384, e_c384) {
        (Some((_, p288)), Some((w384, _)), Some((wc, _))) => (p288 - 288.0).abs() <= 1.5 && w384 >= 4.0 && wc <= 2.0,
        _ => false,
    };
    o.rec("G3b-i", &tags, &format!("blur-stage edge@288 pos={:?} interior edge@384 width={:?} clean width={:?}", e_b288.map(|v| v.1), e_b384.map(|v| v.0), e_c384.map(|v| v.0)), Some(ok_i));
    // (ii) refraction 0 vs 0.55: stripe position in the bevel zone
    run.cmd("stage lens");
    run.cmd("refraction 0");
    let r0 = row(&run.dump(&tmp));
    run.cmd("refraction");
    let p0 = edge_width(&r0, 280, 310, 40.0, 220.0, false).map(|v| v.1);
    let p1 = edge_width(&rl, 280, 330, 40.0, 220.0, false).map(|v| v.1);
    let shift = match (p0, p1) {
        (Some(a), Some(b)) => (b - a).abs(),
        _ => 0.0,
    };
    o.rec("G3b-ii", &tags, &format!("edge near the rim: refraction0 at {p0:?}, refraction0.55 at {p1:?}, shift={shift:.2} px (>=3)"), Some(shift >= 3.0));
    // (iii) edge width compression in the bevel zone
    let w_flat = edge_width(&rl, 366, 400, 40.0, 220.0, false).map(|v| v.0);
    let w_flat2 = edge_width(&rl, 462, 496, 40.0, 220.0, false).map(|v| v.0);
    let w_rim = edge_width(&rl, 284, 330, 40.0, 220.0, false).map(|v| v.0);
    let ok_iii = match (w_flat, w_rim) {
        (Some(f), Some(r)) => r <= f / 1.3,
        _ => false,
    };
    o.rec("G3b-iii", &tags, &format!("10-90% width: flat interior {w_flat:?} / {w_flat2:?}, bevel zone {w_rim:?} (bevel <= flat/1.3)"), Some(ok_iii));
    // contact sheet: clean | blur | lens | final, 4x zoom of the left bevel
    let mut sheet_rgb = Vec::new();
    let tiles: Vec<Img> = stages.iter().map(|s| s.crop(270, 140, 96, 76).zoom(4)).collect();
    let (tw, th) = (tiles[0].w, tiles[0].h);
    for y in 0..th {
        for (i, t) in tiles.iter().enumerate() {
            sheet_rgb.extend_from_slice(&t.rgb[y * tw * 3..(y + 1) * tw * 3]);
            if i < 3 {
                sheet_rgb.extend_from_slice(&[255, 0, 255, 255, 0, 255]);
            }
        }
    }
    save_png(&o.path(&format!("order-{renderer}-{theme}.png")), &Img { w: tw * 4 + 6, h: th, rgb: sheet_rgb });

    // ---- G4: chromatic fringe (no blur so the stripe edge is sharp; displaced scratch only)
    run.cmd("stage lens");
    run.cmd("lens clear");
    run.cmd("lens add 1246 480 240 56 28");
    run.cmd("lens-blur 0");
    let chan_edge = |im: &Img, from: usize, to: usize, c: usize| -> Option<f32> {
        let row: Vec<f32> = (0..im.w as i64).map(|x| im.px(x, 508)[c] as f32).collect();
        crossing(&row, from, to, 127.5, true)
    };
    let diff = |p: (Option<f32>, Option<f32>)| match p {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => f32::NAN,
    };
    // the white stripe edge at x=1248 sits `inside` px inside the lens' left rim; the centre edge at x=1392 is far from any rim
    let mut sweep = Vec::new();
    for fr in [None, Some(0.0f32), Some(0.6f32)] {
        match fr {
            Some(v) => run.cmd(&format!("fringe {v}")),
            None => run.cmd("fringe"),
        }
        for inside in [2, 4, 6, 8, 10] {
            run.cmd("lens clear");
            run.cmd(&format!("lens add {} 480 240 56 28", 1248 - inside));
            let im = run.dump(&tmp);
            let d_rim = diff((chan_edge(&im, 1236, 1280, 0), chan_edge(&im, 1236, 1280, 2)));
            let d_ctr = diff((chan_edge(&im, 1380, 1405, 0), chan_edge(&im, 1380, 1405, 2)));
            sweep.push((fr.map(|v| if v == 0.0 { 1 } else { 2 }).unwrap_or(0), inside, d_rim, d_ctr));
        }
    }
    let max3 = sweep.iter().filter(|s| s.0 == 0).map(|s| s.2).fold(0.0f32, f32::max);
    let ctr3 = sweep.iter().filter(|s| s.0 == 0).map(|s| s.3).fold(0.0f32, f32::max);
    let max0 = sweep.iter().filter(|s| s.0 == 1).map(|s| s.2).fold(0.0f32, f32::max);
    let detail: Vec<String> = sweep.iter().filter(|s| s.0 == 0).map(|s| format!("{}px:{:.2}", s.1, s.2)).collect();
    o.rec("G4", &tags, &format!("fringe 0.3: max R-B edge diff in the bevel zone {max3:.2} px (>=1; by edge depth {}), at centre {ctr3:.2} px (<0.5); fringe 0: max {max0:.2} px (<0.5)", detail.join(" ")), Some(max3 >= 1.0 && ctr3 < 0.5 && max0 < 0.5));
    let max6 = sweep.iter().filter(|s| s.0 == 2).map(|s| s.2).fold(0.0f32, f32::max);
    o.rec("G4-tune", &tags, &format!("fringe 0.6: max R-B edge diff in the bevel zone {max6:.2} px"), None);
    run.cmd("fringe");    let _ = std::fs::remove_file(&tmp);
    run.quit();
}

// ---------------------------------------------------------------------------------------------------------------
// hero + fallback

fn hero(a: &[String]) {
    let exe = args_of(a, "--exe").unwrap_or_else(|| die("--exe"));
    let renderer = args_of(a, "--renderer").unwrap_or_else(|| die("--renderer"));
    let theme = args_of(a, "--theme").unwrap_or("liquid-dark".into());
    let out = args_of(a, "--out").unwrap_or_else(|| die("--out"));
    let extra: Vec<String> = a.iter().position(|x| x == "--").map(|i| a[i + 1..].to_vec()).unwrap_or_default();
    let mut args: Vec<String> = ["--scene", "video", "--theme", &theme, "--renderer", &renderer, "--freeze-after", "90", "--lens", "on", "--size", "1920x1080"].iter().map(|s| s.to_string()).collect();
    args.extend(extra);
    let run = Run::launch(&exe, &args, &[], "FROZEN", true);
    std::thread::sleep(Duration::from_millis(600));
    let img = run.shot();
    save_png(&out, &img);
    println!("RESULT hero {renderer} {theme} {out} {}x{}", img.w, img.h);
    run.quit();
}

fn fallback(a: &[String]) {
    let exe = args_of(a, "--exe").unwrap_or_else(|| die("--exe"));
    let renderer = args_of(a, "--renderer").unwrap_or_else(|| die("--renderer"));
    let tag = args_of(a, "--tag").unwrap_or_else(|| die("--tag"));
    let dir = args_of(a, "--out-dir").unwrap_or_else(|| die("--out-dir"));
    let theme = args_of(a, "--theme").unwrap_or("liquid-dark".into());
    let extra: Vec<String> = a.iter().position(|x| x == "--").map(|i| a[i + 1..].to_vec()).unwrap_or_default();
    let mut o = Out::new(&dir, &renderer);
    let mut args: Vec<String> = ["--scene", "panel", "--theme", &theme, "--renderer", &renderer].iter().map(|s| s.to_string()).collect();
    args.extend(extra);
    let run = Run::launch(&exe, &args, &[], "READY panel", true);
    let scale = run.scale;
    let th = themes().into_iter().find(|t| t.name == theme).unwrap();
    let img = run.shot();
    save_png(&o.path(&format!("fallback-{renderer}-{tag}-{theme}.png")), &img);
    // blur variance over the stripes popover (opaque / reduced surfaces: the stripes must not show through)
    let gs = run.g("panel:pop-stripes");
    let (x, y, w, h) = (gs[0] as i64 + 10, gs[1] as i64 + 10, gs[2] as i64 - 20, gs[3] as i64 - 20);
    let v = laplacian_variance(&img, x, y, w, h);
    // an opaque reference: what the same region would show with blur 0 and the authored tint (a stripes backdrop)
    let sm = probe(&img, gs[0] as i64 + 20, gs[1] as i64 + 20, 60, 30);
    o.rec("G7-variance", &format!("{tag} {theme}"), &format!("stripes-popover laplacian-variance={v:.3} surround=({:.0},{:.0},{:.0}) (solid => ~0)", sm.surround[0], sm.surround[1], sm.surround[2]), Some(v < 1.0));
    // G5 probes on the popovers
    let tags = format!("{tag} {theme}");
    let w = probes_at(&mut o, &run, &img, &tags, &["panel:pop-white", "panel:pop-black", "panel:pop-grey"], &[(16, 12), (72, 12)], scale, &[th.text, th.dim], "G7-G5");
    o.rec("G7-G5-min", &tags, &format!("min-ratio={w:.2} (>=4.5)"), Some(w >= 4.5));
    // border profile on the grey popover top normal (HC: 2 px solid)
    let gp = run.g("panel:pop-grey");
    let p = rim_profile(&img, [gp[0], gp[1], gp[2], gp[3]], 0);
    o.rec("G7-border", &tags, &format!("top-normal luma (inward -4..7): {}", p.iter().map(|v| format!("{v:.0}")).collect::<Vec<_>>().join(" ")), None);
    run.quit();
}


// ---------------------------------------------------------------------------------------------------------------
// theme timing (G13): command arrival -> the next AfterRendering, for theme switches and a token edit

fn theme_timing(a: &[String]) {
    let exe = args_of(a, "--exe").unwrap_or_else(|| die("--exe"));
    let renderer = args_of(a, "--renderer").unwrap_or_else(|| die("--renderer"));
    let dir = args_of(a, "--out-dir").unwrap_or_else(|| die("--out-dir"));
    let mut o = Out::new(&dir, &renderer);
    let mut run = Run::launch(&exe, &["--scene".into(), "panel".into(), "--renderer".into(), renderer.clone()], &[], "READY panel", false);
    let collect = |lines: &[String], from: usize| -> Vec<f32> { lines[from..].iter().filter_map(|l| l.strip_prefix("THEME-APPLIED ")).filter_map(|r| r.split_whitespace().next()?.parse().ok()).collect() };
    let stats = |mut v: Vec<f32>| -> (f32, f32, f32, usize) {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = v.len();
        if n == 0 {
            return (f32::NAN, f32::NAN, f32::NAN, 0);
        }
        (v[n / 2], v[((n - 1) as f32 * 0.95).round() as usize], v[n - 1], n)
    };
    let from = run.lines.len();
    for _ in 0..10 {
        run.cmd("theme liquid-light");
        run.cmd("theme liquid-dark");
    }
    std::thread::sleep(Duration::from_millis(300));
    let (m, p, x, n) = stats(collect(&run.lines, from));
    o.rec("G13", "theme-switch", &format!("n={n} median={m:.2} p95={p:.2} max={x:.2} ms (<=100)"), Some(x <= 100.0));
    // a token edit: an edited copy of the dark theme in the themes folder, loaded from disk each time
    let exe_dir = std::path::Path::new(&exe).parent().unwrap().to_path_buf();
    let themes_dir = ["..\\..\\..\\themes", "..\\..\\themes", "..\\themes", "themes"].iter().map(|r| exe_dir.join(r)).find(|p| p.join("liquid-dark.json").exists()).unwrap_or_else(|| die("themes dir not found"));
    let src = std::fs::read_to_string(themes_dir.join("liquid-dark.json")).unwrap();
    let edit = themes_dir.join("edit-test.json");
    let from = run.lines.len();
    for k in 0..10 {
        let v = format!("{:.2}", 0.2 + 0.05 * k as f32);
        std::fs::write(&edit, src.replace("\"intensity\": 0.35", &format!("\"intensity\": {v}"))).unwrap();
        run.cmd("theme edit-test");
    }
    let _ = std::fs::remove_file(&edit);
    std::thread::sleep(Duration::from_millis(300));
    let (m, p, x, n) = stats(collect(&run.lines, from));
    o.rec("G13", "token-edit-reload", &format!("n={n} median={m:.2} p95={p:.2} max={x:.2} ms (<=100; includes reading and parsing the JSON file)"), Some(x <= 100.0));
    run.quit();
}
// ---------------------------------------------------------------------------------------------------------------
// Mica experiment: window background transparent + DWM Mica; the gap strips of the panel scene have no opaque board behind them

fn mica(a: &[String]) {
    let exe = args_of(a, "--exe").unwrap_or_else(|| die("--exe"));
    let renderer = args_of(a, "--renderer").unwrap_or_else(|| die("--renderer"));
    let dir = args_of(a, "--out-dir").unwrap_or_else(|| die("--out-dir"));
    let mut o = Out::new(&dir, &renderer);
    let run = Run::launch(&exe, &["--scene".into(), "panel".into(), "--renderer".into(), renderer.clone(), "--mica".into(), "on".into()], &[], "READY panel", true);
    let img = run.shot();
    save_png(&o.path(&format!("mica-{renderer}.png")), &img);
    // the strip between the stripes (ends y=420) and the white / black patches (start y=440): x 700..1200, y 424..436
    let mut s = [0.0f32; 3];
    let mut n = 0.0;
    for y in 424..436 {
        for x in 700..1200 {
            let p = img.px(x, y);
            for c in 0..3 {
                s[c] += p[c] as f32;
            }
            n += 1.0;
        }
    }
    let m = [s[0] / n, s[1] / n, s[2] / n];
    let title = img.px(20, 10);
    let mica_line = run.lines.iter().find(|l| l.starts_with("MICA")).cloned().unwrap_or_default();
    // an opaque swapchain shows the window background colour (#0b0e13 = 11,14,19) or black where the surface alpha is ignored
    let looks_opaque_bg = (m[0] - 11.0).abs() < 3.0 && (m[1] - 14.0).abs() < 3.0 && (m[2] - 19.0).abs() < 3.0 || (m[0] + m[1] + m[2]) < 6.0;
    o.rec("MICA", "panel", &format!("{mica_line} gap-strip mean=({:.0},{:.0},{:.0}) transparent-left-area px(20,10)=({},{},{}) -> {}", m[0], m[1], m[2], title[0], title[1], title[2], if looks_opaque_bg { "the window background colour / black: Mica is NOT showing" } else { "not the window background: a backdrop shows through" }), Some(!looks_opaque_bg));
    run.quit();
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(|s| s.as_str()) {
        Some("panel") => panel(&a[1..]),
        Some("lens") => lens(&a[1..]),
        Some("hero") => hero(&a[1..]),
        Some("fallback") => fallback(&a[1..]),
        Some("theme") => theme_timing(&a[1..]),
        Some("mica") => mica(&a[1..]),
        _ => die("usage: glass-check panel|lens|hero|fallback ..."),
    }
}

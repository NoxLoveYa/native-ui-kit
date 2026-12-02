//! Blur check for the preview spikes (DESIGN.md 6.1, "Blur" row).
//!
//! Launches a spike exe that understands `--control-stdin --freeze-after N` and prints `POPOVER x y w h` (client pixels),
//! `FROZEN` and `STATE <cmd>` lines, then for three states of the frosted popover captures the window's client area from
//! the screen (BitBlt) or with PrintWindow, saves PNGs and compares the variance of the Laplacian over a stripe region under
//! the popover (the video's colour bars):
//!
//!   blur   `popover 18`   backdrop-blur 18px over a #10141a99 tint
//!   tint   `popover 0`    the same tint, no blur (the reference the drop is measured against)
//!   none   `popover off`  no popover at all (context only)
//!
//! The content is frozen on one frame so the three captures see the same pixels under the popover.
//!
//! blur-check --exe <spike.exe> --out-prefix <path-prefix> [--renderer NAME] [--size WxH] [--method bitblt|printwindow]
//!            [-- extra spike args]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Shot {
    w: usize,
    h: usize,
    /// RGB, row-major
    rgb: Vec<u8>,
}

fn die(msg: &str) -> ! {
    eprintln!("blur-check: {msg}");
    std::process::exit(2);
}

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
    die("no visible window for the spike process");
}

fn capture(hwnd: HWND, method: &str) -> Shot {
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
        if method == "printwindow" {
            // PW_CLIENTONLY (1) | PW_RENDERFULLCONTENT (2)
            let _ = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(3));
        } else {
            BitBlt(mem, 0, 0, w as i32, h as i32, Some(screen), origin.x, origin.y, SRCCOPY | CAPTUREBLT).expect("BitBlt");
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
        Shot { w, h, rgb }
    }
}

fn save_png(path: &str, w: usize, h: usize, rgb: &[u8]) {
    let f = std::fs::File::create(path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header().unwrap().write_image_data(rgb).unwrap();
}

fn crop(s: &Shot, x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 3);
    for r in y..y + h {
        out.extend_from_slice(&s.rgb[(r * s.w + x) * 3..(r * s.w + x + w) * 3]);
    }
    out
}

/// Variance of the 4-neighbour Laplacian of the luma over the rectangle (its 1-px border is the kernel's margin).
fn laplacian_variance(s: &Shot, x0: usize, y0: usize, w: usize, h: usize) -> f64 {
    let luma = |x: usize, y: usize| {
        let o = (y * s.w + x) * 3;
        0.299 * s.rgb[o] as f64 + 0.587 * s.rgb[o + 1] as f64 + 0.114 * s.rgb[o + 2] as f64
    };
    let mut sum = 0.0;
    let mut sum2 = 0.0;
    let mut n = 0.0;
    for y in y0 + 1..y0 + h - 1 {
        for x in x0 + 1..x0 + w - 1 {
            let l = luma(x - 1, y) + luma(x + 1, y) + luma(x, y - 1) + luma(x, y + 1) - 4.0 * luma(x, y);
            sum += l;
            sum2 += l * l;
            n += 1.0;
        }
    }
    let mean = sum / n;
    sum2 / n - mean * mean
}

fn wait_line(rx: &mpsc::Receiver<String>, starts: &str, timeout: Duration) -> String {
    let t = Instant::now();
    loop {
        let left = timeout.checked_sub(t.elapsed()).unwrap_or_else(|| die(&format!("timeout waiting for '{starts}'")));
        match rx.recv_timeout(left) {
            Ok(l) if l.starts_with(starts) => return l,
            Ok(_) => {}
            Err(_) => die(&format!("spike exited or timed out waiting for '{starts}'")),
        }
    }
}

fn main() {
    let mut exe = None;
    let mut prefix = None;
    let mut renderer = None;
    let mut size = "1920x1080".to_string();
    let mut method = "bitblt".to_string();
    let mut extra: Vec<String> = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--exe" => exe = it.next(),
            "--out-prefix" => prefix = it.next(),
            "--renderer" => renderer = it.next(),
            "--size" => size = it.next().unwrap_or_default(),
            "--method" => method = it.next().unwrap_or_default(),
            "--" => {
                extra.extend(it.by_ref());
            }
            _ => die(&format!("unknown flag {k}")),
        }
    }
    let exe = exe.unwrap_or_else(|| die("--exe required"));
    let prefix = prefix.unwrap_or_else(|| die("--out-prefix required"));
    if let Some(dir) = std::path::Path::new(&prefix).parent() {
        let _ = std::fs::create_dir_all(dir);
    }

    let mut cmd = Command::new(&exe);
    cmd.args(["--compare", "on", "--blur", "on", "--freeze-after", "90", "--no-colour-check", "--control-stdin", "--size", &size]);
    if let Some(r) = &renderer {
        cmd.args(["--renderer", r]);
    }
    cmd.args(&extra).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
    let mut child: Child = cmd.spawn().unwrap_or_else(|e| die(&format!("cannot start {exe}: {e}")));
    let pid = child.id();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            println!("[spike] {l}");
            if tx.send(l).is_err() {
                break;
            }
        }
    });

    let popover_line = wait_line(&rx, "POPOVER", Duration::from_secs(40));
    wait_line(&rx, "FROZEN", Duration::from_secs(40));
    let nums: Vec<usize> = popover_line.split_whitespace().skip(1).take(4).filter_map(|v| v.parse().ok()).collect();
    if nums.len() != 4 {
        die("cannot parse POPOVER line");
    }
    let (px, py, pw, ph) = (nums[0], nums[1], nums[2], nums[3]);
    let hwnd = find_window(pid, Duration::from_secs(10));
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    std::thread::sleep(Duration::from_millis(800));

    // stripe region: inside the popover, over the colour bars (video rows >= 2 blocks = 128 px; the popover starts 24 px below
    // the video top, so popover-relative rows 112.. are bars at 1080p; at 540p the blocks are half as big, rows 56..).
    let src_h: usize = size.split('x').nth(1).and_then(|v| v.parse().ok()).unwrap_or(1080);
    let bars_from = if src_h >= 1000 { 112 } else { 64 };
    let (sx, sy, sw, sh) = (px + 8, py + bars_from, pw - 16, ph - bars_from - 8);

    let mut results = Vec::new();
    for (name, cmdline) in [("blur", "popover 18"), ("tint", "popover 0"), ("none", "popover off")] {
        writeln!(stdin, "{cmdline}").unwrap();
        stdin.flush().unwrap();
        wait_line(&rx, &format!("STATE {cmdline}"), Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(800));
        let shot = capture(hwnd, &method);
        if px + pw > shot.w || py + ph > shot.h {
            die(&format!("popover rect {px},{py} {pw}x{ph} is outside the {}x{} client area", shot.w, shot.h));
        }
        let var = laplacian_variance(&shot, sx, sy, sw, sh);
        let full = format!("{prefix}-{name}.png");
        let part = format!("{prefix}-{name}-popover.png");
        save_png(&full, shot.w, shot.h, &shot.rgb);
        // crop with a 40 px margin so the popover edge and its surroundings show
        let (cx, cy) = (px.saturating_sub(40), py.saturating_sub(40));
        let (cw, ch) = ((pw + 80).min(shot.w - cx), (ph + 80).min(shot.h - cy));
        save_png(&part, cw, ch, &crop(&shot, cx, cy, cw, ch));
        println!("{name:5}: Laplacian variance over stripe region ({sx},{sy} {sw}x{sh}) = {var:.2}   {full}  {part}");
        results.push(var);
    }
    let (blur, tint, none) = (results[0], results[1], results[2]);
    let drop = 100.0 * (1.0 - blur / tint);
    println!("RESULT blur-check method={method} blur={blur:.2} tint_only={tint:.2} no_popover={none:.2}");
    println!("RESULT blur-drop vs tint-only (same rectangle, radius 0): {drop:.1}%  ({})", if drop >= 80.0 { "PASS >= 80%" } else { "FAIL < 80%" });
    println!("RESULT blur-drop vs no popover: {:.1}%", 100.0 * (1.0 - blur / none));
    let _ = child.kill();
    let _ = child.wait();
}

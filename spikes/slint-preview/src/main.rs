//! Spike S-A: Slint 1080p60 NV12 preview with split compare and a frosted popover. See ../README.md.

mod gpu;
mod rec;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpu::{Gpu, SplitState};
use nv12_source::{decode_frame_number, qpc_now, Layout, PairFrame, Source};
use rec::Recorder;
use slint::wgpu_30::{wgpu, WGPUConfiguration, WGPUSettings};

slint::include_modules!();

static FROZEN: AtomicBool = AtomicBool::new(false);

struct Args {
    compare: bool,
    blur: bool,
    width: usize,
    height: usize,
    seconds: Option<f64>,
    out: Option<String>,
    renderer: Option<String>,
    backend: String,
    warmup: f64,
    freeze_after: Option<i64>,
    colour_check: bool,
    control_stdin: bool,
    /// Scripted split drag at 60 Hz through the pointer handler's code path (`move-split`).
    drag: bool,
    /// Window only: no producer, no textures, no rendering notifier (private-bytes baseline).
    empty: bool,
    /// Skip `require_wgpu_30` (the renderer's own graphics backend); only meaningful with `--empty`.
    no_wgpu: bool,
    /// `write` (queue.write_texture, default) or `staging` (persistent mapped staging ring + copy_buffer_to_texture).
    upload: String,
    /// Print a committed-memory region report (VirtualQuery) at 8 s and at exit.
    vmstats: bool,
    /// Every 100 ms a `TRACE <qpc> <private bytes> <working set>` line from a helper thread, plus `WINEVENT <qpc> <event>` lines
    /// for focus / occlusion / resize / scale-factor events and `RENDERSTATE` lines for Slint rendering-state changes.
    trace: bool,
    /// `device.poll(Poll)` once per frame in the write_texture path (the staging path already does it).
    poll: bool,
    /// Number of slots of the staging ring (--upload staging).
    ring: usize,
}

fn parse_args() -> Args {
    let mut a = Args {
        compare: true,
        blur: false,
        width: 1920,
        height: 1080,
        seconds: None,
        out: None,
        renderer: None,
        backend: "dx12".into(),
        warmup: 2.0,
        freeze_after: None,
        colour_check: true,
        control_stdin: false,
        drag: false,
        empty: false,
        no_wgpu: false,
        upload: "write".into(),
        vmstats: false,
        trace: false,
        poll: false,
        ring: gpu::DEFAULT_RING,
    };
    let mut it = std::env::args().skip(1);
    let onoff = |v: &str| matches!(v, "on" | "true" | "1");
    while let Some(k) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| die(&format!("{k} needs a value")));
        match k.as_str() {
            "--compare" => a.compare = onoff(&val()),
            "--blur" => a.blur = onoff(&val()),
            "--size" => {
                let v = val();
                let (w, h) = v.split_once('x').unwrap_or_else(|| die("--size WxH"));
                a.width = w.parse().unwrap_or_else(|_| die("--size WxH"));
                a.height = h.parse().unwrap_or_else(|_| die("--size WxH"));
            }
            "--seconds" => a.seconds = Some(val().parse().unwrap_or_else(|_| die("--seconds N"))),
            "--out" => a.out = Some(val()),
            "--renderer" => a.renderer = Some(val()),
            "--backend" => a.backend = val(),
            "--warmup" => a.warmup = val().parse().unwrap_or_else(|_| die("--warmup S")),
            "--freeze-after" => a.freeze_after = Some(val().parse().unwrap_or_else(|_| die("--freeze-after N"))),
            "--no-colour-check" => a.colour_check = false,
            "--control-stdin" => a.control_stdin = true,
            "--drag-split" => a.drag = true,
            "--empty" => a.empty = true,
            "--no-wgpu" => a.no_wgpu = true,
            "--vmstats" => a.vmstats = true,
            "--trace" => a.trace = true,
            "--poll" => a.poll = true,
            "--ring" => a.ring = val().parse().unwrap_or_else(|_| die("--ring N")),
            "--upload" => {
                a.upload = val();
                if a.upload != "write" && a.upload != "staging" {
                    die("--upload write|staging");
                }
            }
            "-h" | "--help" => {
                println!(
                    "slint-preview [--compare on|off] [--blur on|off] [--size 1920x1080|960x540] [--seconds N] [--out frames.csv]\n\
                     \x20             [--renderer skia|femtovg-wgpu] [--backend dx12|vulkan|auto] [--warmup S] [--freeze-after FRAME] [--no-colour-check] [--control-stdin]\n\
                     \x20             [--drag-split] [--empty] [--no-wgpu] [--upload write|staging] [--vmstats] [--trace] [--poll] [--ring N]\n\
                     Keys: B toggles the popover, O turns the bar, arrows move it 1% (Shift 10%)."
                );
                std::process::exit(0);
            }
            other => die(&format!("unknown flag {other}")),
        }
    }
    a
}

fn die(msg: &str) -> ! {
    eprintln!("slint-preview: {msg}");
    std::process::exit(2);
}

fn default_renderer() -> &'static str {
    if cfg!(feature = "skia") {
        "skia"
    } else {
        "femtovg-wgpu"
    }
}

/// `(private bytes, working set)` of this process.
fn memory() -> (u64, u64) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
    c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), c.cb);
    }
    (c.PrivateUsage as u64, c.WorkingSetSize as u64)
}

fn mem_log(t0: std::time::Instant, label: &str) {
    let (p, w) = memory();
    println!("MEM {:7.2}s {label:28} private {:7.1} MB  working set {:7.1} MB", t0.elapsed().as_secs_f64(), p as f64 / 1048576.0, w as f64 / 1048576.0);
}

/// Committed memory by kind (VirtualQuery walk) and the largest private regions: what the "Private Bytes" figure is made of.
fn vm_report(label: &str) {
    use windows::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_IMAGE, MEM_MAPPED, MEM_PRIVATE};
    let (mut private, mut image, mut mapped) = (0u64, 0u64, 0u64);
    let mut big: Vec<(u64, u64)> = Vec::new(); // (size, base)
    let mut hist = [0u64; 5]; // <64K, <1M, <4M, <16M, >=16M (private committed bytes)
    let mut addr: usize = 0;
    loop {
        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        let n = unsafe { VirtualQuery(Some(addr as *const _), &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) };
        if n == 0 {
            break;
        }
        let size = mbi.RegionSize as u64;
        if mbi.State == MEM_COMMIT {
            if mbi.Type == MEM_PRIVATE {
                private += size;
                big.push((size, mbi.BaseAddress as u64));
                let b = match size { s if s < 65536 => 0, s if s < 1 << 20 => 1, s if s < 4 << 20 => 2, s if s < 16 << 20 => 3, _ => 4 };
                hist[b] += size;
            } else if mbi.Type == MEM_IMAGE {
                image += size;
            } else if mbi.Type == MEM_MAPPED {
                mapped += size;
            }
        }
        let next = (mbi.BaseAddress as usize).wrapping_add(mbi.RegionSize);
        if next <= addr {
            break;
        }
        addr = next;
    }
    let mb = |v: u64| v as f64 / 1048576.0;
    println!("VM {label}: committed private {:.1} MB, image {:.1} MB, mapped {:.1} MB", mb(private), mb(image), mb(mapped));
    println!(
        "VM {label}: private committed by region size: <64K {:.1}  <1M {:.1}  <4M {:.1}  <16M {:.1}  >=16M {:.1} (MB)",
        mb(hist[0]), mb(hist[1]), mb(hist[2]), mb(hist[3]), mb(hist[4])
    );
    big.sort_by(|a, b| b.0.cmp(&a.0));
    let top: Vec<String> = big.iter().take(14).map(|(s, a)| format!("{:.1}@{a:x}", mb(*s))).collect();
    println!("VM {label}: largest private regions (MB@base): {}", top.join(" "));
}

struct Preview {
    gpu: Gpu,
    layout: Layout,
    output: triple_buffer::Output<PairFrame>,
    last_state: Option<SplitState>,
    have_frame: bool,
    shown: u32,
    colour_done: bool,
    compare: bool,
    colour_check: bool,
    freeze_after: Option<i64>,
    print_geometry: bool,
}

fn main() {
    let args = parse_args();
    let renderer = args.renderer.clone().unwrap_or_else(|| default_renderer().to_string());
    let t_proc = std::time::Instant::now();
    mem_log(t_proc, "start");

    // 1. renderer + wgpu device
    let mut settings = WGPUSettings::default();
    settings.backends = match args.backend.as_str() {
        "dx12" => wgpu::Backends::DX12,
        "vulkan" => wgpu::Backends::VULKAN,
        "auto" => wgpu::Backends::all(),
        other => die(&format!("unknown --backend {other}")),
    };
    settings.power_preference = wgpu::PowerPreference::HighPerformance;
    let selector = slint::BackendSelector::new().renderer_name(renderer.clone());
    let selected = if args.no_wgpu && args.empty {
        selector.select()
    } else {
        selector.require_wgpu_30(WGPUConfiguration::Automatic(settings)).select()
    };
    if let Err(e) = selected {
        eprintln!("RESULT select-failed renderer={renderer}: {e}");
        std::process::exit(3);
    }
    mem_log(t_proc, "after-select");

    let app = App::new().unwrap_or_else(|e| die(&format!("App::new: {e}")));
    mem_log(t_proc, "after-App::new");
    app.set_compare(args.compare);
    app.set_blur_on(args.blur);
    app.set_aspect(args.width as f32 / args.height as f32);
    app.set_renderer_label(format!("{renderer}  {}x{}  compare {}", args.width, args.height, if args.compare { "on" } else { "off" }).into());

    let secs = args.seconds.unwrap_or(0.0);
    let recorder = Rc::new(RefCell::new(Recorder::new(((secs + 5.0) * 125.0) as usize + 2000)));

    // 3. producer: every new frame asks the UI thread for one redraw
    let weak = app.as_weak();
    let (mut source, output) = if args.empty {
        (None, None)
    } else {
        let (s, o) = Source::start(args.width, args.height, move |_, _| {
            if FROZEN.load(Ordering::Relaxed) {
                return;
            }
            let _ = weak.upgrade_in_event_loop(|app| app.window().request_redraw());
        });
        (Some(s), Some(o))
    };
    mem_log(t_proc, "after-source-start");

    // 2. rendering notifier
    let mut preview: Option<Preview> = None;
    let mut output = output;
    let (width, height) = (args.width as u32, args.height as u32);
    let app_weak = app.as_weak();
    let rec = recorder.clone();
    let (compare, colour_check, freeze_after) = (args.compare, args.colour_check, args.freeze_after);
    let setup_error = Rc::new(RefCell::new(None::<String>));
    let setup_error2 = setup_error.clone();
    let upload_staging = (args.upload == "staging").then_some(args.ring.max(2));
    let (poll_each_frame, trace) = (args.poll, args.trace);
    // (frame no., private before upload, after upload, after draw) of the frame being rendered; printed by AfterRendering (`--trace`, first 200 frames)
    let mut mf = (0u32, 0u64, 0u64, 0u64);
    let notifier = if args.empty {
        Ok(())
    } else {
        app.window()
        .set_rendering_notifier(move |state, api| match state {
            slint::RenderingState::RenderingSetup => {
                if let slint::GraphicsAPI::WGPU30 { instance: _, device, queue, .. } = api {
                    mem_log(t_proc, "rendering-setup");
                    let t = qpc_now();
                    let mut g = Gpu::new(device, queue, width, height, upload_staging);
                    g.poll = poll_each_frame;
                    if trace {
                        println!("RENDERSTATE {} RenderingSetup", qpc_now());
                    }
                    mem_log(t_proc, "after-Gpu::new");
                    println!("RESULT setup-ok wgpu device+queue received; pipeline built in {:.1} ms", nv12_source::qpc_to_us(qpc_now() - t) / 1000.0);
                    // set the imported image once
                    match slint::Image::try_from(g.output.clone()) {
                        Ok(img) => {
                            if let Some(app) = app_weak.upgrade() {
                                app.set_frame(img);
                            }
                            println!("RESULT import-ok Image::try_from(wgpu::Texture) succeeded (Rgba8Unorm {width}x{height})");
                        }
                        Err(e) => {
                            println!("RESULT import-failed {e:?}");
                            *setup_error2.borrow_mut() = Some(format!("import failed: {e:?}"));
                        }
                    }
                    preview = Some(Preview {
                        gpu: g,
                        layout: Layout::new(width as usize, height as usize),
                        output: output.take().expect("output"),
                        last_state: None,
                        have_frame: false,
                        shown: 0,
                        colour_done: false,
                        compare,
                        colour_check,
                        freeze_after,
                        print_geometry: true,
                    });
                } else {
                    println!("RESULT setup-no-wgpu graphics api is not WGPU30");
                    *setup_error2.borrow_mut() = Some("graphics API is not WGPU30".into());
                }
            }
            slint::RenderingState::BeforeRendering => {
                let t_before = qpc_now();
                let (Some(p), Some(app)) = (preview.as_mut(), app_weak.upgrade()) else { return };
                let new = !FROZEN.load(Ordering::Relaxed) && p.output.update();
                let mut frame_no = -1i64;
                let mut t_arrive = 0i64;
                let mut t_planes = 0i64;
                if new {
                    let f = p.output.output_buffer();
                    t_arrive = f.t_publish;
                    let pic = if p.compare { &f.before } else { &f.after };
                    match decode_frame_number(&pic.y, p.layout.width) {
                        Some(n) => {
                            frame_no = n as i64;
                            if n as u64 != f.frame {
                                rec.borrow_mut().mismatches += 1;
                            }
                        }
                        None => rec.borrow_mut().mismatches += 1,
                    }
                    let m0 = if trace && p.shown < 200 { memory().0 } else { 0 };
                    p.gpu.upload(f, p.compare);
                    t_planes = qpc_now();
                    if m0 != 0 {
                        mf = (p.shown + 1, m0, memory().0, 0);
                    }
                    p.have_frame = true;
                    p.shown += 1;
                    if p.shown == 1 {
                        mem_log(t_proc, "first-frame");
                    }
                }
                let st = SplitState { pair: p.compare, pos: app.get_split(), horizontal: app.get_horizontal() };
                if p.have_frame && (new || p.last_state != Some(st)) {
                    p.gpu.draw(st);
                    p.last_state = Some(st);
                    if mf.0 != 0 {
                        mf.3 = memory().0;
                    }
                }
                let t_up = qpc_now();
                let mut flag = 0;
                if new && p.colour_check && !p.colour_done && p.shown >= 30 {
                    p.colour_done = true;
                    flag = 1;
                    p.gpu.colour_check(p.compare, &p.layout);
                }
                if new && p.print_geometry && p.shown >= 30 {
                    p.print_geometry = false;
                    let s = app.window().scale_factor();
                    let (x, y, w, h) = (app.get_pop_x() * s, app.get_pop_y() * s, app.get_pop_w() * s, app.get_pop_h() * s);
                    println!("POPOVER {} {} {} {} scale {s}", x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32);
                }
                if let Some(fa) = p.freeze_after {
                    if frame_no >= fa && !FROZEN.swap(true, Ordering::Relaxed) {
                        println!("FROZEN at frame {frame_no}");
                    }
                }
                let mut r = rec.borrow_mut();
                r.begin(t_before, frame_no, new, t_arrive);
                if let Some(row) = r.pending.as_mut() {
                    row.t_upload_done = t_up;
                    row.t_planes_done = t_planes;
                    row.flag = flag;
                }
            }
            slint::RenderingState::AfterRendering => {
                let t = qpc_now();
                if mf.0 != 0 {
                    let mb = |v: u64| v as f64 / 1048576.0;
                    println!("MF frame {} private MB: before-upload {:.1} after-upload {:.1} after-draw {:.1} after-render {:.1}", mf.0, mb(mf.1), mb(mf.2), mb(mf.3), mb(memory().0));
                    mf.0 = 0;
                }
                let mut r = rec.borrow_mut();
                if let Some(mut row) = r.pending.take() {
                    row.t_after_render = t;
                    r.rows.push(row);
                }
            }
            slint::RenderingState::RenderingTeardown => {
                if trace {
                    println!("RENDERSTATE {} RenderingTeardown", qpc_now());
                }
                if let Some((u, f)) = preview.as_ref().and_then(|p| p.gpu.staging_counts()) {
                    println!("STAGING uploads {u} fallbacks-to-write_texture {f}");
                }
                preview = None;
            }
            _ => {}
        })
    };
    notifier.unwrap_or_else(|e| {
        println!("RESULT notifier-failed {e:?}");
        die(&format!("set_rendering_notifier: {e:?}"))
    });

    // Remote control for the blur check: lines on stdin, `popover <radius px>` or `popover off`. Echoes `STATE ...`.
    if args.control_stdin {
        let weak = app.as_weak();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let line = line.trim().to_string();
                let w = weak.clone();
                let l2 = line.clone();
                let _ = w.upgrade_in_event_loop(move |app| {
                    match l2.strip_prefix("popover ") {
                        Some("off") => app.set_blur_on(false),
                        Some(r) => {
                            app.set_popover_blur(r.parse::<f32>().unwrap_or(18.0));
                            app.set_blur_on(true);
                        }
                        None => {}
                    }
                    println!("STATE {l2}");
                });
            }
        });
    }

    // stats text at 4 Hz
    let stats_timer = slint::Timer::default();
    {
        let rec = recorder.clone();
        let w = app.as_weak();
        stats_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(250), move || {
            if let Some(app) = w.upgrade() {
                app.set_stats(rec.borrow().live().into());
            }
        });
    }
    // Scripted split drag: 60 Hz pointer moves, sweeping the bar over 0.05..0.95 of the picture every 4 s, through the same
    // Slint function the TouchArea's `moved` handler calls. Each tick also dirties the split, so Slint redraws.
    let drag_timer = slint::Timer::default();
    if args.drag {
        let w = app.as_weak();
        let t0 = std::time::Instant::now();
        drag_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_micros(16_667), move || {
            if let Some(app) = w.upgrade() {
                let phase = (t0.elapsed().as_secs_f32() / 4.0).fract();
                let tri = if phase < 0.5 { phase * 2.0 } else { 2.0 - phase * 2.0 };
                let pos = 0.05 + 0.90 * tri;
                if app.get_horizontal() {
                    app.invoke_move_split(0.0, pos * app.get_video_h());
                } else {
                    app.invoke_move_split(pos * app.get_video_w(), 0.0);
                }
            }
        });
    }
    if args.vmstats {
        slint::Timer::single_shot(std::time::Duration::from_secs(8), || vm_report("t=8s"));
    }
    if let Some(s) = args.seconds {
        slint::Timer::single_shot(std::time::Duration::from_secs_f64(s), || {
            let _ = slint::quit_event_loop();
        });
    }

    if let Err(e) = app.show() {
        println!("RESULT show-failed {e}");
        die(&format!("show: {e}"));
    }
    // physical size: picture 1:1 plus the toolbar
    let scale = app.window().scale_factor();
    let toolbar = (48.0 * scale).round() as u32;
    app.window().set_size(slint::PhysicalSize::new(args.width as u32, args.height as u32 + toolbar));

    mem_log(t_proc, "after-show");
    if args.trace {
        use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
        app.window().on_winit_window_event(|_w, ev| {
            use winit::event::WindowEvent as E;
            let name = match ev {
                E::Focused(b) => Some(format!("Focused({b})")),
                E::Occluded(b) => Some(format!("Occluded({b})")),
                E::Resized(s) => Some(format!("Resized({}x{})", s.width, s.height)),
                E::ScaleFactorChanged { scale_factor, .. } => Some(format!("ScaleFactorChanged({scale_factor})")),
                E::CloseRequested => Some("CloseRequested".to_string()),
                E::Destroyed => Some("Destroyed".to_string()),
                _ => None,
            };
            if let Some(n) = name {
                println!("WINEVENT {} {n}", qpc_now());
            }
            EventResult::Propagate
        });
        std::thread::spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let (p, w) = memory();
            println!("TRACE {} {p} {w}", qpc_now());
        });
    }
    let (priv0, ws0) = memory();
    let t_start = std::time::Instant::now();
    let res = slint::run_event_loop();
    let elapsed = t_start.elapsed().as_secs_f64();
    let (priv1, ws1) = memory();
    mem_log(t_proc, "exit");
    if args.vmstats {
        vm_report("exit");
    }
    if let Some(s) = source.as_mut() {
        s.stop();
    }

    println!("---- summary: renderer {renderer}, {}x{}, compare {}, blur {}, scale {scale}, ran {elapsed:.1}s", args.width, args.height, args.compare, args.blur);
    print!("{}", recorder.borrow().summary(args.warmup));
    if let Some(source) = &source {
        let s = source.stats.clone();
        let produced = s.produced.load(Ordering::Relaxed);
        println!(
            "producer: {produced} frames, mean render {:.3} ms, late(>2ms) {}, worst lateness {:.2} ms",
            s.render_ns.load(Ordering::Relaxed) as f64 / produced.max(1) as f64 / 1e6,
            s.late.load(Ordering::Relaxed),
            s.max_late_us.load(Ordering::Relaxed) as f64 / 1000.0
        );
    }
    println!(
        "memory at start: private {:.1} MB, working set {:.1} MB; at exit: private {:.1} MB, working set {:.1} MB (source ring {:.1} MB included)",
        priv0 as f64 / 1048576.0, ws0 as f64 / 1048576.0, priv1 as f64 / 1048576.0, ws1 as f64 / 1048576.0,
        if args.empty { 0.0 } else { (args.width * args.height * 3 * 3) as f64 / 1048576.0 }
    );
    if let Some(p) = &args.out {
        if let Some(dir) = std::path::Path::new(p).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match recorder.borrow().write_csv(p) {
            Ok(()) => println!("wrote {p}"),
            Err(e) => eprintln!("cannot write {p}: {e}"),
        }
    }
    if let Err(e) = res {
        eprintln!("event loop error: {e}");
        std::process::exit(1);
    }
    let failed = setup_error.borrow().clone();
    if let Some(e) = failed {
        eprintln!("setup error: {e}");
        std::process::exit(4);
    }
}

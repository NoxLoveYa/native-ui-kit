//! Spike S-D: liquid glass in Slint 1.19.1. See ../../docs/design/liquid-glass.md section 6 and results\glass\glass-summary.md.
//!
//! Scenes: `panel` (the test board, pure-Slint glass), `video` (S-A NV12 pipeline + hero glass + lenses over the video),
//! `lens-test` (a synthetic texture with Rust-defined lenses, for G1c/G2c/G3b/G4).

mod appearance;
mod pattern;
mod rec;
mod theme;
#[cfg(feature = "lens")]
mod lens;
#[cfg(feature = "video")]
mod video;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use nv12_source::qpc_now;
use slint::{ComponentHandle, Model};
use theme::{resolve, Context, Effective, Quality, Rgba, Theme};

slint::include_modules!();

static FROZEN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Scene {
    Panel,
    Video,
    LensTest,
}

struct Args {
    scene: Scene,
    theme: String,
    renderer: Option<String>,
    backend: String,
    width: usize,
    height: usize,
    /// physical window size override (`--window 2560x1440`)
    window: Option<(u32, u32)>,
    seconds: Option<f64>,
    warmup: f64,
    out: Option<String>,
    freeze_after: Option<i64>,
    control_stdin: bool,
    rim: i32,
    count: i32,
    lens: bool,
    hero: bool,
    popover: bool,
    place: i32,
    meters: bool,
    glass: Quality,
    simulate: Option<String>,
    upload: String,
    compare: bool,
    dialog: bool,
    mica: bool,
    /// create the window inactive (no focus, no foreground) and set WS_EX_NOACTIVATE; default on
    no_activate: bool,
    /// physical window position; default far off screen so a test window never covers the owner's desktop or game; None = OS default
    position: Option<(i32, i32)>,
}

fn die(msg: &str) -> ! {
    eprintln!("slint-glass: {msg}");
    std::process::exit(2);
}

fn default_renderer() -> &'static str {
    if cfg!(feature = "skia") {
        "skia"
    } else if cfg!(feature = "femtovg-wgpu") {
        "femtovg-wgpu"
    } else {
        "software"
    }
}

fn parse_args() -> Args {
    let mut a = Args {
        scene: Scene::Panel,
        theme: "liquid-dark".into(),
        renderer: None,
        backend: "dx12".into(),
        width: 1920,
        height: 1080,
        window: None,
        seconds: None,
        warmup: 5.0,
        out: None,
        freeze_after: None,
        control_stdin: false,
        rim: 3,
        count: 0,
        lens: true,
        hero: true,
        popover: true,
        place: 1,
        meters: false,
        glass: Quality::Full,
        simulate: None,
        upload: "auto".into(),
        compare: true,
        dialog: false,
        mica: false,
        no_activate: true,
        position: Some((-20000, -20000)),
    };
    let onoff = |v: &str| matches!(v, "on" | "true" | "1");
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| die(&format!("{k} needs a value")));
        match k.as_str() {
            "--scene" => {
                a.scene = match val().as_str() {
                    "panel" => Scene::Panel,
                    "video" => Scene::Video,
                    "lens-test" => Scene::LensTest,
                    o => die(&format!("unknown scene {o}")),
                }
            }
            "--theme" => a.theme = val(),
            "--renderer" => a.renderer = Some(val()),
            "--backend" => a.backend = val(),
            "--size" => {
                let v = val();
                let (w, h) = v.split_once('x').unwrap_or_else(|| die("--size WxH"));
                a.width = w.parse().unwrap_or_else(|_| die("--size WxH"));
                a.height = h.parse().unwrap_or_else(|_| die("--size WxH"));
            }
            "--window" => {
                let v = val();
                let (w, h) = v.split_once('x').unwrap_or_else(|| die("--window WxH"));
                a.window = Some((w.parse().unwrap_or_else(|_| die("--window WxH")), h.parse().unwrap_or_else(|_| die("--window WxH"))));
            }
            "--seconds" => a.seconds = Some(val().parse().unwrap_or_else(|_| die("--seconds N"))),
            "--warmup" => a.warmup = val().parse().unwrap_or_else(|_| die("--warmup S")),
            "--out" => a.out = Some(val()),
            "--freeze-after" => a.freeze_after = Some(val().parse().unwrap_or_else(|_| die("--freeze-after N"))),
            "--control-stdin" => a.control_stdin = true,
            "--rim" => a.rim = val().parse().unwrap_or_else(|_| die("--rim 1|2|3")),
            "--count" => a.count = val().parse().unwrap_or_else(|_| die("--count N")),
            "--lens" => a.lens = onoff(&val()),
            "--hero" => a.hero = onoff(&val()),
            "--popover" => a.popover = onoff(&val()),
            "--place" => a.place = if val() == "app" { 0 } else { 1 },
            "--meters" => a.meters = onoff(&val()),
            "--compare" => a.compare = onoff(&val()),
            "--dialog" => a.dialog = onoff(&val()),
            "--mica" => a.mica = onoff(&val()),
            "--no-activate" => a.no_activate = onoff(&val()),
            "--position" => {
                let v = val();
                a.position = if v == "visible" {
                    None
                } else {
                    let (x, y) = v.split_once(',').unwrap_or_else(|| die("--position X,Y|visible"));
                    Some((x.parse().unwrap_or_else(|_| die("--position X,Y")), y.parse().unwrap_or_else(|_| die("--position X,Y"))))
                }
            }
            "--glass" => {
                a.glass = match val().as_str() {
                    "full" => Quality::Full,
                    "reduced" => Quality::Reduced,
                    "off" => Quality::Off,
                    o => die(&format!("unknown --glass {o}")),
                }
            }
            "--simulate" => a.simulate = Some(val()),
            "--upload" => a.upload = val(),
            "-h" | "--help" => {
                println!("slint-glass [--scene panel|video|lens-test] [--theme liquid-dark|liquid-light] [--rim 1|2|3] [--renderer NAME] [--size WxH] [--window WxH]\n  [--count N] [--lens on|off] [--hero on|off] [--popover on|off] [--place app|stripes] [--meters on|off] [--glass full|reduced|off]\n  [--simulate transparency-off|high-contrast] [--seconds N] [--warmup S] [--out frames.csv] [--freeze-after F] [--control-stdin] [--upload write|staging|auto]\n  Keys: D dialog, B popover, F5 reload theme, O turn the bar, arrows move it.");
                std::process::exit(0);
            }
            other => die(&format!("unknown flag {other}")),
        }
    }
    a
}

// ---------------------------------------------------------------------------------------------------------------
// Shared state (UI thread only)

#[derive(Default, Clone)]
struct Overrides {
    blur: Option<f32>,
    spec: Option<f32>,
    angle: Option<f32>,
    refraction: Option<f32>,
    fringe: Option<f32>,
    lens_blur: Option<f32>,
    rim_width: Option<f32>,
    noise: Option<f32>,
    no_shadow: bool,
    /// minimum physical rim band of a lens in px (default 3: a 1.5 px band cannot hold a gradient at 100% scale)
    rim_min: Option<f32>,
}

struct State {
    themes_dir: std::path::PathBuf,
    theme_name: String,
    theme: Theme,
    ctx: Context,
    sim: appearance::Appearance,
    sim_active: bool,
    rim_build: i32,
    ov: Overrides,
    eff: Effective,
    lens_on: bool,
    stage: u32,
    /// lens-test: x, y, w, h, r in texture px
    test_lenses: Vec<[f32; 5]>,
    lens_dirty: bool,
    dump: Option<String>,
    t_cmd: Option<i64>,
    scene: Scene,
    meters: Option<Rc<slint::VecModel<f32>>>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(s.borrow_mut().as_mut().expect("state")))
}

fn col(c: Rgba) -> slint::Color {
    slint::Color::from_argb_u8(c.0[3], c.0[0], c.0[1], c.0[2])
}

fn level(l: &theme::EffLevel) -> Level {
    Level { blur: l.blur, tint: col(l.tint), sheen: l.sheen, spec: l.spec }
}

fn load_theme(dir: &std::path::Path, name: &str) -> Result<Theme, String> {
    let p = dir.join(format!("{name}.json"));
    let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    Theme::from_json(&s)
}

impl State {
    fn effective_theme(&self) -> Theme {
        let mut t = self.theme.clone();
        if let Some(b) = self.ov.blur {
            t.kit.glass.levels.regular.blur = b;
            t.kit.glass.levels.thick.blur = b;
        }
        if let Some(s) = self.ov.spec {
            t.kit.glass.specular.intensity = s;
        }
        if let Some(a) = self.ov.angle {
            t.kit.glass.specular.angle = a;
        }
        if let Some(w) = self.ov.rim_width {
            t.kit.glass.rim.width = w;
        }
        if let Some(n) = self.ov.noise {
            t.kit.glass.noise = n;
        }
        if self.ov.no_shadow {
            t.kit.glass.shadow.color = t.kit.glass.shadow.color.with_alpha(0.0);
        }
        t
    }
    fn recompute(&mut self) {
        let t = self.effective_theme();
        self.eff = resolve(&t, &self.ctx);
    }
}

fn push_globals(app: &App, e: &Effective, rim_build: i32, lens_active: bool) {
    let g = app.global::<G>();
    g.set_quality(e.quality_code);
    g.set_rim_build(rim_build);
    g.set_flat_border(e.flat_border);
    g.set_radius_surface(e.radius_surface);
    g.set_radius_control(e.radius_control);
    g.set_pill(e.pill);
    g.set_text(col(e.text));
    g.set_dim(col(e.dim));
    g.set_accent(col(e.accent));
    g.set_text_on_glass(col(e.text_on_glass));
    g.set_dim_on_glass(col(e.dim_on_glass));
    g.set_hc_border(col(e.hc_border));
    g.set_scrim(col(e.scrim));
    g.set_noise(e.noise);
    g.set_rim_width(e.rim_width);
    g.set_rim_inner(col(e.rim_inner));
    g.set_rim_mid(col(e.rim_mid));
    g.set_rim_end(col(e.rim_end));
    g.set_rim_outer(col(e.rim_outer));
    g.set_spec_color(col(e.spec_color));
    g.set_spec_intensity(e.spec_intensity);
    g.set_spec_angle(e.spec_angle);
    g.set_spec_spread(e.spec_spread);
    g.set_spec_back(e.spec_back);
    g.set_shadow_color(col(e.shadow.color));
    g.set_shadow_blur(e.shadow.blur);
    g.set_shadow_dy(e.shadow.offset_y);
    g.set_regular(level(&e.regular));
    g.set_thick(level(&e.thick));
    g.set_lite(level(&e.lite));
    g.set_clear(level(&e.clear));
    g.set_solid(level(&e.solid));
    g.set_lens_active(lens_active);
}

fn apply(app: &App) {
    with_state(|s| {
        s.recompute();
        let active = cfg!(feature = "lens") && s.lens_on && s.eff.lens_enabled && s.scene != Scene::Panel;
        push_globals(app, &s.eff, s.rim_build, active);
        s.lens_dirty = true;
        for n in &s.eff.notes {
            println!("NOTE {n}");
        }
    });
    app.window().request_redraw();
}

/// `GLASS <scene>:<name> x y w h r` in physical client pixels.
fn print_geo(app: &App) {
    let sc = app.window().scale_factor();
    let p = |prefix: &str, m: slint::ModelRc<Geo>| {
        for g in m.iter() {
            println!("GLASS {prefix}:{} {} {} {} {} {} scale {sc}", g.name, (g.x * sc).round() as i32, (g.y * sc).round() as i32, (g.w * sc).round() as i32, (g.h * sc).round() as i32, (g.r * sc).round() as i32);
        }
    };
    p("panel", app.get_panel_geo());
    p("video", app.get_video_geo());
    p("lens", app.get_lens_rects());
}

fn command(app: &App, line: &str) {
    let mut it = line.split_whitespace();
    let Some(cmd) = it.next() else { return };
    let arg = it.next();
    let argf = |a: Option<&str>| a.and_then(|v| v.parse::<f32>().ok());
    let t_cmd = qpc_now();
    match cmd {
        "theme" => {
            let name = arg.unwrap_or("liquid-dark").to_string();
            with_state(|s| match load_theme(&s.themes_dir, &name) {
                Ok(t) => {
                    s.theme = t;
                    s.theme_name = name;
                    s.t_cmd = Some(t_cmd);
                }
                Err(e) => println!("ERROR {e}"),
            });
            apply(app);
        }
        "reload" => {
            with_state(|s| {
                // F5 cycles liquid-dark <-> liquid-light; `reload` re-reads the current file when a stdin client sends `reload same`
                let next = if arg == Some("same") { s.theme_name.clone() } else if s.theme_name == "liquid-dark" { "liquid-light".to_string() } else { "liquid-dark".to_string() };
                match load_theme(&s.themes_dir, &next) {
                    Ok(t) => {
                        s.theme = t;
                        s.theme_name = next;
                        s.t_cmd = Some(t_cmd);
                    }
                    Err(e) => println!("ERROR {e}"),
                }
            });
            apply(app);
        }
        "blur" => {
            with_state(|s| s.ov.blur = argf(arg));
            apply(app);
        }
        "spec" => {
            with_state(|s| s.ov.spec = argf(arg));
            apply(app);
        }
        "angle" => {
            with_state(|s| s.ov.angle = argf(arg));
            apply(app);
        }
        "rim-width" => {
            with_state(|s| s.ov.rim_width = argf(arg));
            apply(app);
        }
        "rim-min" => {
            with_state(|s| s.ov.rim_min = argf(arg));
            apply(app);
        }
        "noise" => {
            with_state(|s| s.ov.noise = argf(arg));
            apply(app);
        }
        "shadow" => {
            with_state(|s| s.ov.no_shadow = arg == Some("off"));
            apply(app);
        }
        "rim-build" => {
            with_state(|s| s.rim_build = arg.and_then(|v| v.parse().ok()).unwrap_or(1));
            apply(app);
        }
        "refraction" => {
            with_state(|s| s.ov.refraction = argf(arg));
            apply(app);
        }
        "fringe" => {
            with_state(|s| s.ov.fringe = argf(arg));
            apply(app);
        }
        "lens-blur" => {
            with_state(|s| s.ov.lens_blur = argf(arg));
            apply(app);
        }
        "quality" => {
            let q = match arg {
                Some("reduced") => Quality::Reduced,
                Some("off") => Quality::Off,
                _ => Quality::Full,
            };
            with_state(|s| s.ctx.app_quality = q);
            apply(app);
        }
        "simulate" => {
            let name = arg.unwrap_or("none").to_string();
            with_state(|s| {
                let base = appearance::Appearance { transparency: true, high_contrast: false };
                match appearance::simulate(&name, base) {
                    Some(a) => {
                        s.sim = a;
                        s.sim_active = name != "none";
                        s.ctx.transparency_enabled = a.transparency;
                        s.ctx.high_contrast = a.high_contrast;
                        s.t_cmd = Some(t_cmd);
                    }
                    None => println!("ERROR unknown simulate {name}"),
                }
            });
            apply(app);
        }
        "stage" => {
            #[cfg(feature = "lens")]
            with_state(|s| s.stage = lens::stage_from_name(arg.unwrap_or("final")).unwrap_or(0));
            apply(app);
        }
        "lens" => {
            // lens clear | lens add x y w h [r]
            let rest: Vec<&str> = it.collect();
            with_state(|s| match arg {
                Some("clear") => s.test_lenses.clear(),
                Some("add") => {
                    let v: Vec<f32> = rest.iter().filter_map(|x| x.parse().ok()).collect();
                    if v.len() >= 4 {
                        let r = v.get(4).copied().unwrap_or(v[3] / 2.0).min(v[2] / 2.0).min(v[3] / 2.0);
                        s.test_lenses.push([v[0], v[1], v[2], v[3], r]);
                    }
                }
                _ => {}
            });
            apply(app);
        }
        "dialog" => {
            match arg {
                Some("on") => app.set_dialog_open(true),
                Some("off") => app.set_dialog_open(false),
                _ => app.set_dialog_open(!app.get_dialog_open()),
            }
        }
        "popover" => match arg {
            Some("on") => app.set_popover_open(true),
            Some("off") => app.set_popover_open(false),
            _ => app.set_popover_open(!app.get_popover_open()),
        },
        "pop-material" => app.set_pop_material(if arg == Some("thick") { 1 } else { 0 }),
        "place" => app.set_place(if arg == Some("app") { 0 } else { 1 }),
        "split" => {
            if let Some(v) = argf(arg) {
                app.set_split(v);
            }
        }
        "meters" => {
            // meters on|off is decided at start (the timer); here only the values can be frozen
        }
        "dump" => {
            if let Some(p) = arg {
                with_state(|s| s.dump = Some(p.to_string()));
                app.window().request_redraw();
            }
        }
        "geo" => print_geo(app),
        "ping" => {}
        other => println!("ERROR unknown command {other}"),
    }
    println!("STATE {line}");
}

// ---------------------------------------------------------------------------------------------------------------

/// WS_EX_NOACTIVATE on the window: clicks and programmatic activation attempts never give it the foreground.
#[cfg(windows)]
fn set_no_activate(app: &App) {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
    app.window().with_winit_window(|w| {
        if let Ok(h) = w.window_handle() {
            if let RawWindowHandle::Win32(h) = h.as_raw() {
                let hwnd = HWND(h.hwnd.get() as *mut _);
                unsafe {
                    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
                }
                println!("NOACTIVATE set");
            }
        }
    });
}
/// Window material experiment: DWM system backdrop Mica + the client area extended into the frame (needs a transparent surface).
#[cfg(windows)]
fn apply_mica(app: &App) {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE};
    use windows::Win32::UI::Controls::MARGINS;
    app.window().with_winit_window(|w| {
        if let Ok(h) = w.window_handle() {
            if let RawWindowHandle::Win32(h) = h.as_raw() {
                let hwnd = HWND(h.hwnd.get() as *mut _);
                unsafe {
                    let backdrop: i32 = 2; // DWMSBT_MAINWINDOW = Mica
                    let r1 = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&backdrop as *const i32).cast(), 4);
                    let dark: i32 = 1;
                    let r2 = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const i32).cast(), 4);
                    let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
                    let r3 = DwmExtendFrameIntoClientArea(hwnd, &m);
                    println!("MICA backdrop {r1:?} dark {r2:?} extend {r3:?}");
                }
            }
        }
    });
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

#[cfg(feature = "video")]
mod render {
    use super::*;
    use crate::video::{dump_texture, pattern_texture, Gpu, SplitState};
    use nv12_source::{decode_frame_number, Layout, PairFrame, Source};
    use slint::wgpu_30::wgpu;

    pub struct Preview {
        pub gpu: Option<Gpu>,
        pub layout: Option<Layout>,
        pub output: Option<triple_buffer::Output<PairFrame>>,
        pub clean: wgpu::Texture,
        #[cfg(feature = "lens")]
        pub lens: Option<crate::lens::LensCompositor>,
        pub device: wgpu::Device,
        pub queue: wgpu::Queue,
        pub last_state: Option<SplitState>,
        pub have_frame: bool,
        pub shown: u32,
        pub compare: bool,
        pub freeze_after: Option<i64>,
        pub scene: Scene,
        pub width: u32,
        pub height: u32,
    }

    pub fn setup(device: &wgpu::Device, queue: &wgpu::Queue, args: &SetupArgs, output: Option<triple_buffer::Output<PairFrame>>) -> Result<(Preview, slint::Image), String> {
        let (w, h) = (args.width, args.height);
        let (gpu, layout, clean) = if args.scene == Scene::LensTest {
            let px = pattern::rgba(w, h);
            (None, None, pattern_texture(device, queue, w, h, &px))
        } else {
            let g = Gpu::new(device, queue, w, h, args.staging);
            let c = g.output.clone();
            (Some(g), Some(Layout::new(w as usize, h as usize)), c)
        };
        #[cfg(feature = "lens")]
        let lens = if args.lens { Some(crate::lens::LensCompositor::new(device, queue, &clean)) } else { None };
        #[cfg(feature = "lens")]
        let shown_tex = lens.as_ref().map(|l| l.shown.clone()).unwrap_or_else(|| clean.clone());
        #[cfg(not(feature = "lens"))]
        let shown_tex = clean.clone();
        let img = slint::Image::try_from(shown_tex).map_err(|e| format!("import failed: {e:?}"))?;
        Ok((
            Preview {
                gpu,
                layout,
                output,
                clean,
                #[cfg(feature = "lens")]
                lens,
                device: device.clone(),
                queue: queue.clone(),
                last_state: None,
                have_frame: args.scene == Scene::LensTest,
                shown: 0,
                compare: args.compare,
                freeze_after: args.freeze_after,
                scene: args.scene,
                width: w,
                height: h,
            },
            img,
        ))
    }

    pub struct SetupArgs {
        pub scene: Scene,
        pub width: u32,
        pub height: u32,
        pub staging: Option<usize>,
        pub lens: bool,
        pub compare: bool,
        pub freeze_after: Option<i64>,
    }

    #[cfg(feature = "lens")]
    fn lens_u(e: &Effective, ov: &Overrides, comp: &crate::lens::LensCompositor, rect: [f32; 4], radius: f32, k: f32, stage: u32) -> crate::lens::LensU {
        let lv = &e.clear;
        let sigma = ov.lens_blur.unwrap_or(lv.blur) * k;
        let depth = e.lens.depth * k;
        let refr = ov.refraction.unwrap_or(e.lens.refraction);
        let fringe = ov.fringe.unwrap_or(e.lens.fringe);
        let shadow_blur = e.shadow.blur * k * 0.5;
        let spec_int = e.spec_intensity * lv.spec;
        crate::lens::LensU {
            rect,
            shape: [radius, depth, refr, fringe],
            misc: [sigma, e.noise, (e.rim_width * k).max(ov.rim_min.unwrap_or(3.0)), stage as f32],
            tint: lv.tint.f4(),
            sheen: [lv.sheen, spec_int, e.spec_angle.to_radians(), e.spec_spread.to_radians()],
            spec2: [e.spec_back, e.shadow.color.alpha() * 0.8, shadow_blur, 0.0],
            rim_in: e.rim_inner.f4(),
            rim_mid: e.rim_mid.f4(),
            rim_end: e.rim_end.f4(),
            rim_out: e.rim_outer.f4(),
            spec_col: e.spec_color.f4(),
            foot: comp.footprint(rect, depth, sigma, shadow_blur),
        }
    }

    /// One BeforeRendering step: upload and draw the NV12 frame, then the lens pass. Returns (new frame, frame number, t_arrive, t_planes, t_up).
    pub fn before(p: &mut Preview, app: &App, rec_mismatch: &mut u32) -> (bool, i64, i64, i64, i64) {
        let new = p.scene == Scene::Video && !FROZEN.load(Ordering::Relaxed) && p.output.as_mut().map(|o| o.update()).unwrap_or(false);
        let mut frame_no = -1i64;
        let mut t_arrive = 0i64;
        let mut t_planes = 0i64;
        if new {
            let o = p.output.as_ref().expect("output");
            let f = o.output_buffer();
            let layout = p.layout.expect("layout");
            t_arrive = f.t_publish;
            let pic = if p.compare { &f.before } else { &f.after };
            match decode_frame_number(&pic.y, layout.width) {
                Some(n) => {
                    frame_no = n as i64;
                    if n as u64 != f.frame {
                        *rec_mismatch += 1;
                    }
                }
                None => *rec_mismatch += 1,
            }
            p.gpu.as_ref().expect("gpu").upload(f, p.compare);
            t_planes = qpc_now();
            p.have_frame = true;
            p.shown += 1;
        }
        let st = SplitState { pair: p.compare, pos: app.get_split(), horizontal: app.get_horizontal() };
        let mut drew = false;
        if p.scene == Scene::Video && p.have_frame && (new || p.last_state != Some(st)) {
            p.gpu.as_ref().expect("gpu").draw(st);
            p.last_state = Some(st);
            drew = true;
        }
        // the lens pass: whenever the clean picture changed or a lens moved / a token changed
        #[cfg(feature = "lens")]
        if let Some(lc) = p.lens.as_mut() {
            let (dirty, stage, lenses): (bool, u32, Vec<crate::lens::LensU>) = with_state(|s| {
                let dirty = s.lens_dirty;
                s.lens_dirty = false;
                let mut v = Vec::new();
                if s.eff.lens_enabled {
                    let stage = s.stage;
                    if p.scene == Scene::LensTest {
                        for r in &s.test_lenses {
                            v.push(lens_u(&s.eff, &s.ov, lc, [r[0], r[1], r[2], r[3]], r[4], 1.0, stage));
                        }
                    } else if app.get_show_lens() {
                        let (vx, vy, vw) = (app.get_video_x(), app.get_video_y(), app.get_video_w());
                        let k = lc.width as f32 / vw.max(1.0);
                        for (i, g) in app.get_lens_rects().iter().enumerate() {
                            if i == 0 && !p.compare {
                                continue;
                            }
                            let rect = [(g.x - vx) * k, (g.y - vy) * k, g.w * k, g.h * k];
                            v.push(lens_u(&s.eff, &s.ov, lc, rect, g.r * k, k, stage));
                        }
                    }
                }
                (dirty, s.stage, v)
            });
            if dirty || drew || new {
                lc.encode_and_submit(&lenses, stage);
            }
        }
        let _ = drew;
        let t_up = qpc_now();
        // dump request
        let req = with_state(|s| s.dump.take());
        if let Some(path) = req {
            #[cfg(feature = "lens")]
            let tex = p.lens.as_ref().map(|l| l.shown.clone()).unwrap_or_else(|| p.clean.clone());
            #[cfg(not(feature = "lens"))]
            let tex = p.clean.clone();
            match dump_texture(&p.device, &p.queue, &tex, &path) {
                Ok((w, h)) => println!("DUMPED {path} {w} {h}"),
                Err(e) => println!("ERROR dump {e}"),
            }
        }
        (new, frame_no, t_arrive, t_planes, t_up)
    }

    pub fn start_source(width: usize, height: usize, weak: slint::Weak<App>) -> (Source, triple_buffer::Output<PairFrame>) {
        Source::start(width, height, move |_, _| {
            if FROZEN.load(Ordering::Relaxed) {
                return;
            }
            let _ = weak.upgrade_in_event_loop(|app| app.window().request_redraw());
        })
    }
}

fn main() {
    let args = parse_args();
    let renderer = args.renderer.clone().unwrap_or_else(|| default_renderer().to_string());
    let t_proc = std::time::Instant::now();
    let _ = t_proc;

    #[cfg(not(feature = "video"))]
    if args.scene != Scene::Panel {
        die("this build has no video feature: only --scene panel");
    }

    // 1. renderer (+ wgpu device)
    let selector = slint::BackendSelector::new().renderer_name(renderer.clone());
    // Window attributes at creation: inactive (winit then shows it with SW_SHOWNOACTIVATE, so it never takes focus or the foreground),
    // a far off-screen position, and the Mica system backdrop for --mica. Never SetForegroundWindow / BringWindowToTop / SendInput here.
    let selector = {
        let (no_activate, position, mica) = (args.no_activate, args.position, args.mica);
        selector.with_winit_window_attributes_hook(move |mut attrs| {
            use slint::winit_030::winit::dpi::PhysicalPosition;
            use slint::winit_030::winit::platform::windows::{BackdropType, WindowAttributesExtWindows};
            if no_activate {
                attrs = attrs.with_active(false);
            }
            if let Some((x, y)) = position {
                attrs = attrs.with_position(PhysicalPosition::new(x, y));
            }
            if mica {
                attrs = attrs.with_system_backdrop(BackdropType::MainWindow);
            }
            attrs
        })
    };    #[cfg(feature = "video")]
    let selected = {
        use slint::wgpu_30::{wgpu, WGPUConfiguration, WGPUSettings};
        if renderer == "software" {
            selector.select()
        } else {
            let mut settings = WGPUSettings::default();
            settings.backends = match args.backend.as_str() {
                "dx12" => wgpu::Backends::DX12,
                "vulkan" => wgpu::Backends::VULKAN,
                "auto" => wgpu::Backends::all(),
                other => die(&format!("unknown --backend {other}")),
            };
            settings.power_preference = wgpu::PowerPreference::HighPerformance;
            selector.require_wgpu_30(WGPUConfiguration::Automatic(settings)).select()
        }
    };
    #[cfg(not(feature = "video"))]
    let selected = selector.select();
    if let Err(e) = selected {
        eprintln!("RESULT select-failed renderer={renderer}: {e}");
        std::process::exit(3);
    }

    let app = App::new().unwrap_or_else(|e| die(&format!("App::new: {e}")));

    // 2. theme state
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let themes_dir = ["themes", "../../../themes", "../../themes"]
        .iter()
        .map(std::path::PathBuf::from)
        .chain(exe_dir.iter().flat_map(|d| ["themes", "../themes", "../../themes", "../../../themes"].iter().map(move |r| d.join(r))))
        .find(|p| p.join("liquid-dark.json").exists())
        .unwrap_or_else(|| die("themes\\liquid-dark.json not found"));
    let theme = load_theme(&themes_dir, &args.theme).unwrap_or_else(|e| die(&e));
    let mut ctx = Context { app_quality: args.glass, software_renderer: renderer == "software", ..Context::default() };
    #[cfg(windows)]
    {
        ctx.hc = appearance::hc_colours();
    }
    let mut sim = appearance::Appearance { transparency: true, high_contrast: false };
    let mut sim_active = false;
    if let Some(name) = &args.simulate {
        sim = appearance::simulate(name, sim).unwrap_or_else(|| die("--simulate transparency-off|high-contrast|none"));
        sim_active = name != "none";
        ctx.transparency_enabled = sim.transparency;
        ctx.high_contrast = sim.high_contrast;
    }
    let eff0 = resolve(&theme, &ctx);
    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            themes_dir,
            theme_name: args.theme.clone(),
            theme,
            ctx,
            sim,
            sim_active,
            rim_build: args.rim,
            ov: Overrides::default(),
            eff: eff0,
            lens_on: args.lens,
            stage: 0,
            test_lenses: Vec::new(),
            lens_dirty: true,
            dump: None,
            t_cmd: None,
            scene: args.scene,
            meters: None,
        })
    });
    app.set_scene(if args.scene == Scene::Video || args.scene == Scene::LensTest { 1 } else { 0 });
    app.set_compare(args.compare && args.scene == Scene::Video);
    app.set_aspect(args.width as f32 / args.height as f32);
    app.set_place(args.place);
    app.set_dialog_open(args.dialog);
    app.set_popover_open(args.popover);
    app.set_hero(args.hero && args.scene == Scene::Video);
    app.set_count(args.count);
    app.set_mica(args.mica);
    app.set_show_lens(args.lens && args.scene == Scene::Video);
    apply(&app);

    // 3. appearance: read the real settings once the event loop runs (WinRT needs COM, which winit initialises), subscribe to changes
    #[cfg(windows)]
    {
        let weak = app.as_weak();
        let simulating = args.simulate.is_some();
        let keep: Rc<RefCell<Option<windows::UI::ViewManagement::UISettings>>> = Rc::new(RefCell::new(None));
        let keep2 = keep.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(0), move || {
            let Some(app) = weak.upgrade() else { return };
            if !simulating {
                let a = appearance::read();
                with_state(|s| {
                    s.ctx.transparency_enabled = a.transparency;
                    s.ctx.high_contrast = a.high_contrast;
                });
                println!("APPEARANCE transparency={} high-contrast={}", a.transparency, a.high_contrast);
                apply(&app);
                let weak2 = app.as_weak();
                let sub = appearance::subscribe(move || {
                    let t = qpc_now();
                    let weak3 = weak2.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak3.upgrade() {
                            let a = appearance::read();
                            with_state(|s| {
                                s.ctx.transparency_enabled = a.transparency;
                                s.ctx.high_contrast = a.high_contrast;
                                s.t_cmd = Some(t);
                            });
                            println!("APPEARANCE-CHANGED transparency={} high-contrast={}", a.transparency, a.high_contrast);
                            apply(&app);
                        }
                    });
                });
                *keep2.borrow_mut() = sub;
            }
        });
        std::mem::forget(keep);
    }

    // 4. commands
    {
        let weak = app.as_weak();
        app.on_command(move |c| {
            if let Some(app) = weak.upgrade() {
                command(&app, c.as_str());
            }
        });
    }
    if args.control_stdin {
        let weak = app.as_weak();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let line = line.trim().to_string();
                let w = weak.clone();
                let _ = w.upgrade_in_event_loop(move |app| command(&app, &line));
            }
        });
    }

    // 5. meters at 30 Hz
    let meter_timer = slint::Timer::default();
    if args.meters {
        let model = Rc::new(slint::VecModel::from(vec![0.3f32, 0.5, 0.7, 0.4, 0.6, 0.2, 0.8, 0.5]));
        app.set_meters(slint::ModelRc::from(model.clone()));
        let t0 = std::time::Instant::now();
        meter_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(33), move || {
            let t = t0.elapsed().as_secs_f32();
            for i in 0..8 {
                model.set_row_data(i, 0.5 + 0.45 * (t * (1.0 + i as f32 * 0.37) + i as f32).sin());
            }
        });
    }

    // 6. rendering notifier (video / lens-test scenes, and the theme-apply timing for every scene)
    let recorder = Rc::new(RefCell::new(rec::Recorder::new((args.seconds.unwrap_or(0.0) + 5.0) as usize * 125 + 2000)));
    let setup_error = Rc::new(RefCell::new(None::<String>));
    #[cfg(feature = "video")]
    let mut source: Option<nv12_source::Source> = None;
    #[cfg(feature = "video")]
    let lens_stats: Rc<RefCell<Vec<(f64, f64, u32)>>> = Rc::new(RefCell::new(Vec::new()));
    #[cfg(feature = "video")]
    let lens_info: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    #[cfg(feature = "video")]
    {
        use render::*;
        let (w, h) = (args.width as u32, args.height as u32);
        let output = if args.scene == Scene::Video {
            let (s, o) = start_source(args.width, args.height, app.as_weak());
            source = Some(s);
            Some(o)
        } else {
            None
        };
        let mut output = output;
        let mut preview: Option<Preview> = None;
        let app_weak = app.as_weak();
        let rec = recorder.clone();
        let setup_error2 = setup_error.clone();
        let lens_stats2 = lens_stats.clone();
        let lens_info2 = lens_info.clone();
        let sargs = SetupArgs {
            scene: args.scene,
            width: w,
            height: h,
            staging: match args.upload.as_str() {
                "staging" => Some(crate::video::DEFAULT_RING),
                "write" => None,
                _ => (renderer == "skia").then_some(crate::video::DEFAULT_RING),
            },
            lens: args.lens && cfg!(feature = "lens"),
            compare: args.compare,
            freeze_after: args.freeze_after,
        };
        let scene = args.scene;
        let notifier = app.window().set_rendering_notifier(move |state, api| match state {
            slint::RenderingState::RenderingSetup => {
                if let slint::GraphicsAPI::WGPU30 { instance: _, device, queue, .. } = api {
                    if scene == Scene::Panel {
                        return;
                    }
                    match setup(device, queue, &sargs, output.take()) {
                        Ok((p, img)) => {
                            #[cfg(feature = "lens")]
                            {
                                let ts = p.lens.as_ref().map(|l| l.has_timestamps()).unwrap_or(false);
                                *lens_info2.borrow_mut() = format!("lens compositor: {} (gpu timestamps {})", p.lens.is_some(), ts);
                                println!("RESULT lens-compositor present={} timestamps={}", p.lens.is_some(), ts);
                            }
                            if let Some(app) = app_weak.upgrade() {
                                app.set_frame(img);
                            }
                            println!("RESULT setup-ok {}x{} scene {:?}", w, h, scene);
                            preview = Some(p);
                        }
                        Err(e) => {
                            println!("RESULT setup-failed {e}");
                            *setup_error2.borrow_mut() = Some(e);
                        }
                    }
                } else {
                    *setup_error2.borrow_mut() = Some("graphics API is not WGPU30".into());
                }
            }
            slint::RenderingState::BeforeRendering => {
                let t_before = qpc_now();
                let (Some(p), Some(app)) = (preview.as_mut(), app_weak.upgrade()) else { return };
                let mut mism = 0u32;
                let (new, frame_no, t_arrive, t_planes, t_up) = before(p, &app, &mut mism);
                // keep the GPU timestamp samples as they arrive (the summary is printed before RenderingTeardown runs)
                #[cfg(feature = "lens")]
                if let Some(lc) = p.lens.as_mut() {
                    lens_stats2.borrow_mut().extend(lc.take_samples().iter().map(|s| (s.blit_us, s.lenses_us, s.lens_count)));
                }
                if mism > 0 {
                    rec.borrow_mut().mismatches += mism;
                }
                if let Some(fa) = p.freeze_after {
                    if new && frame_no >= fa && !FROZEN.swap(true, Ordering::Relaxed) {
                        println!("FROZEN at frame {frame_no}");
                        print_geo(&app);
                    }
                }
                let mut r = rec.borrow_mut();
                r.begin(t_before, frame_no, new, t_arrive);
                if let Some(row) = r.pending.as_mut() {
                    row.t_upload_done = t_up;
                    row.t_planes_done = t_planes;
                }
            }
            slint::RenderingState::AfterRendering => {
                let t = qpc_now();
                if let Some(t0) = with_state(|s| s.t_cmd.take()) {
                    println!("THEME-APPLIED {:.2} ms", nv12_source::qpc_to_us(t - t0) / 1000.0);
                }
                let mut r = rec.borrow_mut();
                if let Some(mut row) = r.pending.take() {
                    row.t_after_render = t;
                    r.rows.push(row);
                }
            }
            slint::RenderingState::RenderingTeardown => {
                #[cfg(feature = "lens")]
                if let Some(p) = preview.as_mut() {
                    if let Some(lc) = p.lens.as_mut() {
                        lc.finish_samples();
                        lens_stats2.borrow_mut().extend(lc.take_samples().iter().map(|s| (s.blit_us, s.lenses_us, s.lens_count)));
                    }
                }
                preview = None;
            }
            _ => {}
        });
        notifier.unwrap_or_else(|e| die(&format!("set_rendering_notifier: {e:?}")));
    }
    #[cfg(not(feature = "video"))]
    {
        // panel scene on a build without wgpu code: only the theme-apply timing is lost
        let _ = (&setup_error, &recorder);
    }

    // stats text at 4 Hz (video scene)
    let stats_timer = slint::Timer::default();
    if args.scene == Scene::Video {
        let rec = recorder.clone();
        let w = app.as_weak();
        stats_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(250), move || {
            if let Some(app) = w.upgrade() {
                app.set_stats(rec.borrow().live().into());
            }
        });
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
    let scale = app.window().scale_factor();
    // With SLINT_SCALE_FACTOR set, Slint's scale (e.g. 1.5) is not the OS scale (1.0): `set_size(Physical)` would be divided by the
    // override and the OS window would come out small. A logical size is passed to winit as is, which at OS scale 1.0 is the physical
    // size asked for, and Slint then lays out at physical / override. Without the override the plain physical call is right.
    let (pw, ph) = match (args.scene, args.window) {
        (_, Some((w, h))) => (w, h),
        (Scene::Panel, None) => ((1280.0 * scale).round() as u32, (800.0 * scale).round() as u32),
        (_, None) => (args.width as u32, args.height as u32 + (48.0 * scale).round() as u32),
    };
    if std::env::var("SLINT_SCALE_FACTOR").is_ok() {
        app.window().set_size(slint::LogicalSize::new(pw as f32, ph as f32));
    } else {
        app.window().set_size(slint::PhysicalSize::new(pw, ph));
    }    if args.scene == Scene::Panel {
        // the panel scene has no producer: announce geometry once the first frame has been laid out
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(600), move || {
            if let Some(app) = weak.upgrade() {
                print_geo(&app);
                println!("READY panel scale {}", app.window().scale_factor());
            }
        });
    }
    if args.scene == Scene::LensTest {
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(600), move || {
            if let Some(app) = weak.upgrade() {
                println!("READY lens-test scale {}", app.window().scale_factor());
                app.window().request_redraw();
            }
        });
    }

    #[cfg(windows)]
    if args.no_activate {
        // the winit window exists only once the event loop runs
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
            if let Some(app) = weak.upgrade() {
                set_no_activate(&app);
            }
        });
    }
    #[cfg(windows)]
    if args.mica {
        // the winit window exists only once the event loop runs
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
            if let Some(app) = weak.upgrade() {
                apply_mica(&app);
            }
        });
    }
    let (priv0, ws0) = memory();
    let t_start = std::time::Instant::now();
    let res = slint::run_event_loop();
    let elapsed = t_start.elapsed().as_secs_f64();
    let (priv1, ws1) = memory();
    #[cfg(feature = "video")]
    if let Some(s) = source.as_mut() {
        s.stop();
    }
    println!("---- summary: renderer {renderer}, scene {:?}, theme {}, {}x{}, scale {scale}, ran {elapsed:.1}s", args.scene, args.theme, args.width, args.height);
    print!("{}", recorder.borrow().summary(args.warmup));
    #[cfg(feature = "video")]
    {
        println!("{}", lens_info.borrow());
        let ls = lens_stats.borrow();
        // warm-up: drop the first 5 s worth (60/s)
        let skip = (args.warmup * 60.0) as usize;
        let used: Vec<&(f64, f64, u32)> = ls.iter().skip(skip.min(ls.len().saturating_sub(1))).collect();
        if !used.is_empty() {
            let mut blit: Vec<f64> = used.iter().map(|s| s.0).collect();
            let mut per: Vec<f64> = used.iter().filter(|s| s.2 > 0).map(|s| s.1 / s.2 as f64).collect();
            let mut tot: Vec<f64> = used.iter().map(|s| s.0 + s.1).collect();
            let cnt = used.iter().map(|s| s.2).max().unwrap_or(0);
            for v in [&mut blit, &mut per, &mut tot] {
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            }
            let st = |v: &Vec<f64>| if v.is_empty() { "n/a".to_string() } else { format!("median {:.1} p95 {:.1} mean {:.1} us", rec::percentile(v, 0.5), rec::percentile(v, 0.95), v.iter().sum::<f64>() / v.len() as f64) };
            println!("LENSGPU samples {} lenses {} | blit+copy {} | per lens {} | whole pass {}", used.len(), cnt, st(&blit), st(&per), st(&tot));
        } else {
            println!("LENSGPU no samples");
        }
    }
    println!("memory at start: private {:.1} MB, working set {:.1} MB; at exit: private {:.1} MB, working set {:.1} MB", priv0 as f64 / 1048576.0, ws0 as f64 / 1048576.0, priv1 as f64 / 1048576.0, ws1 as f64 / 1048576.0);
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

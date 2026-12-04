# Spikes (native-ui-kit)

Phase 1: **S-A, Slint 1080p60 NV12 preview** (`slint-preview`), on two renderers. Design: `<workspace>\native-ui-kit-design\DESIGN.md`
sections 2, 6.0, 6.1. Each crate is its own Cargo project (empty `[workspace]`, own `target\`), so the folder can later sit under a
workspace root. Toolchain 1.100.1 (`rust-toolchain.toml`). Machine this was written on: Ryzen 7 9800X3D, RTX 5080, Windows 11 26300,
display 2560 wide at **279 Hz**, 100% scaling, not elevated.

```
spikes\
  rust-toolchain.toml
  common\nv12-source\          lib: 60.000 fps NV12 pair-frame producer (+ unit tests)
  common\measure\              run-sampler.ps1, run-presentmon.ps1, blur-check\ (Rust bin), bin\ (gitignored: PresentMon)
  slint-preview\               S-A
  results\                     CSVs, logs, blur PNGs from the smoke run
```

## Slint versions and features

* `slint = "=1.19.1"`, `slint-build = "=1.19.1"` (1.19.1 is the latest 1.19 patch on crates.io, 2026-12-02).
* The mandatory compat feature in 1.19.1 is **`compat-1-18`** (not `compat-1-19`; the docs list it as "mandatory, enabled by default").
* Features: `std`, `compat-1-18`, `backend-winit`, `accessibility`, `unstable-wgpu-30`, `unstable-winit-030`; renderers by crate feature
  `skia` = `slint/renderer-skia`, `femtovg-wgpu` = `slint/renderer-femtovg-wgpu`.
* **Skia on wgpu exists in 1.19.1 and needs nothing special**: `renderer-skia` + `unstable-wgpu-30`, then
  `BackendSelector::new().renderer_name("skia").require_wgpu_30(WGPUConfiguration::Automatic(..)).select()`. The winit backend's
  `WinitSkiaRenderer::new_wgpu_30_suspended` is used (Skia draws through a wgpu 30 device, here DX12).
  The renderer names that were used: `"skia"` and `"femtovg-wgpu"`.
* wgpu is used only through `slint::wgpu_30::wgpu` in the code. **One exception in `Cargo.toml`**: a feature-only line
  `wgpu = { version = "30", default-features = false, features = ["wgsl"] }`. Slint's Skia build pulls wgpu 30 with the `dx12` feature
  only, so `wgpu::ShaderSource::Wgsl` does not exist there (`error[E0599]` at build); `femtovg-wgpu` enables `wgsl` itself. Cargo unifies
  features into the same wgpu 30.0.x, so the version still matches Slint's. Nothing in the code does `use wgpu::`. The kit needs this line
  (or must ship SPIR-V/passthrough shaders) for any app on the Skia variant.

## Build

```powershell
cd <repo>\spikes\slint-preview
cargo build --release --features skia         --target-dir target/skia           # first build downloads prebuilt Skia
cargo build --release --features femtovg-wgpu --target-dir target/femtovg-wgpu
# exes: target\skia\release\slint-preview.exe   target\femtovg-wgpu\release\slint-preview.exe
cd ..\common\nv12-source; cargo test            # 9 unit tests (encoder, matrix, frame-number decode, patches, producer rate)
cd ..\measure\blur-check; cargo build --release # target\release\blur-check.exe
```

PowerShell shows cargo's stderr progress as `NativeCommandError` and exit code 1; ignore it, read the last line (`Finished`).
Exe sizes: skia 21.3 MB, femtovg-wgpu 18.1 MB.

## Run

```powershell
.\target\skia\release\slint-preview.exe --compare on --blur on --size 1920x1080 --seconds 20 --out ..\results\slint-preview-skia-frames.csv
```

| flag | meaning |
|---|---|
| `--compare on\|off` | on: two pictures uploaded (6.2 MB/frame) and the split bar is shown; off: only "after" (3.1 MB) |
| `--blur on\|off` | frosted popover (`backdrop-blur: 18px`, `#10141a99`, 320x240) forced on; `B` toggles it at run time |
| `--size WxH` | source size, `1920x1080` or `960x540` (any W multiple of 60). The window is resized to W x (H + 48 logical px toolbar) in physical pixels |
| `--seconds N` | quit after N s and print the summary |
| `--out file.csv` | per-frame CSV (see below) |
| `--renderer skia\|femtovg-wgpu` | default: `skia` if built with it, else `femtovg-wgpu` |
| `--backend dx12\|vulkan\|auto` | wgpu backend, default `dx12` |
| `--warmup S` | seconds excluded from the printed summary (default 2) |
| `--no-colour-check` | skip the read-back (it stalls one frame; that row has `flag=1` and is excluded from the summary anyway) |
| `--freeze-after F` / `--control-stdin` | used by blur-check |

Keys: `B` popover, `O` turn the bar, arrows move the bar 1% (Shift 10%). Drag on the picture moves the bar. (All verified.)

Per-frame CSV columns: `seq,frame,new,flag,t_arrive,t_before,t_upload_done,t_after_render,ui_busy_us,upload_us,latency_us,planes_us`.
Times are raw QPC ticks (frequency 10 MHz here; `nv12_source::qpc_freq()`); `frame` is decoded from the luma header of the uploaded
picture (-1 on a redraw without a new frame, `new=0`). Definitions:

* `t_arrive` = producer's publish time (QPC taken just before `triple_buffer` publish).
* `t_before` = entry of the `BeforeRendering` notifier; `t_upload_done` = after `queue.write_texture` x4, pass encode and `queue.submit`;
  `t_after_render` = `AfterRendering` notifier (Slint's CPU-side render is done, before present).
* `ui_busy_us = t_after_render - t_before` (UI-thread busy time), `upload_us = t_upload_done - t_before`, `planes_us` = the `write_texture`
  calls alone, `latency_us = t_after_render - t_arrive` (arrival to submit done, includes the event-loop wake).
* Dropped frames = gaps in `frame` among `new=1` rows. Frames before the first rendered one (startup, 2 s) are not counted as dropped.
* The app redraws only when a frame arrives (`request_redraw` from the producer callback), plus the 4 Hz stats text: about 63 rows/s
  although the display runs at 279 Hz. The summary's "after-render interval" is the interval of `t_after_render` between consecutive new frames.

The summary also prints producer cost (mean CPU time of `Generator::render`, about 0.15 ms: subtract it from CPU figures), source late
frames (>2 ms after its slot), process memory at start and exit (private bytes and working set), and the colour check:
four 16x16-mean patches read back from a scratch copy of the output pass, for "before" and "after", against
`nv12_source::PATCHES` (before: nominal RGB, after: the inverted-chroma encoding decoded with the yuv.ts matrix); pass = within +-2.
The 18.7 MB (at 1080p) ring of 3 pair buffers is allocated once in the producer, inside the process: subtract it from memory figures.

## Measure scripts (`common\measure`)

```powershell
# CPU cores, working set, private bytes, GPU 3D %, GPU dedicated MB of a running process, once a second, CSV + summary
.\run-sampler.ps1 -ProcessNames slint-preview -Seconds 120 -WarmupSeconds 10 -Out ..\..\results\slint-skia-sampler.csv
# PresentMon 2.x (needs an elevated shell or the Performance Log Users group; downloads v2.6.0 into bin\ if missing)
.\run-presentmon.ps1 -ProcessName slint-preview.exe -Seconds 120 -Out ..\..\results\slint-skia-presentmon.csv
# Blur check: launches the exe frozen on frame 90, captures the client area for 3 popover states, saves PNGs, prints the variances
.\blur-check\target\release\blur-check.exe --exe ..\..\slint-preview\target\skia\release\slint-preview.exe --renderer skia --out-prefix ..\..\results\blur-skia
```

* `run-sampler.ps1`: start it when the app is already rendering (GPU engine instances are expanded at start). The first sample is dropped.
* `run-presentmon.ps1` here: **PresentMon 2.6.0 is downloaded and signed (valid), but fails without admin** ("failed to start trace session:
  access denied"; the user is not in Performance Log Users). The script detects this, prints it and exits 3. Run it elevated, or use the
  in-app `after-render interval` (same 60 Hz cadence; it is a CPU-side proxy, not a display-change time).
* `blur-check`: popover states: `blur` (radius 18), `tint` (same translucent rectangle, radius 0), `none` (no popover). The score is
  `1 - var(blur) / var(tint)` of the variance of the 4-neighbour Laplacian of luma over a 304x120 stripe inside the popover that lies over
  the colour bars; pass >= 80%. The tint-only reference matters: the #10141a99 fill alone already cuts contrast to 40% (variance to ~16%,
  so "popover vs no popover" would pass without any blur). It captures with `BitBlt` (window set topmost, content frozen so all
  states show the same pixels); `--method printwindow` is available. Popover geometry comes from the app (`POPOVER x y w h` line).

## Smoke results (this machine, 20 s, compare on, blur on, 1920x1080, scale 100%, 279 Hz display)

| | skia (wgpu 30, DX12) | femtovg-wgpu |
|---|---|---|
| wgpu device and texture import (`Image::try_from(wgpu::Texture)`, Rgba8Unorm) | works | works |
| frames shown / dropped | 1068 of 1068 / 0 | 1067 of 1067 / 0 |
| UI-thread busy (before..after) median / p95 | 2.32 / 2.71 ms | 0.73 / 1.00 ms |
| `write_texture` x4 median / p95 | 1.99 / 2.35 ms | 0.32 / 0.39 ms |
| latency arrive..after median / p95 | 2.62 / 3.60 ms | 0.97 / 1.38 ms |
| after-render interval median / p95 / p99 | 16.68 / 17.69 / 18.01 ms | 16.69 / 17.07 / 17.50 ms |
| colour patches (8 read back) | all within 1 | all within 1 |
| real blur, variance drop vs tint-only | 99.6% (0.22 vs 52.36) | 99.6% (0.21 vs 52.36) |
| sampler (12 s) cpu cores / GPU 3D % | 0.067 / 1.73 | 0.091 / 1.40 |
| sampler working set / private bytes | 132 MB / 266 MB | 133 MB / 236 MB |
| exe size | 21.3 MB | 18.1 MB |

Blur screenshots: `results\blur-<variant>-{blur,tint,none}.png` (full client area) and `...-popover.png` (crop).
Raw logs: `results\slint-preview-<variant>-{smoke.log,frames.csv,sampler.csv}`.

## Quirks and open points for the measurement session

* Skia variant `queue.write_texture` x4 costs about 2.0 ms against 0.32 ms on FemtoVG with identical code and the same wgpu 30.0.2 (only
  with compare on, i.e. 6.2 MB/frame; with compare off both are 0.24 ms). The cause is not found. Its UI p95 (2.7 ms) sits close to the
  3.0 ms pass line. Next thing to try: a persistent mapped staging buffer plus `copy_buffer_to_texture`.
* Skia private bytes varied between runs: 266 MB in the final run, 508 MB at exit in two earlier runs with the popover (Skia blur
  buffers?). Measure it in the 120 s window and in the soak. FemtoVG stayed at 236 MB (private) in every run.
* First rendered frame is about frame 130 to 200 (2.1 to 3.3 s after start: window, wgpu device, fonts); not a startup measurement.
* `--seconds` ends the run with `quit_event_loop`; the per-frame CSV is written at exit (memory: 125 rows/s reserved).
* The wgpu surface uses vsync; with a 279 Hz display the present wait is hidden outside the measured notifier window. Set the display to
  the refresh rate you want in the results table.
* The window must be unobstructed for `blur-check` (BitBlt reads the composed screen). Keyboard input via SendKeys needs the window in the
  foreground (`SetForegroundWindow` after an Alt key tap).
* The PowerShell `NativeCommandError` after cargo is stderr noise, not a failure.

## S-D: liquid glass (`slint-glass`)

Spike S-D of `docs\design\liquid-glass.md` section 6: the glass look in Slint 1.19.1 on both renderers. Own Cargo project (empty `[workspace]`, one
target dir per variant), same Slint features as S-A. Results: `results\glass\glass-summary.md` (pass/fail table, numbers, screenshots).

```powershell
cd <repo>\spikes\slint-glass
cargo build --release --features femtovg-wgpu --target-dir target/femtovg-wgpu            # default renderer
cargo build --release --features skia         --target-dir target/skia
cargo build --release --no-default-features --features video,femtovg-wgpu --target-dir target/femtovg-nolens   # no lens pass (G8)
cargo build --release --no-default-features --features software        --target-dir target/software          # software renderer (G7)
cargo build --release --no-default-features --features femtovg-wgpu          --target-dir target/femtovg-panel         # panel scene only
cargo build --release --no-default-features --features femtovg-wgpu,noglass --target-dir target/femtovg-panel-noglass # same, plain rectangles (G12 size)
cargo test --release --features femtovg-wgpu --target-dir target/femtovg-wgpu   # theme resolver, pattern, lens encoder order
cd ..\common\measure\glass-check; cargo test --release; cargo build --release      # metrics tool (7 unit tests)
```

```powershell
$gc = ".\common\measure\glass-check\target\release\glass-check.exe"
& $gc panel --exe slint-glass\target\femtovg-wgpu\release\slint-glass.exe --renderer femtovg-wgpu --scale 1.5 --out-dir results\glass   # G1 G2 G3a G5
& $gc lens  --exe ... --renderer femtovg-wgpu --out-dir results\glass                                                                    # G1c G2c G3b G4
& $gc hero  --exe ... --renderer skia --theme liquid-dark --out results\glass\hero-skia-liquid-dark.png
& $gc fallback --exe ... --renderer femtovg-wgpu --tag reduced --out-dir results\glass -- --glass reduced                                  # G7
& $gc theme --exe ... --renderer femtovg-wgpu --out-dir results\glass                                                                    # G13
.\common\measure\run-glass-matrix.ps1 -Set scaling100   # one 30 s run after a 5 s warm-up per config; meta.txt flags compile overlap
python -I common\measure\glass-report.py results\glass\perf --csv results\glass\perf-summary.csv
```

`slint-glass` flags: `--scene panel|video|lens-test`, `--theme liquid-dark|liquid-light`, `--rim 1|2|3` (default 3), `--count N`, `--lens on|off`,
`--hero on|off`, `--glass full|reduced|off`, `--simulate transparency-off|high-contrast`, `--window WxH` (physical), `--mica on`, `--control-stdin`
(commands: `theme`, `blur`, `spec`, `angle`, `noise`, `shadow off`, `rim-build`, `rim-width`, `rim-min`, `refraction`, `fringe`, `lens-blur`,
`stage clean|blur|lens|final`, `lens add x y w h r`, `dump <file>`, `pop-material`, `dialog`, `quality`, `simulate`, `geo`). `SLINT_SCALE_FACTOR=1.5` gives the
150% layout (the window is then requested as a logical size, see `main.rs`).

S-D status (2026-12-02): the three look requirements are measured and hold on both renderers with the R3 rim build; cost rows G9/G12 fail and G10/G11 were not run
because the owner stopped all GUI runs. Windows are now created inactive and off screen (`--no-activate`, `--position`), captured with `PrintWindow`; that
change builds but was never run. Details: `results\glass\glass-summary.md`.

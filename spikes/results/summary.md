# S-A measurement summary: Slint 1080p60 NV12 preview with split compare

Spike: `spikes\slint-preview` (Slint `=1.19.1`, wgpu 30, DX12), two renderers: **skia** (Skia on wgpu 30) and **femtovg-wgpu**.
Pass/fail rules: `DESIGN.md` §6.0 and §6.1. All paths below are under `<repo>\spikes\` (the tree moved from `<workspace>\...` during the session; the CSVs were moved with it).

## Verdict (DESIGN §6.1 rules)

* **Slint passes S-A, on the femtovg-wgpu renderer.** On the compare-on / blur-on / 1080p gate it passes every row, judged on the median of 3 runs. Two rows are thin: private bytes 218 MB against 220 MB (the 10-minute soak run read 222 MB), and the Mem Reduct-suspect private-bytes mode (below) can add about 240 MB.
* **Skia does not pass.** Private bytes fail in every config (248 to 260 MB net in the matrix, about 500 MB in the later high mode). The frame rows pass on the median run but fail on 1 of 3 runs: UI p95 3.85 ms against 3.0 ms, and present-interval p95 18.26 ms against 18.0 ms. The scripted drag also dropped 34 frames in 1 of 3 runs.
* **Recommended default renderer: femtovg-wgpu.** It is the cheapest renderer that passes: UI-thread p95 1.03 ms against 2.56 ms, a smaller exe (18.1 MB against 21.3 MB), no run-to-run swing in the frame rows, and lower private bytes. Skia only becomes comfortable on the frame rows with the staging-buffer upload path (below), and that path adds about 50 MB of private bytes.
* Blur is visible on both renderers: the Laplacian variance drops 99.6% against a tint-only popover (build session, screenshots `blur-*.png`). Not re-measured: the popover code is unchanged.
* "In-window blur" is therefore not a blocker: no renderer failed the blur row.

## Machine state and method

* Ryzen 7 9800X3D, RTX 5080, Windows 11 26300, 31.7 GB RAM (11.9 GB free at the end), display 2560 wide at **279 Hz**, 100% scaling, not elevated. The sampler ran in a normal shell.
* **The owner's desktop was in use during every run.** VS Code was the foreground window (the spike window was behind it). Also running: another app, another app, another app, another app, and **Mem Reduct (`memreduct.exe`, pid 18540, running since 11/29)**. Mem Reduct was still running when I stopped. I did not touch it and did not run an A/B. Power plan and AC state were not checked.
* Each run: app started with `--seconds 145`, sampler started about 3.5 s later. Window = 10 s warm-up, then 120 s, counted from the first rendered frame (frame CSV) and from sampler sample 10 to 130. 3 runs per config, interleaved by renderer and config; the table row is the run with the median UI-thread p95. Per-run ranges are in the spread table.
* **PresentMon fallback.** PresentMon 2.6.0 needs elevation and the shell is not elevated (`run-presentmon.ps1` exits 3). The "present interval" row is the in-app interval between `AfterRendering` notifiers of consecutive new frames. It is a CPU-side proxy for `MsBetweenPresents`, not a display-change time.
* "UI-thread time" is measured two ways. Main row: `ui_busy` = BeforeRendering to AfterRendering. Strict row: frame arrival (producer publish) to submit done, which also includes the event-loop wake-up (median 0.2 ms, p95 about 1.4 ms).
* CPU is the raw process figure; the producer thread costs about 0.15 ms per frame (about 0.01 cores), not subtracted. Memory is net of the 17.8 MiB (18.7 MB) source ring unless it says "gross". WS = working set, private = private bytes.
* Analysis: `common\measure\analyze.py`, `report.py`, `check-coverage.py`; drivers `run-one.ps1`, `run-phase.ps1`. All 24 + 6 + 2 + 13 + 8 kept runs pass the coverage check (see Incidents).

## S-A pass/fail table, compare on, blur on, 1920x1080 (median run of 3)

### skia (run `matrix\skia-con-bon-run3`)

| Row | Value | Threshold | Result |
|---|---|---|---|
| Source frames shown | 100.00% (0 dropped); all 3 runs 100.00% | >= 99.5% | PASS |
| Present interval p95 | 17.48 ms (runs 17.42 / 17.48 / **18.26**) | <= 18.0 | PASS on median; **fails 1 of 3 runs** |
| Present interval p99 | 18.18 ms (runs up to 18.99) | <= 22.0 | PASS |
| UI-thread busy p95 | 2.56 ms (runs 2.38 / 2.56 / **3.85**) | <= 3.0 | PASS on median; **fails 1 of 3 runs** |
| UI-thread busy p99 | 3.03 ms (runs up to 4.44) | <= 6.0 | PASS |
| (strict) arrival -> submit p95 / p99 | 2.84 / 3.79 ms (runs up to **4.92** p95) | <= 3.0 / 6.0 | PASS on median; fails p95 in 1 of 3 runs |
| Process CPU | 0.110 cores (runs 0.110..0.136) | <= 0.40 | PASS |
| GPU 3D | 1.87% (1.60..1.87) | <= 10 | PASS |
| Working set, net of ring | 115 MB (gross 133; runs 87..115 net, the low ones are OS trims) | <= 150 | PASS |
| Private bytes, net of ring | **260 MB** (gross 278; runs 249..260; smoke 248) | <= 220 | **FAIL** |
| Memory growth, 10-min soak | WS 132.5 -> 36.6 MB (OS trim, no growth); private 512.2 -> 512.6 (**+0.4 MB**) | <= 5 MB | PASS |
| Split drag at 60 Hz | median run +0.26 ms (2.82 vs 2.56); worst drag run 4.62 ms with 34 drops (99.53% shown) | <= +1.0 ms, no extra drops | PASS on median; **1 of 3 runs adds drops** |
| Colour patches | all 8 within 1 (PASS in every run's log) | within +-2 | PASS |
| Blur | 99.6% variance drop | >= 80% | PASS |

### femtovg-wgpu (run `matrix\femtovg-wgpu-con-bon-run2`)

| Row | Value | Threshold | Result |
|---|---|---|---|
| Source frames shown | 100.00% (0 dropped); all 3 runs 100.00% | >= 99.5% | PASS |
| Present interval p95 | 17.13 ms (runs 17.08..17.23) | <= 18.0 | PASS |
| Present interval p99 | 17.74 ms (up to 18.04) | <= 22.0 | PASS |
| UI-thread busy p95 | 1.03 ms (runs 0.93 / 1.03 / 1.52) | <= 3.0 | PASS |
| UI-thread busy p99 | 1.31 ms (up to 1.96) | <= 6.0 | PASS |
| (strict) arrival -> submit p95 / p99 | 0.99 / 1.57 ms (up to 1.48 p95) | <= 3.0 / 6.0 | PASS |
| Process CPU | 0.105 cores (0.092..0.105) | <= 0.40 | PASS |
| GPU 3D | 1.50% (1.48..1.55) | <= 10 | PASS |
| Working set, net of ring | 115 MB (gross 132; trimmed runs 21 MB) | <= 150 | PASS |
| Private bytes, net of ring | **218 MB** (gross 236; runs 216..218; soak run **222**) | <= 220 | PASS (2 MB margin) |
| Memory growth, 10-min soak | WS 132.1 -> 37.9 MB (OS trim); private 240.0 -> 240.7 (**+0.8 MB**) | <= 5 MB | PASS |
| Split drag at 60 Hz | median run -0.05 ms (0.98 vs 1.03); range 0.95..1.23; 0 drops in all 3 runs | <= +1.0 ms, no extra drops | PASS |
| Colour patches | all 8 within 1 | within +-2 | PASS |
| Blur | 99.6% variance drop | >= 80% | PASS |

The pass thresholds apply to compare on, blur on. The caveats that matter: the private-bytes row on femtovg has a 2 MB margin, and a high-mode run (below) would fail it.

## All 8 configs (median run each, 120 s window, 1080p)

| renderer | compare | blur | shown % (dropped) | interval p95 / p99 ms | UI busy p95 / p99 ms | arrive->submit p95 ms | CPU cores | GPU 3D % | WS MB net | private MB net | write_texture p50 ms |
|---|---|---|---|---|---|---|---|---|---|---|---|
| skia | off | off | 100.00 (0) | 17.06 / 17.52 | 0.50 / 0.63 | 0.74 | 0.058 | 1.09 | 111 | 242 | 0.18 |
| femtovg-wgpu | off | off | 100.00 (0) | 17.06 / 17.47 | 0.67 / 0.84 | 0.75 | 0.069 | 1.20 | 111 | 214 | 0.17 |
| skia | off | on | 100.00 (0) | 17.09 / 17.74 | 0.65 / 0.81 | 0.78 | 0.075 | 1.21 | 97 | 242 | 0.18 |
| femtovg-wgpu | off | on | 100.00 (0) | 17.14 / 17.88 | 0.89 / 1.15 | 0.87 | 0.079 | 1.41 | 115 | 220 | 0.18 |
| skia | on | off | 100.00 (0) | 17.92 / 18.38 | 3.02 / 3.49 | 3.81 | 0.116 | 1.57 | 114 | 248 | 2.04 |
| femtovg-wgpu | on | off | 100.00 (0) | 17.13 / 17.89 | 0.98 / 1.22 | 1.10 | 0.104 | 1.35 | 23 | 217 | 0.34 |
| skia | on | on | 100.00 (0) | 17.48 / 18.18 | 2.56 / 3.03 | 2.84 | 0.110 | 1.87 | 115 | 260 | 1.56 |
| femtovg-wgpu | on | on | 100.00 (0) | 17.13 / 17.74 | 1.03 / 1.31 | 0.99 | 0.105 | 1.50 | 115 | 218 | 0.32 |

Spread over the 3 runs of each config (min..max), compare on:

| renderer | compare | blur | shown % | interval p95 | UI p95 | UI p99 | private net |
|---|---|---|---|---|---|---|---|
| skia | on | off | 96.25..100.00 | 17.78..21.14 | 2.53..8.69 | 2.97..20.66 | 248..255 |
| femtovg-wgpu | on | off | 94.07..100.00 | 17.13..17.25 | 0.92..1.09 | 1.18..1.44 | 215..217 |
| skia | on | on | 100.00 | 17.42..18.26 | 2.38..3.85 | 2.81..4.44 | 249..260 |
| femtovg-wgpu | on | on | 100.00 | 17.08..17.23 | 0.93..1.52 | 1.17..1.96 | 216..218 |

Reading it: with compare off both renderers are far inside every limit (0.5 to 0.9 ms UI p95). The compare-on cost (6.2 MB per frame) is where Skia loses: `write_texture` x4 takes about 1.6 to 2.0 ms median on Skia against 0.32 ms on FemtoVG, with identical code on the same wgpu 30.0.2.

## Split drag (compare on, blur on, 60 Hz scripted moves, 120 s)

`--drag-split` calls the same Slint function as the pointer handler (`move-split`) from a 60 Hz timer; the bar sweeps 5% to 95% every 4 s. Each tick adds about 58 extra redraws per second (the app normally redraws only on new frames).

| renderer | config | UI p95 ms median run (range) | UI p99 | interval p95 / p99 | shown % (dropped) | CPU | GPU 3D |
|---|---|---|---|---|---|---|---|
| skia | no drag (matrix) | 2.56 (2.38..3.85) | 3.03 | 17.48 / 18.18 | 100.00 (0) | 0.110 | 1.87 |
| skia | drag | 2.82 (2.63..4.62) | 3.16 | 17.41 / 18.37 | 100.00 (median); run 1: 99.53 (34 dropped) | 0.101 | 2.46 |
| femtovg-wgpu | no drag (matrix) | 1.03 (0.93..1.52) | 1.31 | 17.13 / 17.74 | 100.00 (0) | 0.105 | 1.50 |
| femtovg-wgpu | drag | 0.98 (0.95..1.23) | 1.20 | 17.29 / 17.92 | 100.00 (0) | 0.113 | 2.48 |

Caveat for Skia: all three Skia drag runs ran in the +240 MB private-bytes mode (about 510 MB gross), and the no-drag Skia runs did not. The drag delta on Skia is therefore confounded with that mode. With the staging upload, Skia drag UI p95 is 0.71 ms (1 run).

## 10-minute soak (compare on, blur on, 600 s window, write_texture path)

| renderer | frames shown (dropped) | UI p95 | interval p95 / p99 | WS first minute -> last minute | private first -> last | WS / private range | CPU | GPU 3D |
|---|---|---|---|---|---|---|---|---|
| skia | 100.00% (0 of 36000) | 3.73 ms | 17.66 / 18.39 | 132.5 -> 36.6 MB (-95.9) | 512.2 -> 512.6 MB (**+0.4**) | 98.6 / 8.8 | 0.136 | 1.67 |
| femtovg-wgpu | 100.00% (0 of 36000) | 1.03 ms | 17.10 / 17.68 | 132.1 -> 37.9 MB (-94.2) | 240.0 -> 240.7 MB (**+0.8**) | 99.2 / 1.2 | 0.095 | 1.50 |

No growth on either renderer (both pass <= 5 MB). The working set fell by about 95 MB once, about 3 minutes in. That is an OS or tool trim, not the app releasing memory (the app has no code that does that). The Skia soak ran in the high private-bytes mode (512 MB gross), which is also why its UI p95 (3.73 ms) is above the matrix run. The soak with the staging upload was not run (stopped by the owner).

## Private bytes: where the figure comes from

Gross private bytes, 120 s (60 s for the baselines) means, no source-ring subtraction:

| renderer | empty Slint window (same features, no textures, no producer) | spike 960x540, compare on, blur on | spike 1080p, compare on, blur on | of which source ring |
|---|---|---|---|---|
| skia | 215 MB (215, 216, 215); Skia on its own D3D, no wgpu: 229 MB | 231 MB (233, 231, 231) | 266 to 278 MB | 4.4 / 17.8 MiB |
| femtovg-wgpu | 198 MB (198, 199, 198) | 192 MB in the 1 low run; 440 / 438 in the other 2 (high mode) | 234 to 237 MB | 4.4 / 17.8 MiB |

Split for the 1080p compare-on / blur-on gate, matrix runs:

| | skia | femtovg-wgpu |
|---|---|---|
| Driver / renderer baseline (empty window) | 215 | 198 |
| Spike textures, pipeline, staging in the driver (remainder) | about 33 to 45 | about 20 |
| Source ring (in-process, subtracted by §6.0) | 17.8 | 17.8 |
| **Gross** | 266 to 278 | 234 to 237 |
| **Net of ring (threshold 220)** | 248 to 260 | 216 to 218 |

* **The baseline alone is 198 to 215 MB, i.e. 90 to 98% of the 220 MB threshold.** Creating the DX12 device and the swapchain commits about 105 MB at once (private goes 53 -> 157 MB between `after-show` and `rendering-setup`, both renderers). The threshold is mostly a driver cost on this machine, not something the spike's textures or the ring drive. Sampler "GPU dedicated" is 141 to 157 MB for the empty window.
* The VirtualQuery walk (`--vmstats`, low-mode Skia run `matrix\skia-con-bon-run1`) lists about 230 MB of committed private regions at 8 s (the rest of the 266 MB gross is kernel-side commit for GPU allocations that VirtualQuery cannot see): 2 x 32 MB, 31, 26, 18, 17 and 16 MB blocks and a few 8 MB regions. In a high-mode run about 30 more 8 MB regions appear (268 MB in the "<16 MB" bucket against 28 MB).
* **A second mode adds about 240 MB.** In some runs private bytes grow by about 8 MB for each of the first 30 to 60 frames (steps of about 48 MB per 100 ms, from 0.5 s after the first rendered frame), then stay about 240 MB higher (about 500 MB gross on Skia, about 440 MB on FemtoVG at 960x540); in some runs the memory is released again later (FemtoVG at 960x540: 440 -> 192 MB at 23 to 49 s; Skia: 467 -> 267 MB at 3.8 s).
  * Located with `--trace` per-frame lines (`results\mem-diag-frames\skia-mf-run*.log`, 4 runs, 200 frames each): the growth is inside `queue.write_texture` (the upload stage), about +8 MB on every frame in the high runs (summed positive increments 1602 to 1615 MB over 200 frames), and +11 to +12 MB in total in the low runs. It is not the draw, not Slint's render, not between frames.
  * Ruled out: window focus / occlusion (the only winit events are two `Resized` events at +0.1 to +0.4 s; no `Focused` / `Occluded`); per-frame `Image` re-import and renderer re-setup (exactly one `setup-ok` and one `import-ok` in each of the 38 matrix, drag, soak and 960x540 logs); `device.poll` per frame (`--poll`, high mode still 2 of 3); my colour check (`--no-colour-check`, still high in 3 of 6 Skia runs and 3 of 3 FemtoVG 960x540 runs); frame-size scaling (the same 48 MB steps at 960x540); the sampler (a sampler-only run is flat at 265.7 MB); the popover (high mode also seen with blur off).
  * It correlates with **time of day**, not with config. All 12 Skia matrix runs (18:08 to 19:14) were low. Skia runs from 19:17 on were mostly high (drag 3 of 3, the soak, 6 of 9 Skia `--trace` runs plus one transient), with low runs interleaved (20:35, 20:40, 20:41, 20:48 to 20:51). FemtoVG was high in 1 of its 15 matrix and drag runs (`coff-boff-run1`, 463 MB net) plus one transient (`con-boff-run2`: 445 MB at 8 s, 234 MB at exit), and in 3 of 3 of the 960x540 `--trace` runs and 2 of 3 of the earlier 960x540 runs. In the main phases (matrix, drag, soak, 960x540) 8 of 38 runs were high; all 8 staging-path runs were low.
  * **Cause: suspected: Mem Reduct working-set trims / driver re-residency, unconfirmed.** What my data supports: a machine-state factor (the mode flips with time), a mechanism in wgpu's `write_texture` staging allocations (about 8 MiB blocks kept alive for about 30 frames), and one OS-level working-set collapse (more than 30% in a second) in 22 of 53 sampled runs. What it does not show: no periodicity and no alignment between those collapses, the frame stalls and the jump (below). The persistent staging ring avoids the whole thing (8 of 8 runs flat).
  * **One short A/B would confirm it** (about 6 minutes): quit Mem Reduct, then run the Skia drag config (`run-one.ps1 -Renderer skia -Drag -VmStats -Window 30 -Warmup 5 -Extra "--trace"`) 3 times, and the same 3 times with Mem Reduct running. If the +240 MB steps vanish with it closed (private flat at about 270 MB gross), the cause is Mem Reduct. If they stay, the cause is wgpu / driver staging reclamation.

### Mem Reduct check on the data I have (no new runs)

* Frame stalls over 100 ms after the first 3 s: 12 stalls in 5 runs, none periodic. Times (s after first frame): femtovg-wgpu con-boff-run1 at 8.7, 9.2, 18.1, 22.1, 54.9 (up to 3.8 s long); skia con-boff-run1 at 118.2, 118.6; skia con-boff-run2 at 7.3, 100.4, 101.4; skia coff-boff-run1 at 7.7; skia drag-run3 at 7.7. The stalls at 7.3 to 8.7 s (0.2 to 0.6 s) match my own `--vmstats` walk at the 8 s mark (UI thread), inside the 10 s warm-up. The longer ones (2.1 s at 9.2 s, 3.8 s at 18.1 s, 2.7 s at 54.9 s, 1.7 s at 118.6 s) are all in compare-on / blur-off runs, at irregular times.
* Working-set collapses: at most one per run, at 5 to 206 s into the run; the 600 s soaks show one each (at 182 s and 206 s of the sampler), not one every few minutes. They do not line up with the stalls (e.g. skia con-boff-run1: collapse at about 98 s, stall at 118 s).
* Conclusion: nothing in the data shows a regular Mem Reduct interval. A trigger on a condition (rather than a timer) cannot be excluded. Mem Reduct is recorded as a **machine-state factor** for all numbers here, including the three disturbed runs below.

## Skia upload fix (`--upload staging`, behind a flag; original path stays the default)

Persistent ring of 4 mapped `MAP_WRITE | COPY_SRC` buffers (6.6 MB each, rows padded to 256 B): memcpy into the next free slot, unmap, 4x `copy_buffer_to_texture`, submit, re-map; `device.poll` each frame; falls back to `write_texture` when no slot is ready. Code: `slint-preview\src\gpu.rs` (`Staging`, `upload_staged`), flags `--upload staging`, `--ring N`.

Compare on, blur on, 120 s, 3 runs each (median run):

| | UI busy p95 / p99 | `write_texture` or staging copy p50 | interval p95 / p99 | CPU | GPU 3D | private net (gross) | UI p95 per run |
|---|---|---|---|---|---|---|---|
| skia, write_texture (default) | 2.56 / 3.03 | 1.56 ms | 17.48 / 18.18 | 0.110 | 1.87 | 260 (278) | 2.38, 2.56, 3.85 |
| **skia, staging** | **0.79 / 0.97** | **0.30 ms** | 17.03 / 17.52 | 0.073 | 1.32 | 301 (319) | 1.39, 0.77, 0.79 |
| femtovg, write_texture (default) | 1.03 / 1.31 | 0.32 ms | 17.13 / 17.74 | 0.105 | 1.50 | 218 (236) | 0.93, 1.03, 1.52 |
| femtovg, staging | 0.95 / 1.16 | 0.31 ms | 17.08 / 17.81 | 0.091 | 1.37 | 269 (287) | 1.17, 0.95, 0.94 |

* Skia: the upload cost drops from about 1.6 to 2.0 ms to 0.3 ms, UI p95 falls to under 1 ms in 2 of 3 runs, the run-to-run swing (2.4 to 3.9 ms) goes away, and Skia's private bytes stay flat at one mode (8 of 8 runs). Drag with staging: Skia 0.71 ms UI p95, FemtoVG 0.90 ms, 0 drops on both.
* FemtoVG: no gain (1.03 -> 0.95 ms).
* Cost: about +50 MB private on both (301 against 260 net on Skia, 269 against 218 on FemtoVG), so the private-bytes row fails on both renderers with the 4-slot ring. A 4-slot ring is 26.5 MB; the rest is allocator overhead.
* Partial ring-size test (30 s windows, stopped by the owner, 1 or 2 runs each, so indicative only): 2 slots gross private 286 MB (Skia) and 255 MB (FemtoVG) against 4 slots 319 and 287; UI p95 1.04 / 1.28 ms (Skia, 2 runs), 1.48 ms (FemtoVG). 3 slots: 292 / 257 MB; 1.19 / 1.49 ms. The fallback counter never printed (teardown is not reached at quit), so ready-slot misses are unknown.
* Decision: the original `write_texture` path stays the default, because the fix is not clearly better on both renderers (no gain, and +50 MB, on FemtoVG). It is the recommended path if Skia is ever needed: use `--upload staging` and a 2- to 3-slot ring.

## Incidents and data hygiene

* **Operator close: `matrix\skia-coff-bon-run3`.** The owner closed the spike window by hand (misclick) about 75 s into the run: 58 of 120 sampler samples, no frame CSV. It is **not an app failure** and not counted as one. Its files are in `discarded\skia-coff-bon-run3-*`; the config was rerun (`matrix\skia-coff-bon-run3-*`, full).
* My own error: the first `-Only` rerun also redid `skia-coff-bon` run 1 and 2 (a PowerShell loop variable shadowed the `-Run` parameter). The original run 1 and 2 were restored to `matrix\`; the two extra, full reruns are kept in `matrix-extra-reruns\`. The script is fixed.
* Instrument failure: `mem\femtovg-wgpu-960x540-con-bon-run2` lost its sampler to a locked file (the app ran the full 85 s). Moved to `discarded\sampler-file-lock-*`, rerun; `run-sampler.ps1` now retries its write.
* Coverage check (`check-coverage.py`, run on every phase): matrix 24 of 24 full (last row at 144.5 to 144.7 s, 121 sampler samples, no early exit), drag 6 of 6, soak 2 of 2, mem 13 of 13, upload-fix 8 of 8. **No other run was truncated.**
* Runs that ran to the end but dropped frames (kept, flagged): `matrix\femtovg-wgpu-con-boff-run1` (94.07% shown, stalls up to 3.8 s), `matrix\skia-con-boff-run1` (98.18%), `matrix\skia-con-boff-run2` (96.25%). All are compare-on / blur-off, not the gate config; the median runs used in the tables are clean (100.00%). Cause unknown; machine state (Mem Reduct, desktop use) is the suspect.
* Stopped by the owner, so **not done**: the Mem Reduct A/B; the 10-minute soak with the staging path (`run-phase.ps1 -Phase soak-staging`); the full ring-size test (5 of 8 planned 30 s runs finished, one interrupted run in `discarded\interrupted-by-owner-stop-*`).
* **Builds.** After the tree moved to `<repo>`, both release variants were rebuilt from scratch with the final code: `cargo build --release --features femtovg-wgpu --target-dir target/femtovg-wgpu` (Finished, 3m 05s, exe 18.2 MB) and `--features skia --target-dir target/skia` (Finished, 1m 29s, exe 21.3 MB). `cargo test` in `common\nv12-source`: 9 passed, 0 failed.
* No `slint-preview` process was running when I finished (stopped at the owner's request). Mem Reduct (pid 18540) was still running and untouched.

## Files

* Matrix: `results\matrix\<renderer>-c{on|off}-b{on|off}-run{1..3}-{frames.csv,sampler.csv,sampler.csv.summary.txt,app.log}`
* Drag: `results\drag\`; soak: `results\soak\`; private-bytes baselines: `results\mem\` (`*-empty-run*`, `*-960x540-con-bon-run*`, `skia-empty-nowgpu-run1`); staging fix: `results\upload-fix\`; targeted traces: `results\mem-diag\`, `results\mem-diag-nocolour\`, `results\mem-diag-frames\`; ring test: `results\ring-test\`; discarded runs: `results\discarded\`; extra reruns: `results\matrix-extra-reruns\`; run progress: `results\progress.log`, `results\phase-*.log`.
* Tools: `common\measure\run-one.ps1`, `run-phase.ps1`, `run-diag-mem.ps1`, `analyze.py`, `report.py`, `check-coverage.py`, `trace-report.py`, `mf-report.py`.
* Code changes (all in `slint-preview`): `src\main.rs` (flags `--drag-split`, `--empty`, `--no-wgpu`, `--upload`, `--ring`, `--vmstats`, `--trace`, `--poll`, memory phase logging), `src\gpu.rs` (staging ring), `ui\app.slint` (`public function move-split`, `video-w`, `video-h`), `Cargo.toml` (`windows` feature `Win32_System_Memory`).

# S-A summary: Slint 1080p60 NV12 preview with split compare

Spike S-A of `<workspace>\native-ui-kit-design\DESIGN.md` §6.1. Written 2026-12-02 from data already in `spikes\results\`. No run was made for this file.
`discarded\` (one memory run lost to a sampler file lock) is excluded.

**Verdict: Slint passes S-A. `femtovg-wgpu` passes every row. Skia fails the private-bytes row in every run. Recommended default renderer: `femtovg-wgpu`.**
Caveat: the femtovg private-bytes pass is 2 MB under the line, and a ~240 MB private-bytes jump seen on both renderers (section 4.3) is unexplained.

## 1. Machine state and method

* Ryzen 7 9800X3D, RTX 5080, Windows 11 26300, display 2560 wide at **279 Hz**, scale 100%, shell **not elevated**.
* Slint `=1.19.1`, feature `compat-1-18`. Skia runs on wgpu 30 (DX12) via `renderer_name("skia")` + `require_wgpu_30`. The other renderer is `femtovg-wgpu`.
  The wgpu texture import (`Image::try_from(wgpu::Texture)`, `Rgba8Unorm`) works on both. Skia needs one extra feature-only line, `wgpu = { version = "30", default-features = false, features = ["wgsl"] }`, for `ShaderSource::Wgsl`. FemtoVG-wgpu does not.
* Per run: 10 s warm-up, 120 s window, 3 runs per config, median run kept (chosen by UI-thread p95, as `report.py` does). Analysis: `common\measure\{analyze,report,check-coverage,trace-report,mf-report}.py`, plus `private-scan.py` and `run-detail.py` (added for this file).
* **PresentMon could not run** (it needs elevation: "access denied" without admin). Present interval is therefore the in-app interval between `t_after_render` of consecutive shown frames. It is a CPU-side proxy, not a display-change time.
* CPU is process CPU from the sampler. The producer's 0.15 ms per frame (~0.01 cores) is **not** subtracted. Memory is net of the 17.8 MiB (18.7 MB) source ring unless it says gross.
* **Mem Reduct (memory cleaner) was running during every run, and the owner's desktop was in use.** Mem Reduct trims working sets, so the *working set* means are unreliable (soak working set falls from ~132 MB to ~37 MB, and some runs have a mean of 21 to 40 MB). Private bytes are not trimmed by a working-set trim. The ~240 MB private-bytes jump may still be linked to it (section 4.3).
* Coverage (`check-coverage.py matrix`): 24 of 24 matrix runs are full-length, 0 truncated. Three `con-boff` runs (femtovg run1, skia run1 and run2) had 1 to 4 s stalls, so they have 6700 to 7069 of 7200 expected window frames. This is "disturbed" data. It does not affect the gate config `con-bon`, where all 6 runs show 100.00% of frames.
* Every run did exactly one renderer setup and one texture import (`RenderingSetup` once in each `--trace` log), so per-frame re-import is ruled out.
* Smoke checks (top-level files `slint-preview-*-smoke.log`, `blur-*.png`, README "Smoke results"): colour patches (8 read back) are all within 1 on both renderers (limit 2). Blur is real on both: Laplacian variance of the stripe under the popover is 0.22 (skia) / 0.21 (femtovg) against 52.36 for a tint-only popover, a **99.6%** drop (limit 80%).

## 2. §6.1 pass/fail, compare on, blur on, 1920x1080 (median run of 3)

Source: `python -I common\measure\report.py results gate` and `... matrix`, folder `matrix\`, runs `*-con-bon-run1..3`. Median run: skia `run3`, femtovg `run2`. Ranges are min..max over the 3 runs.

| Row | Threshold | skia | | femtovg-wgpu | |
|---|---|---|---|---|---|
| Source frames shown | >= 99.5% | 100.00% (0 dropped); all 3 runs 100.00% | PASS | 100.00% (0 dropped); all 3 runs 100.00% | PASS |
| Present interval p95 (proxy) | <= 18.0 ms | 17.48 (17.42..18.26) | PASS (run2 = 18.26 over) | 17.13 (17.08..17.23) | PASS |
| Present interval p99 (proxy) | <= 22.0 ms | 18.18 (18.04..18.99) | PASS | 17.74 (17.60..18.04) | PASS |
| UI-thread busy p95 | <= 3.0 ms | 2.56 (2.38..3.85) | PASS (run2 = 3.85 over) | 1.03 (0.93..1.52) | PASS |
| UI-thread busy p99 | <= 6.0 ms | 3.03 (2.81..4.44) | PASS | 1.31 (1.17..1.96) | PASS |
| Process CPU, mean | <= 0.40 cores | 0.110 (0.110..0.136) | PASS | 0.105 (0.092..0.105) | PASS |
| GPU 3D, mean | <= 10% | 1.87% (1.60..1.87) | PASS | 1.50% (1.48..1.55) | PASS |
| Working set, net of ring | <= 150 MB | 115 MB max (mean 115) | PASS | 115 MB max (mean 115) | PASS |
| Private bytes, net of ring | <= 220 MB | **260 MB** (249..260); gross 278 (267..278) | **FAIL** | 218 MB (216..218); gross 236 (234..236) | PASS (2 MB margin) |
| Memory growth, 10 min soak | <= 5 MB | +0.4 MB (first minute 512.2 -> last minute 512.6) | PASS | +0.8 MB (240.0 -> 240.7) | PASS |
| Split drag, 60 Hz pointer moves | UI p95 <= +1.0 ms, no extra drops | +0.26 ms (2.56 -> 2.82), 0 -> 0 drops in the median run | PASS, with caveat (below) | -0.05 ms (1.03 -> 0.98), 0 -> 0 drops | PASS |
| Colour patches | within +-2 | all within 1 | PASS | all within 1 | PASS |
| Blur (variance drop vs tint) | >= 80% | 99.6% | PASS | 99.6% | PASS |

Notes on the table:

* "Without jump" private bytes: none of the 3 `con-bon` runs of either renderer contains the ~240 MB jump (gross private is flat 234 to 278 MB for all six, `private-scan.py`). So the raw figures above **are** the without-jump figures. The same configs with the jump are in section 4.3: skia drag/soak runs sit at ~510 MB gross (~494 net), and no gate run was in that state.
* Working set: the sampler's working set is trimmed by Mem Reduct in about a third of the runs (means 21 to 40 MB in a few). The row uses the mean and max of the median run; max net is 115 MB for both and cannot pass or fail differently in the other runs (maxima are 114 to 118).
* Drag caveat (skia): all three skia drag runs were in the jump state (gross private 511 to 512 MB) while the no-drag runs were not, so this delta is confounded. Drag run1 dropped 34 frames (99.53% shown) and had UI p95 4.62 ms; run2 and run3 had 0 drops (UI p95 2.63 / 2.82). Femtovg drag runs: 0 drops, UI p95 0.95..1.23.
* Skia's UI-thread pass is thin: UI p95 per run is 2.38, 2.56 and 3.85 ms against 3.0 (one run over), and the interval p95 of run2 is 18.26 ms (line 18.0). The README's smoke-run warning that skia sits close to the 3.0 ms line holds.

## 3. The 4-config matrix (median run, 1920x1080, `matrix\`)

CPU in cores. WS and private are net of the 17.8 MiB ring. `write_texture` is p50 of the four `queue.write_texture` calls.

| renderer | compare | blur | shown % (dropped) | interval p95 / p99 ms | UI busy p95 / p99 ms | CPU | GPU 3D % | WS MB | private MB | write_texture p50 ms |
|---|---|---|---|---|---|---|---|---|---|---|
| skia | off | off | 100.00 (0) | 17.06 / 17.52 | 0.50 / 0.63 | 0.058 | 1.09 | 111 | 242 | 0.18 |
| femtovg-wgpu | off | off | 100.00 (0) | 17.06 / 17.47 | 0.67 / 0.84 | 0.069 | 1.20 | 111 | 214 | 0.17 |
| skia | off | on | 100.00 (0) | 17.09 / 17.74 | 0.65 / 0.81 | 0.075 | 1.21 | 97 | 242 | 0.18 |
| femtovg-wgpu | off | on | 100.00 (0) | 17.14 / 17.88 | 0.89 / 1.15 | 0.079 | 1.41 | 115 | 220 | 0.18 |
| skia | on | off | 100.00 (0) | 17.92 / 18.38 | 3.02 / 3.49 | 0.116 | 1.57 | 114 | 248 | 2.04 |
| femtovg-wgpu | on | off | 100.00 (0) | 17.13 / 17.89 | 0.98 / 1.22 | 0.104 | 1.35 | 23 | 217 | 0.34 |
| skia | on | on | 100.00 (0) | 17.48 / 18.18 | 2.56 / 3.03 | 0.110 | 1.87 | 115 | 260 | 1.56 |
| femtovg-wgpu | on | on | 100.00 (0) | 17.13 / 17.74 | 1.03 / 1.31 | 0.105 | 1.50 | 115 | 218 | 0.32 |

Spread over the 3 runs (`report.py matrix`, "matrix spread"):

* Shown %: min 94.07% (femtovg `con-boff`) and 96.25% (skia `con-boff`). Both come from the disturbed `con-boff` runs with 1 to 4 s stalls. All other configs are 99.85% or higher. Skia `con-boff` UI p95 spans 2.53..8.69 ms for the same reason.
* Femtovg `coff-boff` private 214..463 MB: run1 carries the jump (section 4.3).
* WS net 21..115 (femtovg `con-*`) and 72..111 (skia): working-set trims by Mem Reduct. The femtovg `con-boff` WS of 23 MB in the table is a trimmed run, not a real saving.
* Cost of compare on: skia's `write_texture` goes from 0.18 to 1.56..2.04 ms and UI p95 from 0.50..0.65 to 2.56..3.02 ms. Femtovg goes from 0.17 to 0.32..0.34 ms and UI p95 from 0.67..0.89 to 0.98..1.03 ms. Blur adds 0.15 ms (skia) to 0.22 ms (femtovg) of UI p95 with compare off, nothing measurable with compare on, and under 0.5 point of GPU.

## 4. Drag, soak, memory breakdown, staging-upload fix

### 4.1 Split drag at 60 Hz (`drag\`, 3 runs per renderer, 120 s, `--drag-split`)

| renderer | config | UI busy p95 ms (median run; range) | UI p99 | interval p95 / p99 | shown % (dropped) | CPU | GPU 3D % | extra redraws/s |
|---|---|---|---|---|---|---|---|---|
| skia | no drag | 2.56 (2.38..3.85) | 3.03 | 17.48 / 18.18 | 100.00 (0) | 0.110 | 1.87 | 3.8 |
| skia | drag 60 Hz | 2.82 (2.63..4.62) | 3.16 | 17.41 / 18.37 | 100.00 (0) | 0.101 | 2.46 | 58.2 |
| femtovg-wgpu | no drag | 1.03 (0.93..1.52) | 1.31 | 17.13 / 17.74 | 100.00 (0) | 0.105 | 1.50 | 3.8 |
| femtovg-wgpu | drag 60 Hz | 0.98 (0.95..1.23) | 1.20 | 17.29 / 17.92 | 100.00 (0) | 0.113 | 2.48 | 59.1 |

Delta of UI p95 between median runs: skia +0.26 ms, femtovg -0.05 ms. Dragging adds about 55 redraws per second and about 1 point of GPU on both. Skia drag run1: 34 frames dropped (99.53%).

### 4.2 10-minute soak (`soak\`, compare on, blur on, 1920x1080, `window=600`)

| renderer | shown % (dropped) | UI busy p95 ms | interval p95 / p99 ms | private first minute -> last minute (growth) MB, gross | private range | WS first -> last minute | CPU | GPU 3D % |
|---|---|---|---|---|---|---|---|---|
| skia | 100.00 (0) | 3.73 | 17.66 / 18.39 | 512.2 -> 512.6 (+0.4) | 8.8 | 132.5 -> 36.6 | 0.136 | 1.67 |
| femtovg-wgpu | 100.00 (0) | 1.03 | 17.10 / 17.68 | 240.0 -> 240.7 (+0.8) | 1.2 | 132.1 -> 37.9 | 0.095 | 1.50 |

* No growth trend on either renderer. The first-vs-last-minute means differ by under 1 MB. Skia's private bytes oscillate inside a band 8.8 MB wide, so a single first-to-last sample difference can read +8.4 MB (`phase-soak.log`); that is the band, not a trend.
* The skia soak ran in the jump state (about 512 MB gross, section 4.3). Its UI p95 of 3.73 ms is above the 3.0 ms line (not a soak row, but a warning).
* The WS fall of about 95 MB is Mem Reduct trimming the working set, not a leak. Private bytes did not fall.
* The staging-upload variant has no soak run (`upload-fix\` holds 3 runs + 1 drag run per renderer only).

### 4.3 Memory breakdown and the private-bytes jump

Gross private bytes, mean over the window, no-jump runs only (`mem\`, `matrix\`; `report.py mem`, `private-scan.py`):

| | skia | femtovg-wgpu |
|---|---|---|
| Empty window (renderer baseline, no producer, no textures) | 215 (runs 215, 216, 215); GPU dedicated 157 MB | 198 (198, 199, 198); GPU dedicated 141 MB |
| 960x540, compare on, blur on (ring 4.4 MiB) | 231 (233, 231, 231) | 192 (the one run without the jump; the other two read 440 and 438) |
| 1920x1080, compare on, blur on (ring 17.8 MiB) | 267 / 267 / 278 | 235 / 236 / 234 |
| Of that: source ring | 17.8 | 17.8 |
| Of that: textures, staging buffers, renderer surfaces above the empty window and the ring | 267 - 215 - 17.8 = about 34 (up to 45 for run3) | 235 - 198 - 17.8 = about 19 |
| Net of ring (gate figure) | 249 / 249 / 260 | 217 / 218 / 216 |
| GPU dedicated, 1080p | 174..176 MB | 149 MB |

Reading: the renderer baseline costs 17 MB more on skia (215 vs 198). At 1080p skia adds about 15 MB more for surfaces on top of that (blur and compare). The empty window with `--no-wgpu` on skia is 227 MB (1 run), so the wgpu import itself is not what costs the memory: the renderer is. The 960x540 femtovg figure (192) is below its empty-window figure (198), which is within noise, so texture cost at 960x540 cannot be resolved from these runs.

**The ~240 MB jump.** Some runs on both renderers add about 240 to 250 MB of private bytes in the first second and keep it (gross 1080p: skia 509..519, femtovg 480..483; 960x540 femtovg 435..440).

| where seen | runs with the jump |
|---|---|
| matrix `matrix\` | femtovg `coff-boff` run1 (480 whole window), femtovg `con-boff` run2 (483 at the start, back to 234 later). Skia: none of 12 |
| `drag\` | skia 3 of 3 (509..519), femtovg 0 of 3 |
| `mem\` 960x540 | femtovg run1 (440), run2 (438), not run3 (192). Skia 0 of 3 |
| `soak\` | skia (512), not femtovg |
| `mem-diag*` (`--trace`, 50 s) | skia 9 of 15 (`mem-diag` 6 of 9, `mem-diag-nocolour` 3 of 6, at 507..520 gross), femtovg 6 of 6 (435..439, 3 of them released later in the run) |
| `upload-fix\` (staging) | none of 8 runs (one transient peak of 390 at the first sample, then 318) |

What the traces show (`trace-report.py mem-diag`, `mf-report.py mem-diag-frames\skia-mf-run*.log`, the `VM exit` lines of the app logs):

* The growth happens in frames 2 to about 31 (0.1 to 0.9 s after the first frame), in steps of about 48 MB per 0.1 s: 8 MB per frame in the **upload stage** (`write_texture`), about 30 committed regions of 8 MB. The `VM exit` histogram shows 270 MB in the 4 to 16 MB class in jump runs against 22 to 43 MB in clean runs.
* In the 4 `mem-diag-frames` skia runs, runs 1 and 3 show `u+8` on every one of the first 30+ frames and runs 2 and 4 show it almost never (upload increments total 12 MB). The code path is identical.
* Not caused by the colour read-back (`mem-diag-nocolour\` jumps too), not by dragging (no-drag jumps too), not by the window resize events.
* Release happens in 3 steps of 56 to 97 MB, 0.2 s apart: femtovg at 23.5 s, 45.2 s and 48.9 s (the end of the 50 s run) in three runs; skia at 3.5 s and 3.7 s in two runs.
* **Cause: suspected Mem Reduct working-set trims or GPU-driver re-residency of the upload heaps. Unconfirmed.** The shape fits (random per run, whole-heap releases, both renderers, none in the staging variant), but no run was made with Mem Reduct closed.
* **A/B that would confirm it:** quit Mem Reduct (tray menu, Exit, not just stop cleaning), then run 3 repeats each of `skia-con-bon-drag` (jump rate 3 of 3 today) and `femtovg-wgpu-960x540-con-bon` (2 of 3 today) with the existing `run-phase.ps1`/`run-one.ps1`. Jump in 0 of 6 would confirm Mem Reduct. Jump again would point at wgpu or the NVIDIA driver's upload allocation instead. About 10 minutes of runtime.

### 4.4 Skia staging-upload fix (`upload-fix\`, `--upload staging`, ring of 4 mapped buffers, `copy_buffer_to_texture`)

Compare on, blur on, 1080p, 3 runs (median run; range):

| | skia default (`write`) | skia staging | femtovg default | femtovg staging |
|---|---|---|---|---|
| `write_texture` / upload p50 | 1.56 ms (1.56..2.92) | 0.30 ms (0.30..0.47) | 0.32 ms | 0.31 ms |
| UI busy p95 / p99 | 2.56 / 3.03 (2.38..3.85) | **0.79 / 0.97** (0.77..1.39) | 1.03 / 1.31 | 0.95 / 1.16 |
| interval p95 / p99 | 17.48 / 18.18 | 17.03 / 17.52 | 17.13 / 17.74 | 17.08 / 17.81 |
| frames shown | 100.00% | 100.00% | 100.00% | 100.00% |
| CPU, GPU 3D % | 0.110, 1.87 | 0.073, 1.32 | 0.105, 1.50 | 0.091, 1.37 |
| private net of ring (gross) | 260 (278) | **301** (319); fails 220 | 218 (236) | **269** (287); would fail 220 |
| GPU dedicated | 175 MB | 229 MB | 149 MB | 197 MB |
| drag UI p95 (1 run) | 2.82 (median of 3) | 0.71, 100.00% shown | 0.98 | 0.90, 100.00% shown |

* The staging path removes skia's UI-thread cost (p95 2.56 -> 0.79 ms, `write_texture` p50 1.56 -> 0.30 ms) and brings skia level with femtovg. It does not fix the memory row: private bytes go up by about 41 MB (skia) and 51 MB (femtovg). Each of the 4 slots holds the four planes of one pair (about 6.2 MB), and the GPU dedicated figure also rises (skia +54 MB, femtovg +48 MB).
* The ring size matters (`ring-test\`, single 40 s runs, `--ring 2|3`, default 4): gross private skia 286 (ring 2) / 292 (ring 3) against 319 (ring 4); femtovg 255 / 257 against 287. Skia ring 2 run1 dropped 5 frames (99.79%), run2 dropped none. Too few runs to set the ring size.
* The cause of the skia `write_texture` cost in the default path (2.0 ms against 0.3 ms with identical code and wgpu 30.0.2) is still not found. The staging buffer avoids it.
* No jump was seen in any of the 8 staging runs.

## 5. Verdict per DESIGN §6.1

* "Slint passes S-A if at least one renderer passes every row." **`femtovg-wgpu` passes all 13 rows of the table in section 2**, in the median run and in each of the 3 runs (the private row by 2 MB; a run in the jump state would fail it, and none of the 3 gate runs was in that state). **Slint passes S-A.**
* **Skia fails** the private-bytes row (249 to 260 net against 220, in every run) and passes the frame rows only with a thin margin on UI p95 (run2: 3.85 ms and interval p95 18.26 ms over). With the staging fix its UI rows pass with room, and the private row still fails (301 net).
* The "blur only" fallback of the verdict does not apply: blur passes on both renderers (99.6%). DESIGN risk R2 (blur only on one renderer) is retired for these two renderers, and R3 (Skia size) is moot because Skia is not needed for blur.
* Not tested here: window-level acrylic/Mica with these renderers, 150% scale, display refresh other than 279 Hz (vsync wait is outside the measured notifier window), true present times (no PresentMon), a run with Mem Reduct closed.

### Recommended default renderer: `femtovg-wgpu`

| | skia | femtovg-wgpu |
|---|---|---|
| Passes every §6.1 row | no (private bytes) | yes |
| UI-thread p95 / p99 at 1080p compare + blur | 2.56 / 3.03 ms (up to 3.85 / 4.44) | 1.03 / 1.31 ms (up to 1.52 / 1.96): about 2.5x the headroom |
| Same, with the staging upload | 0.79 / 0.97 ms | 0.95 / 1.16 ms |
| CPU / GPU 3D | 0.110 cores / 1.87% | 0.105 cores / 1.50% |
| Private bytes, net of ring | 260 (empty window alone 215 gross) | 218 (empty window alone 198 gross) |
| GPU dedicated memory | 175 MB | 149 MB |
| Exe size | 21.3 MiB | 18.2 MiB |
| Build | prebuilt Skia download, extra `wgpu`/`wgsl` feature line | pure Rust, no extra line |
| Blur / colour | works / within 1 | works / within 1 |

Reasons: cost (equal CPU, lower GPU and memory), UI-thread headroom (the default `write_texture` path costs skia 2 ms per frame at 6.2 MB per frame and femtovg 0.3 ms), exe size (3.3 MB smaller), memory (42 MB lower private bytes at 1080p, the only row that separates them), and no feature workaround. Skia has no measured advantage in S-A. Choose Skia only if a later spike (acrylic, text quality, S-B widgets) needs something that FemtoVG-wgpu lacks.
Watch items for the kit: (1) femtovg's private margin is 2 MB, so treat the 220 MB line as soft (an empty window is already 198 MB gross); (2) run the Mem Reduct A/B before the owner relies on any private-bytes number; (3) if skia is ever chosen, ship the staging upload.

## 6. Executable sizes (`slint-preview\target\<variant>\release\slint-preview.exe`, release profile of DESIGN §6.0, stripped)

| renderer | bytes | MiB | MB |
|---|---|---|---|
| skia | 22,368,256 | 21.3 | 22.4 |
| femtovg-wgpu | 19,075,584 | 18.2 | 19.1 |
| difference | 3,292,672 | 3.1 | 3.3 |

Both binaries include the `--upload staging` code (built 2026-12-02 20:56). The README's earlier figure for femtovg (18.1) predates the staging code.

Build check for this summary, in `spikes\slint-preview` (not run):
`cargo build --release --features skia --target-dir target/skia` and `cargo build --release --features femtovg-wgpu --target-dir target/femtovg-wgpu`: both `Finished` (exit code 0, up to date, 0.6 s and 1.5 s). The `--target-dir` flag is the README's; without it cargo would start a fresh target and rebuild Skia from scratch.

## 7. Where each number comes from

| Item | Files |
|---|---|
| Matrix, gate, spread | `matrix\*-frames.csv`, `*-sampler.csv`, `*-app.log` via `report.py matrix`, `report.py gate`; `matrix-extra-reruns\` holds 2 extra skia `coff-bon` runs (not used in the tables) |
| Coverage | `check-coverage.py matrix` |
| Drag | `drag\*`, `report.py drag` |
| Soak | `soak\*`, `report.py soak` (window 600), `phase-soak.log` |
| Memory breakdown | `mem\*` (`report.py mem`), `private-scan.py` for the per-run levels, `phase-mem.log`, `phase-mem2.log` |
| Jump | `mem-diag\`, `mem-diag-nocolour\`, `mem-diag-frames\`, `trace-report.py`, `mf-report.py`, `VM exit` lines in the `*-app.log` files, `phase-memdiag.log` |
| Staging fix | `upload-fix\*` (`report.py upload`, `run-detail.py`), `ring-test\*`, `phase-upload.log` |
| Colour, blur, smoke | top-level `slint-preview-*-smoke.log`, `blur-*.png`, README "Smoke results" |
| Per-run detail | `run-detail.py`, `private-scan.py` |

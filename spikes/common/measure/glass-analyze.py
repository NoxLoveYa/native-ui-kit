"""S-D scaling analysis (G9 / G10 / G11 / G12) from the run-glass-matrix.ps1 output.

  python -I glass-analyze.py <perf-dir>

Reads the same per-run data as glass-report.py. Prints markdown tables: the scaling rows per renderer and scale, the fit
(GPU ms per regular surface = slope of GPU 3D % over the surface count x frame time; UI-thread p95 delta), the lens cost
(timestamp queries and the A/B), the S-A rows at 3 surfaces + lenses, idle rows and memory deltas.
"""
import glob
import importlib.util
import math
import os
import sys

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("glass_report", os.path.join(here, "glass-report.py"))
gr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gr)

FRAME_MS = 1000.0 / 60.0


def load(d):
    runs = {}
    for fpath in sorted(glob.glob(os.path.join(d, "*-frames.csv"))):
        tag = os.path.basename(fpath)[: -len("-frames.csv")]
        r = {"tag": tag}
        fr = gr.read_frames(fpath, 8.0)
        if fr:
            r.update(fr)
        sp = os.path.join(d, tag + "-sampler.csv")
        if os.path.exists(sp):
            r.update(gr.read_sampler(sp, 5.0))
        r.update(gr.read_log(os.path.join(d, tag + "-app.log")))
        m = gr.read_meta(os.path.join(d, tag + "-meta.txt"))
        r["compile"] = m.get("compile_overlap", "?")
        runs[tag] = r
    return runs


def slope(xs, ys):
    n = len(xs)
    if n < 2:
        return float("nan")
    mx, my = sum(xs) / n, sum(ys) / n
    den = sum((x - mx) ** 2 for x in xs)
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / den if den else float("nan")


def f(v, nd=2):
    return "n/a" if v is None or (isinstance(v, float) and math.isnan(v)) else f"{v:.{nd}f}"


def main():
    runs = load(sys.argv[1])
    out = []
    for rn, short in (("femtovg-wgpu", "fv"), ("skia", "sk")):
        for scale in ("100", "150"):
            tags = {k: v for k, v in runs.items() if k.startswith(f"{short}-s{scale}-n")}
            if not tags:
                continue
            out.append(f"\n#### {rn}, scale {scale}%\n")
            out.append("| surfaces | lens | UI p95 ms | UI p99 ms | CPU cores | GPU 3D % | private MB | WS MB | GPU dedicated MB | frames shown % | interval p95 ms | lens GPU us (per lens / pass) | compile overlap |")
            out.append("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
            for k in sorted(tags, key=lambda t: (int(t.split("-n")[1].split("-")[0]), t.endswith("lenson"))):
                r = tags[k]
                n = int(k.split("-n")[1].split("-")[0])
                lens = "on" if k.endswith("lenson") else "off"
                out.append(
                    f"| {n} | {lens} | {f(r.get('ui_p95'))} | {f(r.get('ui_p99'))} | {f(r.get('cpu_cores'),3)} | {f(r.get('gpu3d_pct'))} | {f(r.get('private_mb'),0)} | {f(r.get('working_set_mb'),0)} | {f(r.get('gpu_dedicated_mb'),0)} | {f(r.get('shown_pct'),2)} | {f(r.get('ivl_p95'))} | {f(r.get('per_lens_us'),1)} / {f(r.get('pass_us'),1)} | {r.get('compile')} |"
                )
            # fit over N with lens off
            xs = sorted({int(t.split("-n")[1].split("-")[0]) for t in tags})
            offs = [(n, tags.get(f"{short}-s{scale}-n{n}-lensoff")) for n in xs]
            offs = [(n, r) for n, r in offs if r and "gpu3d_pct" in r]
            if len(offs) >= 3:
                gpu_slope = slope([n for n, _ in offs], [r["gpu3d_pct"] for _, r in offs])  # % per surface
                ui_slope = slope([n for n, _ in offs], [r["ui_p95"] for _, r in offs])
                cpu_slope = slope([n for n, _ in offs], [r["cpu_cores"] for _, r in offs])
                out.append(f"\nFit over N (lens off): GPU 3D {gpu_slope:+.3f} pp per surface = **{gpu_slope / 100 * FRAME_MS:.3f} ms GPU per regular 320x240 surface per frame** (60 fps); UI p95 {ui_slope:+.3f} ms per surface; CPU {cpu_slope:+.4f} cores per surface.")
            base = tags.get(f"{short}-s{scale}-n0-lensoff")
            n0on = tags.get(f"{short}-s{scale}-n0-lenson")
            n3on = tags.get(f"{short}-s{scale}-n3-lenson")
            n3off = tags.get(f"{short}-s{scale}-n3-lensoff")
            if base and n0on:
                out.append(f"Lens A/B (N=0): GPU 3D {n0on['gpu3d_pct'] - base['gpu3d_pct']:+.2f} pp = {(n0on['gpu3d_pct'] - base['gpu3d_pct']) / 100 * FRAME_MS / 3:.3f} ms per lens (3 lenses); UI p95 {n0on['ui_p95'] - base['ui_p95']:+.2f} ms; private {n0on['private_mb'] - base['private_mb']:+.1f} MB; GPU dedicated {n0on['gpu_dedicated_mb'] - base['gpu_dedicated_mb']:+.1f} MB.")
            if base and n3on:
                out.append(f"3 surfaces + 3 lenses vs baseline: UI p95 {n3on['ui_p95'] - base['ui_p95']:+.2f} ms, GPU 3D {n3on['gpu3d_pct'] - base['gpu3d_pct']:+.2f} pp, CPU {n3on['cpu_cores'] - base['cpu_cores']:+.3f} cores.")
    # panel rows
    out.append("\n#### Panel scene (idle / S-B-like)\n")
    out.append("| run | CPU cores | GPU 3D % | private MB | WS MB | compile overlap |")
    out.append("|---|---|---|---|---|---|")
    for k, r in sorted(runs.items()):
        if "-panel-" in k:
            out.append(f"| {k} | {f(r.get('cpu_cores'),4)} | {f(r.get('gpu3d_pct'))} | {f(r.get('private_mb'),1)} | {f(r.get('working_set_mb'),1)} | {r.get('compile')} |")
    out.append("\n#### Fallback build (no lens pass)\n")
    out.append("| run | UI p95 ms | CPU cores | GPU 3D % | private MB | frames shown % | compile overlap |")
    out.append("|---|---|---|---|---|---|---|")
    for k, r in sorted(runs.items()):
        if k.startswith("fvnl"):
            out.append(f"| {k} | {f(r.get('ui_p95'))} | {f(r.get('cpu_cores'),3)} | {f(r.get('gpu3d_pct'))} | {f(r.get('private_mb'),0)} | {f(r.get('shown_pct'),2)} | {r.get('compile')} |")
    print("\n".join(out))


if __name__ == "__main__":
    main()

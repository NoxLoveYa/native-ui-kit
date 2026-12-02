"""Summarise S-D measurement runs written by run-glass.ps1.

  python -I glass-report.py <perf-dir> [--csv out.csv]

One row per run (tag): UI-thread busy p95 / p99 (the app's BeforeRendering..AfterRendering, new-frame rows after warm-up),
frames shown %, sampler means (CPU cores, GPU 3D %, private / working set / GPU dedicated MB), lens GPU timestamps from the app
log (`LENSGPU` line), and whether a compile overlapped the run (meta.txt).
"""
import csv
import glob
import os
import re
import sys

FREQ = 10_000_000.0


def pct(v, p):
    if not v:
        return float("nan")
    s = sorted(v)
    return s[int(round((len(s) - 1) * p))]


def read_frames(path, warmup_s):
    rows = []
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            rows.append(r)
    if not rows:
        return None
    t0 = int(rows[0]["t_before"])
    cut = t0 + int(warmup_s * FREQ)
    new = [r for r in rows if int(r["t_before"]) >= cut and r["new"] == "1" and r["flag"] == "0"]
    busy = [float(r["ui_busy_us"]) / 1000.0 for r in new]
    frames = [int(r["frame"]) for r in new]
    shown = len(new)
    expected = (frames[-1] - frames[0] + 1) if frames else 0
    extra = len([r for r in rows if int(r["t_before"]) >= cut and r["new"] == "0"])
    ivl = [(int(b["t_after_render"]) - int(a["t_after_render"])) / FREQ * 1000.0 for a, b in zip(new, new[1:])]
    return {
        "ui_p50": pct(busy, 0.5),
        "ui_p95": pct(busy, 0.95),
        "ui_p99": pct(busy, 0.99),
        "shown_pct": 100.0 * shown / expected if expected else float("nan"),
        "dropped": max(0, expected - shown),
        "ivl_p95": pct(ivl, 0.95),
        "extra_redraws": extra,
        "rows": len(rows),
    }


def read_sampler(path, warmup_s):
    cols = {"cpu_cores": [], "working_set_mb": [], "private_mb": [], "gpu3d_pct": [], "gpu_dedicated_mb": []}
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            if float(r["elapsed_s"]) >= warmup_s:
                for k in cols:
                    cols[k].append(float(r[k]))
    out = {}
    for k, v in cols.items():
        out[k] = sum(v) / len(v) if v else float("nan")
    out["ws_max"] = max(cols["working_set_mb"]) if cols["working_set_mb"] else float("nan")
    out["n"] = len(cols["cpu_cores"])
    return out


def read_log(path):
    d = {}
    if not os.path.exists(path):
        return d
    txt = open(path, errors="replace").read()
    m = re.search(r"LENSGPU samples (\d+) lenses (\d+) \| blit\+copy median ([\d.]+) p95 ([\d.]+) mean ([\d.]+) us \| per lens (median ([\d.]+) p95 ([\d.]+) mean ([\d.]+) us|n/a) \| whole pass median ([\d.]+) p95 ([\d.]+) mean ([\d.]+) us", txt)
    if m:
        d["lens_samples"] = int(m.group(1))
        d["lens_n"] = int(m.group(2))
        d["blit_us"] = float(m.group(3))
        d["per_lens_us"] = float(m.group(7)) if m.group(7) else float("nan")
        d["pass_us"] = float(m.group(10))
    m = re.search(r"THEME-APPLIED", txt)
    return d


def read_meta(path):
    d = {}
    if os.path.exists(path):
        for l in open(path):
            if "=" in l:
                k, v = l.strip().split("=", 1)
                d[k] = v
    return d


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return
    d = sys.argv[1]
    out_csv = sys.argv[sys.argv.index("--csv") + 1] if "--csv" in sys.argv else None
    rows = []
    for fpath in sorted(glob.glob(os.path.join(d, "*-frames.csv"))):
        tag = os.path.basename(fpath)[: -len("-frames.csv")]
        r = {"tag": tag}
        fr = read_frames(fpath, 8.0)
        if fr:
            r.update(fr)
        sp = os.path.join(d, tag + "-sampler.csv")
        if os.path.exists(sp):
            r.update(read_sampler(sp, 5.0))
        r.update(read_log(os.path.join(d, tag + "-app.log")))
        m = read_meta(os.path.join(d, tag + "-meta.txt"))
        r["compile"] = m.get("compile_overlap", "?")
        rows.append(r)
    keys = ["tag", "ui_p50", "ui_p95", "ui_p99", "shown_pct", "dropped", "ivl_p95", "cpu_cores", "gpu3d_pct", "private_mb", "working_set_mb", "gpu_dedicated_mb", "blit_us", "per_lens_us", "pass_us", "lens_n", "compile"]
    print(",".join(keys))
    for r in rows:
        print(",".join("" if r.get(k) is None else (f"{r[k]:.3f}" if isinstance(r.get(k), float) else str(r.get(k))) for k in keys))
    if out_csv:
        with open(out_csv, "w", newline="") as f:
            w = csv.writer(f)
            w.writerow(keys)
            for r in rows:
                w.writerow([r.get(k, "") for k in keys])


if __name__ == "__main__":
    main()

"""Metrics of one S-A run from its in-app frame CSV and sampler CSV (DESIGN.md 6.1).

    python -I analyze.py <prefix> [--window 120] [--warmup 10] [--size 1920x1080] [--empty]

<prefix> is the path without the "-frames.csv" / "-sampler.csv" suffix. Prints one JSON object. The frame window is
[first rendered row + warmup, + warmup + window); the sampler window is elapsed_s >= warmup (the sampler already stopped at
warmup + window).
"""
import csv
import json
import math
import os
import sys

FREQ = 10_000_000.0  # QPC ticks per second on this machine (checked against ui_busy_us below)


def pct(sorted_vals, p):
    if not sorted_vals:
        return float("nan")
    i = int(round((len(sorted_vals) - 1) * p))
    return sorted_vals[i]


def stats(vals):
    v = sorted(vals)
    if not v:
        return {"n": 0}
    return {"n": len(v), "mean": sum(v) / len(v), "p50": pct(v, 0.5), "p95": pct(v, 0.95), "p99": pct(v, 0.99), "max": v[-1]}


def read_frames(path):
    rows = []
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            rows.append(
                dict(
                    seq=int(r["seq"]), frame=int(r["frame"]), new=int(r["new"]), flag=int(r["flag"]),
                    t_arrive=int(r["t_arrive"]), t_before=int(r["t_before"]), t_up=int(r["t_upload_done"]),
                    t_after=int(r["t_after_render"]), busy=float(r["ui_busy_us"]), upload=float(r["upload_us"]),
                    latency=float(r["latency_us"]), planes=float(r["planes_us"]),
                )
            )
    return rows


def frame_metrics(rows, warmup, window):
    if not rows:
        return {"error": "no rows"}
    t0 = rows[0]["t_before"]
    lo, hi = t0 + warmup * FREQ, t0 + (warmup + window) * FREQ
    used = [r for r in rows if lo <= r["t_before"] < hi and r["flag"] == 0]
    new = [r for r in used if r["new"] == 1]
    out = {"rows_in_window": len(used), "new_rows": len(new), "extra_redraws": len(used) - len(new)}
    if len(new) < 2:
        return out
    # check the clock
    chk = new[0]["busy"] / ((new[0]["t_after"] - new[0]["t_before"]) / FREQ * 1e6)
    out["clock_check"] = round(chk, 4)
    f0, f1 = new[0]["frame"], new[-1]["frame"]
    expected = f1 - f0 + 1
    shown = len({r["frame"] for r in new})
    out["span_s"] = (new[-1]["t_before"] - new[0]["t_before"]) / FREQ
    out["expected"] = expected
    out["shown"] = shown
    out["dropped"] = expected - shown
    out["shown_pct"] = 100.0 * shown / expected
    ivl = [(b["t_after"] - a["t_after"]) / FREQ * 1e3 for a, b in zip(new, new[1:])]
    out["after_interval_ms"] = stats(ivl)
    out["ivl_over_22ms"] = sum(1 for x in ivl if x > 22.0)
    out["ivl_over_18ms"] = sum(1 for x in ivl if x > 18.0)
    out["ui_busy_ms"] = stats([r["busy"] / 1e3 for r in new])
    out["ui_busy_all_rows_ms"] = stats([r["busy"] / 1e3 for r in used])
    out["arrive_to_submit_ms"] = stats([(r["t_up"] - r["t_arrive"]) / FREQ * 1e3 for r in new])
    out["arrive_to_after_ms"] = stats([r["latency"] / 1e3 for r in new])
    out["wake_ms"] = stats([(r["t_before"] - r["t_arrive"]) / FREQ * 1e3 for r in new])
    out["upload_submit_ms"] = stats([r["upload"] / 1e3 for r in new])
    out["write_texture_ms"] = stats([r["planes"] / 1e3 for r in new])
    return out


def read_sampler(path):
    rows = []
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            rows.append({k: float(v) for k, v in r.items()})
    return rows


def sampler_metrics(rows, warmup, ring_mib):
    use = [r for r in rows if r["elapsed_s"] >= warmup] or rows
    if not use:
        return {"error": "no samples"}

    def col(k):
        return [r[k] for r in use]

    m = lambda v: sum(v) / len(v)
    out = {
        "samples": len(use),
        "cpu_cores": stats(col("cpu_cores")),
        "gpu3d_pct": stats(col("gpu3d_pct")),
        "ws_mb": stats(col("working_set_mb")),
        "private_mb": stats(col("private_mb")),
        "gpu_dedicated_mb": stats(col("gpu_dedicated_mb")),
        "ring_mib": ring_mib,
        "ws_net_mean": m(col("working_set_mb")) - ring_mib,
        "private_net_mean": m(col("private_mb")) - ring_mib,
        "ws_net_max": max(col("working_set_mb")) - ring_mib,
        "private_net_max": max(col("private_mb")) - ring_mib,
    }
    # first minute vs last minute (soak), relative to the first sample after warm-up
    t0 = use[0]["elapsed_s"]
    t1 = use[-1]["elapsed_s"]
    if t1 - t0 >= 150:
        first = [r for r in use if r["elapsed_s"] < t0 + 60]
        last = [r for r in use if r["elapsed_s"] > t1 - 60]
        for k, name in (("working_set_mb", "ws"), ("private_mb", "private")):
            a, b = m([r[k] for r in first]), m([r[k] for r in last])
            out[f"soak_{name}_first_min"] = a
            out[f"soak_{name}_last_min"] = b
            out[f"soak_{name}_growth"] = b - a
            out[f"soak_{name}_range"] = max(r[k] for r in use) - min(r[k] for r in use)
    return out


def analyze(prefix, window=120, warmup=10, size="1920x1080", empty=False):
    w, h = (int(x) for x in size.split("x"))
    ring = 0.0 if empty else w * h * 9 / 1048576.0
    out = {"prefix": os.path.basename(prefix)}
    fp, sp = prefix + "-frames.csv", prefix + "-sampler.csv"
    if os.path.exists(fp) and not empty:
        out["frames"] = frame_metrics(read_frames(fp), warmup, window)
    if os.path.exists(sp):
        out["sampler"] = sampler_metrics(read_sampler(sp), warmup, ring)
    return out


if __name__ == "__main__":
    a = sys.argv[1:]
    prefix = a[0]
    opt = {"window": 120, "warmup": 10, "size": "1920x1080", "empty": False}
    i = 1
    while i < len(a):
        if a[i] == "--empty":
            opt["empty"] = True
            i += 1
        else:
            opt[a[i].lstrip("-")] = type(opt[a[i].lstrip("-")])(a[i + 1])
            i += 2
    print(json.dumps(analyze(prefix, **opt), indent=1))

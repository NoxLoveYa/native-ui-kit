"""Coverage check of every run in a results folder: did the 120 s window (default) get fully recorded?

    python -I check-coverage.py <folder> [--window 120] [--warmup 10] [--min-frac 0.99]

For each <tag>-frames.csv: app 'ran N s' (log) vs expected, new frames inside the window vs window*60, sampler samples after
warm-up vs window. A run is TRUNCATED when any of them falls below min-frac of the expectation. Prints one line per run.
"""
import csv
import glob
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402

a = sys.argv[1:]
folder = a[0]
window, warmup, min_frac = 120.0, 10.0, 0.99
for i in range(1, len(a), 2):
    k = a[i].lstrip("-")
    if k == "window":
        window = float(a[i + 1])
    elif k == "warmup":
        warmup = float(a[i + 1])
    elif k == "min-frac":
        min_frac = float(a[i + 1])

bad = 0
for lp in sorted(glob.glob(os.path.join(folder, "*-app.log"))):
    prefix = lp[: -len("-app.log")]
    fp = prefix + "-frames.csv"
    tag = os.path.basename(prefix)
    log = open(prefix + "-app.log", errors="replace").read() if os.path.exists(prefix + "-app.log") else ""
    m = re.search(r"ran ([0-9.]+)s", log)
    ran = float(m.group(1)) if m else -1.0
    exp_ran = window + warmup + 15
    is_empty = "-empty" in tag
    try:
        rows = analyze.read_frames(fp) if os.path.exists(fp) else []
    except Exception:
        rows = []
    nframes = 0
    if rows:
        t0 = rows[0]["t_before"]
        lo, hi = t0 + warmup * analyze.FREQ, t0 + (warmup + window) * analyze.FREQ
        nframes = sum(1 for r in rows if r["new"] == 1 and lo <= r["t_before"] < hi and r["flag"] == 0)
    sp = prefix + "-sampler.csv"
    ns = 0
    if os.path.exists(sp):
        ns = sum(1 for r in analyze.read_sampler(sp) if r["elapsed_s"] >= warmup)
    last_s = (rows[-1]["t_after"] - rows[0]["t_before"]) / analyze.FREQ if rows else 0.0
    ok_ran = ran >= exp_ran * min_frac
    ok_last = is_empty or last_s >= warmup + window
    ok_sp = ns >= window * min_frac
    ok_fr = is_empty or nframes >= window * 60 * min_frac
    # TRUNCATED = the run ended early (window closed, crash, killed). DROPS = it ran to the end but frames are missing in the window.
    if not (ok_ran and ok_last and ok_sp):
        status = "TRUNCATED"
        bad += 1
    elif not ok_fr:
        status = "drops"
    else:
        status = "full"
    print(f"{status:9} {tag:42} ran {ran:6.1f}s (exp {exp_ran:.0f})  last row {last_s:6.1f}s  window frames {nframes:5d} (exp {int(window * 60)})  sampler samples {ns:4d} (exp {int(window)})")
print(f"{bad} truncated of {len(glob.glob(os.path.join(folder, '*-app.log')))}")

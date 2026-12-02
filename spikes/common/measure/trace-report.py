"""Lines up the private-bytes trace of a --trace run with winit events and frame stalls.

    python -I trace-report.py <folder> [tag-substring]

Per run: private MB at 1 s / 3 s / 10 s / end, the time of every step of >= 40 MB (relative to the first rendered frame), WINEVENT lines,
RENDERSTATE lines, and the stalls (gap between consecutive new frames > 50 ms) with their start time.
"""
import glob
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402

folder = sys.argv[1]
sub = sys.argv[2] if len(sys.argv) > 2 else ""
F = analyze.FREQ
for lp in sorted(glob.glob(os.path.join(folder, "*-app.log"))):
    tag = os.path.basename(lp)[: -len("-app.log")]
    if sub not in tag:
        continue
    rows = analyze.read_frames(lp[: -len("-app.log")] + "-frames.csv")
    t0 = rows[0]["t_before"] if rows else 0
    trace, events = [], []
    for line in open(lp, errors="replace"):
        m = re.match(r"TRACE (\d+) (\d+) (\d+)", line)
        if m:
            trace.append(((int(m.group(1)) - t0) / F, int(m.group(2)) / 1048576.0, int(m.group(3)) / 1048576.0))
            continue
        m = re.match(r"(WINEVENT|RENDERSTATE) (\d+) (.*)", line)
        if m:
            events.append(((int(m.group(2)) - t0) / F, m.group(1), m.group(3).strip()))
    def at(t):
        c = [p for p in trace if p[0] <= t]
        return c[-1][1] if c else float("nan")
    steps = []
    for a, b in zip(trace, trace[1:]):
        if abs(b[1] - a[1]) >= 40:
            steps.append(f"{b[0]:+.1f}s {a[1]:.0f}->{b[1]:.0f}")
    new = [r for r in rows if r["new"] == 1]
    stalls = [(round((a["t_after"] - t0) / F, 1), round((b["t_after"] - a["t_after"]) / F * 1e3)) for a, b in zip(new, new[1:]) if (b["t_after"] - a["t_after"]) / F > 0.05]
    end = trace[-1][1] if trace else float("nan")
    print(f"{tag}: private MB at 0.5s {at(0.5):.0f}, 1s {at(1):.0f}, 3s {at(3):.0f}, 10s {at(10):.0f}, end {end:.0f}")
    print(f"   steps >=40MB: {', '.join(steps) or 'none'}")
    print(f"   events: {'; '.join(f'{t:+.1f}s {k} {n}' for t, k, n in events) or 'none'}")
    print(f"   stalls >50ms (t s, ms): {stalls[:12]}{' ...' if len(stalls) > 12 else ''}  ({len(stalls)} total)")

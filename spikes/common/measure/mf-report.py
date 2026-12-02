"""Which stage of the first frames grows private bytes? Parses `MF frame N private MB: ...` lines (slint-preview --trace).

    python -I mf-report.py <log>

Prints the sum of the positive private-bytes increments per stage (between frames = from the previous after-render to this
before-upload; upload; draw; render = Slint/renderer draw until AfterRendering) over all logged frames, the frames with an increment
>= 3 MB, and the frame number of each.
"""
import re
import sys

raw = open(sys.argv[1], "rb").read()
text = raw.decode("utf-16" if raw[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8", errors="replace")
prev_after = None
tot = {"between": 0.0, "upload": 0.0, "draw": 0.0, "render": 0.0}
big = []
n = 0
for line in text.splitlines():
    m = re.match(r"MF frame (\d+) private MB: before-upload ([0-9.]+) after-upload ([0-9.]+) after-draw ([0-9.]+) after-render ([0-9.]+)", line)
    if not m:
        continue
    f, b, u, d, a = int(m.group(1)), *(float(m.group(i)) for i in range(2, 6))
    n += 1
    inc = {"between": (b - prev_after) if prev_after is not None else 0.0, "upload": u - b, "draw": d - u, "render": a - d}
    for k, v in inc.items():
        if v > 0:
            tot[k] += v
    if f > 1 and max(inc.values()) >= 3:
        big.append(f"f{f}:" + ",".join(f"{k[0]}+{v:.0f}" for k, v in inc.items() if v >= 3))
    prev_after = a
print(f"{n} frames; positive increments MB by stage (frame 1 excluded from 'big'): " + ", ".join(f"{k} {v:.0f}" for k, v in tot.items()))
print("frames with an increment >= 3 MB: " + (" ".join(big[:60]) or "none") + (" ..." if len(big) > 60 else ""))

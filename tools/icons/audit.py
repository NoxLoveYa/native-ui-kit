"""Optical audit of the kit's icon files (phase-hig-redesign.md 6.8, WP1 step 6).

Each icon sits on a 16 x 16 grid. The audit flattens the single <path> of every `crates/nuk/ui/icons/*.svg`, and reports

  - the bounding box of the geometry (the stroke's half width is added: 0.75 px at stroke 1.5, 1 px for `grip` and `more`),
  - the offset of the bounding box's centre from the centre of the grid (8, 8),
  - the offset of the centre of ink (the mean of points sampled along the path, so a heavy corner pulls it), which is what the eye
    centres on,
  - a flag when the box is off-centre by more than 0.5 px on an axis, or the ink by more than 1 px.

An asymmetric glyph (`down`, `up`, `play`, `undo`) is allowed to be off-centre when the offset is its optical centring: the report is
for a human to read, the flag is only a prompt. Run with `python -I tools/icons/audit.py` from the repository root. Reads the icon
files as data; writes nothing.
"""

import math
import re
import sys
from pathlib import Path

NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
ARGS = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7, "Z": 0}


def arc_points(x0, y0, rx, ry, rot, large, sweep, x1, y1, steps=24):
    """Points of an SVG elliptical arc (endpoint parameterisation, SVG 1.1 appendix F.6)."""
    if rx == 0 or ry == 0 or (x0 == x1 and y0 == y1):
        return [(x1, y1)]
    phi = math.radians(rot)
    cp, sp = math.cos(phi), math.sin(phi)
    dx, dy = (x0 - x1) / 2, (y0 - y1) / 2
    x1p, y1p = cp * dx + sp * dy, -sp * dx + cp * dy
    rx, ry = abs(rx), abs(ry)
    lam = (x1p**2) / (rx**2) + (y1p**2) / (ry**2)
    if lam > 1:
        rx, ry = rx * math.sqrt(lam), ry * math.sqrt(lam)
    num = rx**2 * ry**2 - rx**2 * y1p**2 - ry**2 * x1p**2
    den = rx**2 * y1p**2 + ry**2 * x1p**2
    co = math.sqrt(max(0.0, num / den)) * (-1 if large == sweep else 1)
    cxp, cyp = co * rx * y1p / ry, -co * ry * x1p / rx
    cx, cy = cp * cxp - sp * cyp + (x0 + x1) / 2, sp * cxp + cp * cyp + (y0 + y1) / 2

    def ang(ux, uy, vx, vy):
        a = math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        return a

    t1 = ang(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
    dt = ang((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
    if not sweep and dt > 0:
        dt -= 2 * math.pi
    elif sweep and dt < 0:
        dt += 2 * math.pi
    pts = []
    for i in range(1, steps + 1):
        t = t1 + dt * i / steps
        px, py = rx * math.cos(t), ry * math.sin(t)
        pts.append((cp * px - sp * py + cx, sp * px + cp * py + cy))
    return pts


def arc_args(body):
    """The 7-tuples of an arc command; the two flags are single characters and may be packed (`a4 4 0 100 9` is `4 4 0 1 0 0 9`)."""
    out = []
    i = 0
    skip = lambda: re.compile(r"[\s,]*").match(body, i).end()
    num = lambda: NUM.match(body, i)
    while True:
        i = skip()
        if i >= len(body):
            return out
        vals = []
        for k in range(7):
            i = skip()
            if k in (3, 4):
                vals.append(float(body[i]))
                i += 1
            else:
                m = num()
                vals.append(float(m.group(0)))
                i = m.end()
        out.append(vals)


def flatten(d):
    """Polyline points of a path (curves sampled)."""
    pts = []
    x = y = sx = sy = 0.0
    last_c = None
    for m in re.finditer(r"([MmLlHhVvCcSsQqTtAaZz])([^MmLlHhVvCcSsQqTtAaZz]*)", d):
        cmd, body = m.group(1), m.group(2)
        n = ARGS[cmd.upper()]
        rel = cmd.islower()
        c = cmd.upper()
        if c == "A":
            groups = arc_args(body)
            for a in groups:
                ox, oy = (x, y) if rel else (0.0, 0.0)
                rx, ry, rot, large, sweep, ex, ey = a
                ex, ey = ox + ex, oy + ey
                pts.extend(arc_points(x, y, rx, ry, rot, int(large), int(sweep), ex, ey))
                x, y = ex, ey
            continue
        nums = [float(t) for t in NUM.findall(body)]
        if n == 0:
            x, y = sx, sy
            pts.append((x, y))
            continue
        first = True
        for i in range(0, len(nums), n):
            a = nums[i : i + n]
            ox, oy = (x, y) if rel else (0.0, 0.0)
            if c == "M" and first:
                x, y = ox + a[0], oy + a[1]
                sx, sy = x, y
                pts.append((x, y))
            elif c in ("M", "L"):
                x, y = ox + a[0], oy + a[1]
                pts.append((x, y))
            elif c == "H":
                x = (x if rel else 0.0) + a[0]
                pts.append((x, y))
            elif c == "V":
                y = (y if rel else 0.0) + a[0]
                pts.append((x, y))
            elif c == "C":
                p0, p1, p2, p3 = (x, y), (ox + a[0], oy + a[1]), (ox + a[2], oy + a[3]), (ox + a[4], oy + a[5])
                for k in range(1, 17):
                    t = k / 16
                    u = 1 - t
                    pts.append(tuple(u**3 * p0[j] + 3 * u * u * t * p1[j] + 3 * u * t * t * p2[j] + t**3 * p3[j] for j in range(2)))
                x, y = p3
            elif c == "Q":
                p0, p1, p2 = (x, y), (ox + a[0], oy + a[1]), (ox + a[2], oy + a[3])
                for k in range(1, 17):
                    t = k / 16
                    u = 1 - t
                    pts.append(tuple(u * u * p0[j] + 2 * u * t * p1[j] + t * t * p2[j] for j in range(2)))
                x, y = p2
            elif c == "A":
                rx, ry, rot, large, sweep, ex, ey = a
                ex, ey = ox + ex, oy + ey
                pts.extend(arc_points(x, y, rx, ry, rot, int(large), int(sweep), ex, ey))
                x, y = ex, ey
            else:  # S, T: not used by the kit's icons
                raise SystemExit(f"unsupported command {cmd}")
            first = False
    return pts


def audit(path):
    text = path.read_text(encoding="utf-8")
    d = re.search(r'<path d="([^"]+)"', text).group(1)
    sw = float(re.search(r'stroke-width="([\d.]+)"', text).group(1))
    pts = flatten(d)
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    half = sw / 2
    box = (min(xs) - half, min(ys) - half, max(xs) + half, max(ys) + half)
    bx, by = (box[0] + box[2]) / 2 - 8, (box[1] + box[3]) / 2 - 8
    ix, iy = sum(xs) / len(xs) - 8, sum(ys) / len(ys) - 8
    flag = abs(bx) > 0.5 or abs(by) > 0.5 or abs(ix) > 1.0 or abs(iy) > 1.0
    return path.stem, box, bx, by, ix, iy, flag


if __name__ == "__main__":
    root = Path(sys.argv[1] if len(sys.argv) > 1 else "crates/nuk/ui/icons")
    rows = [audit(p) for p in sorted(root.glob("*.svg"))]
    print(f"{'icon':18} {'box (x0,y0,x1,y1)':26} {'box dx':>7} {'box dy':>7} {'ink dx':>7} {'ink dy':>7}  flag")
    for name, box, bx, by, ix, iy, flag in rows:
        print(f"{name:18} {box[0]:5.2f},{box[1]:5.2f},{box[2]:5.2f},{box[3]:5.2f}   {bx:+7.2f} {by:+7.2f} {ix:+7.2f} {iy:+7.2f}  {'OFF-CENTRE' if flag else ''}")
    print(f"{len(rows)} icons, {sum(1 for r in rows if r[6])} flagged")

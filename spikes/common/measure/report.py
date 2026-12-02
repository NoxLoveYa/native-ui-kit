"""Aggregates the run folders under spikes/results into markdown tables (input of summary.md).

    python -I report.py <results dir> <section>     section: matrix | gate | drag | soak | mem | upload | colour | all
"""
import glob
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402

RENDERERS = ["skia", "femtovg-wgpu"]


def runs(folder, stem, **kw):
    """All analysed runs whose frames CSV is <stem>-run<N>-frames.csv (or the single <stem>-frames.csv)."""
    out = []
    for f in sorted(glob.glob(os.path.join(folder, stem + "-run*-frames.csv")) + glob.glob(os.path.join(folder, stem + "-frames.csv"))):
        prefix = f[: -len("-frames.csv")]
        r = analyze.analyze(prefix, **kw)
        r["log"] = prefix + "-app.log"
        out.append(r)
    return out


def median_run(rs, key=lambda r: r["frames"]["ui_busy_ms"]["p95"]):
    rs = [r for r in rs if "frames" in r and "ui_busy_ms" in r["frames"]]
    rs.sort(key=key)
    return rs[len(rs) // 2] if rs else None


def f(x, n=2):
    return "n/a" if x is None or (isinstance(x, float) and x != x) else f"{x:.{n}f}"


def colour_result(log):
    try:
        t = open(log, errors="replace").read()
    except OSError:
        return None
    m = re.findall(r"colour check: (PASS|FAIL)", t)
    return m[-1] if m else None


def rng(rs, getter, n=2):
    v = [getter(r) for r in rs]
    return f"{min(v):.{n}f}..{max(v):.{n}f}"


def row_metrics(r):
    fr, sp = r["frames"], r["sampler"]
    return {
        "shown": fr["shown_pct"], "dropped": fr["dropped"],
        "ivl95": fr["after_interval_ms"]["p95"], "ivl99": fr["after_interval_ms"]["p99"],
        "ui95": fr["ui_busy_ms"]["p95"], "ui99": fr["ui_busy_ms"]["p99"],
        "st95": fr["arrive_to_submit_ms"]["p95"], "st99": fr["arrive_to_submit_ms"]["p99"],
        "cpu": sp["cpu_cores"]["mean"], "gpu": sp["gpu3d_pct"]["mean"],
        "ws": sp["ws_net_mean"], "ws_max": sp["ws_net_max"], "pv": sp["private_net_mean"], "pv_max": sp["private_net_max"],
        "wt": fr["write_texture_ms"]["p50"],
    }


def matrix_table(folder):
    lines = ["| renderer | compare | blur | shown % (dropped) | after-render ivl p95 / p99 ms | UI busy p95 / p99 ms | arrive->submit p95 ms | CPU cores | GPU 3D % | WS MB (net) | private MB (net) | write_texture p50 ms |",
             "|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for cmp_ in ("off", "on"):
        for blur in ("off", "on"):
            for rn in RENDERERS:
                rs = runs(folder, f"{rn}-c{cmp_}-b{blur}")
                mr = median_run(rs)
                if not mr:
                    continue
                m = row_metrics(mr)
                lines.append(
                    f"| {rn} | {cmp_} | {blur} | {m['shown']:.2f} ({m['dropped']}) | {m['ivl95']:.2f} / {m['ivl99']:.2f} | {m['ui95']:.2f} / {m['ui99']:.2f} "
                    f"| {m['st95']:.2f} | {m['cpu']:.3f} | {m['gpu']:.2f} | {m['ws']:.0f} | {m['pv']:.0f} | {m['wt']:.2f} |"
                )
    return "\n".join(lines)


def spread_table(folder):
    lines = ["| renderer | compare | blur | runs | shown % | ivl p95 | ivl p99 | UI p95 | UI p99 | CPU | GPU | WS net | private net (mean / max) |",
             "|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for cmp_ in ("off", "on"):
        for blur in ("off", "on"):
            for rn in RENDERERS:
                rs = [r for r in runs(folder, f"{rn}-c{cmp_}-b{blur}") if "frames" in r and "shown_pct" in r["frames"]]
                if not rs:
                    continue
                ms = [row_metrics(r) for r in rs]
                g = lambda k, n=2: f"{min(m[k] for m in ms):.{n}f}..{max(m[k] for m in ms):.{n}f}"
                lines.append(
                    f"| {rn} | {cmp_} | {blur} | {len(rs)} | {g('shown')} | {g('ivl95')} | {g('ivl99')} | {g('ui95')} | {g('ui99')} | {g('cpu', 3)} | {g('gpu')} | {g('ws', 0)} | {g('pv', 0)} / {g('pv_max', 0)} |"
                )
    return "\n".join(lines)


def gate(folder, stem_fmt="{rn}-con-bon", **kw):
    """Pass/fail rows for compare on / blur on (median run), per renderer."""
    out = []
    for rn in RENDERERS:
        rs = runs(folder, stem_fmt.format(rn=rn), **kw)
        mr = median_run(rs)
        if not mr:
            continue
        m = row_metrics(mr)
        ok = lambda c: "PASS" if c else "FAIL"
        out.append(f"### {rn} (median of {len(rs)} runs: {mr['prefix']})\n")
        out.append("| row | value | threshold | result |\n|---|---|---|---|")
        out.append(f"| frames shown | {m['shown']:.2f}% ({m['dropped']} dropped) | >= 99.5% | {ok(m['shown'] >= 99.5)} |")
        out.append(f"| after-render interval p95 | {m['ivl95']:.2f} ms | <= 18.0 | {ok(m['ivl95'] <= 18.0)} |")
        out.append(f"| after-render interval p99 | {m['ivl99']:.2f} ms | <= 22.0 | {ok(m['ivl99'] <= 22.0)} |")
        out.append(f"| UI-thread busy p95 | {m['ui95']:.2f} ms | <= 3.0 | {ok(m['ui95'] <= 3.0)} |")
        out.append(f"| UI-thread busy p99 | {m['ui99']:.2f} ms | <= 6.0 | {ok(m['ui99'] <= 6.0)} |")
        out.append(f"| (strict) arrival -> submit done p95 | {m['st95']:.2f} ms | <= 3.0 | {ok(m['st95'] <= 3.0)} |")
        out.append(f"| (strict) arrival -> submit done p99 | {m['st99']:.2f} ms | <= 6.0 | {ok(m['st99'] <= 6.0)} |")
        out.append(f"| process CPU (mean) | {m['cpu']:.3f} cores | <= 0.40 | {ok(m['cpu'] <= 0.40)} |")
        out.append(f"| GPU 3D (mean) | {m['gpu']:.2f}% | <= 10 | {ok(m['gpu'] <= 10)} |")
        out.append(f"| working set net of 17.8 MiB ring (mean / max) | {m['ws']:.0f} / {m['ws_max']:.0f} MB | <= 150 | {ok(m['ws'] <= 150)} |")
        out.append(f"| private bytes net of ring (mean / max) | {m['pv']:.0f} / {m['pv_max']:.0f} MB | <= 220 | {ok(m['pv'] <= 220)} |")
        c = colour_result(mr["log"])
        out.append(f"| colour patches | {c} | within +-2 | {c} |")
        out.append("")
    return "\n".join(out)


def drag_table(results):
    lines = ["| renderer | config | runs | UI busy p95 ms (median run; range) | UI busy p99 | ivl p95 / p99 | shown % (dropped) | CPU | GPU 3D | extra redraws/s |",
             "|---|---|---|---|---|---|---|---|---|---|"]
    delta = []
    for rn in RENDERERS:
        base_all = runs(os.path.join(results, "matrix"), f"{rn}-con-bon")
        drag_all = runs(os.path.join(results, "drag"), f"{rn}-con-bon-drag")
        for name, rs in (("no drag", base_all), ("drag 60 Hz", drag_all)):
            mr = median_run(rs)
            if not mr:
                continue
            m = row_metrics(mr)
            fr = mr["frames"]
            lines.append(
                f"| {rn} | {name} | {len(rs)} | {m['ui95']:.2f} ({rng(rs, lambda r: r['frames']['ui_busy_ms']['p95'])}) | {m['ui99']:.2f} | {m['ivl95']:.2f} / {m['ivl99']:.2f} "
                f"| {m['shown']:.2f} ({m['dropped']}) | {m['cpu']:.3f} | {m['gpu']:.2f} | {fr['extra_redraws'] / 120.0:.1f} |"
            )
        b, d = median_run(base_all), median_run(drag_all)
        if b and d:
            delta.append(
                f"{rn}: UI busy p95 delta {d['frames']['ui_busy_ms']['p95'] - b['frames']['ui_busy_ms']['p95']:+.2f} ms (median runs), "
                f"no-drag run range {rng(base_all, lambda r: r['frames']['ui_busy_ms']['p95'])}, drag run range {rng(drag_all, lambda r: r['frames']['ui_busy_ms']['p95'])}; "
                f"drops {b['frames']['dropped']} -> {d['frames']['dropped']}"
            )
    return "\n".join(lines) + "\n\n" + "\n".join("- " + x for x in delta)


def soak_table(folder, suffix="soak"):
    lines = ["| renderer | frames shown % (dropped) | UI busy p95 | ivl p95 / p99 | WS first min -> last min (growth) MB | private first -> last (growth) MB | WS range | private range | CPU | GPU 3D |",
             "|---|---|---|---|---|---|---|---|---|---|"]
    for rn in RENDERERS:
        p = os.path.join(folder, f"{rn}-{suffix}")
        if not os.path.exists(p + "-frames.csv"):
            continue
        r = analyze.analyze(p, window=600)
        fr, sp = r["frames"], r["sampler"]
        lines.append(
            f"| {rn} | {fr['shown_pct']:.2f} ({fr['dropped']}) | {fr['ui_busy_ms']['p95']:.2f} | {fr['after_interval_ms']['p95']:.2f} / {fr['after_interval_ms']['p99']:.2f} "
            f"| {sp['soak_ws_first_min']:.1f} -> {sp['soak_ws_last_min']:.1f} ({sp['soak_ws_growth']:+.1f}) "
            f"| {sp['soak_private_first_min']:.1f} -> {sp['soak_private_last_min']:.1f} ({sp['soak_private_growth']:+.1f}) "
            f"| {sp['soak_ws_range']:.1f} | {sp['soak_private_range']:.1f} | {sp['cpu_cores']['mean']:.3f} | {sp['gpu3d_pct']['mean']:.2f} |"
        )
    return "\n".join(lines)


def mem_table(folder):
    lines = ["| renderer | scenario | runs | WS MB (mean, gross) | private MB (mean, gross) | private MB per run (mean over window) | private max | GPU dedicated MB | CPU | UI busy p95 |",
             "|---|---|---|---|---|---|---|---|---|---|"]
    scen = [("empty", "empty window", True, "1920x1080"), ("960x540-con-bon", "spike 960x540, compare on, blur on", False, "960x540")]
    for rn in RENDERERS:
        for stem, name, empty, size in scen:
            rs = runs(folder, f"{rn}-{stem}", window=60, empty=empty, size=size)
            sp = [r["sampler"] for r in rs if "sampler" in r]
            if not sp:
                continue
            gross_ws = sum(s["ws_mb"]["mean"] for s in sp) / len(sp)
            gross_pv = sum(s["private_mb"]["mean"] for s in sp) / len(sp)
            per = ", ".join(f"{s['private_mb']['mean']:.0f}" for s in sp)
            mx = max(s["private_mb"]["max"] for s in sp)
            gd = sum(s["gpu_dedicated_mb"]["mean"] for s in sp) / len(sp)
            cpu = sum(s["cpu_cores"]["mean"] for s in sp) / len(sp)
            ui = "-"
            if not empty:
                ui = f"{median_run(rs)['frames']['ui_busy_ms']['p95']:.2f}"
            lines.append(f"| {rn} | {name} | {len(sp)} | {gross_ws:.0f} | {gross_pv:.0f} | {per} | {mx:.0f} | {gd:.0f} | {cpu:.3f} | {ui} |")
    return "\n".join(lines)


if __name__ == "__main__":
    results, section = sys.argv[1], sys.argv[2]
    if section in ("matrix", "all"):
        print("## matrix (median run)\n" + matrix_table(os.path.join(results, "matrix")) + "\n")
        print("## matrix spread (min..max over runs)\n" + spread_table(os.path.join(results, "matrix")) + "\n")
    if section in ("gate", "all"):
        print(gate(os.path.join(results, "matrix")))
    if section in ("drag", "all"):
        print("## drag\n" + drag_table(results) + "\n")
    if section in ("soak", "all"):
        print("## soak\n" + soak_table(os.path.join(results, "soak")) + "\n")
    if section in ("mem", "all"):
        print("## mem\n" + mem_table(os.path.join(results, "mem")) + "\n")
    if section in ("upload", "all"):
        print("## staging fix, compare on blur on\n" + gate(os.path.join(results, "upload-fix"), "{rn}-con-bon-staging") + "\n")
        print("## staging soak\n" + soak_table(os.path.join(results, "upload-fix"), "soak-staging") + "\n")

"""Per-run frame + sampler metrics of the con-bon matrix runs, upload-fix, drag and ring-test (summary.md tables).

    python -I run-detail.py
"""
import glob,os,sys,json
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import analyze
B=os.path.join(os.path.dirname(os.path.abspath(__file__)),"..","..","results")
def show(folder,stem,**kw):
    for f in sorted(glob.glob(os.path.join(B,folder,stem+"-frames.csv"))):
        p=f[:-11]; r=analyze.analyze(p,**kw)
        fr=r.get("frames",{}); sp=r["sampler"]
        if fr:
            print(f"{folder}\\{os.path.basename(p):48} shown {fr['shown_pct']:.2f} drop {fr['dropped']} ui95 {fr['ui_busy_ms']['p95']:.2f} ui99 {fr['ui_busy_ms']['p99']:.2f} ivl {fr['after_interval_ms']['p95']:.2f}/{fr['after_interval_ms']['p99']:.2f} wt50 {fr['write_texture_ms']['p50']:.2f} cpu {sp['cpu_cores']['mean']:.3f} gpu {sp['gpu3d_pct']['mean']:.2f} ws {sp['ws_mb']['mean']:.0f} pvgross {sp['private_mb']['mean']:.0f} pvmax {sp['private_mb']['max']:.0f} gded {sp['gpu_dedicated_mb']['mean']:.0f}")
        else:
            print(f"{folder}\\{os.path.basename(p)} {sp['private_mb']['mean']:.0f}")
show("matrix","*-con-bon-run*")
show("upload-fix","*")
show("drag","*")
show("ring-test","*",window=40,warmup=5)


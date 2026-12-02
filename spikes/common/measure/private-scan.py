"""Private bytes / working set range of every sampler CSV under results (finds the ~240 MB jump runs).

    python -I private-scan.py
"""
import glob,os,sys,csv
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import analyze
base=os.path.join(os.path.dirname(os.path.abspath(__file__)),"..","..","results")
for folder in ["matrix","matrix-extra-reruns","drag","mem","soak","upload-fix","mem-diag","mem-diag-nocolour","ring-test"]:
    for f in sorted(glob.glob(os.path.join(base,folder,"*-sampler.csv"))):
        rows=analyze.read_sampler(f)
        pv=[r["private_mb"] for r in rows]; ws=[r["working_set_mb"] for r in rows]
        if not pv: continue
        print(f"{folder}\\{os.path.basename(f)[:-12]:55} pv first {pv[0]:6.0f} min {min(pv):6.0f} max {max(pv):6.0f} last {pv[-1]:6.0f}  ws min {min(ws):5.0f} max {max(ws):5.0f}")


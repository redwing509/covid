#!/usr/bin/env python3
"""Rule B of UNIT06-ENGINE-AGREEMENT.md. Python standard library only.
usage: compare_mc.py E1_DIR E2_DIR E3_DIR REPORT.md [E2_SEEDS E3_SEEDS]"""
import csv, sys, math, os, glob

e1d, e2d, e3d, rep = sys.argv[1:5]
K2 = int(sys.argv[5]) if len(sys.argv) > 5 else 20
K3 = int(sys.argv[6]) if len(sys.argv) > 6 else 20
STACKS = [int(x) for x in os.environ.get('STACKS', ','.join(map(str, range(24)))).split(',')]
def rd(p):
    with open(p) as fh:
        r = csv.reader(fh); next(r)
        return [[float(v) for v in row] for row in r]
# column maps (0-based, after freq col 0)
C1 = {"peak": (1, 2, 3), "R": (4, 5, 6)}
C2 = {"peak": (1, 2, 3), "R": (4, 5, 6), "dense": (10, 11, 12)}
C3 = {"R": (1, 2, 3), "dense": (4, 5, 6)}
def load(d, pat, ns):
    out = {}
    for s in STACKS:
        fl = sorted(glob.glob(os.path.join(d, pat.format(s=s))))
        if len(fl) < ns: raise SystemExit(f"{d} stack {s}: found {len(fl)} seed files, need {ns}")
        out[s] = [rd(f) for f in fl[:ns]]
    return out
D1 = {}
for s in STACKS:
    fl = sorted(glob.glob(os.path.join(e1d, f"mc_s{s:02d}_seed*.csv")))
    assert len(fl) == 20, (s, len(fl))
    D1[s] = [rd(f) for f in fl]
D2 = load(e2d, "e2_mc_s{s:02d}_seed*.csv", K2)
D3 = load(e3d, "e3_mc_s{s:02d}_seed*.csv", K3)

def stats(D, s, fi, col):
    v = [run[fi][col] for run in D[s]]
    n = len(v); m = sum(v)/n
    sd = math.sqrt(sum((x-m)**2 for x in v)/(n-1))
    return m, sd, n

def compare(A, ca, B, cb, name, key):
    zs = []; maxrel = 0.0; worst = None
    for s in STACKS:
        for fi in range(61):
            for q in range(3):
                ma, sa, na = stats(A, s, fi, ca[key][q])
                mb, sb, nb = stats(B, s, fi, cb[key][q])
                se = math.sqrt(sa*sa/na + sb*sb/nb)
                z = (ma-mb)/se if se > 0 else 0.0
                zs.append(z)
                if q == 1 and mb != 0:
                    rel = abs(ma-mb)/abs(mb)
                    if rel > maxrel: maxrel = rel; worst = (s, fi)
    n = len(zs); big = sum(1 for z in zs if abs(z) > 3.5)/n
    mz = sum(zs)/n; mx = max(abs(z) for z in zs)
    ok = big <= 0.01 and mx <= 7 and abs(mz) <= 0.3
    return dict(name=name, n=n, share_gt35=big, max_abs_z=mx, mean_z=mz, max_rel_p50=maxrel, worst_p50=worst, ok=ok)

res = [
    compare(D2, C2, D1, C1, "B1 peak(grid): engine2 - engine1", "peak"),
    compare(D2, C2, D1, C1, "B1 R: engine2 - engine1", "R"),
    compare(D3, C3, D1, C1, "B2 R: engine3 - engine1", "R"),
    compare(D3, C3, D2, C2, "B3 dense peak: engine3 - engine2", "dense"),
    compare(D3, C3, D2, C2, "B3b R: engine3 - engine2", "R"),
]
ok = all(r["ok"] for r in res)
with open(rep, "w") as fh:
    fh.write(f"# Rule B (Monte Carlo percentile curves)\n\nOVERALL: **{'PASS' if ok else 'FAIL'}**  (engine 2: {K2} seeds, engine 3: {K3} seeds, engine 1: 20 seeds)\n\n")
    fh.write("| comparison | cells | share |z|>3.5 | max |z| | mean z | max rel diff of p50 | verdict |\n|---|---|---|---|---|---|---|\n")
    for r in res:
        fh.write(f"| {r['name']} | {r['n']} | {r['share_gt35']*100:.2f} % | {r['max_abs_z']:.2f} | {r['mean_z']:+.3f} | {r['max_rel_p50']*100:.3f} % (stack/freq {r['worst_p50']}) | {'PASS' if r['ok'] else 'FAIL'} |\n")
print(open(rep).read())
sys.exit(0 if ok else 1)

#!/usr/bin/env python3
"""Rule A of UNIT06-ENGINE-AGREEMENT.md. Python standard library only.
usage: compare_det.py E1_DIR E2_DIR E3_DIR REPORT.md"""
import csv, sys, json, math

e1d, e2d, e3d, rep = sys.argv[1:5]
def rd(p):
    with open(p) as fh:
        r = csv.reader(fh); next(r)
        return [row for row in r]

worst = {k: 0.0 for k in ["A1_R","A1_abs","A1_into","A1_peak_rel","A1_surf_rel","A2_R","A2_abs","A2_into","A3_peak_rel","A4_e2_bal","A4_e3_bal","A4_e2_int","freq_rel"]}
fails = {}
def chk(name, val, tol, ctx):
    worst[name] = max(worst[name], val)
    if not (val <= tol):
        fails.setdefault(name, []).append((ctx, val))
depth_mismatch = []
e2ge1_viol = 0
nrows = 0
for s in range(24):
    a = rd(f"{e1d}/tmm_s{s:02d}.csv"); b = rd(f"{e2d}/e2_tmm_s{s:02d}.csv"); c = rd(f"{e3d}/e3_tmm_s{s:02d}.csv")
    assert len(a) == len(b) == len(c) == 366, (s, len(a), len(b), len(c))
    for i, (x, y, z) in enumerate(zip(a, b, c)):
        ctx = f"s{s:02d} row{i} f={x[0]} th={x[1]} {x[2]}"
        nrows += 1
        assert x[1] == y[1][:len(x[1])] or float(x[1]) == float(y[1]), ctx
        assert x[2] == y[2] == z[2]
        chk("freq_rel", max(abs(float(x[0])-float(y[0]))/float(x[0]), abs(float(x[0])-float(z[0]))/float(x[0])), 1e-12, ctx)
        e1 = dict(R=float(x[3]), a1=float(x[4]), a2=float(x[5]), into=float(x[6]), peak=float(x[7]), depth=float(x[8]), surf=float(x[9]))
        e2 = dict(R=float(y[3]), a1=float(y[4]), a2=float(y[5]), into=float(y[6]), pg=float(y[7]), dg=float(y[8]), surf=float(y[9]), pd=float(y[10]), bal=float(y[12]), ie=float(y[13]))
        e3 = dict(R=float(z[3]), a1=float(z[4]), a2=float(z[5]), into=float(z[6]), pd=float(z[7]), bal=float(z[9]))
        chk("A1_R", abs(e1["R"]-e2["R"]), 1e-9, ctx)
        chk("A1_abs", max(abs(e1["a1"]-e2["a1"]), abs(e1["a2"]-e2["a2"])), 1e-9, ctx)
        chk("A1_into", abs(e1["into"]-e2["into"]), 1e-9, ctx)
        if e1["peak"] > 1e-30:
            chk("A1_peak_rel", abs(e1["peak"]-e2["pg"])/e1["peak"], 1e-8, ctx)
        if e1["surf"] > 1e-30:
            chk("A1_surf_rel", abs(e1["surf"]-e2["surf"])/e1["surf"], 1e-8, ctx)
        if abs(e1["depth"]-e2["dg"]) > 1e-9:
            depth_mismatch.append(ctx)
        chk("A2_R", abs(e1["R"]-e3["R"]), 1e-6, ctx)
        chk("A2_abs", max(abs(e1["a1"]-e3["a1"]), abs(e1["a2"]-e3["a2"])), 1e-6, ctx)
        chk("A2_into", abs(e1["into"]-e3["into"]), 1e-6, ctx)
        if e2["pd"] > 1e-30:
            chk("A3_peak_rel", abs(e2["pd"]-e3["pd"])/e2["pd"], 1e-4, ctx)
        if e2["pd"] < e1["peak"]*(1-1e-6):
            e2ge1_viol += 1
        chk("A4_e2_bal", e2["bal"], 1e-9, ctx)
        chk("A4_e3_bal", e3["bal"], 1e-6, ctx)
        chk("A4_e2_int", e2["ie"], 1e-6, ctx)
ok = not fails and e2ge1_viol == 0
with open(rep, "w") as fh:
    fh.write(f"# Rule A (deterministic sweep), {nrows} rows\n\nOVERALL: **{'PASS' if ok else 'FAIL'}**\n\n| check | worst value | tolerance | failing rows |\n|---|---|---|---|\n")
    tol = {"A1_R":1e-9,"A1_abs":1e-9,"A1_into":1e-9,"A1_peak_rel":1e-8,"A1_surf_rel":1e-8,"A2_R":1e-6,"A2_abs":1e-6,"A2_into":1e-6,"A3_peak_rel":1e-4,"A4_e2_bal":1e-9,"A4_e3_bal":1e-6,"A4_e2_int":1e-6,"freq_rel":1e-12}
    for k, v in worst.items():
        fh.write(f"| {k} | {v:.3e} | {tol[k]:.0e} | {len(fails.get(k, []))} |\n")
    fh.write(f"\nengine 2 dense peak below engine 1 grid peak x (1-1e-6): {e2ge1_viol} rows\n")
    fh.write(f"engine 1 vs engine 2 grid peak depth mismatches (>1e-9 m): {len(depth_mismatch)}\n")
    for k, v in fails.items():
        fh.write(f"\n## failures {k} (first 10 of {len(v)})\n")
        for ctx, val in sorted(v, key=lambda t: -t[1])[:10]:
            fh.write(f"- {ctx}: {val:.3e}\n")
    for m in depth_mismatch[:10]:
        fh.write(f"- depth mismatch {m}\n")
print(open(rep).read()[:3000])
sys.exit(0 if ok else 1)

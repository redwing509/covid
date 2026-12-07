"""Covid unit 6 (SAR and photon-energy physics) CPU job, James t1747u, 5 Dec 2026 PST.
MODEL-ONLY. Engine 1 only (cancer-cure TMM engine ccq.analytic, built by Grok Bot); a Covid PR
needs 3 independent engines + citation checks (t1520u), so nothing here goes to a PR as-is.
SAR is reported PER 1 W/m^2 incident plane-wave power density (linear scaling), so no deployed
power level is assumed here; deployed levels must come from opened sources in a later step.
Frequencies: log grid 0.6-60 GHz (61 pts), spanning cellular bands; no band-allocation claim made.
Photon energy E = h f with h = 6.62607015e-34 J s (exact SI definition), e = 1.602176634e-19 C (exact).
Usage: python unit06_sar.py tmm|mc|summary OUTDIR [workers]"""
import json, os, sys, time
sys.path.insert(0, "/opt/cancer-compute/code")
import numpy as np
from multiprocessing import get_context
from ccq.refill import STACKS
from ccq.analytic_jobs import tmm_sweep, mc_uncertainty

FMIN, FMAX, NF = 6e8, 6e10, 61
step, out = sys.argv[1], sys.argv[2]
W = int(sys.argv[3]) if len(sys.argv) > 3 else 2
os.makedirs(out, exist_ok=True)

def tmm_specs():
    for i, st in enumerate(STACKS):
        yield f"tmm_s{i:02d}", {"kind": "tmm_sweep", "layers": st, "last": "muscle", "fmin_hz": FMIN, "fmax_hz": FMAX,
                                "nfreq": NF, "angles_deg": [0.0, 30.0, 60.0], "pols": ["TE", "TM"]}

def mc_specs():
    for i, st in enumerate(STACKS):
        for seed in range(20):
            yield f"mc_s{i:02d}_seed{seed:02d}", {"kind": "mc_uncertainty", "layers": st, "last": "muscle", "fmin_hz": FMIN,
                   "fmax_hz": FMAX, "nfreq": NF, "samples": 500, "rel_sd": 0.1, "thick_sd": 0.2, "seed": 9_000_000 + 100 * i + seed,
                   "pol": "TE", "angle_deg": 0.0}

def one(arg):
    name, spec = arg
    p = os.path.join(out, name + ".json")
    if os.path.exists(p):
        return name, "skip"
    t = time.time()
    fn = tmm_sweep if spec["kind"] == "tmm_sweep" else mc_uncertainty
    res = fn(spec, p)
    tmp = p + ".tmp"
    json.dump({"spec": spec, "result": res, "sec": round(time.time() - t, 1), "model_only": True}, open(tmp, "w"))
    os.replace(tmp, p)
    return name, "ok"

if step in ("tmm", "mc"):
    todo = list(tmm_specs() if step == "tmm" else mc_specs())
    print(time.strftime("%F %T"), step, "jobs", len(todo), flush=True)
    with get_context("fork").Pool(W, maxtasksperchild=4) as pool:
        for name, st in pool.imap_unordered(one, todo):
            print(time.strftime("%F %T"), name, st, flush=True)
    print(step.upper() + "_DONE", flush=True)
elif step == "summary":
    h, e = 6.62607015e-34, 1.602176634e-19
    f = np.geomspace(FMIN, FMAX, NF)
    s = {"photon_energy_eV": {"f_min": FMIN, "E_min_eV": h * FMIN / e, "f_max": FMAX, "E_max_eV": h * FMAX / e},
         "note": "SAR columns are W/kg per W/m^2 incident; model-only; engine 1 of 3"}
    bal = []
    for n, _ in tmm_specs():
        r = json.load(open(os.path.join(out, n + ".json")))["result"]; bal.append(r["max_balance_err"])
    s["tmm_max_balance_err"] = max(bal); s["tmm_jobs"] = len(bal)
    s["mc_jobs_done"] = sum(os.path.exists(os.path.join(out, n + ".json")) for n, _ in mc_specs())
    json.dump(s, open(os.path.join(out, "SUMMARY.json"), "w"), indent=1); print(json.dumps(s, indent=1))

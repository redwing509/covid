# covid-u6-engine1

Rust port of Covid unit 6 **engine 1** (`results/unit-06/engine1-reference/unit06_sar.py` and `run.sh`):
the analytic transfer-matrix model of plane-wave absorption (SAR, per 1 W/m² incident) in skin, fat and
muscle slabs, with the 4-Cole-Cole tissue model of Gabriel, Lau and Gabriel (1996). It also ports the
parts of cancer-compute's `ccq` package that engine 1 uses: `analytic.py` (`layered`),
`analytic_jobs.py` (`tmm_sweep`, `mc_uncertainty`), `cole_cole.py`, `constants.py` and the `STACKS` table
of `refill.py`. Model only; engine 1 of the three engines unit 6 needs.

```
covid-u6-engine1 tmm     OUTDIR     # 24 transfer-matrix sweeps, 0.6-60 GHz, 61 points, TE and TM
covid-u6-engine1 mc      OUTDIR     # 480 Monte Carlo runs (24 stacks x 20 seeds, 500 samples per frequency)
covid-u6-engine1 summary OUTDIR     # SUMMARY.json
covid-u6-engine1 chain   OUTDIR     # run.sh: tmm, gate (24 files, balance error < 1e-6), mc, summary
```

Output file names and formats are the same as the Python (`tmm_sNN.csv/json`, `mc_sNN_seedMM.csv/json`,
`SUMMARY.json`). Existing result files are skipped, as in the Python. `summary` and `chain` read the 24 TMM result files; a missing or damaged one is reported as an error naming the file (exit 1), not a panic. A `max_balance_err` that is negative, infinite or not a number is also an error (the Python accepted a negative one, which can never trip the `< 1e-6` gate); this is intentionally stricter than the Python. The worker-count argument is accepted
and ignored (the Rust runs the jobs one after another).

## How the numbers stay identical to Python

The goal is byte-identical files (CSV exactly; JSON apart from the `sec` timing), so the port reproduces what CPython and numpy actually compute, not just
the formulas:

* **Cole-Cole** uses plain Python complex arithmetic: CPython's `complex ** float` (polar form with libm
  `hypot/pow/atan2/cos/sin`, integer exponents by repeated multiplication) and `_Py_c_quot` division.
* **Layer solver** uses numpy scalar behaviour: libm `csqrt`, `cexp`, Smith-style complex division, `abs` =
  `hypot`, and `np.float64 ** 2` = libm `pow`.
* **Array expressions** (the depth profiles) use numpy's SIMD loops: fused multiply-add complex multiply
  and `np.abs` = `larger * sqrt(fma(r, r, 1))`.
* `np.linspace`, `np.geomspace`, `np.trapezoid` with numpy's pairwise summation, and `np.percentile`
  (linear) are re-implemented bit for bit.
* **Random numbers**: `np.random.default_rng(seed)` = `SeedSequence` -> PCG64 (XSL-RR 128/64) -> ziggurat
  normal, ported from numpy's `bit_generator.pyx`, `pcg64.h` and `distributions.c` (BSD-3-Clause). The
  ziggurat tables in `src/zig.rs` are generated from numpy's `ziggurat_constants.h`.

## Parity

`tests/fixtures/golden/` holds output of the original Python run on a server with numpy 2.4.4, glibc 2.39
and an AVX2+FMA CPU: all 24 TMM sweeps, the seed-00 Monte Carlo run of each stack and the matching
`SUMMARY.json`.

* On that kind of machine `COVID_U6_STRICT=1 cargo test --release` requires byte-identical CSV files and byte-identical
  JSON text once the `"sec"` timing value is normalized. The TMM test runs the command-line binary; the Monte Carlo
  test calls `jobs::run_job`, the function the `mc` step runs for every job, for the seed-00 job of each stack.
  The tests cover 24 TMM jobs and 24 Monte Carlo jobs (the seed-00 job of each stack), so 48 job files, not all 504,
  and they do not run the whole 480-job `mc` command. A full run of the original code on such a machine (all 24 TMM
  sweeps and all 480 Monte Carlo runs) gave byte-identical CSV files; that run was made before the JSON writer was
  fixed (see below) and has not been repeated, so the full 504-file JSON claim is not backed by a run of the current code.
* The job JSON files are written like `json.dump(doc, f)` (one line, `", "` and `": "` separators). Before the
  review fix they were written with `indent=2`, which the parity tests did not notice because they compared parsed
  values; the tests now also compare the text layout with every number masked.
* Elsewhere the default test accepts 1e-12 relative (+1e-15 absolute) differences. libm results can differ
  by one ulp between glibc versions: on a glibc 2.41 box 8 of 8,808 TMM rows differ in the last digit of R.
* numpy's own `np.exp` on AVX-512 CPUs is not libm's `exp`; the Monte Carlo step matches the AVX2 behaviour.
* Known-answer tests cover the random generator (4 seeds incl. a seed above 2^32) and `np.percentile`.

The old Python (`results/unit-06/engine1-reference/unit06_sar.py`) was removed from the repository (git history, `8486c49`). It needed the `ccq` package from cancer-compute, so it could not be rerun from this repository; the golden files are the output it wrote on mail (see `../PARITY-FIXTURES.md`).

Linux only (links glibc's libm for `cpow`, `csqrt`, `cexp`). Rust 1.89.

## Licensing
The crate's own code is MIT, like the repository (`license = "MIT AND BSD-3-Clause"` because of the ported NumPy code). `src/rng.rs` and `src/zig.rs` are ports of NumPy's random code (SeedSequence,
PCG64, ziggurat normal and tables); the upstream NumPy, PCG (MIT) and Julia notices are in [`LICENSES/`](LICENSES/README.md).

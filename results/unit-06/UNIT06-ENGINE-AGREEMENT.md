# Covid unit 6 (SAR and photon-energy physics): engines 2 and 3, pre-registered agreement rule

Written 7 Dec 2026 (Pacific Time) **before** any engine 2 or engine 3 output was compared with engine 1.
James approved building engines 2 and 3 (t1827u). This is MODEL-ONLY physics. It makes no medical
claim and no claim about any deployed field level (SAR is per 1 W/m^2 incident intensity).

## What unit 6 computes (engine 1, built earlier, not changed here)

Engine 1 is the cancer-cure analytic code (`ccq.analytic.layered`, a transfer-matrix / layer-amplitude solver in
Python + numpy), driven by `unit06_sar.py` on mail (`/opt/covid-tools/unit06-sar`), run 5-6 Dec 2026:

* plane wave from air onto 24 skin/fat/muscle stacks (skin: wet 1 mm, wet 2 mm, dry 1.5 mm; fat 3, 10, 20, 35 mm,
  not-infiltrated and infiltrated; muscle half-space), 61 log-spaced frequencies 0.6 to 60 GHz,
  angles 0/30/60 deg, TE and TM: reflectance R, power absorbed per layer, power entering muscle, peak and
  surface SAR (W/kg per W/m^2, rho = 1000 kg/m^3 conventional), energy-balance residual;
* Monte-Carlo (500 samples x 20 seeds per stack and frequency): lognormal scaling (sigma 0.1) of eps' and eps''
  of every tissue and 20 % Gaussian layer-thickness jitter, TE, normal incidence; percentiles p5/p50/p95
  of peak SAR, R and peak depth;
* photon energy E = h f over the band.
Dielectric model for all engines: Gabriel, Lau and Gabriel, Phys. Med. Biol. 41 (1996) 2271, eq. (4) and Table 1.

## The new engines (no shared code with engine 1 or with each other)

| | method | language | code |
|---|---|---|---|
| engine 1 | layer-amplitude (a_j, b_j) transfer matrix, backward recursion | Python/numpy | cancer-cure `ccq.analytic` |
| engine 2 | Born & Wolf characteristic matrices of tangential fields (u, v), admittance / outgoing-wave substrate; Cole-Cole by complex ln/exp; own xoshiro256** RNG | Rust, std only | `engine2-charmatrix/` |
| engine 3 | 1-D finite-difference frequency-domain Helmholtz solve, tridiagonal complex system, exact outgoing boundary conditions, two grids + Richardson; Cole-Cole in real closed form; own splitmix64 RNG | Rust, std only | `engine3-fdfd/` |

Engine 3 contains no transfer matrix, no layer amplitudes and no analytic layer solution; it discretises
the wave equation. Neither new engine imports, reads or copies engine 1 code or outputs while running.
(Agreement is judged only by `compare/` after the runs.)

### Known limit of the independence (stated up front)
The Table 1 numbers (the Cole-Cole rows for five tissues), CODATA eps0 and exact c are the same published DATA in all three
engines (each engine carries its own typed copy; no code is shared). A wrong Table 1 value would not be caught by
cross-engine agreement. Mitigation: `gate` in both new engines checks the model against an externally published table
(eps_r and sigma of skin (dry), fat (not infiltrated) and muscle at 402, 900, 2000, 2450, 6000 and 10000 MHz;
Chen et al., IET Microw. Antennas Propag. 2018, Table 2, itself computed from the Gabriel 4-Cole-Cole model;
eps_r within 0.6 %, sigma within 8 % because the reference sigma is rounded to 1-2 digits). **Not covered by that
external check:** the skin (wet) and fat (infiltrated) rows used by 16 of the 24 stacks and part of the others.
Those two rows are covered only by the earlier source-opened transcription of Table 1 in engine 1; a citation check
of them against the paper is still open (needed for any PR, t1520u).

## Frozen agreement rule

All rows are matched by (stack, frequency index, angle, polarisation). "abs" = absolute difference.

**A. Deterministic sweep (24 stacks x 61 f x 3 angles x 2 pol = 8784 rows)**

* A1, engine 2 vs engine 1: R, absorbed fraction of each finite layer and fraction entering muscle agree to
  abs <= 1e-9; peak SAR on engine 1's own 60-points-per-layer + 200-point tail sampling and surface SAR agree to
  relative <= 1e-8 (where engine 1 value > 1e-30), and the peak depth on that grid is identical (ties excepted and listed).
* A2, engine 3 vs engine 1: R, absorbed fractions and fraction entering muscle agree to abs <= 1e-6.
* A3, engine 3 vs engine 2: dense-sampled peak SAR (engine 2: 2000 pts/layer + 4000 tail; engine 3: finite-difference
  nodes after Richardson) agrees to relative <= 1e-4. Engine 2 dense peak >= engine 1 grid peak x (1 - 1e-6).
* A4, each engine's own energy balance |1 - R - sum(abs) - into| <= 1e-6 (engine 3), <= 1e-9 (engine 2);
  engine 2 independent integral check (Simpson of local power vs flux difference) <= 1e-6.

**B. Monte Carlo (percentile curves; random streams cannot be identical)**

Engine 1: 20 seeds x 500 samples. Engine 2: 20 seeds x 10000 samples. Engine 3: 20 seeds x 5000 samples
(same sampling model: lognormal sigma 0.1 on eps' and eps'' of each tissue including muscle, thickness x (1 + N(0, 0.2)) floored at 10 um,
TE, 0 deg). For each stack, frequency and quantity (p5, p50, p95) the means over seeds are compared with
z = (m_a - m_b) / sqrt(sd_a^2/n_a + sd_b^2/n_b) (n = seeds).

* B1, engine 2 vs engine 1: peak SAR (grid sampling) p5/p50/p95 and R p5/p50/p95.
* B2, engine 3 vs engine 1: R p5/p50/p95. (Engine 3's peak is on a different, dense sampling, so it is compared with engine 2's dense peak, not with engine 1's grid peak.)
* B3, engine 3 vs engine 2: dense-sampled peak SAR p5/p50/p95 (engine 2 dense: 240 pts/layer + 400 tail).
Pass for each comparison set: share of cells with |z| > 3.5 is at most 1 %, max |z| <= 7, and |mean z| <= 0.3; additionally the
largest relative difference of p50 values is reported (expected < 1 %). Peak depth is reported only.

**C. Photon energy:** E = h f at 0.6 and 60 GHz from each engine (h = 6.62607015e-34 J s, e = 1.602176634e-19 C, exact SI) equals engine 1 SUMMARY to relative 1e-12.

**D. Table gate:** both new engines print `TABLE_GATE PASS` (see above).

## Outcome rule
Unit 6 satisfies the 2-engine cross-check rule only if A, B, C and D all pass. Any failed cell is reported and
investigated; thresholds are NOT loosened after the comparison except by a dated, logged amendment that states why.
This note does not make unit 6 PR-ready: the citation check of the skin (wet) and fat (infiltrated) rows, a review set (t997u) and
James's per-PR yes are still needed.

## Tolerance provenance
A1-A4 were chosen after a one-stack, one-row smoke check of engines 2 and 3 (stack 0, 0.6 GHz: engine 2 matched engine 1 to ~1e-14,
engine 3 to ~1e-8 after Richardson), before the full comparison. Whole-grid results were not looked at when setting them.

## Execution log (append-only; thresholds above were not changed)

* 7 Dec 2026 11:52 AM PST: first full deterministic comparison (rule A). A1 (engine 2 vs engine 1) and A2 (engine 3 vs engine 1)
  passed. **A3 failed** (engine 3 vs engine 2 dense peak SAR, 960 of 8784 rows, worst 3.4e-3, all TM and near an
  interface). Cause found in engine 3: the node flux u'/p was the average of the two neighbouring midpoint fluxes, which is only
  first order where g = kz^2/p jumps at a material interface. Fix (engine 3 code only): left-sided relation F_i = F_(i-1/2) - (h/2) g u_i.
* A3 then failed on 365 rows at 2.1e-4: the sampled maximum of an interior standing-wave peak (node sampling). Fix (engine 3
  post-processing only): vertex of a 3-node parabola around the maximum node of each medium. Then 20 rows failed at 2.1e-4 where the maximum lies just
  inside a layer end; the parabola was extended to the two inward neighbours at a medium end. Final A3 worst 2.0e-6. Tolerances A1-A4 unchanged; no engine 1 or engine 2 change.
  The final committed engine 3 is the one used for the sweep and the Monte-Carlo run below.
* Final rule A result (engine 1 outputs from mail `/opt/covid-tools/unit06-sar/results`, 24 tmm files): see `DET-REPORT.md` in this directory. PASS.
* Rule C (photon energy): engines 2 and 3 print E_min = 2.481400618154315e-06 eV and E_max = 2.481400618154315e-04 eV, bit-identical to engine 1's SUMMARY.json. PASS.
* Rule D: `TABLE_GATE PASS` for both new engines (18 external reference values each).
* Monte-Carlo run started 7 Dec 2026 11:51 AM PST (engine 2, vps3, 3 threads, nice 10, 20 seeds x 10000 samples) and 11:57 AM PST (engine 3, box, 2 threads, nice 10, 20 seeds x 5000 samples).
  The rule B comparison is run by `compare/compare_mc.py` after both finish (see `MC-REPORT.md`). Until it exists, rule B is NOT satisfied and unit 6 does not yet meet the 2-engine rule.
* Rule B (Monte Carlo percentile curves), finished 7 Dec 2026 2:09 PM PST: see `mc/MC-REPORT.md` (re-run of `compare/compare_mc.py` on the same inputs reproduced it byte for byte, SHA-256 9655d333...).
  Engine 2 20 seeds, engine 3 20 seeds, engine 1 20 seeds. OVERALL PASS: B1 peak(grid) e2-e1 0.39 % |z|>3.5, max |z| 4.80, mean z -0.030;
  B1 R e2-e1 0.39 %, 4.91, -0.011; B2 R e3-e1 0.25 %, 4.53, -0.069; B3 dense peak e3-e2 0.18 %, 4.48, +0.146; B3b R e3-e2 0.27 %, 4.41, -0.153.
  The largest relative p50 difference was 4.664 % (B2, stack/freq (4, 6)); the rule says only "reported (expected < 1 %)", so this is above
  the expectation but not a pass criterion. Not investigated further here. Thresholds unchanged.
* Citation check of the Gabriel 1996 Table 1 rows (7 Dec 2026, about 2:25 PM PST): the publisher PDF copy was opened and all five tissue
  rows used by the engines match it, including the skin (wet) and fat (infiltrated) rows that were open above. Authors, title, journal,
  volume and pages 2271–2293 also match Crossref (DOI 10.1088/0031-9155/41/11/003). See `CITATION-CHECK-GABRIEL1996.md`.
* Controller look at the 4.664 % p50 gap (7 Dec 2026, about 2:30 PM PST; observation only, no threshold change): at stack/freq (4, 6),
  R p50 over seeds: engine 1 mean 0.08231 (sd 0.00517), engine 2 0.07858 (sd 0.00103), engine 3 0.07848 (sd 0.00180). Engines 2 and 3 agree
  with each other to 0.13 %; engine 1 is the outlier and has the larger seed-to-seed spread, consistent with its 500 samples per seed against
  10000 (engine 2) and 5000 (engine 3). The gap is within engine 1's own seed noise (z about -3.2 for that cell).
* Status after the above (7 Dec 2026, about 2:55 PM PST; the pre-registered text above is not edited): the citation check named as open in
  "Known limit of the independence" and in "Outcome rule" is done, see `CITATION-CHECK-GABRIEL1996.md` (skin (wet) and fat (infiltrated)
  Table 1 rows MATCH the opened publisher PDF copy). What remains before a PR is the review set (t997u; Claude slot staged, not sent,
  Claude hold t1825u) and James's per-PR yes. Free-model review (Nemotron on vps3, job 20261207-233801): PASS WITH NITS; findings listed in
  /workspace/covid-unit06-engines/review/FREE-MODEL-REVIEW.md (outside the repo).

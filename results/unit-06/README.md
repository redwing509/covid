# Covid unit 6 (SAR and photon energy): independent engines 2 and 3

MODEL-ONLY physics (planar skin / fat / muscle stack under a plane wave, 0.6 to 60 GHz). Not medical advice; no deployed-field
claim (SAR is per 1 W/m^2 incident intensity). Rule and outcome: [`UNIT06-ENGINE-AGREEMENT.md`](UNIT06-ENGINE-AGREEMENT.md).

| engine | where | method | independence |
|---|---|---|---|
| 1 | `engine1-reference/` (driver) + cancer-cure `ccq.analytic` on mail | layer-amplitude transfer matrix, Python/numpy | built earlier by Grok Bot |
| 2 | `engine2-charmatrix/` | Born & Wolf characteristic matrices of tangential fields, outgoing-wave substrate; complex ln/exp Cole-Cole; own xoshiro256** | no code shared with 1 or 3 |
| 3 | `engine3-fdfd/` | 1-D finite-difference frequency-domain Helmholtz solve on a tridiagonal complex system, exact outgoing boundary conditions, 2 grids + Richardson, parabola-refined peak; real closed-form Cole-Cole; own splitmix64 | no code shared with 1 or 2; no transfer matrix |

Build and run (Rust 1.89.0, std only, no crates):

```
cd engine2-charmatrix && cargo +1.89.0 build --release
./target/release/unit06-e2 gate                       # external dielectric-table check
./target/release/unit06-e2 sweep OUT                  # 24 stacks x 61 f x 3 angles x TE/TM
./target/release/unit06-e2 mc OUT SEEDS SAMPLES THREADS [SEED0]
./target/release/unit06-e2 summary                    # photon energy
# engine3-fdfd: same commands, binary unit06-e3 (`photon` instead of `summary`)
covid-u6-compare det E1_DIR E2_DIR E3_DIR REPORT.md   # tools-rs/covid-u6-compare (replaces compare/compare_det.py)
covid-u6-compare mc  E1_DIR E2_DIR E3_DIR REPORT.md   # replaces compare/compare_mc.py
```

Rerunning `mc` on an existing OUT resumes: a seed file is skipped only if it is complete (header, 61 frequency rows on
the grid, 13 or 10 finite numbers per row) and OUT's `e2_mc_config.txt` / `e3_mc_config.txt` records the same settings
(samples, relative and thickness sd, grid, and for engine 3 points per wavelength); incomplete files are regenerated,
different settings are refused (exit 2). An OUT that has Monte Carlo files but no config record (made before this check
existed) is refused unless `U06_ADOPT_EXISTING=1` says to record the current settings for it. Bad or missing arguments
exit 2 with a message naming the argument; SEED0 + SEEDS must not exceed 1000 (the RNG seed is base + 1000 x stack + seed, so larger offsets would reuse the next stack's streams). An operating-system file lock on `e2_mc.lock` / `e3_mc.lock` in OUT keeps two runs from using one OUT at once (the second exits 2 and names the first run's pid); the lock is released when the process ends, however it ends, so a leftover lock file never blocks a later run and nothing has to be cleaned up. `cargo test --release` in each engine directory checks this.

`outputs/` holds the deterministic sweeps of engines 2 and 3 and `DET-REPORT.md`. Engine 1's outputs stay on mail
(`/opt/covid-tools/unit06-sar/results`) and in `/workspace/covid-unit06-engines/e1-results` on the box.
`compare/finish-unit06.sh` waits for the Monte-Carlo runs and then writes `MC-REPORT.md`.

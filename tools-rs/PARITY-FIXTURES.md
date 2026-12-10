# Parity fixtures: where the reference output comes from

Each Rust crate here was checked against the program it replaced. The reference output is committed under the crate's
`tests/fixtures/`, so `cargo test` needs no Python. The Python originals were removed from the repository in the commit
"Remove Python originals (Rust ports replace them)". They are still in the git history; the last commit that has them
(and the scripts that regenerated the fixtures) is **`8486c49`**.

| crate | reference output | written by | how it was checked on 9 Dec 2026 |
|---|---|---|---|
| `covid-pairwise-identity` | `tests/fixtures/golden/*.{stdout,stderr,rc}` (9 FASTA cases) | the Python Test 1 identity-gate script | Python rerun from `8486c49` in a scratch copy: regenerated files byte-identical to the committed ones |
| `covid-test01` | `tests/fixtures/golden/*.txt` (20 cases) | the Python Test 1 runner (with fake tools) | same rerun, byte-identical |
| `covid-q17` | `tests/fixtures/golden/*.txt` (44 cases), `tests/fixtures/unit/*.json` | the Python Q-17 runner and Test 1 runner (with fake tools) | same rerun (the crate's fixture-regeneration script and the Python unit-golden script, both in `8486c49`), byte-identical; the Python unit tests also passed (10 tests) |
| `covid-u6-compare` | `tests/fixtures/golden/*.{md,stdout,rc}` (5 cases) | the Python unit 6 comparators (rule A and rule B) | same rerun, byte-identical |
| `covid-u6-engine1` | `tests/fixtures/golden/` (24 TMM sweeps, 24 seed-00 Monte Carlo runs, `SUMMARY.json`) | the Python engine 1 driver on mail (numpy 2.4.4, glibc 2.39, AVX2+FMA) | **not rerun**: the Python needs the `ccq` package from cancer-compute, which is not in this repository. The fixtures are the files written on mail. |
| `covid-finish-u6` | `tests/fixtures/shell-golden/`, `golden/` | `results/unit-06/compare/finish-unit06.sh` (a shell script, kept) with a fake compare program | unchanged; the shell script is still in the repository and now runs `covid-u6-compare` too |

To regenerate a fixture set, check out `8486c49` in a scratch directory and run the crate's `tests/regen-golden.sh`
(for `covid-q17` also its Python unit-golden script). Nothing in a test run starts the Python originals.

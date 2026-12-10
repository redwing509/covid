# covid-u6-compare

Rust port (Rust 1.89.0, standard library only, no crates) of the Covid unit 6 engine-agreement checks:

| subcommand | replaces | rule |
|---|---|---|
| `covid-u6-compare det E1_DIR E2_DIR E3_DIR REPORT.md` | `results/unit-06/compare/compare_det.py` | Rule A, deterministic sweep |
| `covid-u6-compare mc E1_DIR E2_DIR E3_DIR REPORT.md [E2_SEEDS E3_SEEDS]` | `results/unit-06/compare/compare_mc.py` | Rule B, Monte Carlo (env `STACKS=0,1,...`) |

Same arguments, same report file, same stdout and same exit code (0 PASS, 1 FAIL or error) as the Python scripts.
The Python originals were removed (they are in git history at `8486c49`); see `../PARITY-FIXTURES.md`.

```
cargo +1.89.0 build --release
./target/release/covid-u6-compare det e1-results ../../results/unit-06/outputs/engine2-sweep ../../results/unit-06/outputs/engine3-sweep DET-REPORT.md
```

## Parity

`cargo test` checks the Rust binary byte for byte (report, stdout, exit code) against golden files that the
**original Python scripts** wrote on the same inputs (committed fixtures; provenance in `../PARITY-FIXTURES.md`):

| case | inputs | Python verdict |
|---|---|---|
| det-real | engine 1 TMM CSVs (`tests/fixtures/e1-tmm`) + committed engine 2/3 sweeps | PASS |
| det-fail | same, with the edits in `tests/fixtures/perturb-det.tsv` (NaN, ties, >10 failures, depth mismatch) | FAIL |
| mc-real | stack 0, 20 seeds per engine (`tests/fixtures/mc`) | PASS |
| mc-k5k7 | same, engine 2 = 5 seeds, engine 3 = 7 seeds | PASS |
| mc-fail | same, with `tests/fixtures/perturb-mc.tsv` | FAIL |

Full-data check on the box (7 Dec 2026, all 24 stacks, 480 Monte Carlo files per engine): the Rust and Python
`DET-REPORT.md` / `MC-REPORT.md` and stdout were byte-identical (`cmp`), both PASS. Rust ran rule B in 0.2 s vs 1.5 s.

Number formatting copies Python (`.3e` gives `1.234e-05`), and sums use CPython 3.12+'s compensated
(Neumaier) `sum()`, so the means match to the last bit.

## Input validation and rule A depth check (Codex review of Covid PR 6, 9 Dec 2026)

These checks are stricter than the Python originals, so on invalid inputs the Rust and Python results differ on purpose.
What `cargo test` proves: the 5 golden cases from the Python scripts (`det-real`, `det-fail`, `mc-real`, `mc-k5k7`, `mc-fail`, table
above) give reports, stdout and exit codes identical to Python. `det-real` runs on the committed unit 6 sweeps and its report
is byte-identical to the committed `results/unit-06/DET-REPORT.md`. The Monte Carlo cases cover stack 0 (20 seeds per engine)
only; the full all-stack `MC-REPORT.md` is not reproduced by any test (engine 1's Monte Carlo files are not in the repository).
It was reproduced once by hand (full-data check above). Other valid inputs are not claimed to be byte-identical; in particular
a rule A depth difference that the frozen rule would excuse as a listed tie fails here (below).

- `mc` (rule B): rejects (exit 1, message `input error: ...`) a non-finite value in any seed file, a seed file without
  exactly 61 frequency rows, and a frequency grid that differs from the first file's by more than relative 1e-12
  (rows are compared by position). If the standard error is 0 and the two means differ, z is infinite, so the
  comparison fails; equal means with se 0 still give z = 0.
- `det` (rule A): the angle column is compared numerically for engine 2 and engine 3 (the old string prefix match let
  "3" match "30" and did not look at engine 3's angle). Any engine 1 vs engine 2 grid peak-depth mismatch fails rule A,
  because A1 requires identical depths except listed ties and the outputs carry no tie flag.
- Limit of the depth check: A1 excepts listed ties, but nothing in the sweep outputs says whether a depth difference is a
  tie. The check therefore fails every depth mismatch. The committed unit 6 data has none. If a real tie ever shows up it
  would need a tie marker in the engine output or a dated, logged amendment to the rule.
- "Constant" seed populations are detected from the raw values (all equal), not from a computed standard deviation,
  because compensated summation can give 20 copies of one value a mean one ulp away and a spurious tiny sd.

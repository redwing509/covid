# covid-finish-u6

Rust port (Rust 1.89.0, std only) of `results/unit-06/compare/finish-unit06.sh`. It waits until the Covid unit 6
Monte-Carlo output is complete: engine 2 (vps3 `~/covid-unit06/e2` + mail `~/covid-unit06/e2b`) and engine 3
(`run-e3-mc`) each have 480 CSV files, polling every 600 s. Then it pulls engine 2 with `rsync -a` and runs the
rule B comparison.

```
cargo +1.89.0 build --release
./target/release/covid-finish-u6     # FINISH_DIR, FINISH_POLL_SECS, COVID_U6_COMPARE override the defaults
```

Differences from the shell script, on purpose:

- the comparison is the Rust `covid-u6-compare mc` (port of `compare_mc.py`) instead of
  `python3 wt/results/unit-06/compare/compare_mc.py`. It is found next to this binary, then on `PATH`.

Kept on purpose: the shell quirk in `echo "$(date ...) finished rc=$?"`, which logs the exit status of `date`, so
the logged `rc` is always 0. As in the script, a failed rsync pull stops the second pull (`&&`) but the comparison
still runs.

The shell original stays until James approves removing it.

## Parity

`cargo test` runs 8 cases against golden output from the original shell script (`tests/regen-golden.sh`), with fake
`ssh`, `rsync`, `sleep` and a fake compare program shared by both sides: ready at once, two polls needed, ssh
failures, engine 3 short then complete, rsync failure, compare exit 1 and 2, counts over target. Compared:
FINISH.log (timestamps normalized), files in `run-e2-mc`, stdout, stderr, exit code, and the sequence of
ssh/rsync/sleep calls. All 8 match.

## Failure behaviour (Codex review of Covid PR 6, 9 Dec 2026)

Changed from the shell original: if `mkdir run-e2-mc` or either rsync fails, the run stops before the comparison and
exits 3 (a line `rsync failed: ...` is logged), so stale local files are not compared. The logged `finished rc=` and the
exit code are the comparator's real status (127 if it cannot be started). Successful runs log and exit 0 as before.
The shell script's output for the three failure cases is kept in `tests/fixtures/shell-golden/`.

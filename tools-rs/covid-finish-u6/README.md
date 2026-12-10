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

- the comparison is the Rust `covid-u6-compare mc`, found next to this binary, then on `PATH`. The shell script in
  the repository runs the same program since 9 Dec 2026 (it used to run the Python comparator, which was removed).

Changed after the Codex review of Covid PR 6 (t2009u, M3): the shell quirk in `echo "$(date ...) finished rc=$?"`
logged the exit status of `date`, so the logged `rc` was always 0, and a failed rsync pull did not stop the comparison.
Now, if `mkdir run-e2-mc` or either rsync fails, the run stops before the comparison and exits 3 (a line
`rsync failed: ...` is logged), so stale local files are not compared. The logged `finished rc=` and the exit code are
the comparator's real status (127 if it cannot be started). Successful runs log and exit 0 as before.

The shell script stays in the repository; it now runs the Rust comparator too.

## Parity

`cargo test` runs 8 cases: 5 against golden output of the original shell script (`tests/regen-golden.sh`) and 3 failure cases against corrected expectations (below), with fake
`ssh`, `rsync`, `sleep` and a fake compare program shared by both sides: ready at once, two polls needed, ssh
failures, engine 3 short then complete, rsync failure, compare exit 1 and 2, counts over target. Compared:
FINISH.log (timestamps normalized), files in `run-e2-mc`, stdout, stderr, exit code, and the sequence of
ssh/rsync/sleep calls. The 5 successful cases match the shell script. The 3 failure cases (rsync failure, compare exit 1
and 2) match the corrected behaviour; the shell script's own output for them is kept in `tests/fixtures/shell-golden/`.
`tests/regen-golden.sh` writes the shell output to `tests/fixtures/shell-golden/`, so re-running it does not overwrite
the corrected goldens.

## Failure behaviour (Codex review of Covid PR 6, 9 Dec 2026)

Changed from the shell original: if `mkdir run-e2-mc` or either rsync fails, the run stops before the comparison and
exits 3 (a line `rsync failed: ...` is logged), so stale local files are not compared. The logged `finished rc=` and the
exit code are the comparator's real status (127 if it cannot be started). Successful runs log and exit 0 as before.
The shell script's output for the three failure cases is kept in `tests/fixtures/shell-golden/`.

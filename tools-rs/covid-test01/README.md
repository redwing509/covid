# covid-test01

Rust port (Rust 1.89.0, std only; uses the sibling `covid-pairwise-identity` crate) of the Python Test 1 runner (removed from the repository, git history at `8486c49`),
the pre-registered Covid Test 1 genome classification runner. Same pinned commands (BLAST+, MAFFT, IQ-TREE from
`/opt/covid-tools/bin`), same decision rule, same files written, same stdout and exit codes.

```
cargo +1.89.0 build --release
./target/release/covid-test01 [SELECTION.json [ROOT]]     # defaults: $TEST01_SELECTION, $TEST01_ROOT, else ./
```

Differences from the Python runner, on purpose:

- the identity gate runs in-process (the Rust `covid-pairwise-identity` port) instead of starting
  the Python identity-gate script, so that one line of `commands.log` reads `$ covid-pairwise-identity <aln>`;
- the default root is the current directory (the Python default was the script's repo); `COVID_TOOLS_BIN`
  can point at another tool directory (the tests use it for fake tools).

The Python original was removed (git history, `8486c49`); see `../PARITY-FIXTURES.md`.

## Parity

- `cargo test` runs 20 fixture cases against golden bundles written by the original Python runner
  (committed in `tests/fixtures/golden`, same fake tools in `tests/fake-bin`, synthetic sequences): every decision letter
  (A-blast, B-blast, A, A-nested, B, C-neither, C-unrooted, C-homology, C-alignment, C-BLAST, C-support), tied
  bitscores, versionless BLAST accessions, quoted Newick leaves, missing tree, and three error exits.
  Each bundle holds stdout, stderr, exit code and every file the runner writes (BLAST-SUMMARY.json, TRIM-INFO.json,
  commands.log, FASTA work files, alignments, tree copy).
- Real data, 7 Dec 2026 on mail: the real Test 1 selection and FASTA with the real BLAST+ in `/opt/covid-tools/bin`.
  Python and Rust output bundles were byte-identical (after dropping BLAST's own "current time" lines);
  decision `B-blast`, as in the committed result.
- `float_repr` (Python `repr(float)`) matched Python on 300,000 random doubles (`examples/repr.rs`).

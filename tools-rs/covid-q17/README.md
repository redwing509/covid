# covid-q17

Rust port (Rust 1.89.0, std only; uses the sibling `covid-test01` and `covid-pairwise-identity` crates) of
the Python Q-17 verification runner (removed from the repository, git history at `8486c49`): Method 2 (T-protocol site-homology trim, falling back to
T-full; MAFFT 7.526 + IQ-TREE 3.1.4 from `/opt/covid-tools/bin`; monophyly rule) and Method 3 (k = 21
canonical k-mers, Jaccard, Mash distance, nearest/mean rule, neighbor-joining topology). It does not change
the Test 1 letter (B-blast). Same pins check (FASTA SHA-256, record count, selection, tool versions), same
commands, same files (`SUMMARY.json`, `method2.json`, `method3.json`, `method3-pairs.json`, `commands.log`,
`work/…`), same stdout and exit code (0 PASS, 1 FAIL or refusal).

```
cargo +1.89.0 build --release
Q17_ROOT=/path/to/covid ./target/release/covid-q17   # Q17_RESULT_DIR overrides results/test-01/q17
```

Differences from the Python runner, on purpose:

- the identity gate runs in-process (the Rust `covid-pairwise-identity` port) instead of
  the Python identity-gate script, so that line of `commands.log` (and a failure note, if any) reads
  `covid-pairwise-identity <aln>`, and no copy of the Python identity-gate script is written to the result directory;
- the default root is the current directory (the Python default was the script's repo); `COVID_TOOLS_BIN`
  can point at another tool directory (the tests use it for fake tools).

The Python unit tests are ported too (`tests/q17_unit.rs`: frozen agreement document, pins, k-mers, Mash, NJ,
tree rule, Method 3 rule, committed selection). The Python originals were removed (git history, `8486c49`); see `../PARITY-FIXTURES.md`.

## Parity

- `cargo test` runs 44 fixture cases (`tests/fixtures/base` plus each case's overlay, synthetic sequences)
  against golden bundles written by the original Python runner (committed in `tests/fixtures/golden`, fake MAFFT/IQ-TREE in
  `tests/fake-bin`): T-protocol and T-full trees, every Method 2 verdict branch (AGREE, DISAGREE, supported
  mixed placement, inferred outgroup split, low support, UFBoot-only and bad labels, leaf mismatch, missing
  tree/report), MAFFT failure, empty/ragged/CRLF alignments, low identity, identity gate with no pairs,
  Method 3 DISAGREE/tie/outgroup-nearest/empty k-mer set, and 17 refusal exits. Each bundle holds stdout, stderr,
  exit code and every file written (`method3-pairs.json` as its SHA-256 except in `agree-tfull`).
  Timestamps and paths are normalized.
- `tests/q17_unit.rs` compares `assess_tree`, `method3` (including a primary-vs-NJ conflict) and
  `neighbor_joining` output with the Python functions' JSON (committed in `tests/fixtures/unit`).
- Real data, 7 Dec 2026 (box): the real Q-17 inputs (64-record FASTA, selection, BLAST tables) with the
  recorded MAFFT alignment and IQ-TREE tree replayed by the fake tools: Python and Rust outputs were
  byte-identical (12 files plus stdout), and `method3.json` / `method3-pairs.json` are byte-identical to the
  committed 22 Nov 2026 run (AGREE, nearest NC_004718.3, D_M 0.143719; overall PASS).
- Real tools, 7 Dec 2026 on mail: the original Python runner and then `covid-q17` on the real Q-17 inputs (64-record
  FASTA, selection, BLAST tables) with the real MAFFT 7.526 and IQ-TREE 3.1.4 in `/opt/covid-tools/bin` (one IQ-TREE run
  each, one thread, nice 19). Every file matched after normalizing the two result-directory paths, the run
  timestamps and IQ-TREE's own timing lines: SUMMARY.json, method2.json, method3.json, method3-pairs.json,
  commands.log, TRIM-INFO.json, the MAFFT alignment, and IQ-TREE's treefile, contree, splits, mldist, bionj, report,
  log, checkpoint and model files (the last two after gunzip). Both runs: Method 2 AGREE, Method 3 AGREE, overall
  PASS. The only other differences are the intended identity-gate line and the missing copy of the Python identity-gate script.

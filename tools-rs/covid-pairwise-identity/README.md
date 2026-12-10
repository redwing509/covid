# covid-pairwise-identity

Rust port (Rust 1.89.0, std only) of the Python Test 1 identity-gate script, which the Python Test 1 runner called
(both removed from the repository, git history at `8486c49`; the two copies were the same file).

```
cargo +1.89.0 build --release
./target/release/covid-pairwise-identity aln.filtered.fa
# MEAN_PAIRWISE_IDENTITY=0.950805 PAIRS=21    (exit 0; "NA PAIRS=0" exits 2; unequal lengths exit 1)
```

Pairs skip any column where either sequence has `-` or `N` (after upper-casing). Lines are split like
Python's `str.splitlines()`, headers take the first whitespace word, and the mean uses CPython's compensated `sum()`.

## Parity

`cargo test` runs the binary on the 9 fixtures in `tests/fixtures` (normal, 15 x 29,903 genome-length, CRLF,
lower case, preamble before the first header, unequal lengths, all gap, single sequence, empty) and checks stdout,
stderr and exit code against golden files written by the original Python script (committed in `tests/fixtures/golden`).
A one-off fuzz run of 300 random FASTA files (mixed line endings, tabs, odd headers) also matched on 7 Dec 2026.
The Python original was removed (git history, `8486c49`); see `../PARITY-FIXTURES.md`.

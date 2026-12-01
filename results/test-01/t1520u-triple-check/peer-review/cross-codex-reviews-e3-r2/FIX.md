
# Engine 3 second local fix after Codex r2 FAIL (local only; not pushed)

Updated: 2026-11-30 14:21 PST (America/Los_Angeles).

Codex re-review r2 (`peer-review/cross-codex-reviews-e3-r2/REVIEW.md`) returned FAIL. It confirmed the r1 membership-swap and empty-set fixes, 24 tests passing, and byte-for-byte official AGREE / B-blast. Two new must-fix items were then fixed locally. This is the one allowed fix after r2. A single r3 re-review follows. Nothing was pushed.

## Fixes (r2 findings)

1. **High — official FASTA digest is now frozen in the engine.** `OFFICIAL_FASTA_SHA256` is pinned to `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3`. Official scoring requires both the file digest and the CLI expected digest to match that pin. A modified FASTA supplied with its own replacement digest now exits 2 with `NOT SCORED` and no AGREE. Supplying the original pin with a modified file still exits 2, as before.

2. **Medium — group means with zero eligible pairs are undefined.** Top-level `d_cov` / `d_flu` no longer report `placeholder-dominated (0 of 0 pairs J=0; ...)`. They use `undefined (no eligible pairs)`. Official placeholder-dominated strings (2 of 6, 7 of 7) are unchanged.

## Tests

Debug and release `cargo test` with `RUSTUP_TOOLCHAIN=1.89.0`: **27 passed** (2 unit + 25 constructed; was 24 after the first fix, plus 3 new). New tests: official pin helper, replacement-digest CLI rejection, and mean-group labeling for zero eligible pairs.

## Official Method 3 result

A fresh release run reproduced, byte for byte, the official JSON, genomes, pairwise, query-distances, NJ matrix, Newick, and clade tables. Verdict **AGREE**. Test 1 letter **B-blast**. Official files in `engine3-claude/` were not overwritten (comparison used `/tmp/engine3-official-rerun-fix-r2/`).

## Source SHA-256 after the second fix

- `engine/src/lib.rs` `3d93f2d021f9f72a8329b494aad8705822dd22a11b7f4d0dc5d57f8c34787cd9`
- `engine/src/main.rs` `b5612ea2873142dcb404f1f742bf14548be5980a334d883b1f858ae693b1f7f2`
- `engine/tests/constructed.rs` `cbb69e00b36523191303a4925408585ba8cfdbd5855e4b67b29eede75b71bce6`

# t1520u Test 1 engines 2 and 3

This folder holds the two new Test 1 verification engines built under James t1520u / t1535u, plus the peer reviews that gated this push.

The pre-registered Test 1 letter remains **B-blast**. These engines do not change that letter. They report AGREE, DISAGREE, or INCONCLUSIVE relative to it, under the frozen Q-17 agreement rule in [`tests/PRE-REGISTERED-AGREEMENT-Q17.md`](../../../tests/PRE-REGISTERED-AGREEMENT-Q17.md). The implementation and builder assignment are in [`PRE-REGISTERED-AMENDMENT-T1520U.md`](PRE-REGISTERED-AMENDMENT-T1520U.md).

The earlier Q-17 run on this branch (PR #2) is historical only. It does not satisfy the one-builder-per-engine rule, because one assistant built both added methods and Method 3 was not in Rust.

| Engine | Method | Builder | Official verdict |
|---|---|---|---|
| 1 | BLAST+ 2.17.0 (already run) | Grok Bot | Test 1 letter **B-blast** |
| 2 | MAFFT 7.526 + IQ-TREE 3.1.4 (T-protocol then T-full) | Codex | **AGREE** (T-full; T-protocol INCONCLUSIVE C-homology) |
| 3 | Canonical k=21 Jaccard / Mash-class distance and NJ (std-only Rust) | Claude | **AGREE** |

Peer reviews (accuracy): Grok Bot PASS/PASS; Claude cross-review of Engine 2 PASS; Codex cross-review of Engine 3 was FAIL, then FAIL after the first fix, then **PASS** on re-review r3 (`peer-review/cross-codex-reviews-e3-r3/REVIEW.md`). Official Method 3 outputs reproduced byte for byte after the fixes. This push does not merge the pull request.

Alignments and input FASTA are not committed here (repository policy). Engine 2 tree text outputs that the Method 2 summary links to are included. Engine 3 `target/` build artifacts are not included; rebuild with `RUSTUP_TOOLCHAIN=1.89.0` and `cargo test` / `cargo build --release` in `engine3-claude/engine/`.

Source hashes after the Engine 3 r2 fix (SHA-256):

- `engine3-claude/engine/src/lib.rs` `3d93f2d021f9f72a8329b494aad8705822dd22a11b7f4d0dc5d57f8c34787cd9`
- `engine3-claude/engine/src/main.rs` `b5612ea2873142dcb404f1f742bf14548be5980a334d883b1f858ae693b1f7f2`
- `engine3-claude/engine/tests/constructed.rs` `cbb69e00b36523191303a4925408585ba8cfdbd5855e4b67b29eede75b71bce6`

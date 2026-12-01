# Codex re-review of Claude’s Engine 3, round 2

## Plain-language summary

The official Method 3 **AGREE** result reproduced byte for byte, and the Test 1 letter remains **B-blast**. Both membership swaps now stop the scorer. Empty-set distances and placeholder counts are fixed. The review fails because the CLI can score a FASTA that differs from the frozen hash, and the JSON mislabels means when all query comparisons are undefined.

## High severity

- **The CLI accepts a replacement for the frozen FASTA hash.** The amendment requires the run to stop if the FASTA differs from the pinned digest. The CLI compares the file with the digest supplied on the command line. In a temporary copy, appending one newline and supplying the original pin produced exit 2 and `NOT SCORED`, even with a missing membership path. Supplying the changed file’s digest with the official membership produced exit 0 and **AGREE**. The SHA-256 computation and comparison worked in both runs. The scorer needs to enforce the frozen digest when issuing an official verdict. The official reproduction used the correct pin. [CLI hash gate](../../engine3-claude/engine/src/main.rs#L52), [amendment](../../PRE-REGISTERED-AMENDMENT-T1520U.md).

## Medium severity

- **The JSON labels undefined group means as placeholder-dominated.** A synthetic FASTA with the 64 expected accessions, an all-`N` query, and nonempty references produced **INCONCLUSIVE** and skipped NJ. The pairwise and query tables reported `undefined` for each affected `J`, `D_J`, and `D_M`. The off-diagonal NJ entries for those pairs were `undefined`, and nonempty disjoint pairs still gave `J=0` and `D_J=1`. Both mean detail objects correctly showed zero eligible pairs, zero placeholders, and null means. The top-level `d_cov` and `d_flu` each reported `placeholder-dominated (0 of 0 pairs J=0; finite-only mean undefined)`. The formatter needs to represent a group with zero eligible pairs as undefined. [Mean accumulation](../../engine3-claude/engine/src/lib.rs#L474), [JSON mean formatter](../../engine3-claude/engine/src/main.rs#L216).

## Low severity

- No additional confirmed findings.

## Reproduction and controls

- The engine checks each of the 64 membership rows against the frozen genome ID, role, segment number, and accession in official order. I independently matched all rows against `selection.json` and the Q-17 pins. With the official FASTA and digest, both the query/outgroup role swap and the segment-1/2 accession swap for `NC_026438.1` exited 1 with a mapping error and produced no score files.
- Offline debug and release tests under `RUSTUP_TOOLCHAIN=1.89.0` each passed **24 tests** (2 unit and 22 integration). The six additions cover official table acceptance, both swaps at the library and CLI layers, and empty-query and empty-reference cases in the analysis layer. The existing cases cover SHA-256 known answers, FASTA parsing, canonicalization and reverse complements, the 20/21-base boundary, lowercase and ambiguous bases, ordered no-spacer concatenation, distance formulas, mean ordering, and a known additive NJ tree.
- A fresh release run in a temporary directory matched `METHOD3-SUMMARY.json`, `genomes.tsv`, `pairwise.tsv`, `query-distances.tsv`, `nj-matrix.tsv`, `nj-clades.tsv`, `nj-rooted.newick`, and recorded stdout byte for byte. The primary rule and NJ both gave **AGREE**. The outgroup-rooted tree contains the exact query-plus-coronavirus clade, and `NC_004718.3` was the unique nearest reference. I confirmed **B-blast** in the recorded BLAST summary.
- I independently checked the official FASTA digest and recomputed all 105 pairwise counts and distances with a string-based canonical 21-mer calculation. Ordered influenza concatenation included valid windows crossing segment boundaries, as specified in the Q-17 erratum. The official means used 2 of 6 and 7 of 7 zero-overlap placeholders for the coronavirus and influenza groups, respectively.

VERDICT: FAIL

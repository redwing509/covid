# Codex accuracy re-review of Claude’s Engine 3, round 3

## Plain-language summary

All four prior findings are fixed. A fresh release run reproduced the official Method 3 outputs byte for byte and returned **AGREE**. The recorded Test 1 letter remains **B-blast**. All 27 tests passed in both debug and release under Rust 1.89.0.

## High severity

- **Round 1 membership finding resolved.** With the pinned FASTA and digest, swapping the query and outgroup roles or swapping the first two segment accessions for `NC_026438.1` produced exit 1, a mapping error, and no scoring files. I independently matched all 64 official membership rows against the frozen selection and cross-checked the query, coronavirus accessions, and outgroup against the Q-17 pins.
- **Round 2 FASTA digest finding resolved.** The CLI requires both the computed and supplied digests to match the compiled official pin. Appending one newline and supplying either the original pin or the changed file’s independently computed digest produced exit 2 and a `NOT SCORED` summary. The official file paired with the replacement digest also produced exit 2 and `NOT SCORED`. Each rejected run emitted only the status summary.

## Medium severity

- **Round 1 empty-set finding resolved.** The constructed empty-query and empty-reference tests confirm undefined pair distances, undefined off-diagonal NJ matrix entries for affected pairs, and exclusion from zero-overlap placeholder counts. The empty-set control yields **INCONCLUSIVE** with NJ skipped. Nonempty disjoint sets still use `J = 0`, `D_J = 1`, and undefined `D_M`.
- **Round 2 zero-eligible-pairs finding resolved.** The new mean-summary test covers zero eligible pairs, finite means, and means with placeholders. I traced the undefined case through the JSON formatter for both `d_cov` and `d_flu`, which emits `undefined (no eligible pairs)`. The empty-set behavior was verified with constructed library tests and formatter inspection. The official CLI applies the frozen hash gate before it can analyze synthetic input.

## Low severity

No additional correctness findings.

## Reproduction and controls

- Offline debug and release runs each passed 2 unit and 25 integration tests, including all three round 2 additions. The suite covers SHA-256 known answers, FASTA first-token parsing and case preservation, the 20/21-base boundary, reverse-complement canonicalization, windows containing ambiguous and lowercase bases, sorted no-spacer concatenation, Jaccard counts, the Mash-like formula, placeholder ordering, an all-disjoint tie, and the known additive NJ tree.
- The temporary release rerun matched `METHOD3-SUMMARY.json`, `genomes.tsv`, `pairwise.tsv`, `query-distances.tsv`, `nj-matrix.tsv`, `nj-rooted.newick`, `nj-clades.tsv`, and the recorded stdout and stderr byte for byte.
- I independently reconstructed the 15 genome-level sequences from the frozen selection and recalculated all 105 pairwise counts and distances with string-based canonical 21-mers. Influenza segments were joined in ascending order without spacers, so valid junction-spanning windows were included as described in the Q-17 erratum. I checked the NJ input matrix against those distances and parsed the rooted Newick to verify the outgroup split and exact query-plus-coronavirus clade.
- The unique nearest reference was `NC_004718.3`, with 1,457 shared canonical 21-mers out of a union of 58,141 and `D_M = 0.143718824223`. The coronavirus and influenza means used 2 of 6 and 7 of 7 zero-overlap placeholders, respectively. The coronavirus mean is smaller for every common finite placeholder above the largest finite distance. The primary rule and NJ both returned **AGREE**. The frozen BLAST summary records **B-blast**.

VERDICT: PASS

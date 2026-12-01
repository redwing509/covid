# Codex cross-review of Engine 3

## Plain-language summary

The official Method 3 result of **AGREE** reproduced. The pinned data give the same nearest reference, distances, and coronavirus clade in a fresh Rust run and an independent calculation. The accuracy review fails because the scorer accepts incorrect accession assignments under the correct FASTA hash and reports numerical distances for comparisons that the frozen rule defines as undefined. The Test 1 letter remains **B-blast**.

## High severity

- **The scorer accepts incorrect accession assignments under the pinned FASTA hash.** The frozen agreement requires runtime verification of both the FASTA and accession membership. The CLI checks unique record use, group counts, and influenza segment numbers, but trusts the supplied accession-to-role and accession-to-segment mapping. With the official FASTA and correct hash, swapping the query and outgroup roles exited 0 and emitted **INCONCLUSIVE** instead of rejecting the invalid official membership. In a second run, swapping the accession assignments for influenza segments 1 and 2 of `NC_026438.1` also exited 0. Its comparison with `NC_026422.1` changed from 522 shared 21-mers to 521, while the overall score stayed **AGREE**. The published membership matched the frozen selection in all 64 rows. [Frozen inputs](../../../covid/tests/PRE-REGISTERED-AGREEMENT-Q17.md), [membership validation](../../engine3-claude/engine/src/main.rs#L62-L126).

## Medium severity

- **Empty-set comparisons are reported as zero-overlap comparisons.** Method 3 makes a pairwise comparison undefined if either set is empty. In a 64-record synthetic control with an all-`N` query and nonempty reference sets, the engine correctly returned **INCONCLUSIVE** and skipped NJ. Its pairwise and query tables still reported `J=0` and `D_J=1` for those pairs, and the JSON counted them as zero-overlap mean placeholders. The NJ matrix also assigned 1 to those undefined comparisons. The pair calculator checks only for an empty union, so a pair with exactly one empty set is indistinguishable from a valid disjoint pair in the distance reports. All official sets were nonempty. [Pair calculation](../../engine3-claude/engine/src/lib.rs#L231-L249), [placeholder accumulation](../../engine3-claude/engine/src/lib.rs#L314-L341), [NJ fallback](../../engine3-claude/engine/src/lib.rs#L599-L616).

## Low severity

- No additional confirmed findings.

## Reproduction and controls

- Rebuilt and tested offline with Rust 1.89.0. All 18 tests passed, including SHA-256 vectors, FASTA first-token parsing and case preservation, canonical and reverse-complement k-mers, the 20/21-base boundary, ambiguity and lowercase skipping, ordered no-spacer concatenation, the Mash-class formula, and a known additive NJ tree. All five recorded engine and membership checksums matched. Appending a newline to a temporary FASTA copy while supplying the original pin gave exit 2 and `NOT SCORED` before membership was read.
- The fresh run reproduced the JSON summary, genome statistics, pairwise table, query ranking, NJ matrix, rooted Newick, and clade table byte for byte. I independently reconstructed all 15 genomes from the frozen selection, compared all 105 pairs with a string-based canonical 21-mer implementation, and recovered the reported `{Q + S_cov}` clade by rooting an independently calculated NJ tree on `NC_140766.1`. The smallest query clade contained `NC_045512.2` and `NC_004718.3`. The latter was the unique nearest reference with 1,457 shared 21-mers out of 58,141 and `D_M = 0.143718824223`. Ordered no-spacer concatenation includes valid windows spanning segment junctions, as recorded by the Q-17 erratum.
- The official means had 2 of 6 and 7 of 7 zero-overlap pairs in the coronavirus and influenza groups, respectively. The coronavirus mean is smaller for every common finite placeholder greater than the largest finite distance, so the documented limiting comparison gives the same official decision.
- The Rust CLI returned **INCONCLUSIVE** for the supplied shuffled-query decoy in a review-only run. Independent primary checks also returned **INCONCLUSIVE** for that decoy with the real query retained as an extra reference and for the outgroup-as-query control. The SARS-CoV and MERS query swaps and the review-only k=17 calculation returned **AGREE** on the primary rule.

VERDICT: FAIL

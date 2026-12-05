# Engine 3 (Claude) implementation decisions, fixed before scoring

Written before the engine was built or run on the pinned FASTA. No change of the frozen rule;
these only record how ambiguous edges of the frozen Method 3 text are implemented.

1. Membership: `membership.tsv` was extracted with `jq` from `results/test-01/selection.json`
   (query, cov, flu_a + flu_b, outgroup; `skipped_same_subtype` excluded). The S_cov list was
   diffed against `tests/q17-pins.json` (match). An influenza genome is named by its segment-1
   accession.version.
2. Alphabet: only the bytes `A`,`C`,`G`,`T`. No upper-casing; lowercase counts as non-ACGT.
3. Ties: nearest-reference ordering uses exact rational J (cross-multiplied integers).
   D_M is strictly decreasing in J, so this is the same order as D_M without float error.
   Any tie for nearest (including two S_cov genomes) is INCONCLUSIVE, per the rule text.
4. J = 0 placeholder for d_cov / d_flu: a value L larger than any finite D_M, taken in the
   limit L -> infinity. Means are compared first on the placeholder fraction
   (n_placeholder / n), then on the finite part (sum of finite D_M / n). Exact equality = tie.
5. Primary precedence: empty k-mer set -> INCONCLUSIVE; tie for nearest -> INCONCLUSIVE;
   AGREE test; DISAGREE test; otherwise INCONCLUSIVE (outgroup nearest or tie of means).
   If a DISAGREE trigger and an INCONCLUSIVE trigger both hold, the engine records
   `ambiguous_case` = true in the output.
6. NJ: Saitou-Nei with Studier-Keppler Q criterion; ties in Q broken by lowest (i,j) index in
   the active list, and Q ties are counted and reported. Negative branch lengths are kept as
   computed. Rooting: on the outgroup's leaf edge (midpoint). In that rooted tree a taxon set
   X (no outgroup) is a clade iff X is one side of an edge split of the unrooted tree.
   Supports AGREE iff {Q} + S_cov is exactly a clade. Supports DISAGREE iff {Q} + S_flu is
   exactly a clade, or neither set is a clade ("with neither").
7. Overall: empty set -> INCONCLUSIVE; primary INCONCLUSIVE -> INCONCLUSIVE (topology does not
   override); primary and NJ agree -> that verdict; otherwise INCONCLUSIVE (conflict).
8. SHA-256 of the FASTA is computed by the engine (own std-only implementation, tested against
   FIPS 180-2 vectors) and also by coreutils `sha256sum`; either mismatch stops scoring.

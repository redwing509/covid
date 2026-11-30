# Engine 3 fix after Codex FAIL (local only; not pushed)

Updated: 2026-11-30 14:11 PST (America/Los_Angeles).

Codex cross-review of Engine 3 returned FAIL (`REVIEW.md`). This pass fixes the two findings in Engine 3 only. Nothing was pushed. PRs #2 and #4 were not opened or changed. Engine 2's medium follow-up (runner.rs missing AGREE / rooted Newick / critical-branch outputs and unit tests) was not started; it remains noted in `STATUS.md`.

## Fixes

1. **High — accession-to-role and accession-to-segment mapping.** After the pinned FASTA hash matches, the CLI no longer trusts a supplied membership table that only has unique records, influenza segments 1–8, and 1/6/7/1 group counts. `load_official_membership` in `lib.rs` requires the table to match the frozen official 64-row mapping, in official row order. Swapping the query and outgroup roles, or swapping influenza segment 1 and 2 accessions of `NC_026438.1`, now fails closed (nonzero exit, no AGREE JSON).

2. **Medium — empty-set pairs.** A pair where either canonical 21-mer set is empty is undefined. `Pair` now reports `J`, `D_J`, and `D_M` as undefined (not `J=0` / `D_J=1`). Those pairs are not counted as zero-overlap mean placeholders. The NJ matrix stores NaN (printed `undefined`) instead of 1; NJ is still skipped when any set is empty. Nonempty disjoint pairs still use `J=0` and `D_J=1` as before.

## Tests

Debug and release `cargo test` with `RUSTUP_TOOLCHAIN=1.89.0` (no `rustup default`): **24 passed** (previous 18, plus 6 new). New tests: official table accepted; library and CLI rejections of the query/outgroup role swap and the `NC_026438.1` segment-1/2 accession swap; empty-set pair reporting (`J`/`D_J` undefined, NJ not 1, no J=0 placeholder count).

## Official Method 3 result

A fresh release run on the pinned FASTA and official `membership.tsv` reproduced, byte for byte: `METHOD3-SUMMARY.json`, `genomes.tsv`, `pairwise.tsv`, `query-distances.tsv`, `nj-matrix.tsv`, `nj-rooted.newick`, and `nj-clades.tsv`. Verdict remains **AGREE**. Test 1 letter remains **B-blast**. Official output files in `engine3-claude/` were not overwritten (comparison used `/tmp/engine3-official-rerun-fix/`).

## Source SHA-256 after the fix

- `engine/src/lib.rs` `aff1546ec4711ff4776b882de29fbc329bd77e9b26ee7c3e94f8f4b560ba10d4`
- `engine/src/main.rs` `c4e04cc6a133e0454cc1bfc4d7c22423ef26c79c7fac2511685cc508c8cb97de`
- `engine/tests/constructed.rs` `49cac4947daabf4c829a94b00f8ad0f940117aa8f8ada4ecb6015603649e7cc8`

## Re-review

Local fix and tests are done. A Codex/Claude re-review is ready but was not started here: the prior review job is in `codex-backlog/done/`, and no local queued re-review script was found.

## Follow-up after Codex r2 FAIL (2026-11-30 14:21 PST)

Codex r2 confirmed the r1 fixes, official AGREE, and B-blast, but FAILed on a replacement FASTA digest being accepted and on `placeholder-dominated (0 of 0 ...)` labels. Those were fixed in a second local pass. Details: `peer-review/cross-codex-reviews-e3-r2/FIX.md`. Tests are now 27 passed. Nothing pushed. One r3 re-review follows.

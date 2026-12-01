# Peer-review known-answer and decoy controls (written before the control runs)

**Written:** 2026-11-30 10:21:18 PST (America/Los_Angeles). Written **before** any shuffled decoy was generated, before any k ≠ 21 official-FASTA rescoring, and before any query-swap or added-decoy tree run. The official Engine 2 and Engine 3 scores on the pinned 15-genome set already exist and are not re-opened here to choose these expectations.

These controls are for the t1535u peer-review accuracy gate. They do not change the frozen Q-17 rule or the Test 1 letter (B-blast).

## Pinned inputs

- Official FASTA: `/workspace/covid/data/raw/test-01/fasta/all-selected.fasta`
- SHA-256: `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3`
- Membership as in Engine 3 `membership.tsv` / Engine 2 `genomes.txt`
- Decoy: a length-preserving shuffle of Q = NC_045512.2. Only A/C/G/T bases are shuffled; any non-ACGT base stays in place. Deterministic Fisher–Yates with seed `20261130` (Python `random.Random(20261130)`). Header: `DECOY_SHUFFLE_NC_045512.2_seed20261130`. The decoy FASTA SHA-256 will be recorded when it is first written.

## Expected landings (pre-registered)

### Already scored official 15-genome set (checked against raw outputs, not re-decided)

- SARS-CoV-2 (NC_045512.2, official Q): must group with coronaviruses, not influenza. For Engine 3, nearest reference must be in S_cov. For Engine 2, Q must be monophyletic with S_cov excluding S_flu, with SH-aLRT ≥ 80 and UFBoot ≥ 95 on that critical branch.
- SARS-CoV (NC_004718.3): must sit with the coronavirus group, as the closest or a close sister of Q, not with influenza or the outgroup.
- MERS-CoV (NC_019843.3): must sit inside the coronavirus clade in the Engine 2 tree, not with influenza or the outgroup. For an Engine 3 query-swap (MERS as Q; original Q moved into S_cov), the nearest reference must not be an influenza genome. If every pair has J = 0, INCONCLUSIVE is acceptable; DISAGREE (nearest influenza, or d_flu < d_cov) is a fail.
- Non-coronavirus outgroup (NC_140766.1, bat paramyxovirus): must lie outside {Q + S_cov} in the Engine 2 tree. For an Engine 3 query-swap (outgroup as Q), the result must **not** be AGREE.

### New runs

- Shuffled decoy as Engine 3 query against the official 14 references (Q remains a reference in S_cov? **No:** the decoy replaces Q as the query; the real NC_045512.2 is moved into S_cov so the reference sets stay 6 CoV + 1 real SARS-CoV-2, 7 flu, 1 outgroup — wait, that would make 7 S_cov. **Correction, fixed before the run:** decoy is the query; official membership is otherwise unchanged, and NC_045512.2 stays Q's accession is **not** used as Q. The decoy is query; S_cov remains the six CoVs (including SARS-CoV and MERS); the real SARS-CoV-2 is **omitted** from this control so we test whether a composition-matched nonsense sequence spuriously matches CoVs. Expected: **not AGREE**. Typical: all or nearly all J = 0, INCONCLUSIVE (tie or no unique nearest with d_cov < d_flu in the AGREE sense). AGREE is a specificity fail.
- Alternative documented check: also score decoy vs the official 15 genomes (decoy as query, real Q kept as an extra S_cov). Expected still **not AGREE**.
- Engine 2 T-full with the decoy added as a 16th taxon, same pinned MAFFT / IQ-TREE commands and seed 12345. Expected: the decoy must **not** fall inside {NC_045512.2 + the six S_cov} as a short-branch coronavirus with UFBoot ≥ 95 and SH-aLRT ≥ 80. A long branch, a placement with the outgroup, or an unsupported/unresolved placement is acceptable.
- k-mer sensitivity (Engine 3 mathematics, official 15-genome set, official Q): score k = 21 (already official) and k = 17. Expected: primary nearest remains in S_cov and d_cov < d_flu (AGREE primary) at both k. A flip to DISAGREE at k = 17 is a robustness fail. k = 17 is a review-only rescoring; the official engine binary still requires k = 21.

## Query-swap expectations (Engine 3, k = 21, official sequences)

- Query = NC_004718.3 (SARS-CoV); NC_045512.2 moves to S_cov; MERS and the other four CoVs stay in S_cov; flu and outgroup unchanged. Expected: nearest is NC_045512.2 or another S_cov genome, not flu or the outgroup, and d_cov < d_flu (AGREE-like grouping with coronaviruses).
- Query = NC_019843.3 (MERS); NC_045512.2 moves to S_cov. Expected: nearest is not S_flu; AGREE or INCONCLUSIVE is acceptable; DISAGREE is a fail.
- Query = NC_140766.1 (outgroup); original Q moves to a new reference kind that is neither scored as S_cov nor S_flu for the AGREE test — specifically, the original Q is added to S_cov (coronavirus references) and the outgroup is the query, with no outgroup left for NJ (NJ secondary may be skipped or marked inapplicable). Primary expected: **not AGREE**.


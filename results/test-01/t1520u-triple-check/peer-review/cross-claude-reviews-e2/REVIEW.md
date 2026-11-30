# Independent review: t1520u Test 1 Engine 2 (Codex, MAFFT 7.526 + IQ-TREE 3.1.4)

**Reviewer:** Claude (Opus 5.5), cross-builder peer review. James t1535u / t1536u / t1520u.
**Date:** 2026-11-30
**Scope:** I reviewed the code and the results of `engine2-codex/`. This is not medical advice. It is a model-only sequence comparison, and the Test 1 letter stays **B-blast**.

**Independence:** I did not open `/workspace/covid/results/test-01/q17/` or `peer-review/`. Every check below I re-derived myself from the pinned inputs. I used my own Python scripts in `/tmp/e2rev/` and none of Codex's code. I edited nothing except this file.

## Plain-language summary

Codex's Rust runner does what the frozen Q-17 Method 2 rule says to do.

- **T-protocol** stopped at C-homology, as expected. No BLAST hit of e <= 1e-5 linked the query to any influenza genome or to the bat paramyxovirus outgroup, so those genomes kept zero bases.
- **T-full** used the 15 whole genomes. It built the alignment, filtered columns, passed the identity gate (49.52% over 105 pairs, 19,676 columns) and ran IQ-TREE with the exact pinned flags.

I rebuilt each step independently and got identical results:

- the input FASTA
- the trim counts
- the gap filter
- the identity value
- the tree splits

In the raw IQ-TREE treefile, SARS-CoV-2 sits in a clade with all six other coronaviruses and with no influenza genome. That branch has SH-aLRT 100 / UFBoot 100. All seven influenza genomes form their own 100/100 clade, and the outgroup lies outside both. That matches **AGREE** with B-blast under the frozen rule, as Codex reported. I found no correctness bug and no mis-reported support value.

## What I verified (all matched)

| Check | Result |
|---|---|
| FASTA SHA-256 | `787a51c2...ba0b3`. I recomputed it and it matches the pin. The runner halts on a mismatch (`runner.rs:194-205`). |
| Membership / accession matching | `genomes.txt` matches `selection.json` exactly: Q, 6 S_cov, 7 S_flu with segments sorted by the `segment` field, and outgroup `NC_140766.1`. The runner asserts 15 genomes, 64 unique records, and that the records equal the FASTA's (`runner.rs:214-217`). |
| Influenza concatenation | `t-full/in.fa` is byte-identical in sequence to my own build: segments in increasing segment number, joined by exactly 10 `N`, header = first segment's `accession.version`, same order. |
| BLAST interval trim | Column indices match the pinned outfmt (`evalue`=5, `qstart/qend`=8/9, `sstart/send`=10/11). The 1-based closed interval maps to `[min-1 .. max)` (`runner.rs:43`), with no off-by-one. Reverse-strand HSPs are taken as positive intervals. The Q mask uses HSPs from all three tables, as step 8 requires. My recomputed per-genome kept bases equal `kept-bases.tsv` exactly (Q 29,435; S_cov 5,148-29,399; every S_flu and the outgroup 0). The S_flu and outgroup BLAST tables are empty files, so C-homology is correct and T-full was correctly triggered. |
| Gap filter | `gaps*2 <= n` keeps columns with gap fraction <= 0.50 and drops those > 0.50 (`runner.rs:131`). With n=15 an exact 0.50 tie cannot occur. My count is 39,165 -> 19,676, which equals `columns.txt`. My filtered alignment equals `aln.filtered.fa` exactly. The ungapped alignment equals the input, so MAFFT did not drop or alter any residues. |
| Identity gate | I re-ran the pinned script on `aln.filtered.fa`: `MEAN_PAIRWISE_IDENTITY=0.495224 PAIRS=105`, identical to the reported value. The runner's 0.30 threshold uses the same fraction scale the script prints. The runner also checks the 200-column minimum. |
| IQ-TREE flags | `tree.log` line 7: `iqtree -s ../aln.filtered.fa -m MFP --ufboot 1000 --alrt 1000 --seed 12345 -T 1 -o NC_140766.1 -pre tree`. This is exactly the pinned command. Seed 12345 is confirmed. Run in a fresh empty directory (`fs::create_dir` fails if it exists). Exit 0. Best model GTR+F+R3 by BIC. |
| Critical branch in raw treefile | I parsed `tree.treefile` myself. The split {Q + 6 S_cov} vs {7 S_flu + outgroup} has label `100/100`, branch length 0.3401896737. IQ-TREE's report says labels are SH-aLRT/UFBoot, so SH-aLRT=100 >= 80 and UFBoot=100 >= 95. The `.contree` also shows 100. No {Q + S_flu} split exists. |
| Rooting | The ML tree has a three-way basal node: (cov clade, flu clade, outgroup). The outgroup is a single leaf, so it forms a single split. `tree.rooted.nwk` places the root halfway along the outgroup's branch (0.5686 + 0.5686 = 1.1373). It keeps every split and support label of the raw treefile; I checked set equality of all bipartitions. In the rooted tree, the clade that is exactly {Q + S_cov} exists with 100/100, the outgroup is outside it, and the smallest clade holding Q plus any influenza genome is the whole 14-taxon ingroup. |

## Known-answer placements (official tree)

- **SARS-CoV-2 (NC_045512.2)** is sister to **SARS-CoV (NC_004718.3)** at 100/100. This is correct; both are sarbecoviruses.
- **MERS-CoV (NC_019843.3)** is inside the coronavirus clade. The coronavirus splits, read unrooted, all fit accepted taxonomy:
  - {229E, NL63} (alphacoronaviruses)
  - {OC43, HKU1} (embecoviruses)
  - {alpha + embeco} vs {sarbeco + MERS}
- **Influenza:** B/Lee/1940 (NC_002204.1) is basal to the six influenza A genomes, which is correct. Influenza A forms a 100/100 clade.
- **Bat paramyxovirus outgroup (NC_140766.1)** is outside both the coronavirus and influenza clades. It has the longest branch (1.137), as expected for an unrelated negative-strand family.

None of these placements contradicts what a coronavirus-versus-influenza test should show.

## Findings

### High
None.

### Medium
- **M1. The runner stops at the tree. It does not score the verdict or make the rooted tree.** `runner.rs` ends after IQ-TREE and writes only `outcome.txt` ("report present: true"). Codex made `tree.rooted.nwk` and `critical-branch.txt` afterwards with one-off awk/regex shell commands (`codex.out` around lines 1754-1765). It then wrote the AGREE verdict, `METHOD2-SUMMARY.md` and `.json` by hand. The rule can be applied by reading the raw treefile, and I verified it independently, so this is not a FAIL. Still, the AGREE/DISAGREE/INCONCLUSIVE decision is not reproducible from the Rust code alone, and the rooting step is not in the runner.
- **M2. Some setup lives outside the runner.** The runner depends on its working directory and on a `genomes.txt` made by a separate `jq` command (`commands.txt`). That command uses a fragile `if length == 6 then .[]` trick to flatten the S_cov list. The runner's assertions (15 genomes, 64 records, record-set equality) would catch a malformed manifest, and I confirmed this manifest is correct. A different S_cov count, though, would make the `jq` command silently produce a wrong layout.

### Low
- **L1. Adjacent intervals are merged without a spacer.** The trim uses a boolean union mask, so intervals that touch but do not overlap (e.g. 1-10 and 11-20) become one interval with no spacer. Step 8 says to merge *overlapping* intervals and put a spacer between *disjoint* ones. This had no effect here because T-protocol stopped at C-homology before writing any trimmed FASTA. It would matter only in a future run where the trim succeeds.
- **L2. No unit tests,** and there is no fixture test of the trim, filter or tree parsing. I recorded this as the task asks; it is not a FAIL.
- **L3. The gate interpreter is not version-pinned.** It runs as `/usr/bin/python3` without `nice`/`ionice`, and its version is not logged. The script is standard-library only and deterministic, so the risk is minimal.
- **L4. A harmless stderr line.** `iqtree.stderr` contains `libarcher.so: cannot open shared object file`. This is an optional OpenMP tooling library, IQ-TREE exited 0, and the report is complete. It is noted for completeness only.
- **L5. The runner never checks IQ-TREE's exit status.** It uses "report present and non-empty" as its success test (`runner.rs:185`). The exit status was 0 here, and the outcome file records it.
- **L6. Odd-looking root inside the coronavirus clade (informational).** The midpoint-on-outgroup root puts the coronavirus clade's internal root on the sarbecovirus branch, so in the rooted picture the alphacoronaviruses appear nested among betacoronaviruses. This comes from rooting with a very distant outgroup. It does not change any split, and it does not affect the {Q + S_cov} vs S_flu test. The influenza A internal topology, including one weak 51.2/59 node, is likewise outside the scope of the rule.

## Reproducibility

- **Recorded:** host, start and end times, MAFFT v7.526 and IQ-TREE 3.1.4 version strings, the FASTA checksum, the full command list, the build command (`rustc +1.89.0 --edition=2021 -O`), seed 12345, `-T 1`, `--thread 1`, `nice 19`, `ionice -c3`.
- **Independence:** the runner uses only std, does not reuse `q17_run.py`, and the build log shows no reads of `results/test-01/q17/` (only the allowed `q17-pins.json`).
- **Gaps:** the verdict scoring and the rooted-Newick step are manual (M1).

## Conclusion

I found no correctness bug in the runner's trim, concatenation, gap filter, gate, accession handling or IQ-TREE invocation. The reported SH-aLRT 100 / UFBoot 100 on the {Q + S_cov} branch is in the raw treefile. The rooted topology fits AGREE under the frozen Q-17 rule, and the known-answer placements are sound. Method 2 = **AGREE (T-full)** stands. The Test 1 letter remains **B-blast**.

VERDICT: PASS

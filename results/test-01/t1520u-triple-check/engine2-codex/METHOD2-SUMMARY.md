# Test 1 Engine 2 — MAFFT + IQ-TREE

**Method 2 verdict: AGREE (T-full).** In the tree rooted on `NC_140766.1`, Q (`NC_045512.2`) forms a monophyletic clade with all six S_cov genomes. All seven S_flu genomes and the outgroup lie outside the clade. The critical branch has **100% SH-aLRT** and **100% UFBoot**, meeting the frozen thresholds of 80% and 95%, respectively.

| Run detail | Value |
| --- | --- |
| Host | grok-bot-vm-342803711 |
| Start (America/Los_Angeles) | 2026-11-29T21:56:54-08:00 |
| End (America/Los_Angeles) | 2026-11-29T22:14:12-08:00 |
| MAFFT | v7.526 (2024/Apr/26) |
| IQ-TREE | IQ-TREE version 3.1.4 for Linux x86 64-bit built Sep 10 2026 |
| Compute settings | One thread per tool, nice 19, ionice class 3 |
| Computed FASTA SHA-256 | `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3` (matches pin) |

## T-protocol

**INCONCLUSIVE (C-homology).** The union of intervals supported by HSPs at e-value ≤ 1e-5 retained zero bases for all seven influenza genomes and the outgroup. T-protocol stopped before MAFFT or IQ-TREE, and the absence of an IQ-TREE report triggered T-full. [Per-genome retained base counts](t-protocol/kept-bases.tsv)

## T-full

The alignment used 15 genome-level sequences. The gap filter removed 19,489 of 39,165 columns and retained 19,676. The pinned gate returned mean pairwise identity of 49.5224% across 105 pairs. IQ-TREE selected **GTR+F+R3** by BIC. IQ-TREE labeled the maximum-likelihood tree unrooted and drew the designated outgroup at the root. The explicit rooted Newick places the root halfway along the terminal outgroup branch and preserves the inferred splits and their support values.

[Rooted Newick](t-full/iqtree/tree.rooted.nwk) · [Original treefile](t-full/iqtree/tree.treefile) · [IQ-TREE report](t-full/iqtree/tree.iqtree) · [IQ-TREE log](t-full/iqtree/tree.log)

## Commands

```bash
source /workspace/covid-tools/env.sh
nice -n 19 ionice -c3 mafft --version
nice -n 19 ionice -c3 iqtree --version
# From t-full/
nice -n 19 ionice -c3 mafft --auto --maxiterate 1000 --thread 1 in.fa > aln.fa
# runner.rs drops every column with gap fraction greater than 0.50
/usr/bin/python3 /workspace/covid/tools/test01_mean_pairwise_identity.py aln.filtered.fa
# From the newly created empty t-full/iqtree/
nice -n 19 ionice -c3 iqtree -s ../aln.filtered.fa -m MFP --ufboot 1000 --alrt 1000 --seed 12345 -T 1 -o NC_140766.1 -pre tree
```

[Independent Rust runner](runner.rs) · [Command record](commands.txt) · [Machine-readable summary](METHOD2-SUMMARY.json)

**The Test 1 letter remains B-blast.**

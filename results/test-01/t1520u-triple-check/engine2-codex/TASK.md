# Codex task — Test 1 engine 2 (MAFFT + IQ-TREE)

You are Codex. James t1520u (29 Nov 2026): each of Codex, Claude, and Grok Bot may build at most one engine. You build and run **engine 2 only**.

This is model-only sequence comparison. It is not medical advice. It is not a statement about patient illness, isolation, transmission, or 5G. Do not commit, push, merge, open a PR, or send email.

## What to read (and what not to read)

Read, in this order:

1. `/workspace/covid-t1520u-triple-check/PRE-REGISTERED-AMENDMENT-T1520U.md`
2. `/workspace/covid/tests/PRE-REGISTERED-AGREEMENT-Q17.md` (frozen scientific rule; do not edit it)
3. `/workspace/covid/tests/q17-pins.json`
4. `/workspace/covid/results/test-01/selection.json`
5. The site-homology trim and identity-gate sections of `/workspace/covid/tests/TEST-01-genome-classification.md` (needed for T-protocol)
6. The pinned identity-gate script `/workspace/covid/tools/test01_mean_pairwise_identity.py`

Do **not** read `/workspace/covid/results/test-01/q17/` or `/workspace/covid/tools/q17_run.py` before you have written METHOD2-SUMMARY.md. Do not try to match a previous number. Do not change the decision rule to fit a result.

## Pinned inputs

- FASTA: `/workspace/covid/data/raw/test-01/fasta/all-selected.fasta`
- Required SHA-256: `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3`
- If the hash differs, stop and do not score. Write that in METHOD2-SUMMARY.md.

## Tools (already restored; do not install anything)

```bash
source /workspace/covid-tools/env.sh
# MAFFT 7.526 at /workspace/covid-tools/bin/mafft
# IQ-TREE 3.1.4 at /workspace/covid-tools/bin/iqtree  (and iqtree3)
```

Record `mafft --version` and `iqtree --version` before the run. Use `/usr/bin/python3` only for the pinned identity-gate script (stdlib). No new packages. No rustup downloads. If you write a runner, use `cargo +1.89.0` (already installed) and std only.

## Pinned commands (unchanged from the frozen rule)

```bash
mafft --auto --maxiterate 1000 --thread 1 in.fa > aln.fa
# column filter: drop every alignment column whose gap fraction is greater than 0.50
# then the pinned mean-pairwise-identity script; if fewer than 200 columns remain, or mean pairwise identity is below 30%, the alignment is not informative
iqtree -s aln.filtered.fa -m MFP --ufboot 1000 --alrt 1000 --seed 12345 -T 1 -o OUTGROUP_ACCESSION -pre PREFIX
```

Run every MAFFT and IQ-TREE invocation as `nice -n 19 ionice -c3`, on the box, single-threaded as pinned. Each IQ-TREE attempt uses a new empty directory. FASTA headers are `accession.version`. Segmented influenza genomes are one sequence by concatenating segments in increasing segment number, with a spacer of ten `N` characters between segments. The IQ-TREE `-o` string is `NC_140766.1`.

## What to run

1. Write your own runner under `/workspace/covid-t1520u-triple-check/engine2-codex/` (Rust preferred, std only). Do not copy `q17_run.py`.
2. Attempt **T-protocol** first, using the committed Test 1 BLAST tables under `/workspace/covid/results/test-01/blast/` for the step-8 site-homology trim (do not rerun BLAST to choose a letter). If any required genome has zero kept bases, do not run MAFFT or IQ-TREE on T-protocol; record INCONCLUSIVE (C-homology) and proceed to T-full, as the frozen rule states.
3. If and only if T-protocol does not produce an IQ-TREE report, run **T-full** on the full concatenated genomes (no site-homology trim), same MAFFT, filter, identity gate, and IQ-TREE pins.
4. Apply the frozen Method 2 tree agreement rule to the produced, outgroup-rooted tree (UFBoot ≥ 95 and SH-aLRT ≥ 80 on the critical branch). Verdict is AGREE, DISAGREE, or INCONCLUSIVE as defined in the frozen rule.
5. The Test 1 letter remains **B-blast**. You do not change it.

## Output

Write `/workspace/covid-t1520u-triple-check/engine2-codex/METHOD2-SUMMARY.md` containing:

- Host, start/end time in America/Los_Angeles, tool versions, commands, thread count, nice value
- FASTA SHA-256 as computed by you
- T-protocol outcome (including C-homology if that is what the trim produces)
- T-full outcome if it ran: column counts, mean pairwise identity, selected model, critical-branch SH-aLRT and UFBoot, Newick of the rooted tree or a pointer to the treefile
- Method 2 verdict: AGREE, DISAGREE, or INCONCLUSIVE, with the frozen-rule reason
- A one-line reminder that the Test 1 letter remains B-blast

Also write machine-readable `/workspace/covid-t1520u-triple-check/engine2-codex/METHOD2-SUMMARY.json` with keys `method2_verdict`, `method2_attempt`, `method2_reason`, `fasta_sha256`, `sh_alrt`, `ufboot`, `test1_letter_unchanged`. Keep all logs, alignments, and treefiles under `/workspace/covid-t1520u-triple-check/engine2-codex/`. Do not modify `/workspace/covid` except by reading it.

You are Claude. James t1520u (29 Nov 2026): each of Codex, Claude, and Grok Bot may build at most one engine. You build and run Test 1 **engine 3 only**: an alignment-free canonical k-mer distance engine, in Rust.

This is model-only sequence comparison. It is not medical advice. It is not a statement about patient illness, isolation, transmission, or 5G. Do not commit, push, merge, open a PR, or send email. Do not install packages or run rustup updates.

## What to read (and what not to read)

Read, in this order:

1. `/workspace/covid-t1520u-triple-check/PRE-REGISTERED-AMENDMENT-T1520U.md`
2. `/workspace/covid/tests/PRE-REGISTERED-AGREEMENT-Q17.md` — Method 3 section is the frozen scientific rule; do not edit it
3. `/workspace/covid/tests/q17-pins.json`
4. `/workspace/covid/results/test-01/selection.json`

Do **not** read `/workspace/covid/results/test-01/q17/` or `/workspace/covid/tools/q17_run.py` before you have written METHOD3-SUMMARY.md. Do not try to match a previous number. Do not change the decision rule to fit a result. You do not build or run MAFFT or IQ-TREE.

## Pinned inputs

- FASTA: `/workspace/covid/data/raw/test-01/fasta/all-selected.fasta`
- Required SHA-256: `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3`
- If the hash differs, stop and do not score. Write that in METHOD3-SUMMARY.md.
- Membership: Q `NC_045512.2`; S_cov and S_flu and outgroup `NC_140766.1` as in selection.json / q17-pins.json.

## Toolchain

- `cargo +1.89.0` and `rustc +1.89.0` already installed. Do not run `rustup default`. Do not add crates.io dependencies (std only).
- Build with `CARGO_BUILD_JOBS=1`. Run the build and the engine as `nice -n 19 ionice -c3`.
- Work and write only under `/workspace/covid-t1520u-triple-check/engine3-claude/`.

## Frozen Method 3 rule (implement exactly)

- Alphabet: uppercase A, C, G, T only. Other characters, including N, are not part of any k-mer: skip a window if it contains a non-ACGT base.
- Canonical k-mers: each window contributes min(kmer, reverse_complement(kmer)).
- k = 21.
- For each influenza genome, concatenate its eight segments in increasing segment number **with no spacer**.
- Jaccard similarity J = |A ∩ B| / |A ∪ B| on the canonical 21-mer sets. If either set is empty, Method 3 is INCONCLUSIVE.
- Report D_J = 1 − J, and Mash-like D_M = −(1/k) ln(2J / (1+J)) when J > 0; if J = 0, D_M is undefined and is treated as larger than any finite distance for nearest-neighbor purposes.
- Primary distances are the D_M values; D_J is reported and is used only if D_M is undefined for a pair that still has J = 0.
- Primary agreement rule for Q = NC_045512.2:
  - d_cov = mean finite D_M to the six S_cov genomes; d_flu = mean finite D_M to the seven S_flu genomes. Pairs with undefined D_M and J = 0 are assigned a distance larger than any finite D_M for this mean (they count as far).
  - Nearest reference = smallest finite D_M (or D_J if all nearest D_M are undefined). A tie, including a tie between an S_cov genome and an S_flu or outgroup genome, is INCONCLUSIVE.
  - AGREE iff the nearest reference is in S_cov (not S_flu, not the outgroup) AND d_cov < d_flu (strict).
  - DISAGREE if the nearest reference is in S_flu, or d_flu < d_cov.
  - INCONCLUSIVE if the nearest is the outgroup, there is a tie, or a set is empty.
- Secondary: neighbor-joining tree from the pairwise D_M matrix on the 15 genome-level sequences. For a pair with undefined D_M (J = 0), use D_J = 1. Root by placing the outgroup NC_140766.1. No bootstrap. Topology supports AGREE if Q groups with S_cov to the exclusion of S_flu (outgroup outside {Q + S_cov}); supports DISAGREE if Q groups with S_flu to the exclusion of S_cov, or with neither. Topology does not override the primary rule. If topology and the primary rule conflict, Method 3 is INCONCLUSIVE (conflict).

Write tests for the distance formula, canonical k-mers, the no-spacer concatenation, and the AGREE/DISAGREE/INCONCLUSIVE cases on tiny constructed sequences (not the Test 1 FASTA). Then run the official pinned FASTA.

## Output

Write `/workspace/covid-t1520u-triple-check/engine3-claude/METHOD3-SUMMARY.md` containing:

- Host, start/end time in America/Los_Angeles, rustc/cargo version (`+1.89.0`), commands, nice value
- FASTA SHA-256 as computed by you
- Nearest reference (accession.version, kind, J, D_J, D_M)
- d_cov, d_flu, and how placeholders for J = 0 were assigned
- Primary verdict and NJ topology verdict, then the overall Method 3 verdict (AGREE, DISAGREE, or INCONCLUSIVE), with the frozen-rule reason
- A one-line reminder that the Test 1 letter remains B-blast

Also write `/workspace/covid-t1520u-triple-check/engine3-claude/METHOD3-SUMMARY.json` with keys `method3_verdict`, `method3_primary`, `method3_nj`, `method3_reason`, `fasta_sha256`, `nearest`, `d_cov`, `d_flu`, `test1_letter_unchanged`. Save the pairwise table, NJ Newick, and test results in the same directory. Do not modify `/workspace/covid` except by reading it.

# Grok Bot independent review of Test 1 Engines 2 and 3

**Reviewer:** Grok Bot (t1536u / t1535u / t1520u). This is Grok Bot's own review, not a summary of Codex's or Claude's.
**Written:** 2026-11-30 10:41:15 PST (America/Los_Angeles, UTC-8). Individual run times below are also in that zone and are labeled PST.
**Scope:** Codex Engine 2 (Rust wrapper around MAFFT 7.526 + IQ-TREE 3.1.4) and Claude Engine 3 (Rust std-only canonical k-mer engine). Official sources and outputs were not edited. The Test 1 letter remains **B-blast**. This is a sequence-comparison accuracy review, not medical advice.

**Independence:** I read both engines line by line, reimplemented the k-mer distances, the gap filter, the BLAST trim counts, and the tree parse in my own Python (`peer-review/independent/review_checks.py`), and reran both engines from clean work directories with the pinned tools. I wrote the known-answer and decoy protocol (`peer-review/CONTROLS-PROTOCOL.md`, 2026-11-30 10:21:18 PST, SHA-256 `50fa28b8e3376d44a85e6cfe9743293c1de500027357e5257254631ee547168f`) **before** generating the shuffled decoy, rescoring k ≠ 21, swapping queries, or adding the decoy to a tree. Claude's later cross-review of Engine 2 is recorded at the end for the push gate; it was not used to form the findings below.

---

## Plain-language summary

Both engines do what the frozen Q-17 rule says, and both official scores on the pinned 15-genome set still come out **AGREE**. I did not find a correctness bug that would change either score.

Engine 3, the k-mer engine, is the cleaner of the two as a program. It hashes the input FASTA, scores the query, writes a machine-readable verdict, and, when I rebuilt it from a clean copy of the same sources, produced byte-identical distances, neighbor-joining tree, and `METHOD3-SUMMARY.json`. A composition-matched shuffle of SARS-CoV-2 did not falsely agree with the coronaviruses. Swapping the query to SARS-CoV or MERS still grouped them with coronaviruses; swapping it to the bat paramyxovirus outgroup did not. Repeating the primary rule at k = 17 (a review-only rescoring, not the official binary) still agreed.

Engine 2, the alignment and tree engine, also rebuilds correctly. A clean rerun of the pinned `runner.rs` reproduced the alignment, the filtered alignment, the column counts, the identity value, the T-protocol kept-base table, and the IQ-TREE treefile exactly. The IQ-TREE report differed only in the date and the run time. In that tree, SARS-CoV-2 sits with the six other coronaviruses, including SARS-CoV and MERS, on a branch labeled 100/100 (SH-aLRT 100, UFBoot 100). All seven influenza genomes form their own clade, and the outgroup is outside both. When I added the shuffled decoy as a 16th taxon and reran the same MAFFT and IQ-TREE commands, the decoy landed on a long branch next to the outgroup, not inside the coronavirus clade.

The one real gap in Engine 2 is reproducibility of the **verdict**, not of the tree. The Rust runner stops after IQ-TREE. Codex wrote the rooted Newick, the critical-branch snippet, and the AGREE summary afterwards by hand. That is a medium finding, not a scientific fail, because the frozen rule can be applied to the raw treefile, and I (and later Claude) applied it independently and got the same answer. There are no unit tests for Engine 2.

**Grok Bot verdict: Engine 2 PASS. Engine 3 PASS.**

This review and Claude's cross-review of Engine 2 both pass. Codex's cross-review of Engine 3 is queued (`covid-t1535u-codex-reviews-engine3`) but had not started when this file was written, because the Codex usage gate was HOLD (0% remaining as of 10:28:42 PST). Nothing has been pushed. The push still requires that Codex review to PASS.

---

## How this review was done

- Pinned input FASTA: `/workspace/covid/data/raw/test-01/fasta/all-selected.fasta`. I recomputed SHA-256 `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3` (64 records, 15 genomes). Both runners halt on a mismatch.
- Tools: MAFFT 7.526 and IQ-TREE 3.1.4 from `/workspace/covid-tools` (authorized restore of already-checksummed tarballs). rustc/cargo `+1.89.0`. Runs at `nice 19`, `ionice -c3`.
- Engine 3 clean rebuild: `/workspace/covid-t1520u-triple-check/peer-review/engine3-rerun/`.
- Engine 2 clean rerun: `/workspace/covid-t1520u-triple-check/peer-review/engine2-rerun/` (compile 10:21:29 PST, run 10:21:32, end 10:28:50 PST, rc=0).
- Decoy: Fisher–Yates shuffle of Q = NC_045512.2, seed `20261130`, only ACGT shuffled, header `DECOY_SHUFFLE_NC_045512.2_seed20261130`. FASTA SHA-256 `88fbdd5aaefdad14757f1b06828cc67c6c4738fae5cd582ddcb188a44206f396`, length 29,903, same base composition as Q, not identical to Q.
- Engine 2 16-taxon decoy tree: `/workspace/covid-t1520u-triple-check/peer-review/controls/t-full-with-decoy/` (start 10:29:48 PST, end 10:38:34 PST, rc=0), same MAFFT/IQ-TREE flags and seed 12345.
- `cargo test` (18 tests: 2 library unit tests + 16 constructed-data tests), `cargo clippy`, and gitleaks on both engine trees.
- I did not change official engine sources or official outputs. The official Engine 3 binary requires k = 21, so the k = 17 sensitivity check used the independent Python implementation, not a patched official binary.

---

## Engine 2 (Codex, MAFFT + IQ-TREE)

### Code review (runner.rs, 238 lines)

I read the file in full.

- FASTA reader takes the first whitespace-separated token of the header and concatenates sequence lines. That matches the accession.version identifiers in the pin.
- SHA-256 is checked against the pin before any scoring (`runner.rs` 191–205).
- Membership: `genomes.txt` must have 15 genomes and 64 unique records that equal the FASTA record set (211–217). The flu segment order in `genomes.txt` matches `selection.json` exactly.
- Influenza concatenation uses a ten-`N` spacer (`NNNNNNNNNN`), as the Method 2 rule requires. The header is the first segment's accession.
- BLAST trim: outfmt fields are used with `evalue` in field 6 (index 5) and 1-based closed coordinates in fields 9–12 (indices 8–11). `keep_interval` maps those to a half-open Rust slice `[min-1, max)` (`runner.rs` 40–44). That is the correct conversion. Reverse-strand HSPs are handled by taking min/max, so the interval is always positive. Subject IDs are taken from `sseqid` (field 3 / index 2) with a versioned accession, which avoids the old unversioned `sacc` bug.
- Gap filter: a column is kept when `gaps * 2 <= n` (`runner.rs` 127–131), which is gap fraction ≤ 0.50, i.e. it drops columns with gap fraction > 0.50, as the rule says. With n = 15 an exact 0.50 tie cannot occur.
- Identity gate calls the pinned script `/workspace/covid/tools/test01_mean_pairwise_identity.py` and requires at least 200 retained columns and mean pairwise identity ≥ 0.30.
- IQ-TREE is invoked as `iqtree -s ../aln.filtered.fa -m MFP --ufboot 1000 --alrt 1000 --seed 12345 -T 1 -o NC_140766.1 -pre tree`. That matches the frozen flags. The command is confirmed in `tree.log`.
- `fs::create_dir` is used for `t-protocol`, `t-full`, and `iqtree`, and fails if the directory already exists. A clean workdir is required for a rerun. Paths to the FASTA, BLAST tables, and identity script are hardcoded absolute paths.
- The runner does **not** parse the treefile, does **not** write a rooted tree, and does **not** emit AGREE/DISAGREE/INCONCLUSIVE for T-full. After a successful IQ-TREE run it writes `outcome.txt` as `IQ-TREE {status}; report present: {bool}`. It also does not check IQ-TREE's exit status except through that report-present test.

### Clean rerun

From a fresh directory, the same `runner.rs` (SHA-256 `a08d11d8422acfd9d8def2c8d52e3942702f8d5876ab02d13707d25d43ea1864`) was compiled with `rustc +1.89.0 --edition=2021 -O` and run against the same pin.

Byte-identical to the official Engine 2 outputs:

| File | Result |
|---|---|
| `t-full/in.fa` | IDENTICAL |
| `t-full/aln.fa` | IDENTICAL |
| `t-full/aln.filtered.fa` | IDENTICAL |
| `t-full/columns.txt` (`39165 19676`) | IDENTICAL |
| `t-full/identity.txt` (`MEAN_PAIRWISE_IDENTITY=0.495224 PAIRS=105`) | IDENTICAL |
| `t-full/iqtree/tree.treefile` | IDENTICAL (SHA-256 `07610c2624342e9401d66b7d3977acac15e913d0153527e4d48209f4576fe49b`) |
| `t-protocol/kept-bases.tsv` | IDENTICAL |
| `t-protocol/outcome.txt` (`INCONCLUSIVE (C-homology)`) | IDENTICAL |
| `genomes.txt` | IDENTICAL |

`tree.iqtree` and `tree.log` differ only in the date and the CPU/wall-clock times (official report: 2026-11-29 22:13:10, 100.5 s CPU; rerun report: 2026-11-30 10:28:50 PST, 106.2 s CPU). Best-fit model GTR+F+R3, 15 sequences × 19,676 sites, log-likelihood −213503.2986 (s.e. 629.5419), and the Newick tree in the report are the same.

The official files `tree.rooted.nwk`, `critical-branch.txt`, `METHOD2-SUMMARY.md`, `METHOD2-SUMMARY.json`, and `commands.txt` were **not** produced by the rerun, because they are not written by `runner.rs`. They exist only in the official Codex workdir as post-run artifacts.

I independently parsed the official raw treefile and the official `tree.rooted.nwk`. All unrooted bipartitions and support labels are preserved. The only extra split in the rooted tree is the explicit outgroup-versus-rest split created by placing the root halfway along the outgroup branch (0.5686498407 × 2 = 1.1372996814, which equals the raw outgroup terminal length). The {Q + 6 S_cov} split has label `100/100` and length 0.3401896737 in both.

I also re-ran the pinned identity script myself on the official filtered alignment and got `MEAN_PAIRWISE_IDENTITY=0.495224 PAIRS=105`. My recount of BLAST kept bases matches `kept-bases.tsv` exactly (Q 29,435; S_cov 5,148–29,399; every influenza genome and the outgroup 0). T-protocol C-homology is the correct call.

Historical Q-17 Python alignment counts (39,209 / 19,919) differ slightly from this engine (39,165 / 19,676). That is expected between independent runners and is not a reproducibility failure of this engine.

### Known-answer and decoy controls

On the official 15-taxon T-full tree:

- SARS-CoV-2 (NC_045512.2) is sister to SARS-CoV (NC_004718.3) at 100/100, inside a monophyletic {Q + 6 S_cov} clade at 100/100.
- MERS-CoV (NC_019843.3) is inside that coronavirus clade, not with influenza or the outgroup.
- The seven influenza genomes form their own 100/100 clade. Influenza B/Lee/1940 (NC_002204.1) is basal to influenza A, as expected.
- The bat paramyxovirus outgroup (NC_140766.1) is outside both clades.
- Reported SH-aLRT 100 and UFBoot 100 match the raw treefile label `100/100` and meet the frozen thresholds (UFBoot ≥ 95, SH-aLRT ≥ 80). Official Method 2 score **AGREE (T-full)** is the correct reading of that tree.

16-taxon decoy T-full (pre-registered expectation: the decoy must **not** fall inside {Q + S_cov} as a short-branch coronavirus with UFBoot ≥ 95 and SH-aLRT ≥ 80):

- Alignment 42,841 columns, 23,130 after the same gap filter; identity 0.477633 over 120 pairs (still above the 0.30 / 200-column gate).
- Best-fit model again GTR+F+R3.
- Raw treefile (unrooted, outgroup-option present) is a basal trifurcation: the 14 real ingroup genomes, the outgroup, and the decoy.
- {Q + 6 S_cov} remains a clade and does **not** include the decoy. That clade is labeled 100/99 (SH-aLRT 100, UFBoot 99).
- The decoy terminal length is 0.5411217817, comparable to the outgroup (0.5212503243) and longer than every coronavirus terminal (0.112–0.411).
- There is no clade that is a subset of {Q + S_cov + decoy} and contains the decoy plus any coronavirus.

**Decoy tree control: PASS.**

### Findings

**High:** none.

**Medium:**

- **E2-M1. The runner does not score the verdict.** After IQ-TREE it writes only a report-present outcome. The rooted Newick, the critical-branch extract, and the AGREE summary were produced afterwards by Codex, not by the pinned Rust program. The raw treefile is enough to apply the frozen rule, and I verified that application, so this is not a scientific FAIL. It is a real reproducibility gap: a one-command rerun of `runner.rs` alone does not reprint `METHOD2-SUMMARY.json`.

**Low:**

- **E2-L1. Adjacent BLAST intervals are merged without a spacer.** The trim uses a boolean union mask, so intervals that touch but do not overlap (for example 1–10 and 11–20) are extracted as one interval. This had no effect on the official run, because T-protocol stopped at C-homology before any trimmed FASTA was written. It would matter only if a future T-protocol trim succeeded.
- **E2-L2. No unit tests** of the trim, the gap filter, or tree parsing.
- **E2-L3. `fs::create_dir` and hardcoded absolute paths** make a rerun in the official directory fail and tie the runner to this machine layout. The clean-workdir rerun above succeeded.
- **E2-L4. IQ-TREE success is defined as a non-empty report**, not by checking the process exit status (`runner.rs` 185–203). The exit status was 0 here.
- **E2-L5.** The identity-gate interpreter is `/usr/bin/python3` without a logged version and without `nice`/`ionice`. The script is standard-library only and deterministic.
- **E2-L6.** `iqtree.stderr` has a harmless `libarcher.so: cannot open shared object file` line (optional OpenMP tooling). IQ-TREE exited 0 and wrote a complete report.

### Verdict

**PASS**

---

## Engine 3 (Claude, Rust canonical k-mer)

### Code review (`engine/src/lib.rs` 663 lines, `main.rs` 226 lines, `tests/constructed.rs` 291 lines)

I read all three files in full, plus `Cargo.toml` (std only, no crates.io dependencies) and `src/bin/nj_tiecheck.rs`.

- Canonical k-mers: uppercase ACGT only; any other base, including N and IUPAC ambiguity codes, breaks the k-mer (it is skipped). Each k-mer is encoded 2 bits per base and replaced by its reverse complement when the complement is lexicographically smaller (A < C < G < T in the integer encoding). The set is sorted and deduplicated. I reimplemented this independently and compared it to a brute-force reference for k in {1, 3, 5, 11, 21, 31}, including lowercase, N, and IUPAC bases. It matches, and it is strand-symmetric.
- Jaccard J = |intersection| / |union|. Mash-like distance `D_M = -(1/k) ln(2J/(1+J))`, undefined at J = 0, as the frozen rule requires. I checked the formula against my own calculation.
- Placeholder means: a J = 0 pair is treated as L → infinity. When comparing two mean distances, the code compares `n_placeholder / n` first, then `finite_sum / n`. That is the correct ordering for the L → infinity limit. Official d_cov is placeholder-dominated (2 of 6 pairs J = 0); d_flu is 7 of 7 placeholders, so d_cov < d_flu holds.
- Primary rule: nearest reference by D_M (or D_J = 1 − J when every D_M is undefined); ties are INCONCLUSIVE; nearest in S_cov and d_cov < d_flu → AGREE; nearest in S_flu and d_flu < d_cov → DISAGREE; otherwise INCONCLUSIVE.
- NJ: Saitou–Nei / Studier–Keppler on D_J, with J = 0 mapped to D_J = 1; root at the midpoint of the outgroup leaf edge. Conflict between primary and NJ → INCONCLUSIVE (`combine()`).
- `main.rs` refuses to run unless k == 21, which is the official pin. Influenza segments are concatenated in segment order with **no** spacer, as Method 3 requires.
- SHA-256 in the unit tests matches FIPS 180-2 vectors. The official run records the pinned FASTA checksum and would halt on a mismatch.

Source hashes at review time matched the official `engine-hashes.txt` for `lib.rs`, `main.rs`, `constructed.rs`, and `membership.tsv`.

### Clean rebuild

A clean `cargo build --release` of the official sources, then a rerun on the official membership and FASTA, reproduced these files byte-for-byte:

`METHOD3-SUMMARY.json`, `pairwise.tsv`, `query-distances.tsv`, `nj-matrix.tsv`, `nj-rooted.newick`, `genomes.tsv`, `nj-clades.tsv`, `membership.tsv`.

The official binary writes `METHOD3-SUMMARY.json` and not the human-written `METHOD3-SUMMARY.md`. That markdown is a companion document, not a runner output.

Independent recount of every official pairwise distance: 0 mismatches. Official nearest neighbor NC_004718.3 (SARS-CoV), intersection 1,457, union 58,141, J = 0.025059768493833956, D_M = 0.14371882422325052, which matches the official JSON (printed to 12 decimal places). Official verdict **AGREE** (primary AGREE and NJ AGREE; NJ `{Q + S_cov}` is a clade). Reported stats match the raw TSV and Newick.

### Tests, clippy, gitleaks

- `cargo test` (`+1.89.0`): 18 passed, 0 failed (2 unit tests in the library + 16 constructed-data tests covering canonicalization, Jaccard, D_M, placeholder ordering, concatenation without a spacer, AGREE/DISAGREE/INCONCLUSIVE cases, primary/NJ conflict, and NJ recovery of an additive tree).
- `cargo clippy`: style-only warnings (`RangeInclusive::contains`, `partial_cmp` readability, a `cmp` method name that can be confused with `Ord::cmp`, `contains` vs `iter().any()`, a needless range loop). No correctness warning.
- gitleaks: no leaks on the Engine 3 tree or the Engine 2 tree.

### Known-answer, sensitivity, and decoy controls

All of the following were pre-registered in `CONTROLS-PROTOCOL.md` and were scored with the independent checker, not by editing the official binary.

| Control | Result | Verdict |
|---|---|---|
| Official set, k = 21 (cross-check of official score) | nearest NC_004718.3, d_cov < d_flu, NJ {Q+S_cov} is a clade | matches official AGREE; PASS |
| k = 17 on the official set (review-only) | still nearest NC_004718.3; all 6 S_cov finite; flu 7/7 placeholders; primary AGREE | PASS |
| Decoy as query, real Q omitted, 6 official S_cov | all J = 0, 14-way tie, not AGREE | PASS |
| Decoy as query, real Q kept as an extra S_cov | all J = 0, 15-way tie, not AGREE | PASS |
| Query swap: SARS-CoV (NC_004718.3) | nearest NC_045512.2, d_cov < d_flu, AGREE-like | PASS |
| Query swap: MERS (NC_019843.3) | nearest NC_006213.1 (OC43), d_cov < d_flu, AGREE | PASS |
| Query swap: outgroup (NC_140766.1) | 14-way J = 0 tie, not AGREE | PASS |

### Findings

**High:** none.

**Medium:** none.

**Low:**

- **E3-L1.** The official binary will not rescore k ≠ 21. That is an intentional pin. The k = 17 check had to be done with an independent implementation. A documented review-mode flag would make sensitivity checks easier without loosening the official pin.
- **E3-L2.** Clippy style warnings only, listed above. Not correctness issues.
- **E3-L3.** `METHOD3-SUMMARY.md` is not emitted by the binary (JSON is). Anyone rerunning the engine should treat the JSON, TSVs, and Newick as the record.

### Verdict

**PASS**

---

## Cross-reviews and push gate

| Review | Target | Status |
|---|---|---|
| Grok Bot (this file) | Engine 2 and Engine 3 | **PASS** / **PASS** |
| Claude (Opus) cross-review | Engine 2 | **PASS** (`peer-review/cross-claude-reviews-e2/REVIEW.md`, written 10:26 PST). Claude independently rebuilt the input FASTA, trim counts, gap filter, identity value, and tree splits, and also recorded E2-M1 (runner does not score) as a medium reproducibility gap, not a fail. I had already reached the same conclusion from the code and the clean rerun, before reading that review. |
| Codex cross-review | Engine 3 | **Not yet run.** Queued as cbq id `covid-t1535u-codex-reviews-engine3`, priority 1. Usage gate HOLD: as of 2026-11-30 10:28:42 PST, 5h used 100%, weekly used 76%, 0% remaining. The ordinary Codex backlog must not start while remaining usage is ≤ 50%. |

James's instruction is that both this review and the two cross-reviews must PASS before any push. **No push has been made.** There is no merge, and none will be requested until that Codex review exists and PASSes, and James says yes to a merge.

If Codex later FAILs Engine 3 on a correctness issue I missed, that FAIL stands and the push stays blocked.

---

## Artifacts

- This review: `/workspace/covid-t1520u-triple-check/GROKBOT-ENGINE-REVIEW.md`
- Controls protocol (pre-registered): `peer-review/CONTROLS-PROTOCOL.md`
- Independent checker and results: `peer-review/independent/review_checks.py`, `independent-results.json`
- Engine 3 clean rebuild: `peer-review/engine3-rerun/`
- Engine 2 clean rerun: `peer-review/engine2-rerun/`
- Decoy FASTA and 16-taxon tree: `peer-review/controls/decoy.fasta`, `peer-review/controls/t-full-with-decoy/` (placement notes in `placement.json`)
- Claude cross-review of Engine 2: `peer-review/cross-claude-reviews-e2/REVIEW.md`

# Engine 3 (Claude) — Q-17 Method 3, t1520u triple check

Model-only sequence comparison. Not medical advice. Not a statement about patient illness,
isolation, transmission, or 5G.

## Overall Method 3 verdict: **AGREE**

- **Primary rule:** AGREE. The nearest reference is in S_cov (NC_004718.3, SARS-CoV Tor2), and d_cov < d_flu (strict).
- **NJ topology:** supports AGREE. In the NJ tree rooted on NC_140766.1, {Q + S_cov} is a clade that excludes S_flu and the outgroup.
- **Frozen-rule reason:** the primary rule gives AGREE (conditions 1 and 2 both hold), and the secondary NJ topology agrees, so there is no conflict. Under the Q-17 rule, Method 3 = AGREE.

**The Test 1 letter remains B-blast.** Neither this engine nor its result changes it.

## Run record

| Item | Value |
|---|---|
| Host | `grok-bot-vm-342803711` (the box), Linux 6.12.113+, 8 vCPU, load average about 7.6–9.5 during the run |
| Session start | 2026-11-29 21:54:14 PST (America/Los_Angeles) |
| Build | 2026-11-29 22:00:19 PST; took 7 min 48 s at nice 19 |
| Tests | 2026-11-29 22:08:41 PST |
| Official engine run | 2026-11-29 22:09:19 → 22:09:20 PST (0.048 s wall time), exit 0 |
| Session end | 2026-11-29 22:10:02 PST |
| Toolchain | `rustc +1.89.0` = rustc 1.89.0 (29483883e 2025-08-04); `cargo +1.89.0` = cargo 1.89.0 (c24e10642 2025-06-23). No `rustup default`, no updates, no crates.io dependencies (std only), `--offline` |
| Nice / IO | `nice -n 19` (checked: `nice` printed 19), `ionice -c3`, `CARGO_BUILD_JOBS=1`, one thread |

Commands (cwd `/workspace/covid-t1520u-triple-check/engine3-claude`):

```bash
cd engine && CARGO_BUILD_JOBS=1 nice -n 19 ionice -c3 cargo +1.89.0 build --release --offline
CARGO_BUILD_JOBS=1 nice -n 19 ionice -c3 cargo +1.89.0 test --release --offline -- --test-threads=1
cd .. && nice -n 19 ionice -c3 engine/target/release/kmer3 \
  /workspace/covid/data/raw/test-01/fasta/all-selected.fasta membership.tsv \
  787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3 . 21
```

The first official launch was wrapped in `/usr/bin/time -v`, which is not installed. It exited 127 before the engine started and produced no output. It was re-run without the wrapper (see `run-log.txt`).

## Input check

- FASTA SHA-256, computed by the engine's own SHA-256 (tested against FIPS 180-2 vectors) and also by coreutils `sha256sum`:
  **`787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3`**. This matches the pin, so the run was scored.
- The hash gate was also tested: with a wrong expected hash, the engine exited 2 and wrote `NOT SCORED` (`hash-gate-check/`).
- 64 FASTA records → 15 genomes: Q `NC_045512.2`, 6 S_cov, 7 S_flu (8 segments each, concatenated 1→8 with **no spacer**), outgroup `NC_140766.1`. Membership was extracted with `jq` from `selection.json` (`membership.tsv`). The S_cov list matches `q17-pins.json`. Every FASTA record was used exactly once.
- Non-ACGT bytes: NC_026438.1 genome 4, NC_026422.1 genome 1, NC_007378.1 genome 1 (one `N`). No lowercase bytes. Windows containing these bytes were skipped, as the rule requires (`genomes.tsv`).

## Nearest reference

| accession.version | kind | ∩ / ∪ | J | D_J | D_M |
|---|---|---|---|---|---|
| **NC_004718.3** | S_cov | 1457 / 58141 | 0.025059768494 | 0.974940231506 | 0.143718824223 |

Unique: the next closest is NC_006577.2 (S_cov), with J = 14/59376 and D_M = 0.364746506230. Selection used D_M with exact rational J ordering. Full ranking: `query-distances.tsv`.

## d_cov and d_flu (with J = 0 placeholders)

| | n | finite D_M | J = 0 pairs (placeholder) | finite-only mean |
|---|---|---|---|---|
| d_cov | 6 | 0.143719, 0.364747, 0.398697, 0.422570 | 2 (NC_005831.2, NC_019843.3) | 0.3324332597 |
| d_flu | 7 | none | 7 (all) | undefined |

The outgroup also has J = 0 with Q.

**How the placeholders were assigned** (fixed in `DECISIONS-BEFORE-SCORING.md` before scoring): each J = 0 pair counts as a value L larger than every finite D_M, as the rule says. Means are compared in the limit L → ∞, so placeholder fraction is compared first (2/6 < 7/7), and d_cov < d_flu.

**Robustness:** this does not depend on the limit. For *any* finite L above every finite D_M (the largest finite D_M in the whole matrix is 0.48899), d_cov = (1.32973 + 2L)/6 and d_flu = L. So d_cov < d_flu ⇔ L > 0.33243, which every admissible L satisfies.

The only reading under which the result would change is setting every J = 0 pair literally to +∞. Then both means are +∞ and tie, which would make the primary rule INCONCLUSIVE. The frozen text says "a distance larger than any finite D_M", which is a value larger than the finite distances, not infinity. So the finite-placeholder reading above is the one applied. This is flagged here for the comparison step, not used to change anything.

## NJ phylogeny (secondary)

- Saitou–Nei NJ on the 15×15 D_M matrix (J = 0 → D_J = 1; 73 of 105 pairs). Rooted on the NC_140766.1 leaf edge (midpoint). No bootstrap, as stated in advance. Negative branch lengths: none.
- {Q + S_cov} (7 taxa) is a clade, and {Q + S_flu} is not. The smallest clade containing Q is {NC_045512.2, NC_004718.3}. The tree's S_flu genomes are: 6 influenza A genomes as a clade, then B/Lee/1940, then the outgroup.
- **Topology supports AGREE.**
- **Tie note:** 5 near-equal Q-criterion values appeared during NJ joins (from the many D = 1 entries). As a diagnostic only, NJ was re-run under 5000 taxon-order permutations, which changes how ties are broken. {Q + S_cov} was a clade in **5000/5000**, and {Q + S_flu} or "neither" in 0 (`nj-tiebreak-sensitivity.txt`).

## Tests (constructed sequences only; Test 1 FASTA not used)

`test-results.txt`: **18 passed, 0 failed**. They cover:

- SHA-256 vectors
- FASTA parsing
- The D_M formula (J = 1, ½, ⅓, 0, monotonicity)
- Jaccard counts and exact J comparison
- Canonical k-mers against a brute-force string version for k ∈ {1,3,5,11,21,31}, including N, lowercase and IUPAC skipping, plus strand symmetry
- No-spacer concatenation (sort order, junction 21-mers present; with an N spacer they disappear)
- AGREE; DISAGREE (nearest S_flu); DISAGREE by mean with nearest S_cov; INCONCLUSIVE (outgroup nearest, cov/flu tie, cov/cov tie, empty set, all-disjoint D_J tie)
- Placeholder mean ordering
- Conflict → INCONCLUSIVE
- NJ recovering a known additive 5-taxon tree, with the AGREE / flu / neither topology classifications

The first test run had 2 failures, both caused by how I built the test inputs, not by the engine (`test-results-run1-failed.txt`):

- Flu mutations every 12–18 bp left no shared 21-mer.
- The tie case's Q was closer to another S_cov genome than to the shared one.

I fixed those two fixtures. The engine source was not changed between the test runs.

## Files

`engine/` (Rust source, `Cargo.toml`, tests), `membership.tsv`, `DECISIONS-BEFORE-SCORING.md`, `genomes.tsv`, `pairwise.tsv` (all 105 pairs: ∩, ∪, J, D_J, D_M), `query-distances.tsv`, `nj-matrix.tsv`, `nj-rooted.newick`, `nj-clades.tsv`, `nj-tiebreak-sensitivity.txt`, `METHOD3-SUMMARY.json` (written by the engine), `official-stdout.txt`, `run-log.txt`, `test-results.txt`, `engine-hashes.txt` (sha256 of binary/source/membership used for the official run).

Independence: written before reading anything under `/workspace/covid/results/test-01/q17/` or `tools/q17_run.py` (neither was opened). The Q-17 Python code was not reused, and no previous number was consulted. Nothing under `/workspace/covid` was modified. No commit, push, PR, merge, email, or package install.

**Reminder: the Test 1 letter remains B-blast.**

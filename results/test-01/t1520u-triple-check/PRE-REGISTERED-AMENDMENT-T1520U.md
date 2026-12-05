# t1520u amendment to the Q-17 Test 1 verification rule

**Written:** 2026-11-29 21:50:55  (America/Los_Angeles). Written **before** any new MAFFT alignment, IQ-TREE run, or k-mer distance calculation for the t1520u engines was started. Tool-restore smoke tests used only constructed sequences and the official IQ-TREE bundled `example.phy`; they did not open the Test 1 FASTA.

This file freezes the implementation and builder assignment for engines 2 and 3. It must not be edited to fit later numbers. The scientific decision / agreement rule is **unchanged**: it remains the frozen rule in `/workspace/covid/tests/PRE-REGISTERED-AGREEMENT-Q17.md` (committed 22 Nov 2026 as `9e7e716`, authorized James t1270s6510).

## Authority

James t1520u (29 Nov 2026, 9:43 PM PST): hold all results to triple checks; anything that needs a code engine is held to the same rule; if an engine needs to be built, or even if two engines are needed, use Codex and Claude.

Combined with earlier rules:

- Three independent engines (different codes or methods, not reruns) must agree (t1431u).
- Codex, Claude, and Grok Bot may each build at most one engine (t1432u).
- All new code we write is in Rust. Outside tools such as BLAST, MAFFT, and IQ-TREE stay as they are.
- No installs on rig1 or the laptop without OK.
- Research PRs only when there is progress (t1442u). No merges without James's yes. No email on Covid.

## Why the existing Q-17 run is not the t1520u triple check

Test 1 already has a pre-registered letter **B-blast** (21 Nov 2026, engine 1 = BLAST+, runner and decision by Grok Bot). A later Q-17 verification (22 Nov 2026, open PR https://github.com/redwing509/covid/pull/2) added a MAFFT+IQ-TREE tree and a Python k-mer distance method, under the frozen agreement rule, and reported verification PASS. That work does **not** satisfy t1432u / t1520u, because Grok Bot built and ran both added methods, and Method 3 was not in Rust. Those outputs stay as historical verification only. They are **not inputs** to the new engines. The Test 1 letter remains **B-blast**; neither Q-17 nor this amendment changes it.

## Builder assignment (one engine each)

| Engine | Method | Builder | Role |
|---|---|---|---|
| 1 | BLAST+ 2.17.0 under the Test 1 protocol (already run) | **Grok Bot** | Official Test 1 letter **B-blast** |
| 2 | MAFFT 7.526 + IQ-TREE 3.1.4 (Q-17 Method 2: T-protocol then T-full) | **Codex** | Builds its own runner (Rust, calling the pinned outside binaries) and runs it |
| 3 | Alignment-free canonical k=21 Jaccard / Mash-class distance and NJ phylogeny (Q-17 Method 3) | **Claude** | Builds a std-only Rust engine and runs it |

Grok Bot may restore already-authorized tools, write this amendment, launch the builders, and later compare the three reported results. Grok Bot must not write or run engines 2 or 3.

## Decision rule (unchanged)

Apply `/workspace/covid/tests/PRE-REGISTERED-AGREEMENT-Q17.md` as written:

- Pinned FASTA: `/workspace/covid/data/raw/test-01/fasta/all-selected.fasta` SHA-256 `787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3`. If the hash differs, stop and do not score.
- Membership: `results/test-01/selection.json` / `tests/q17-pins.json` (Q `NC_045512.2`; six S_cov; seven S_flu; outgroup `NC_140766.1`).
- Method 2 commands, column filter, 200-column / 30% identity gate, UFBoot ≥ 95, SH-aLRT ≥ 80, T-protocol then T-full, and AGREE / DISAGREE / INCONCLUSIVE definitions: unchanged.
- Method 3 k=21 canonical k-mers, no spacer on influenza concatenation, Jaccard and Mash-like distances, primary nearest-neighbor / mean-distance rule, secondary NJ topology, and conflict → INCONCLUSIVE: unchanged.
- The Test 1 letter stays **B-blast** in every case. Engines 2 and 3 report AGREE, DISAGREE, or INCONCLUSIVE relative to that letter. Results are reported as-is.

The Q-17 overall PASS/FAIL formula is still recorded, but t1520u also requires an explicit comparison of the three engine outcomes (BLAST letter, Method 2 verdict, Method 3 verdict). Disagreement is reported; it is not repaired by editing the rule.

## Implementation amendments only (not a change of the scientific rule)

1. **Tools prefix.** `/opt/covid-tools` is missing on the box after a refresh. The same official, already-authorized tarballs (t1227s6218) were restored, checksum-verified, to `/workspace/covid-tools` on the box (MAFFT 7.526, IQ-TREE 3.1.4). BLAST+ was not re-extracted (engine 1 already ran). Use `source /workspace/covid-tools/env.sh`. Mail still has `/opt/covid-tools` at the same versions; the t1520u runs are on the box. No new packages. No installs on rig1 or the laptop.
2. **Engine 2 runner language.** Codex writes a new Rust wrapper that invokes the pinned `mafft` and `iqtree` commands and the existing identity-gate script `/workspace/covid/tools/test01_mean_pairwise_identity.py` (Python standard library, already pinned). Codex must not reuse `/workspace/covid/tools/q17_run.py` as its engine, and must not read `/workspace/covid/results/test-01/q17/` before scoring.
3. **Engine 3 language.** Claude writes a new std-only Rust engine (`rustc` / `cargo` **+1.89.0**, already installed; do not run `rustup default` and do not add crates.io dependencies). Same frozen Method 3 mathematics. Claude must not reuse the Q-17 Python Method 3 code, and must not read `/workspace/covid/results/test-01/q17/` before scoring.
4. **Compute.** Box only, `nice 19`, `ionice -c3`, single-thread MAFFT (`--thread 1`) and IQ-TREE (`-T 1`), `CARGO_BUILD_JOBS=1`. Do not use the mail cancer-queue or Fan runner. Do not starve Wazuh, Falco, mdatp, Sentinel, Postfix, or Dovecot.
5. **Independence.** Codex builds at most engine 2. Claude builds at most engine 3. Neither builder should be given the other's output, or the historical Q-17 numbers, before it scores.
6. **Git / email.** Do not commit, push, open a PR, merge, or send email.

## Host and paths

- Work root: `/workspace/covid-t1520u-triple-check/`
- Engine 2 output: `/workspace/covid-t1520u-triple-check/engine2-codex/METHOD2-SUMMARY.md` (plus commands, hashes, trees, logs)
- Engine 3 output: `/workspace/covid-t1520u-triple-check/engine3-claude/METHOD3-SUMMARY.md` (plus commands, hashes, distance tables, NJ tree, logs)

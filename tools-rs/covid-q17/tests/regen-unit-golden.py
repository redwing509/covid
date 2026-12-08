#!/usr/bin/env python3
"""Writes tests/fixtures/unit/*.json from the ORIGINAL tools/q17_run.py functions on the inputs of
tests/test_q17.py (assess_tree trees; method3 small sequences; neighbor_joining matrices)."""
import json, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools"))
from q17_run import assess_tree, method3, neighbor_joining  # noqa: E402

out = HERE / "fixtures" / "unit"
out.mkdir(parents=True, exist_ok=True)
for name, nwk in json.loads((HERE / "unit-inputs.json").read_text())["trees"]:
    r = assess_tree(nwk, "Q", "O", ["F1", "F2"], ["C1", "C2"])
    (out / f"tree-{name}.json").write_text(json.dumps(r, indent=2, sort_keys=True) + "\n")

def g(a): return {"org": a, "segs": [{"segment": 1, "accession": a}], "concat_header": a}
cases = {
    "outgroup_nearest": {"Q": "ACGT" * 30, "O": "ACGT" * 29 + "ACGA", "C1": "TTTT" * 30, "C2": "TTTT" * 30,
                         "F1": "ACGT" * 10 + "GGGG" * 20, "F2": "ACGT" * 10 + "GGGG" * 20},
    "nj_neither": {"Q": "ACGT" * 40, "C1": "ACGT" * 39 + "AAAA", "C2": "TTTT" * 40, "F1": "ACGT" * 20 + "CCCC" * 20,
                   "F2": "GGGG" * 40, "O": "ATAT" * 40},
    # found by a seeded random search: primary AGREE, NJ "neither" DISAGREE, so the method is INCONCLUSIVE
    "conflict": {'C1': 'GAGTCATCCATCACTCGATGCTTCTCAGCGGATGATGGAGAGCGAAGTGTATCGTTTCACGCGGTCGAGTGTCCCGGTCCGGAGTGTGGGAGCGCGAGATCACGGCGGTAAAGCTCCAAA', 'C2': 'CAGTCATTCACCACTGCATGGTATTCATCGGATGGTGGCGAGCGATGAGTATCTTTTCACGCGGCGGAGTGTCCCGGTCAGGAGTGTGGGAGCCGAAAATCACTGATGTAAAGGGCCGAA', 'Q': 'GAGTCATCCATCACTCCATGCTTCTCAGCGGATGATGGAGAGCGAAGTGTATCGTTTCACGCGGTCGAGCGTCCCGGTCCGGAGTGTGGGAGCGCGACATCACGGCGGTAGAGCTCCAAA', 'F1': 'GAGTCTTCCAGCACACCATGCTTCTCAGCGGATGATGGAGCGCGAATTATATCGTTTCACGCGATCGAGGGCTCCGGTCTGGAGTGTGTGTGCGCGAGATCACGGAGCAAAAGCTCCAAA', 'F2': 'GGGTCATTCAGCACTCAATGCTTCGCAGCGGTTGATGTAGGGCGAAGTGTATCGTTTTGCGCGGTGGAGTGTCGCGGTCCGGTGTGTGGGAGCGCGAGTTCACGGCGGTAGAGCTCCAAC', 'O': 'GTGTCCTCCATGACTGCACGGTTCTCAGCGGGAGTTGGATACCGAAATGTACGGTTTCATCGGTTCAAGGGGACCGGTGAGCACTGTGGCGGCAGGCGACATAGGTGGAGAAGCTCCAAA'},
}
for name, seqs in cases.items():
    r = method3(g("Q"), [g("F1"), g("F2")], [g("C1"), g("C2")], g("O"), seqs)
    (out / f"method3-{name}.json").write_text(json.dumps({"input": seqs, "result": r}, indent=2, sort_keys=True) + "\n")
import random
rng = random.Random(5)
mats = []
for n in (2, 3, 5, 9, 17):
    names = [f"T{i}" for i in range(n)]
    m = [[0.0] * n for _ in range(n)]
    for i in range(n):
        for j in range(i + 1, n):
            m[i][j] = m[j][i] = rng.choice([rng.random(), 1.0, round(rng.random(), 2)])
    mats.append({"names": names, "matrix": m, "newick": neighbor_joining(names, m)})
(out / "nj.json").write_text(json.dumps(mats, indent=2) + "\n")
print("ok")

//! Rust versions of tests/test_q17.py, plus exact comparisons against outputs of the original Python
//! functions (tests/fixtures/unit, written by tests/regen-unit-golden.py).

use covid_q17::kmer::{canonical_kmers, jaccard, mash_distance, neighbor_joining, K};
use covid_q17::runner::{method3, sort_keys, validate_selection, Fail, G};
use covid_q17::tree::assess_tree;
use covid_test01::py::{dumps, parse_json, J};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn unit(name: &str) -> J {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/unit")
        .join(name);
    parse_json(&fs::read_to_string(p).unwrap()).unwrap()
}
fn sv(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn agreement_document_frozen() {
    let text = fs::read_to_string(repo().join("tests/PRE-REGISTERED-AGREEMENT-Q17.md")).unwrap();
    for want in [
        "Written:** Sun 22 Nov 2026, 4:46 PM PST",
        "before any new",
        "The letter remains B-blast regardless of these results.",
        "k = 21",
        "UFBoot ≥ 95",
    ] {
        assert!(text.contains(want), "{want}");
    }
    let pins =
        parse_json(&fs::read_to_string(repo().join("tests/q17-pins.json")).unwrap()).unwrap();
    assert_eq!(
        pins.get("written_before_mafft_iqtree_or_kmer"),
        Some(&J::Bool(true))
    );
    assert_eq!(
        pins.get("test1_letter_unchanged").and_then(J::as_str),
        Some("B-blast")
    );
    let sha = pins
        .get("fasta")
        .and_then(|f| f.get("sha256"))
        .and_then(J::as_str)
        .unwrap();
    assert_eq!(
        sha,
        "787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3"
    );
    let fasta = repo().join("data/raw/test-01/fasta/all-selected.fasta");
    if fasta.is_file() {
        assert_eq!(covid_q17::sha256::hex(&fs::read(fasta).unwrap()), sha);
    }
}

#[test]
fn kmers() {
    assert_eq!(canonical_kmers("ACGNTTA", 3).len(), 2);
    let a = canonical_kmers(&"ACGT".repeat(20), K);
    assert_eq!(jaccard(&a, &a.clone()), Some(1.0));
    assert_eq!(mash_distance(Some(1.0), 21).map(f64::abs), Some(0.0));
    assert_eq!(mash_distance(Some(0.0), 21), None);
    assert_eq!(mash_distance(None, 21), None);
    let j: f64 = 0.5;
    let want = -(1.0 / 21.0) * ((2.0 * j) / (1.0 + j)).ln();
    assert_eq!(mash_distance(Some(j), 21), Some(want));
    assert_eq!(jaccard(&Default::default(), &a), None);
}

#[test]
fn neighbor_joining_matches_python() {
    let nwk = neighbor_joining(
        &sv(&["A", "B", "C"]),
        &[
            vec![0.0, 0.1, 0.9],
            vec![0.1, 0.0, 0.9],
            vec![0.9, 0.9, 0.0],
        ],
    );
    assert!(nwk.contains('A') && nwk.contains('B') && nwk.contains('C') && nwk.ends_with(';'));
    for m in unit("nj.json").as_list().unwrap() {
        let names: Vec<String> = m
            .get("names")
            .unwrap()
            .as_list()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_string())
            .collect();
        let mat: Vec<Vec<f64>> = m
            .get("matrix")
            .unwrap()
            .as_list()
            .unwrap()
            .iter()
            .map(|r| {
                r.as_list()
                    .unwrap()
                    .iter()
                    .map(|x| match x {
                        J::Float(f) => *f,
                        J::Int(i) => *i as f64,
                        _ => panic!(),
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            neighbor_joining(&names, &mat),
            m.get("newick").unwrap().as_str().unwrap()
        );
    }
}

#[test]
fn tree_agreement_matches_python() {
    let inputs = parse_json(
        &fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/unit-inputs.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let want_v = [
        ("agree", "AGREE"),
        ("disagree", "DISAGREE"),
        ("low", "INCONCLUSIVE"),
        ("neither", "DISAGREE"),
        ("neither_low", "INCONCLUSIVE"),
        ("singleton_og", "AGREE"),
    ];
    for t in inputs.get("trees").unwrap().as_list().unwrap() {
        let l = t.as_list().unwrap();
        let (name, nwk) = (l[0].as_str().unwrap(), l[1].as_str().unwrap());
        let r = assess_tree(nwk, "Q", "O", &sv(&["F1", "F2"]), &sv(&["C1", "C2"])).unwrap();
        assert_eq!(
            dumps(&sort_keys(&r)) + "\n",
            fs::read_to_string(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("tests/fixtures/unit/tree-{name}.json"))
            )
            .unwrap(),
            "{name}"
        );
        let v = want_v.iter().find(|x| x.0 == name).unwrap().1;
        assert_eq!(r.get("verdict").and_then(J::as_str), Some(v), "{name}");
    }
}

fn g(a: &str) -> G {
    G {
        org: a.into(),
        segs: vec![a.into()],
        header: a.into(),
    }
}

#[test]
fn method3_matches_python() {
    for (name, primary, verdict) in [
        ("outgroup_nearest", "INCONCLUSIVE", None),
        ("nj_neither", "AGREE", None),
        ("conflict", "AGREE", Some("INCONCLUSIVE")),
    ] {
        let fx = unit(&format!("method3-{name}.json"));
        let seqs: HashMap<String, String> = match fx.get("input").unwrap() {
            J::Obj(kv) => kv
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
                .collect(),
            _ => panic!(),
        };
        let m = method3(
            &g("Q"),
            &[g("F1"), g("F2")],
            &[g("C1"), g("C2")],
            &g("O"),
            &seqs,
        )
        .unwrap();
        let mut obj = m.obj.clone();
        obj.push(("pairs".into(), m.pairs.clone()));
        let got = dumps(&sort_keys(&J::Obj(obj)));
        let want = dumps(fx.get("result").unwrap());
        assert_eq!(got, want, "{name}");
        let r = fx.get("result").unwrap();
        assert_eq!(r.get("primary").and_then(J::as_str), Some(primary));
        if let Some(v) = verdict {
            assert_eq!(r.get("verdict").and_then(J::as_str), Some(v));
            assert!(r
                .get("reason")
                .and_then(J::as_str)
                .unwrap()
                .contains("conflicts with NJ topology"));
        }
    }
}

#[test]
fn committed_selection_matches_pins() {
    let pins =
        parse_json(&fs::read_to_string(repo().join("tests/q17-pins.json")).unwrap()).unwrap();
    let sel =
        parse_json(&fs::read_to_string(repo().join("results/test-01/selection.json")).unwrap())
            .unwrap();
    validate_selection(&sel, &pins).unwrap();
    let bad = match sel {
        J::Obj(mut kv) => {
            for (k, v) in kv.iter_mut() {
                if k == "query" {
                    *v = J::Str("NC_999999.1".into());
                }
            }
            J::Obj(kv)
        }
        _ => panic!(),
    };
    assert!(matches!(
        validate_selection(&bad, &pins),
        Err(Fail::Exit(_))
    ));
}

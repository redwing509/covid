//! `assess_tree()` of tools/q17_run.py (Method 2 monophyly rule on IQ-TREE bipartitions).

use covid_test01::core::{
    parse_newick_bipartitions, parse_support_label, R, SHALRT_MIN, UFBOOT_MIN,
};
use covid_test01::py::J;
use std::collections::BTreeSet;

type Set = BTreeSet<String>;

fn set<'a>(it: impl IntoIterator<Item = &'a String>) -> Set {
    it.into_iter().cloned().collect()
}

fn f(x: Option<f64>) -> J {
    x.map(J::Float).unwrap_or(J::Null)
}

fn supported(sh: Option<f64>, uf: Option<f64>) -> bool {
    matches!((sh, uf), (Some(s), Some(u)) if u >= UFBOOT_MIN && s >= SHALRT_MIN)
}

pub fn put(o: &mut Vec<(String, J)>, k: &str, v: J) {
    match o.iter_mut().find(|(a, _)| a == k) {
        Some(slot) => slot.1 = v,
        None => o.push((k.to_string(), v)),
    }
}

fn py_list_repr_sorted(s: &Set) -> String {
    covid_test01::py::list_repr(&s.iter().collect::<Vec<_>>())
}

pub fn assess_tree(
    newick: &str,
    query: &str,
    outgroup: &str,
    flu: &[String],
    cov: &[String],
) -> R<J> {
    let (lv, parts) = parse_newick_bipartitions(newick)?;
    let leaves: Set = lv.into_iter().collect();
    let parts: Vec<(Set, String)> = parts
        .into_iter()
        .map(|(c, l)| (c.into_iter().collect(), l))
        .collect();
    let mut expected: Set = set(flu);
    expected.extend(cov.iter().cloned());
    expected.insert(query.to_string());
    expected.insert(outgroup.to_string());
    let mut rep: Vec<(String, J)> = vec![
        (
            "leaves".into(),
            J::List(leaves.iter().cloned().map(J::Str).collect()),
        ),
        ("expected_ok".into(), J::Bool(leaves == expected)),
        ("outgroup_split".into(), J::Bool(false)),
        ("has_q_cov".into(), J::Bool(false)),
        ("has_q_flu".into(), J::Bool(false)),
        ("q_cov_sh".into(), J::Null),
        ("q_cov_uf".into(), J::Null),
        ("q_cov_label".into(), J::Null),
        ("q_flu_sh".into(), J::Null),
        ("q_flu_uf".into(), J::Null),
        ("q_flu_label".into(), J::Null),
        ("verdict".into(), J::Str("INCONCLUSIVE".into())),
        ("reason".into(), J::Str(String::new())),
    ];
    if leaves != expected {
        let missing: Set = expected.difference(&leaves).cloned().collect();
        let extra: Set = leaves.difference(&expected).cloned().collect();
        put(
            &mut rep,
            "reason",
            J::Str(format!(
                "leaf set mismatch missing={} extra={}",
                py_list_repr_sorted(&missing),
                py_list_repr_sorted(&extra)
            )),
        );
        return Ok(J::Obj(rep));
    }
    let other = |c: &Set| -> Set { leaves.difference(c).cloned().collect() };
    let og1: Set = [outgroup.to_string()].into_iter().collect();
    let mut og_split = false;
    for (clade, label) in &parts {
        if *clade == og1 || other(clade) == og1 {
            og_split = true;
            put(&mut rep, "outgroup_label", J::Str(label.clone()));
            break;
        }
    }
    let find = |a: &Set, b: &Set| -> (Option<f64>, Option<f64>, Option<String>) {
        let u: Set = a.union(b).cloned().collect();
        if u != leaves {
            return (None, None, None);
        }
        for (clade, label) in &parts {
            if clade == a || other(clade) == *a {
                let (sh, uf) = parse_support_label(label);
                return (sh, uf, Some(label.clone()));
            }
        }
        (None, None, None)
    };
    let q = query.to_string();
    let mut q_cov: Set = set(cov);
    q_cov.insert(q.clone());
    let mut q_flu: Set = set(flu);
    q_flu.insert(q.clone());
    let mut flu_og: Set = set(flu);
    flu_og.insert(outgroup.to_string());
    let mut cov_og: Set = set(cov);
    cov_og.insert(outgroup.to_string());
    let (sh_b, uf_b, lab_b) = find(&q_cov, &flu_og);
    let (sh_a, uf_a, lab_a) = find(&q_flu, &cov_og);
    let has_b = lab_b.is_some();
    let has_a = lab_a.is_some();
    put(&mut rep, "has_q_cov", J::Bool(has_b));
    put(&mut rep, "has_q_flu", J::Bool(has_a));
    put(&mut rep, "q_cov_sh", f(sh_b));
    put(&mut rep, "q_cov_uf", f(uf_b));
    put(
        &mut rep,
        "q_cov_label",
        lab_b.clone().map(J::Str).unwrap_or(J::Null),
    );
    put(&mut rep, "q_flu_sh", f(sh_a));
    put(&mut rep, "q_flu_uf", f(uf_a));
    put(
        &mut rep,
        "q_flu_label",
        lab_a.clone().map(J::Str).unwrap_or(J::Null),
    );
    if !og_split && (has_b || has_a) {
        og_split = true;
        put(
            &mut rep,
            "outgroup_label",
            J::Str("inferred-from-monophyly-split".into()),
        );
    }
    // (qside, label, sh, uf) for splits with Q on one side and the outgroup on the other.
    let q_vs_og = |require_support: bool| -> Vec<Set> {
        let mut found = Vec::new();
        for (clade, label) in &parts {
            let (sh, uf) = parse_support_label(label);
            if require_support && !supported(sh, uf) {
                continue;
            }
            let oth = other(clade);
            if clade.contains(query) && oth.contains(outgroup) {
                found.push(clade.clone());
            } else if oth.contains(query) && clade.contains(outgroup) {
                found.push(oth);
            }
        }
        found
    };
    if !og_split && !q_vs_og(true).is_empty() {
        og_split = true;
        put(
            &mut rep,
            "outgroup_label",
            J::Str("inferred-from-supported-mixed-split".into()),
        );
    }
    put(&mut rep, "outgroup_split", J::Bool(og_split));
    let verdict = |rep: &mut Vec<(String, J)>, v: &str, r: &str| {
        put(rep, "reason", J::Str(r.into()));
        put(rep, "verdict", J::Str(v.into()));
    };
    if !og_split {
        verdict(
            &mut rep,
            "INCONCLUSIVE",
            "outgroup does not form a single split from all other taxa",
        );
        return Ok(J::Obj(rep));
    }
    if has_b && supported(sh_b, uf_b) {
        verdict(
            &mut rep,
            "AGREE",
            "Q groups with S_cov to the exclusion of S_flu with support at threshold",
        );
        return Ok(J::Obj(rep));
    }
    if has_a && supported(sh_a, uf_a) {
        verdict(
            &mut rep,
            "DISAGREE",
            "Q groups with S_flu to the exclusion of S_cov with support at threshold",
        );
        return Ok(J::Obj(rep));
    }
    if !has_b && !has_a {
        let mixed = q_vs_og(true)
            .into_iter()
            .any(|qs| qs != q_cov && qs != q_flu);
        if mixed {
            verdict(
                &mut rep,
                "DISAGREE",
                "supported topology places Q outside both {Q+S_cov} and {Q+S_flu}",
            );
        } else {
            verdict(
                &mut rep,
                "INCONCLUSIVE",
                "neither {Q+S_cov} nor {Q+S_flu} is a split, and no supported mixed placement is present",
            );
        }
        return Ok(J::Obj(rep));
    }
    verdict(
        &mut rep,
        "INCONCLUSIVE",
        "required monophyly split missing or support below threshold",
    );
    Ok(J::Obj(rep))
}

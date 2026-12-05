use kmer3::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::process::exit;

fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
fn jnum(x: Option<f64>) -> String {
    match x {
        Some(v) if v.is_finite() => format!("{:.12}", v),
        _ => "null".into(),
    }
}
fn fnum(x: Option<f64>) -> String {
    match x {
        Some(v) => format!("{:.10}", v),
        None => "undefined".into(),
    }
}
fn f12(x: Option<f64>) -> String {
    match x {
        Some(v) if v.is_finite() => format!("{:.12}", v),
        _ => "undefined".into(),
    }
}
fn f12_finite(v: f64) -> String {
    if v.is_finite() {
        format!("{:.12}", v)
    } else {
        "undefined".into()
    }
}

fn die(msg: &str) -> ! {
    eprintln!("ERROR: {}", msg);
    exit(1)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 6 {
        die("usage: kmer3 FASTA MEMBERSHIP.tsv EXPECTED_SHA256 OUT_DIR K");
    }
    let (fasta, memb, expected, out, k) = (&a[1], &a[2], &a[3], &a[4], a[5].parse::<usize>().unwrap_or(0));
    if k != 21 {
        die("frozen rule requires k = 21");
    }
    let bytes = fs::read(fasta).unwrap_or_else(|e| die(&format!("read fasta: {}", e)));
    let sha = sha256_hex(&bytes);
    println!("fasta_sha256\t{}", sha);
    if !official_fasta_pin_ok(&sha, expected) {
        let why = if sha != expected.to_lowercase() {
            format!("FASTA SHA-256 {} differs from pinned {}; run stopped, not scored", sha, expected)
        } else {
            format!(
                "FASTA SHA-256 {} differs from the frozen official pin {}; run stopped, not scored",
                sha, OFFICIAL_FASTA_SHA256
            )
        };
        let j = format!(
            "{{\n  \"method3_verdict\": \"NOT SCORED\",\n  \"method3_primary\": null,\n  \"method3_nj\": null,\n  \"method3_reason\": {},\n  \"fasta_sha256\": {},\n  \"nearest\": null,\n  \"d_cov\": null,\n  \"d_flu\": null,\n  \"test1_letter_unchanged\": \"B-blast\"\n}}\n",
            jstr(&why),
            jstr(&sha)
        );
        fs::write(format!("{}/METHOD3-SUMMARY.json", out), j).ok();
        eprintln!("SHA-256 MISMATCH: stop, not scored");
        exit(2);
    }

    // ---- records and membership
    let recs = parse_fasta(&bytes).unwrap_or_else(|e| die(&e));
    let mut by_id: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (id, s) in &recs {
        if by_id.insert(id.clone(), s.clone()).is_some() {
            die(&format!("duplicate FASTA id {}", id));
        }
    }
    let mtext = fs::read_to_string(memb).unwrap_or_else(|e| die(&format!("read membership: {}", e)));
    // Fail closed if accession-to-role or accession-to-segment mapping is not the frozen official table.
    let rows = load_official_membership(&mtext).unwrap_or_else(|e| die(&e));
    // genome_id -> (kind, [(segment, accession)]) keeping first-seen order
    let mut order: Vec<String> = vec![];
    let mut gm: BTreeMap<String, (Kind, Vec<(u32, String)>)> = BTreeMap::new();
    for r in &rows {
        let e = gm.entry(r.genome_id.clone()).or_insert_with(|| {
            order.push(r.genome_id.clone());
            (r.kind, vec![])
        });
        if e.0 != r.kind {
            die("inconsistent kind");
        }
        e.1.push((r.segment, r.accession.clone()));
    }
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut genomes = vec![];
    for gid in &order {
        let (kind, segs) = &gm[gid];
        let mut parts = vec![];
        if *kind == Kind::Flu {
            let mut nums: Vec<u32> = segs.iter().map(|s| s.0).collect();
            nums.sort();
            if nums != (1..=8).collect::<Vec<u32>>() {
                die(&format!("{}: influenza genome does not have segments 1..8 exactly", gid));
            }
        } else if segs.len() != 1 {
            die(&format!("{}: non-influenza genome must be one record", gid));
        }
        for (n, acc) in segs {
            let s = by_id.get(acc).unwrap_or_else(|| die(&format!("{} not in FASTA", acc)));
            if !used.insert(acc.clone()) {
                die(&format!("{} used twice", acc));
            }
            parts.push((*n, s.clone()));
        }
        genomes.push(Genome { id: gid.clone(), kind: *kind, seq: concat_segments(parts), n_segments: segs.len() });
    }
    if used.len() != by_id.len() {
        die(&format!("{} FASTA records but {} used by membership", by_id.len(), used.len()));
    }
    let count = |k: Kind| genomes.iter().filter(|g| g.kind == k).count();
    if (count(Kind::Q), count(Kind::Cov), count(Kind::Flu), count(Kind::Out)) != (1, 6, 7, 1) {
        die("membership counts are not 1/6/7/1");
    }
    println!("records\t{}\tgenomes\t{}", recs.len(), genomes.len());

    // ---- analysis
    let an = analyze(genomes, k);
    let g = &an.genomes;
    let n = g.len();
    let names: Vec<String> = g.iter().map(|x| x.id.clone()).collect();

    // genomes.tsv
    let mut s = String::from("genome\tkind\tn_segments\tlength\tnon_ACGT_bytes\tlowercase_bytes\tN_bytes\tvalid_21mer_windows\tdistinct_canonical_21mers\n");
    for (i, x) in g.iter().enumerate() {
        let non = x.seq.iter().filter(|b| encode_base(**b).is_none()).count();
        let low = x.seq.iter().filter(|b| b.is_ascii_lowercase()).count();
        let nn = x.seq.iter().filter(|b| **b == b'N').count();
        let mut win = 0usize;
        let mut run = 0usize;
        for b in &x.seq {
            if encode_base(*b).is_some() { run += 1; if run >= k { win += 1; } } else { run = 0; }
        }
        writeln!(s, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", x.id, x.kind.label(), x.n_segments, x.seq.len(), non, low, nn, win, an.set_sizes[i]).unwrap();
    }
    fs::write(format!("{}/genomes.tsv", out), &s).unwrap();

    // pairwise.tsv
    let mut s = String::from("a\tkind_a\tb\tkind_b\tsize_a\tsize_b\tintersection\tunion\tJ\tD_J\tD_M\n");
    for i in 0..n {
        for j in (i + 1)..n {
            let p = an.pairs[i][j];
            writeln!(s, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", g[i].id, g[i].kind.label(), g[j].id, g[j].kind.label(), an.set_sizes[i], an.set_sizes[j], p.inter, p.union, f12(p.j()), f12(p.dj()), f12(p.dm(k))).unwrap();
        }
    }
    fs::write(format!("{}/pairwise.tsv", out), &s).unwrap();

    // query-distances.tsv (sorted nearest first by exact J)
    let mut qr: Vec<usize> = an.refs.clone();
    qr.sort_by(|&x, &y| an.pairs[an.q][y].cmp_j(&an.pairs[an.q][x]));
    let mut s = String::from("rank\treference\tkind\tintersection\tunion\tJ\tD_J\tD_M\n");
    for (r, &i) in qr.iter().enumerate() {
        let p = an.pairs[an.q][i];
        writeln!(s, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", r + 1, g[i].id, g[i].kind.label(), p.inter, p.union, f12(p.j()), f12(p.dj()), f12(p.dm(k))).unwrap();
    }
    fs::write(format!("{}/query-distances.tsv", out), &s).unwrap();

    // nj-matrix.tsv
    let mut s = format!("genome\t{}\n", names.join("\t"));
    for i in 0..n {
        let row: Vec<String> = an.nj_matrix[i].iter().map(|v| f12_finite(*v)).collect();
        writeln!(s, "{}\t{}", names[i], row.join("\t")).unwrap();
    }
    fs::write(format!("{}/nj-matrix.tsv", out), &s).unwrap();

    let out_idx = g.iter().position(|x| x.kind == Kind::Out).unwrap();
    let mut nj_summary = String::new();
    if let (Some(t), Some(nj)) = (&an.tree, &an.nj) {
        fs::write(format!("{}/nj-rooted.newick", out), format!("{}\n", t.newick_rooted(out_idx, &names))).unwrap();
        let mut s = String::from("clade_size\tmembers(kind)\n");
        for c in t.clades_rooted_on(out_idx) {
            let mem: Vec<String> = (0..n).filter(|i| c & (1 << i) != 0).map(|i| format!("{}({})", names[i], g[i].kind.label())).collect();
            writeln!(s, "{}\t{}", c.count_ones(), mem.join(",")).unwrap();
        }
        writeln!(s, "#q_ties_in_NJ_selection\t{}", t.q_ties).unwrap();
        fs::write(format!("{}/nj-clades.tsv", out), &s).unwrap();
        let sq: Vec<String> = (0..n).filter(|i| nj.smallest_q_clade & (1 << i) != 0).map(|i| names[i].clone()).collect();
        nj_summary = sq.join(",");
    }

    // ---- summary JSON
    let p = &an.primary;
    let nearest_json = if p.nearest.len() == 1 {
        let i = an.refs[p.nearest[0]];
        let pr = an.pairs[an.q][i];
        format!(
            "{{\"accession\": {}, \"kind\": {}, \"intersection\": {}, \"union\": {}, \"J\": {}, \"D_J\": {}, \"D_M\": {}, \"selected_by\": {}}}",
            jstr(&g[i].id), jstr(g[i].kind.label()), pr.inter, pr.union, jnum(pr.j()), jnum(pr.dj()), jnum(pr.dm(k)), jstr(p.nearest_by)
        )
    } else if p.nearest.is_empty() {
        "null".into()
    } else {
        let t: Vec<String> = p.nearest.iter().map(|&r| jstr(&g[an.refs[r]].id)).collect();
        format!("{{\"tie\": [{}]}}", t.join(", "))
    };
    let mean_detail = |m: &MeanDist| {
        format!(
            "{{\"n\": {}, \"n_J0_placeholder\": {}, \"mean_D_M\": {}, \"finite_only_mean_D_M\": {}, \"placeholder_rule\": \"J=0 pair counts as L > any finite D_M, L -> infinity\"}}",
            m.n, m.n_placeholder, jnum(m.value()), jnum(m.finite_only_mean())
        )
    };
    let dval = |m: &MeanDist| match mean_group_summary(m) {
        MeanGroupSummary::Finite(v) => jnum(Some(v)),
        MeanGroupSummary::UndefinedNoEligiblePairs => jstr("undefined (no eligible pairs)"),
        MeanGroupSummary::PlaceholderDominated { n_placeholder, n, finite_only_mean } => {
            jstr(&format!("placeholder-dominated ({} of {} pairs J=0; finite-only mean {})", n_placeholder, n, fnum(finite_only_mean)))
        }
    };
    let (njv, njr, qc, qf) = match &an.nj {
        Some(x) => (jstr(x.verdict.label()), jstr(&x.reason), x.q_cov_is_clade.to_string(), x.q_flu_is_clade.to_string()),
        None => ("null".into(), "null".into(), "null".into(), "null".into()),
    };
    let j = format!(
        "{{\n  \"method3_verdict\": {},\n  \"method3_primary\": {},\n  \"method3_nj\": {},\n  \"method3_reason\": {},\n  \"fasta_sha256\": {},\n  \"nearest\": {},\n  \"d_cov\": {},\n  \"d_flu\": {},\n  \"test1_letter_unchanged\": \"B-blast\",\n  \"primary_reason\": {},\n  \"primary_ambiguous_case\": {},\n  \"nj_reason\": {},\n  \"nj_q_plus_s_cov_is_clade\": {},\n  \"nj_q_plus_s_flu_is_clade\": {},\n  \"nj_smallest_clade_containing_q\": {},\n  \"nj_q_ties\": {},\n  \"d_cov_detail\": {},\n  \"d_flu_detail\": {},\n  \"k\": {},\n  \"engine\": \"engine3-claude kmer3 (Rust std-only, rustc +1.89.0)\"\n}}\n",
        jstr(an.verdict.label()), jstr(p.verdict.label()), njv, jstr(&an.reason), jstr(&sha), nearest_json,
        dval(&p.d_cov), dval(&p.d_flu), jstr(&p.reason), p.ambiguous_case, njr, qc, qf, jstr(&nj_summary),
        an.tree.as_ref().map(|t| t.q_ties).unwrap_or(0), mean_detail(&p.d_cov), mean_detail(&p.d_flu), k
    );
    fs::write(format!("{}/METHOD3-SUMMARY.json", out), &j).unwrap();
    print!("{}", j);
}

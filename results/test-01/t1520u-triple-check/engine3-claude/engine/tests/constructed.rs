//! Tests on tiny constructed sequences only (never the Test 1 FASTA).
use kmer3::*;
use std::cmp::Ordering;
use std::collections::BTreeSet;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn seq(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| b"ACGT"[(self.next() % 4) as usize]).collect()
    }
}
/// Substitute a different base at every `every`-th position starting at `offset`.
fn mutate(s: &[u8], every: usize, offset: usize) -> Vec<u8> {
    let mut v = s.to_vec();
    let mut i = offset;
    while i < v.len() {
        v[i] = match v[i] { b'A' => b'C', b'C' => b'G', b'G' => b'T', _ => b'A' };
        i += every;
    }
    v
}
fn brute_canonical(s: &str, k: usize) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    if s.len() < k { return set; }
    for i in 0..=(s.len() - k) {
        let w = &s[i..i + k];
        if w.bytes().all(|b| b"ACGT".contains(&b)) {
            let rc = revcomp_str(w);
            set.insert(if rc.as_str() < w { rc } else { w.to_string() });
        }
    }
    set
}
fn g(id: &str, kind: Kind, seq: Vec<u8>) -> Genome {
    Genome { id: id.into(), kind, seq, n_segments: 1 }
}
const K: usize = 21;

// ---------------------------------------------------------------- distance formula
#[test]
fn mash_distance_formula() {
    assert_eq!(mash_distance(1.0, 21), Some(0.0));
    assert_eq!(mash_distance(0.0, 21), None);
    let want_half = -(1.0f64 / 21.0) * (2.0f64 / 3.0).ln(); // J = 1/2 -> 2J/(1+J) = 2/3
    assert!((mash_distance(0.5, 21).unwrap() - want_half).abs() < 1e-15);
    assert!((want_half - 0.019307862290865).abs() < 1e-12);
    // J = 1/3 -> 2J/(1+J) = 1/2 -> ln2 / 21
    assert!((mash_distance(1.0 / 3.0, 21).unwrap() - std::f64::consts::LN_2 / 21.0).abs() < 1e-15);
    // strictly decreasing in J
    let mut prev = f64::INFINITY;
    for i in 1..=100 { let d = mash_distance(i as f64 / 100.0, 21).unwrap(); assert!(d < prev); prev = d; }
}

#[test]
fn jaccard_counts_and_exact_compare() {
    assert_eq!(inter_union(&[1, 2, 3, 5], &[2, 3, 4]), (2, 5));
    assert_eq!(inter_union(&[], &[]), (0, 0));
    assert_eq!(inter_union(&[7], &[]), (0, 1));
    let p = Pair { inter: 1, union: 3, either_empty: false };
    let q = Pair { inter: 2, union: 6, either_empty: false };
    assert_eq!(p.cmp_j(&q), Ordering::Equal);
    assert_eq!(Pair { inter: 2, union: 5, either_empty: false }.cmp_j(&p), Ordering::Greater);
    assert!((p.dj().unwrap() - 2.0 / 3.0).abs() < 1e-15);
    let one_empty = Pair::new(0, 7, 0, 7);
    assert!(one_empty.either_empty);
    assert_eq!(one_empty.j(), None);
    assert_eq!(one_empty.dj(), None);
    assert_eq!(one_empty.dm(21), None);
    let both_empty = Pair::new(0, 0, 0, 0);
    assert_eq!(both_empty.j(), None);
    assert_eq!(both_empty.dj(), None);
}

// ---------------------------------------------------------------- canonical k-mers
#[test]
fn canonical_matches_bruteforce_and_is_strand_symmetric() {
    let mut r = Lcg(42);
    for &k in &[1usize, 3, 5, 11, 21, 31] {
        for t in 0..20 {
            let mut s = r.seq(200 + t);
            if t % 3 == 0 { s[50] = b'N'; s[51] = b'a'; s[120] = b'R'; }
            let st = String::from_utf8(s.clone()).unwrap();
            let fast: BTreeSet<String> = canonical_kmers(&s, k).into_iter().map(|c| decode_kmer(c, k)).collect();
            assert_eq!(fast, brute_canonical(&st, k), "k={} t={}", k, t);
            if t % 3 != 0 {
                let rc = revcomp_str(&st);
                assert_eq!(canonical_kmers(&s, k), canonical_kmers(rc.as_bytes(), k));
            }
        }
    }
}

#[test]
fn canonical_small_examples() {
    // AAC / GTT are reverse complements: canonical is AAC
    assert_eq!(canonical_kmers(b"GTT", 3), canonical_kmers(b"AAC", 3));
    assert_eq!(decode_kmer(canonical_kmers(b"GTT", 3)[0], 3), "AAC");
    // N, lowercase and IUPAC break windows
    let v: Vec<String> = canonical_kmers(b"ACGNACG", 3).into_iter().map(|c| decode_kmer(c, 3)).collect();
    assert_eq!(v, vec!["ACG".to_string()]); // ACG appears twice, CGN/GNA/NAC skipped; ACG rc = CGT
    assert!(canonical_kmers(b"acgtacgtacgtacgtacgtacgt", 21).is_empty());
    assert!(canonical_kmers(b"ACGTACGTACGTACGTACGT", 21).is_empty()); // 20 < k
    assert_eq!(canonical_kmers(b"ACGTACGTACGTACGTACGTA", 21).len(), 1);
    assert!(canonical_kmers(&vec![b'N'; 500], 21).is_empty());
}

// ---------------------------------------------------------------- concatenation
#[test]
fn concatenation_sorted_no_spacer() {
    let segs = vec![(3u32, b"GGG".to_vec()), (1, b"AAAA".to_vec()), (2, b"CC".to_vec())];
    assert_eq!(concat_segments(segs), b"AAAACCGGG".to_vec());
    // junction k-mers exist with no spacer and vanish with an N spacer
    let mut r = Lcg(7);
    let s1 = r.seq(30);
    let s2 = r.seq(30);
    let cat = concat_segments(vec![(2, s2.clone()), (1, s1.clone())]);
    assert_eq!(cat.len(), 60);
    let junction = [&s1[20..], &s2[..11]].concat(); // 21-mer spanning the boundary
    let jc = canonical_kmers(&junction, 21)[0];
    assert!(canonical_kmers(&cat, 21).binary_search(&jc).is_ok());
    let spaced = [s1.clone(), vec![b'N'; 10], s2.clone()].concat();
    assert!(canonical_kmers(&spaced, 21).binary_search(&jc).is_err());
    // windows: 60-21+1 = 40 with no spacer; 2*(30-21+1) = 20 with spacer
    assert!(canonical_kmers(&cat, 21).len() <= 40 && canonical_kmers(&cat, 21).len() > 30);
}

// ---------------------------------------------------------------- decision cases
fn base_world(seed: u64) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut r = Lcg(seed);
    (r.seq(3000), r.seq(3000), r.seq(3000)) // cov base, flu base, outgroup base
}
fn world(q: Vec<u8>, cov: Vec<Vec<u8>>, flu: Vec<Vec<u8>>, out: Vec<u8>) -> Vec<Genome> {
    let mut v = vec![g("Q", Kind::Q, q)];
    for (i, s) in cov.into_iter().enumerate() { v.push(g(&format!("C{}", i), Kind::Cov, s)); }
    for (i, s) in flu.into_iter().enumerate() { v.push(g(&format!("F{}", i), Kind::Flu, s)); }
    v.push(g("OUT", Kind::Out, out));
    v
}
fn covs(c: &[u8]) -> Vec<Vec<u8>> { (0..6).map(|i| mutate(c, 40 + 7 * i, i)).collect() }
fn flus(f: &[u8]) -> Vec<Vec<u8>> { (0..7).map(|i| mutate(f, 40 + 7 * i, i)).collect() }

#[test]
fn case_agree() {
    let (c, f, o) = base_world(1);
    let a = analyze(world(mutate(&c, 45, 3), covs(&c), flus(&f), o), K);
    assert_eq!(a.primary.verdict, Verdict::Agree, "{}", a.primary.reason);
    assert_eq!(a.genomes[a.refs[a.primary.nearest[0]]].kind, Kind::Cov);
    assert_eq!(a.primary.d_flu.n_placeholder, 7); // random flu shares no 21-mer
    assert_eq!(a.nj.as_ref().unwrap().verdict, Verdict::Agree);
    assert_eq!(a.verdict, Verdict::Agree, "{}", a.reason);
}

#[test]
fn case_disagree_nearest_flu() {
    let (c, f, o) = base_world(2);
    let a = analyze(world(mutate(&f, 45, 3), covs(&c), flus(&f), o), K);
    assert_eq!(a.primary.verdict, Verdict::Disagree, "{}", a.primary.reason);
    assert_eq!(a.genomes[a.refs[a.primary.nearest[0]]].kind, Kind::Flu);
    assert_eq!(a.nj.as_ref().unwrap().verdict, Verdict::Disagree);
    assert!(a.nj.as_ref().unwrap().q_flu_is_clade);
    assert_eq!(a.verdict, Verdict::Disagree);
}

#[test]
fn case_disagree_by_mean_although_nearest_is_cov() {
    // One cov genome is close to Q; the other five share nothing (J=0 placeholders).
    // All seven flu genomes share some k-mers with Q, so d_flu < d_cov.
    let (c, f, o) = base_world(3);
    let mut r = Lcg(99);
    let q = [c.clone(), f.clone()].concat();
    let mut cov = vec![c.clone()];
    for _ in 0..5 { cov.push(r.seq(3000)); }
    let flu: Vec<Vec<u8>> = (0..7).map(|i| mutate(&f, 60 + i, i)).collect();
    let a = analyze(world(q, cov, flu, o), K);
    assert_eq!(a.genomes[a.refs[a.primary.nearest[0]]].kind, Kind::Cov);
    assert_eq!(a.primary.d_cov.n_placeholder, 5);
    assert_eq!(a.primary.d_flu.n_placeholder, 0);
    assert_eq!(a.primary.verdict, Verdict::Disagree, "{}", a.primary.reason);
}

#[test]
fn case_inconclusive_nearest_outgroup() {
    let (c, f, o) = base_world(4);
    let a = analyze(world(mutate(&o, 45, 3), covs(&c), flus(&f), o), K);
    assert_eq!(a.genomes[a.refs[a.primary.nearest[0]]].kind, Kind::Out);
    assert_eq!(a.primary.verdict, Verdict::Inconclusive, "{}", a.primary.reason);
    assert_eq!(a.verdict, Verdict::Inconclusive);
}

#[test]
fn case_inconclusive_tie_cov_vs_flu() {
    let (c, f, o) = base_world(5);
    let mut cv = covs(&c);
    let mut fl = flus(&f);
    let shared = mutate(&c, 33, 1);
    cv[0] = shared.clone();
    fl[0] = shared; // an S_flu genome identical to an S_cov genome
    let q = mutate(&cv[0], 200, 5); // Q derived from the shared genome
    let a = analyze(world(q, cv, fl, o), K);
    assert_eq!(a.primary.nearest.len(), 2, "{}", a.primary.reason);
    assert_eq!(a.primary.verdict, Verdict::Inconclusive);
    assert_eq!(a.verdict, Verdict::Inconclusive);
}

#[test]
fn case_inconclusive_tie_within_cov() {
    let (c, f, o) = base_world(6);
    let mut cv = covs(&c);
    cv[1] = cv[0].clone();
    let a = analyze(world(cv[0].clone(), cv, flus(&f), o), K);
    assert_eq!(a.primary.nearest.len(), 2);
    assert_eq!(a.primary.verdict, Verdict::Inconclusive);
}

#[test]
fn case_inconclusive_empty_set() {
    let (c, f, o) = base_world(7);
    let a = analyze(world(vec![b'N'; 3000], covs(&c), flus(&f), o.clone()), K);
    assert_eq!(a.primary.verdict, Verdict::Inconclusive);
    assert_eq!(a.verdict, Verdict::Inconclusive);
    let mut fl = flus(&f);
    fl[2] = b"ACGTACGT".to_vec(); // shorter than k
    let a = analyze(world(mutate(&c, 45, 3), covs(&c), fl, o), K);
    assert_eq!(a.verdict, Verdict::Inconclusive, "{}", a.reason);
}

#[test]
fn case_all_disjoint_uses_dj_and_ties() {
    let (c, f, o) = base_world(8);
    let mut r = Lcg(1234);
    let a = analyze(world(r.seq(3000), covs(&c), flus(&f), o), K);
    assert_eq!(a.primary.nearest_by, "D_J");
    assert_eq!(a.primary.nearest.len(), 14);
    assert_eq!(a.primary.verdict, Verdict::Inconclusive);
}

#[test]
fn placeholder_mean_ordering() {
    let m = |n, p, s| MeanDist { n, n_placeholder: p, finite_sum: s };
    assert_eq!(m(6, 0, 6.0).cmp(&m(7, 1, 0.1)), Ordering::Less); // any placeholder is farther
    assert_eq!(m(6, 1, 0.0).cmp(&m(7, 1, 0.0)), Ordering::Greater); // 1/6 > 1/7
    assert_eq!(m(6, 6, 0.0).cmp(&m(7, 7, 0.0)), Ordering::Equal); // all far: tie
    assert_eq!(m(6, 0, 0.6).cmp(&m(7, 0, 1.4)), Ordering::Less); // 0.1 < 0.2
}

#[test]
fn conflict_is_inconclusive() {
    let md = MeanDist { n: 1, n_placeholder: 0, finite_sum: 0.0 };
    let p = |v| Primary { verdict: v, reason: "x".into(), nearest: vec![0], nearest_by: "D_M", d_cov: md.clone(), d_flu: md.clone(), ambiguous_case: false };
    let nj = |v| NjResult { verdict: v, reason: "y".into(), q_cov_is_clade: false, q_flu_is_clade: false, smallest_q_clade: 0 };
    assert_eq!(combine(false, &p(Verdict::Agree), Some(&nj(Verdict::Disagree))).0, Verdict::Inconclusive);
    assert!(combine(false, &p(Verdict::Agree), Some(&nj(Verdict::Disagree))).1.contains("conflict"));
    assert_eq!(combine(false, &p(Verdict::Disagree), Some(&nj(Verdict::Agree))).0, Verdict::Inconclusive);
    assert_eq!(combine(false, &p(Verdict::Agree), Some(&nj(Verdict::Agree))).0, Verdict::Agree);
    assert_eq!(combine(false, &p(Verdict::Disagree), Some(&nj(Verdict::Disagree))).0, Verdict::Disagree);
    assert_eq!(combine(false, &p(Verdict::Inconclusive), Some(&nj(Verdict::Agree))).0, Verdict::Inconclusive);
    assert_eq!(combine(true, &p(Verdict::Agree), Some(&nj(Verdict::Agree))).0, Verdict::Inconclusive);
}

// ---------------------------------------------------------------- NJ
#[test]
fn nj_recovers_additive_tree() {
    // Classic 5-taxon additive example (a,b | c | d,e); true lengths a=2 b=3 c=4 d=2 e=1.
    let d = vec![
        vec![0.0, 5.0, 9.0, 9.0, 8.0],
        vec![5.0, 0.0, 10.0, 10.0, 9.0],
        vec![9.0, 10.0, 0.0, 8.0, 7.0],
        vec![9.0, 10.0, 8.0, 0.0, 3.0],
        vec![8.0, 9.0, 7.0, 3.0, 0.0],
    ];
    let t = neighbor_joining(&d);
    let leaf_len = |i: usize| t.edges.iter().find(|e| e.1 == i || e.0 == i).unwrap().2;
    for (i, want) in [2.0, 3.0, 4.0, 2.0, 1.0].iter().enumerate() {
        assert!((leaf_len(i) - want).abs() < 1e-9, "leaf {} len {}", i, leaf_len(i));
    }
    let clades = t.clades_rooted_on(2); // root on c
    assert!(clades.contains(&0b00011)); // {a,b}
    assert!(clades.contains(&0b11000)); // {d,e}
    // NJ topology classification with c as outgroup, a=Q, b=cov, d,e=flu
    let kinds = [Kind::Q, Kind::Cov, Kind::Out, Kind::Flu, Kind::Flu];
    let r = nj_topology(&t, &kinds);
    assert!(r.q_cov_is_clade);
    assert_eq!(r.verdict, Verdict::Agree);
    let kinds2 = [Kind::Q, Kind::Flu, Kind::Out, Kind::Cov, Kind::Cov];
    assert_eq!(nj_topology(&t, &kinds2).verdict, Verdict::Disagree);
    assert!(nj_topology(&t, &kinds2).q_flu_is_clade);
    // Q with neither: a=Q, b=cov, d=cov, e=flu  -> {Q,b,d} not a clade, {Q,e} not a clade
    let kinds3 = [Kind::Q, Kind::Cov, Kind::Out, Kind::Cov, Kind::Flu];
    let r3 = nj_topology(&t, &kinds3);
    assert!(!r3.q_cov_is_clade && !r3.q_flu_is_clade);
    assert_eq!(r3.verdict, Verdict::Disagree);
    let names: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|s| s.to_string()).collect();
    let nw = t.newick_rooted(2, &names);
    assert!(nw.starts_with("(c:") && nw.ends_with(");"));
}


fn official_rows() -> Vec<MembershipRow> {
    OFFICIAL_MEMBERSHIP
        .iter()
        .map(|&(genome_id, kind, segment, accession)| MembershipRow {
            genome_id: genome_id.into(),
            kind,
            segment,
            accession: accession.into(),
        })
        .collect()
}

#[test]
fn official_membership_accepts_pinned_table() {
    let rows = official_rows();
    verify_official_membership(&rows).unwrap();
    let path = format!("{}/../membership.tsv", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).expect("membership.tsv");
    let parsed = load_official_membership(&text).expect("official membership.tsv must pass");
    assert_eq!(parsed.len(), 64);
    assert_eq!(parsed, rows);
}

#[test]
fn official_membership_rejects_query_outgroup_role_swap() {
    let mut rows = official_rows();
    let q = rows.iter_mut().find(|r| r.accession == "NC_045512.2").unwrap();
    q.kind = Kind::Out;
    let o = rows.iter_mut().find(|r| r.accession == "NC_140766.1").unwrap();
    o.kind = Kind::Q;
    let err = verify_official_membership(&rows).expect_err("role swap must fail closed");
    assert!(
        err.contains("accession-to-role/segment mapping") && err.contains("NC_045512.2"),
        "{}",
        err
    );
    assert_ne!(err.contains("AGREE"), true);
}

#[test]
fn official_membership_rejects_influenza_segment_accession_swap() {
    let mut rows = official_rows();
    let i1 = rows
        .iter()
        .position(|r| r.genome_id == "NC_026438.1" && r.segment == 1)
        .unwrap();
    let i2 = rows
        .iter()
        .position(|r| r.genome_id == "NC_026438.1" && r.segment == 2)
        .unwrap();
    assert_eq!(rows[i1].accession, "NC_026438.1");
    assert_eq!(rows[i2].accession, "NC_026435.1");
    let a1 = rows[i1].accession.clone();
    let a2 = rows[i2].accession.clone();
    rows[i1].accession = a2;
    rows[i2].accession = a1;
    let err = verify_official_membership(&rows).expect_err("segment accession swap must fail closed");
    assert!(
        err.contains("accession-to-role/segment mapping")
            && err.contains("NC_026438.1")
            && err.contains("NC_026435.1"),
        "{}",
        err
    );
}

fn run_cli(fasta: &str, membership: &str, expected: &str, out: &std::path::Path) -> std::process::Output {
    std::fs::create_dir_all(out).unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_kmer3"))
        .args([fasta, membership, expected, out.to_str().unwrap(), "21"])
        .output()
        .expect("run kmer3")
}

fn assert_cli_rejects_swap(label: &str, swapped_tsv: &str) {
    let fasta = "/workspace/covid/data/raw/test-01/fasta/all-selected.fasta";
    let hash = "787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3";
    assert!(std::path::Path::new(fasta).exists(), "official FASTA missing");
    let root = std::env::temp_dir().join(format!("kmer3-{}-{}-{}", label, std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();
    let memb = root.join("membership.tsv");
    let out = root.join("out");
    std::fs::write(&memb, swapped_tsv).unwrap();
    let output = run_cli(fasta, memb.to_str().unwrap(), hash, &out);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_ne!(output.status.code(), Some(0), "swap must fail closed ({label}): stdout={stdout} stderr={stderr}");
    assert!(stderr.contains("ERROR:"), "stderr={stderr}");
    assert!(
        stderr.contains("accession-to-role/segment mapping") || stderr.contains("frozen official membership"),
        "stderr={stderr}"
    );
    assert!(!stdout.contains("AGREE") && !stderr.contains("\"method3_verdict\": \"AGREE\""));
    let summary = out.join("METHOD3-SUMMARY.json");
    if summary.exists() {
        let s = std::fs::read_to_string(&summary).unwrap();
        assert!(!s.contains("\"method3_verdict\": \"AGREE\""), "{s}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_rejects_query_outgroup_role_swap() {
    let path = format!("{}/../membership.tsv", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    let swapped = text
        .replace("NC_045512.2\tQ\t0\tNC_045512.2", "NC_045512.2\toutgroup\t0\tNC_045512.2")
        .replace("NC_140766.1\toutgroup\t0\tNC_140766.1", "NC_140766.1\tQ\t0\tNC_140766.1");
    assert_ne!(swapped, text);
    assert_cli_rejects_swap("role-swap", &swapped);
}

#[test]
fn cli_rejects_influenza_segment_accession_swap() {
    let path = format!("{}/../membership.tsv", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap();
    let swapped = text
        .replace("NC_026438.1\tS_flu\t1\tNC_026438.1", "NC_026438.1\tS_flu\t1\tNC_026435.1")
        .replace("NC_026438.1\tS_flu\t2\tNC_026435.1", "NC_026438.1\tS_flu\t2\tNC_026438.1");
    assert_ne!(swapped, text);
    assert_cli_rejects_swap("seg-swap", &swapped);
}

#[test]
fn empty_set_pair_is_undefined_not_j0() {
    let (c, f, o) = base_world(7);
    // all-N query, nonempty references
    let a = analyze(world(vec![b'N'; 3000], covs(&c), flus(&f), o.clone()), K);
    assert_eq!(a.verdict, Verdict::Inconclusive);
    assert_eq!(a.set_sizes[a.q], 0);
    for &i in &a.refs {
        let p = a.pairs[a.q][i];
        assert!(p.either_empty);
        assert_eq!(p.j(), None, "empty-set J must be undefined, not 0");
        assert_eq!(p.dj(), None, "empty-set D_J must be undefined, not 1");
        assert_eq!(p.dm(K), None);
        assert!(
            a.nj_matrix[a.q][i].is_nan(),
            "NJ must not substitute D_J=1 for an empty-set pair, got {}",
            a.nj_matrix[a.q][i]
        );
    }
    // Do not count empty-set pairs as zero-overlap mean placeholders.
    assert_eq!(a.primary.d_cov.n_placeholder, 0);
    assert_eq!(a.primary.d_flu.n_placeholder, 0);
    assert_eq!(a.primary.d_cov.n, 0);
    assert_eq!(a.primary.d_flu.n, 0);

    // One empty influenza reference, nonempty query and remaining references.
    let mut fl = flus(&f);
    fl[2] = b"ACGTACGT".to_vec(); // shorter than k
    let a = analyze(world(mutate(&c, 45, 3), covs(&c), fl, o), K);
    assert_eq!(a.verdict, Verdict::Inconclusive, "{}", a.reason);
    let empty_idx = a.genomes.iter().position(|g| g.id == "F2").unwrap();
    assert_eq!(a.set_sizes[empty_idx], 0);
    let p = a.pairs[a.q][empty_idx];
    assert!(p.either_empty);
    assert_eq!(p.j(), None);
    assert_eq!(p.dj(), None);
    assert!(a.nj_matrix[a.q][empty_idx].is_nan());
    // The empty flu genome is omitted from the flu mean; it is not a J=0 placeholder.
    assert_eq!(a.primary.d_flu.n, 6);
    // Nonempty disjoint pairs (query vs other flu) may still be J=0 placeholders.
    assert!(a.primary.d_flu.n_placeholder <= 6);
    // Nonempty cov refs are unaffected as defined pairs.
    assert_eq!(a.primary.d_cov.n, 6);
}


#[test]
fn official_fasta_pin_rejects_replacement_digest() {
    assert!(official_fasta_pin_ok(OFFICIAL_FASTA_SHA256, OFFICIAL_FASTA_SHA256));
    assert!(official_fasta_pin_ok(&OFFICIAL_FASTA_SHA256.to_uppercase(), OFFICIAL_FASTA_SHA256));
    let other = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert!(!official_fasta_pin_ok(other, other));
    assert!(!official_fasta_pin_ok(OFFICIAL_FASTA_SHA256, other));
    assert!(!official_fasta_pin_ok(other, OFFICIAL_FASTA_SHA256));
}

#[test]
fn mean_group_summary_marks_zero_eligible_pairs_undefined() {
    let empty = MeanDist { n: 0, n_placeholder: 0, finite_sum: 0.0 };
    assert!(matches!(mean_group_summary(&empty), MeanGroupSummary::UndefinedNoEligiblePairs));
    let placeholders = MeanDist { n: 6, n_placeholder: 2, finite_sum: 1.0 };
    match mean_group_summary(&placeholders) {
        MeanGroupSummary::PlaceholderDominated { n_placeholder, n, .. } => {
            assert_eq!((n_placeholder, n), (2, 6));
        }
        other => panic!("expected placeholder-dominated, got {:?}", other),
    }
    let finite = MeanDist { n: 6, n_placeholder: 0, finite_sum: 1.2 };
    match mean_group_summary(&finite) {
        MeanGroupSummary::Finite(v) => assert!((v - 0.2).abs() < 1e-15),
        other => panic!("expected finite, got {:?}", other),
    }
}

#[test]
fn cli_rejects_replacement_fasta_digest() {
    let fasta = "/workspace/covid/data/raw/test-01/fasta/all-selected.fasta";
    let memb = format!("{}/../membership.tsv", env!("CARGO_MANIFEST_DIR"));
    assert!(std::path::Path::new(fasta).exists(), "official FASTA missing");
    let root = std::env::temp_dir().join(format!(
        "kmer3-rephash-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let mut bytes = std::fs::read(fasta).unwrap();
    bytes.push(b'\n');
    let alt = root.join("all-selected-plus-newline.fasta");
    std::fs::write(&alt, &bytes).unwrap();
    let digest = sha256_hex(&bytes);
    assert_ne!(digest, OFFICIAL_FASTA_SHA256);
    let out = root.join("out");
    let output = run_cli(alt.to_str().unwrap(), &memb, &digest, &out);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "stdout={stdout} stderr={stderr}");
    assert!(stderr.contains("SHA-256 MISMATCH") || stderr.contains("not scored"), "stderr={stderr}");
    assert!(!stdout.contains("\"method3_verdict\": \"AGREE\""));
    let summary = out.join("METHOD3-SUMMARY.json");
    assert!(summary.exists());
    let s = std::fs::read_to_string(&summary).unwrap();
    assert!(s.contains("\"method3_verdict\": \"NOT SCORED\""), "{s}");
    assert!(!s.contains("\"method3_verdict\": \"AGREE\""));
    assert!(s.contains("frozen official pin") || s.contains("differs from the frozen official"), "{s}");
    let _ = std::fs::remove_dir_all(&root);
}

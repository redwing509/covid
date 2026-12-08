//! Diagnostic only: NJ topology under taxon-order permutations (changes tie-breaking).
use kmer3::*;
use std::fs;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = fs::read_to_string(&a[1]).unwrap(); // nj-matrix.tsv
    let gt = fs::read_to_string(&a[2]).unwrap(); // genomes.tsv
    let n_perm: usize = a[3].parse().unwrap();
    let kinds_of: std::collections::BTreeMap<String, Kind> = gt.lines().skip(1)
        .map(|l| { let f: Vec<&str> = l.split('\t').collect(); (f[0].to_string(), Kind::parse(f[1]).unwrap()) }).collect();
    let mut lines = m.lines();
    let names: Vec<String> = lines.next().unwrap().split('\t').skip(1).map(|s| s.to_string()).collect();
    let d: Vec<Vec<f64>> = lines.map(|l| l.split('\t').skip(1).map(|x| x.parse().unwrap()).collect()).collect();
    let n = names.len();
    let mut st = 0x9e3779b97f4a7c15u64;
    let (mut agree, mut flu, mut neither, mut with_ties) = (0, 0, 0, 0);
    for p in 0..n_perm {
        let mut perm: Vec<usize> = (0..n).collect();
        if p > 0 {
            for i in (1..n).rev() {
                st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let j = ((st >> 33) as usize) % (i + 1);
                perm.swap(i, j);
            }
        }
        let dp: Vec<Vec<f64>> = perm.iter().map(|&i| perm.iter().map(|&j| d[i][j]).collect()).collect();
        let kinds: Vec<Kind> = perm.iter().map(|&i| kinds_of[&names[i]]).collect();
        let t = neighbor_joining(&dp);
        if t.q_ties > 0 { with_ties += 1; }
        let r = nj_topology(&t, &kinds);
        if r.q_cov_is_clade { agree += 1 } else if r.q_flu_is_clade { flu += 1 } else { neither += 1 }
    }
    println!("permutations\t{}\nq_plus_s_cov_clade\t{}\nq_plus_s_flu_clade\t{}\nneither\t{}\nruns_with_Q_ties\t{}", n_perm, agree, flu, neither, with_ties);
}

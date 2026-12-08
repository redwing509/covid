//! Method 3 building blocks of tools/q17_run.py: canonical k-mers, Jaccard, Mash distance, neighbor joining.

/// k-mer length fixed by the pre-registered rule.
pub const K: usize = 21;

fn code(c: char) -> Option<u64> {
    match c {
        'A' => Some(0),
        'C' => Some(1),
        'G' => Some(2),
        'T' => Some(3),
        _ => None,
    }
}

/// `canonical_kmers(seq, k)`: windows of `seq.upper()` with only A/C/G/T, each as min(window, revcomp).
/// A k-mer is stored as its 2-bit code (A<C<G<T), whose numeric order equals the string order Python
/// compares, so the set has the same size and the same intersections as the Python set of strings.
pub fn canonical_kmers(seq: &str, k: usize) -> std::collections::HashSet<u64> {
    assert!((1..=32).contains(&k), "k must be 1..=32");
    let up: Vec<char> = seq.to_uppercase().chars().collect();
    let mask = if k == 32 {
        u64::MAX
    } else {
        (1u64 << (2 * k)) - 1
    };
    let shift = 2 * (k as u32 - 1);
    let mut out = std::collections::HashSet::new();
    let (mut fwd, mut rc, mut run) = (0u64, 0u64, 0usize);
    for &c in &up {
        match code(c) {
            Some(x) => {
                fwd = ((fwd << 2) | x) & mask;
                rc = (rc >> 2) | ((3 - x) << shift);
                run += 1;
                if run >= k {
                    out.insert(fwd.min(rc));
                }
            }
            None => run = 0,
        }
    }
    out
}

/// `jaccard(a, b)`: None when either set is empty.
pub fn jaccard(
    a: &std::collections::HashSet<u64>,
    b: &std::collections::HashSet<u64>,
) -> Option<f64> {
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let (s, l) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let inter = s.iter().filter(|x| l.contains(x)).count();
    let union = a.len() + b.len() - inter;
    if union == 0 {
        return None;
    }
    Some(inter as f64 / union as f64)
}

/// `mash_distance(j, k)`: None means the Python string "undefined" (J is None or 0).
pub fn mash_distance(j: Option<f64>, k: usize) -> Option<f64> {
    match j {
        None => None,
        Some(0.0) => None,
        Some(j) => Some(-(1.0 / k as f64) * ((2.0 * j) / (1.0 + j)).ln()),
    }
}

/// CPython >= 3.12 builtin `sum()` over floats: Neumaier compensated summation.
pub fn py_sum(v: impl IntoIterator<Item = f64>) -> f64 {
    let (mut f, mut c) = (0.0f64, 0.0f64);
    for x in v {
        let t = f + x;
        if f.abs() >= x.abs() {
            c += (f - t) + x;
        } else {
            c += (x - t) + f;
        }
        f = t;
    }
    if c != 0.0 && c.is_finite() {
        f += c;
    }
    f
}

/// `neighbor_joining(names, matrix)`: same pair choice (first minimum Q in list order), same branch
/// arithmetic, same `nodeN` names and `{:.8f}` lengths, so the Newick string is identical.
pub fn neighbor_joining(names: &[String], matrix: &[Vec<f64>]) -> String {
    let n0 = names.len();
    let cap = 2 * n0.max(1);
    let mut d = vec![vec![0.0f64; cap]; cap];
    for i in 0..n0 {
        for j in 0..n0 {
            d[i][j] = if i == j { 0.0 } else { matrix[i][j] };
        }
    }
    let mut newick: Vec<String> = names.to_vec();
    let mut nodes: Vec<usize> = (0..n0).collect();
    while nodes.len() > 2 {
        let n = nodes.len();
        let r: Vec<f64> = nodes
            .iter()
            .map(|&a| py_sum(nodes.iter().filter(|&&b| b != a).map(|&b| d[a][b])))
            .collect();
        let mut best: Option<(f64, usize, usize)> = None;
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (nodes[i], nodes[j]);
                let q = (n - 2) as f64 * d[a][b] - r[i] - r[j];
                if best.is_none_or(|(bq, _, _)| q < bq) {
                    best = Some((q, i, j));
                }
            }
        }
        let (_, i, j) = best.unwrap();
        let (a, b) = (nodes[i], nodes[j]);
        let delta = d[a][b];
        let da = 0.5 * delta + (r[i] - r[j]) / (2 * (n - 2)) as f64;
        let db = delta - da;
        let u = newick.len();
        newick.push(format!("({}:{da:.8},{}:{db:.8})", newick[a], newick[b]));
        if u >= d.len() {
            for row in d.iter_mut() {
                row.resize(u + 1, 0.0);
            }
            d.resize(u + 1, vec![0.0; u + 1]);
        }
        for &c in &nodes {
            if c == a || c == b {
                continue;
            }
            let v = 0.5 * (d[a][c] + d[b][c] - delta);
            d[u][c] = v;
            d[c][u] = v;
        }
        d[u][u] = 0.0;
        nodes.retain(|&c| c != a && c != b);
        nodes.push(u);
    }
    if nodes.len() < 2 {
        // Python: `a, b = nodes` raises ValueError for fewer than two names.
        panic!(
            "ValueError: not enough values to unpack (expected 2, got {})",
            nodes.len()
        );
    }
    let (a, b) = (nodes[0], nodes[1]);
    let h = d[a][b] / 2.0;
    format!("({}:{h:.8},{}:{h:.8});", newick[a], newick[b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_matches_python_examples() {
        let km = canonical_kmers("ACGNTTA", 3);
        let s = |t: &str| t.chars().fold(0u64, |acc, c| (acc << 2) | code(c).unwrap());
        assert_eq!(km, [s("ACG"), s("TAA")].into_iter().collect());
        let a = canonical_kmers(&"ACGT".repeat(20), 21);
        assert_eq!(jaccard(&a, &a.clone()), Some(1.0));
        assert_eq!(mash_distance(Some(1.0), 21), Some(-0.0));
        assert_eq!(mash_distance(Some(0.0), 21), None);
        assert_eq!(mash_distance(None, 21), None);
        assert_eq!(jaccard(&Default::default(), &a), None);
    }

    #[test]
    fn nj_three_taxa() {
        let names: Vec<String> = ["A", "B", "C"].iter().map(|s| s.to_string()).collect();
        let m = vec![
            vec![0.0, 0.1, 0.9],
            vec![0.1, 0.0, 0.85],
            vec![0.9, 0.85, 0.0],
        ];
        let t = neighbor_joining(&names, &m);
        assert!(t.starts_with('(') && t.ends_with(");"));
    }
}

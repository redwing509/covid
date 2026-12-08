//! Data handling and decision helpers (ports of the module-level functions in tools/test01_run.py).

use crate::py::{float_repr, J};
use covid_pairwise_identity::{py_space, splitlines};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const PROTOCOL_EVALUE: f64 = 1e-5;
pub const COVERAGE_THRESHOLD: f64 = 0.50;
pub const GAP_FRACTION: f64 = 0.50;
pub const MIN_COLUMNS: usize = 200;
pub const MIN_IDENTITY: f64 = 0.30;
pub const UFBOOT_MIN: f64 = 95.0;
pub const SHALRT_MIN: f64 = 80.0;
pub const SPACER: &str = "NNNNNNNNNN";
pub const SEED: &str = "12345";
pub const THREADS: &str = "1";

/// Python `SystemExit(message)`.
pub type R<T> = Result<T, String>;

pub fn read_fa_text(text: &str) -> R<Vec<(String, String)>> {
    let mut seqs = Vec::new();
    let mut name: Option<String> = None;
    let mut buf = String::new();
    for line in splitlines(text) {
        if let Some(rest) = line.strip_prefix('>') {
            if let Some(n) = name.take() {
                seqs.push((n, std::mem::take(&mut buf)));
            }
            let first = rest
                .split(py_space)
                .find(|t| !t.is_empty())
                .ok_or("IndexError: list index out of range")?;
            name = Some(first.to_string());
            buf.clear();
        } else {
            buf.push_str(line.trim_matches(py_space));
        }
    }
    if let Some(n) = name {
        seqs.push((n, buf));
    }
    Ok(seqs)
}

pub fn read_fa(path: &Path) -> R<Vec<(String, String)>> {
    let t = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    read_fa_text(&t)
}

pub fn write_fa(path: &Path, records: &[(String, String)]) -> R<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut lines: Vec<String> = Vec::new();
    for (name, seq) in records {
        lines.push(format!(">{name}"));
        let ch: Vec<char> = seq.chars().collect();
        for c in ch.chunks(70) {
            lines.push(c.iter().collect());
        }
    }
    fs::write(path, lines.join("\n") + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

/// Merge 1-based inclusive intervals; ignore empty.
pub fn merge_intervals(intervals: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut norm: Vec<(i64, i64)> = Vec::new();
    for &(a, b) in intervals {
        let (mut lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if lo < 1 {
            lo = 1;
        }
        if hi < lo {
            continue;
        }
        norm.push((lo, hi));
    }
    if norm.is_empty() {
        return Vec::new();
    }
    norm.sort();
    let mut out = vec![norm[0]];
    for &(lo, hi) in &norm[1..] {
        let last = out.last_mut().unwrap();
        if lo <= last.1 + 1 {
            last.1 = last.1.max(hi);
        } else {
            out.push((lo, hi));
        }
    }
    out
}

pub fn covered_bases(intervals: &[(i64, i64)]) -> i64 {
    merge_intervals(intervals)
        .iter()
        .map(|(lo, hi)| hi - lo + 1)
        .sum()
}

/// Python slice `seq[lo-1:hi]` on a char vector (indices clamp like Python).
fn pyslice(seq: &[char], start: i64, end: i64) -> String {
    let n = seq.len() as i64;
    let norm = |i: i64| -> usize {
        let j = if i < 0 { (i + n).max(0) } else { i.min(n) };
        j as usize
    };
    let (a, b) = (norm(start), norm(end));
    if a >= b {
        String::new()
    } else {
        seq[a..b].iter().collect()
    }
}

pub fn extract_trimmed(seq: &str, intervals: &[(i64, i64)]) -> String {
    let merged = merge_intervals(intervals);
    if merged.is_empty() {
        return String::new();
    }
    let ch: Vec<char> = seq.chars().collect();
    let parts: Vec<String> = merged
        .iter()
        .map(|&(lo, hi)| pyslice(&ch, lo - 1, hi))
        .collect();
    parts.join(SPACER)
}

#[derive(Clone, Debug)]
pub struct Row {
    pub qseqid: String,
    pub sacc: String,
    pub sseqid: String,
    pub pident: f64,
    pub length: i64,
    pub evalue: f64,
    pub bitscore: f64,
    pub qcovs: f64,
    pub qstart: i64,
    pub qend: i64,
    pub sstart: i64,
    pub send: i64,
    pub qlen: i64,
    pub slen: i64,
    pub sacc_resolved: Option<String>,
}

fn pyfloat(s: &str) -> R<f64> {
    let t = s.trim_matches(py_space);
    t.parse().map_err(|_| {
        format!(
            "ValueError: could not convert string to float: {}",
            crate::py::str_repr(s)
        )
    })
}
fn pyint(s: &str) -> R<i64> {
    let t = s.trim_matches(py_space);
    t.parse().map_err(|_| {
        format!(
            "ValueError: invalid literal for int() with base 10: {}",
            crate::py::str_repr(s)
        )
    })
}

/// Parse the pinned outfmt 6 table.
pub fn parse_blast_tsv(path: &Path) -> R<Vec<Row>> {
    let mut rows = Vec::new();
    let Ok(meta) = fs::metadata(path) else {
        return Ok(rows);
    };
    if meta.len() == 0 {
        return Ok(rows);
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    for line in splitlines(&text) {
        if line.trim_matches(py_space).is_empty() || line.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() < 14 {
            return Err(format!(
                "unexpected BLAST row in {}: {}",
                path.display(),
                crate::py::str_repr(line)
            ));
        }
        rows.push(Row {
            qseqid: p[0].into(),
            sacc: p[1].into(),
            sseqid: p[2].into(),
            pident: pyfloat(p[3])?,
            length: pyint(p[4])?,
            evalue: pyfloat(p[5])?,
            bitscore: pyfloat(p[6])?,
            qcovs: pyfloat(p[7])?,
            qstart: pyint(p[8])?,
            qend: pyint(p[9])?,
            sstart: pyint(p[10])?,
            send: pyint(p[11])?,
            qlen: pyint(p[12])?,
            slen: pyint(p[13])?,
            sacc_resolved: None,
        });
    }
    Ok(rows)
}

/// Map BLAST sacc/sseqid onto a pinned accession.version (see the Python docstring).
pub fn resolve_subject(row: &Row, accs: &[String]) -> Option<String> {
    let (sacc, sseqid) = (&row.sacc, &row.sseqid);
    if accs.iter().any(|a| a == sacc) {
        return Some(sacc.clone());
    }
    let pre = format!("{sacc}.");
    let base: Vec<&String> = accs
        .iter()
        .filter(|a| *a == sacc || a.starts_with(&pre))
        .collect();
    if base.len() == 1 {
        return Some(base[0].clone());
    }
    let exact: Vec<&String> = accs
        .iter()
        .filter(|a| sseqid.contains(a.as_str()))
        .collect();
    if base.len() > 1 {
        return if exact.len() == 1 {
            Some(exact[0].clone())
        } else {
            None
        };
    }
    if exact.len() == 1 {
        return Some(exact[0].clone());
    }
    None
}

pub fn resolve_blast_table(rows: Vec<Row>, accs: &[String]) -> Vec<Row> {
    rows.into_iter()
        .map(|mut r| {
            let acc = resolve_subject(&r, accs);
            if let Some(a) = &acc {
                r.sacc = a.clone();
            }
            r.sacc_resolved = acc;
            r
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub segment: J,
    pub accession: String,
    pub length: i64,
}

#[derive(Clone, Debug)]
pub struct Genome {
    pub org: String,
    pub segs: Vec<Seg>,
    pub concat_header: String,
}

pub fn genome_accessions(genomes: &[Genome]) -> Vec<String> {
    genomes
        .iter()
        .flat_map(|g| g.segs.iter().map(|s| s.accession.clone()))
        .collect()
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub genome: String,
    pub n_hsps: usize,
    pub covered_q: i64,
    pub covered_s: i64,
    pub qlen: Option<i64>,
    pub glen: i64,
    pub bitscore_max: Option<f64>,
    pub pident_of_max: Option<f64>,
    pub qualifying: bool,
    pub cov: Option<f64>,
    pub l_short: Option<i64>,
    pub covered_short: Option<i64>,
}

impl Hit {
    pub fn to_json(&self) -> J {
        let oi = |v: Option<i64>| v.map_or(J::Null, J::Int);
        let of = |v: Option<f64>| v.map_or(J::Null, J::Float);
        J::Obj(vec![
            ("genome".into(), J::Str(self.genome.clone())),
            ("n_hsps".into(), J::Int(self.n_hsps as i64)),
            ("covered_query_bases".into(), J::Int(self.covered_q)),
            ("covered_subject_bases".into(), J::Int(self.covered_s)),
            ("Qlen".into(), oi(self.qlen)),
            ("Glen".into(), J::Int(self.glen)),
            ("bitscore_max".into(), of(self.bitscore_max)),
            ("pident_of_max_bitscore".into(), of(self.pident_of_max)),
            ("qualifying".into(), J::Bool(self.qualifying)),
            ("shorter_molecule_coverage".into(), of(self.cov)),
            ("L_short".into(), oi(self.l_short)),
            ("covered_bases_on_shorter".into(), oi(self.covered_short)),
        ])
    }
}

/// Qualifying hit of one query record against one reference genome (step 5).
pub fn genome_hit(query_acc: &str, rows: &[Row], genome: &Genome) -> Hit {
    let mut seg_accs: Vec<String> = Vec::new();
    for s in &genome.segs {
        if !seg_accs.contains(&s.accession) {
            seg_accs.push(s.accession.clone());
        }
    }
    let seg_of = |acc: &str| {
        genome
            .segs
            .iter()
            .rev()
            .find(|s| s.accession == acc)
            .map(|s| s.segment.clone())
    };
    let mut hsps: Vec<Row> = Vec::new();
    for r in rows {
        if r.evalue > PROTOCOL_EVALUE {
            continue;
        }
        let acc = match &r.sacc_resolved {
            Some(a) if !a.is_empty() => Some(a.clone()),
            _ => resolve_subject(r, &seg_accs),
        };
        let Some(acc) = acc else { continue };
        if !seg_accs.contains(&acc) {
            continue;
        }
        let mut r2 = r.clone();
        r2.sacc_resolved = Some(acc.clone());
        r2.sacc = acc;
        hsps.push(r2);
    }
    let q_iv: Vec<(i64, i64)> = hsps.iter().map(|r| (r.qstart, r.qend)).collect();
    let covered_q = covered_bases(&q_iv);
    // segment key -> intervals; keyed by the JSON text of the segment value
    let mut by_seg: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
    let mut slens: Vec<(String, i64)> = Vec::new();
    for r in &hsps {
        let seg = seg_of(&r.sacc).unwrap();
        let (mut a, mut b) = (r.sstart, r.send);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        by_seg
            .entry(crate::py::dumps(&seg))
            .or_default()
            .push((a, b));
        match slens.iter_mut().find(|(k, _)| *k == r.sacc) {
            Some(e) => e.1 = r.slen,
            None => slens.push((r.sacc.clone(), r.slen)),
        }
    }
    let covered_s: i64 = by_seg.values().map(|iv| covered_bases(iv)).sum();
    let mut glen = 0;
    for s in &genome.segs {
        glen += slens
            .iter()
            .find(|(k, _)| *k == s.accession)
            .map_or(s.length, |e| e.1);
    }
    let mut qlen = rows
        .iter()
        .find(|r| r.qseqid == query_acc || r.qseqid.starts_with(query_acc))
        .map(|r| r.qlen);
    if qlen.is_none() {
        qlen = rows.first().map(|r| r.qlen);
    }
    let mut bitscore_max: Option<f64> = None;
    let mut pident_of_max = None;
    for r in &hsps {
        // max() keeps the first maximum
        if bitscore_max.is_none_or(|m| r.bitscore > m) {
            bitscore_max = Some(r.bitscore);
            pident_of_max = Some(r.pident);
        }
    }
    let mut hit = Hit {
        genome: genome.org.clone(),
        n_hsps: hsps.len(),
        covered_q,
        covered_s,
        qlen,
        glen,
        bitscore_max,
        pident_of_max,
        qualifying: false,
        cov: None,
        l_short: None,
        covered_short: None,
    };
    let Some(q) = qlen else { return hit };
    if q <= 0 || glen <= 0 {
        return hit;
    }
    let l_short = q.min(glen);
    let covered_short = if q < glen {
        covered_q
    } else if glen < q {
        covered_s
    } else {
        covered_q.min(covered_s)
    };
    let cov = covered_short as f64 / l_short as f64;
    hit.l_short = Some(l_short);
    hit.covered_short = Some(covered_short);
    hit.cov = Some(cov);
    hit.qualifying = cov >= COVERAGE_THRESHOLD;
    hit
}

/// Best qualifying genome in a set: highest bitscore; ties left tied.
pub fn best_of_set(hits: &[Hit]) -> (Option<Vec<Hit>>, bool) {
    let qual: Vec<&Hit> = hits
        .iter()
        .filter(|h| h.qualifying && h.bitscore_max.is_some())
        .collect();
    if qual.is_empty() {
        return (None, false);
    }
    let mut best = qual[0].bitscore_max.unwrap();
    for h in &qual[1..] {
        let b = h.bitscore_max.unwrap();
        if b > best {
            best = b;
        }
    }
    let tops: Vec<Hit> = qual
        .into_iter()
        .filter(|h| h.bitscore_max == Some(best))
        .cloned()
        .collect();
    let tie = tops.len() > 1;
    (Some(tops), tie)
}

/// Parse a Newick string; returns (all leaves, [(clade leaves, label)]) in post-order.
/// (clade leaves, support label) for each internal node, post-order.
pub type Parts = Vec<(Vec<String>, String)>;

pub fn parse_newick_bipartitions(newick: &str) -> R<(Vec<String>, Parts)> {
    let t = newick.trim_matches(py_space);
    let s: Vec<char> = t.strip_suffix(';').unwrap_or(t).chars().collect();
    let n = s.len();
    let stop = |c: char| ",():;".contains(c);
    let mut stack: Vec<Vec<String>> = vec![Vec::new()];
    let mut supports = Vec::new();
    let read_name = |mut j: usize| -> (String, usize) {
        let start = j;
        while j < n && !stop(s[j]) {
            j += 1;
        }
        let name: String = s[start..j].iter().collect();
        (name.trim_matches(py_space).to_string(), j)
    };
    let mut i = 0;
    while i < n {
        let c = s[i];
        if c == '(' {
            stack.push(Vec::new());
            i += 1;
        } else if c == ',' {
            i += 1;
        } else if c == ')' {
            i += 1;
            let mut label = String::new();
            if i < n && !stop(s[i]) {
                let (l, j) = read_name(i);
                label = l;
                i = j;
            }
            if i < n && s[i] == ':' {
                i += 1;
                while i < n && !stop(s[i]) {
                    i += 1;
                }
            }
            let clade = stack.pop().unwrap();
            let Some(top) = stack.last_mut() else {
                return Err("Newick parse underflow".into());
            };
            top.extend(clade.iter().cloned());
            supports.push((clade, label));
        } else if c == ':' {
            i += 1;
            while i < n && !stop(s[i]) {
                i += 1;
            }
        } else {
            let (mut name, j) = read_name(i);
            i = j;
            if !name.is_empty() {
                if name.chars().count() >= 1
                    && ((name.starts_with('\'') && name.ends_with('\''))
                        || (name.starts_with('"') && name.ends_with('"')))
                {
                    let ch: Vec<char> = name.chars().collect();
                    name = if ch.len() >= 2 {
                        ch[1..ch.len() - 1].iter().collect()
                    } else {
                        String::new()
                    };
                }
                stack.last_mut().unwrap().push(name);
            }
            if i < n && s[i] == ':' {
                i += 1;
                while i < n && !stop(s[i]) {
                    i += 1;
                }
            }
        }
    }
    Ok((stack.swap_remove(0), supports))
}

/// Return (sh_alrt, ufboot) as floats, or (None, None) if unusable.
pub fn parse_support_label(label: &str) -> (Option<f64>, Option<f64>) {
    if label.is_empty() {
        return (None, None);
    }
    let l = label.trim_matches(py_space);
    let f = |x: &str| -> Option<f64> { x.trim_matches(py_space).parse().ok() };
    if let Some((a, b)) = l.split_once('/') {
        return match (f(a), f(b)) {
            (Some(x), Some(y)) => (Some(x), Some(y)),
            _ => (None, None),
        };
    }
    match f(l) {
        Some(v) => (None, Some(v)),
        None => (None, None),
    }
}

pub fn fmt_float(x: f64) -> String {
    float_repr(x)
}

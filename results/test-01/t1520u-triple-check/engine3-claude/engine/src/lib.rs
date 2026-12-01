//! Engine 3 (Claude, t1520u): alignment-free canonical k-mer distance, std only.
//! Implements the frozen Q-17 Method 3 rule. Model-only sequence comparison.

use std::cmp::Ordering;
use std::collections::BTreeMap;

// ---------------------------------------------------------------- SHA-256

pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].iter().enumerate() {
            h[i] = h[i].wrapping_add(*v);
        }
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}

// ---------------------------------------------------------------- FASTA

/// Parse FASTA. Record id = first whitespace-delimited token of the header.
/// Sequence bytes are kept exactly (no case change); only whitespace is removed.
pub fn parse_fasta(text: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for line in text.split(|&b| b == b'\n') {
        let line: &[u8] = if line.last() == Some(&b'\r') { &line[..line.len() - 1] } else { line };
        if line.first() == Some(&b'>') {
            let hdr = String::from_utf8_lossy(&line[1..]).to_string();
            let id = hdr.split_whitespace().next().unwrap_or("").to_string();
            if id.is_empty() {
                return Err("FASTA header with empty id".into());
            }
            out.push((id, Vec::new()));
        } else if !line.is_empty() {
            match out.last_mut() {
                Some(r) => r.1.extend(line.iter().filter(|b| !b.is_ascii_whitespace())),
                None => return Err("sequence data before first header".into()),
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- k-mers

#[inline]
pub fn encode_base(b: u8) -> Option<u64> {
    match b {
        b'A' => Some(0),
        b'C' => Some(1),
        b'G' => Some(2),
        b'T' => Some(3),
        _ => None, // includes N, IUPAC codes, lowercase
    }
}

/// Sorted, deduplicated canonical k-mer codes (2 bits/base, A<C<G<T so integer order
/// equals lexicographic string order). Windows with any non-ACGT byte are skipped.
pub fn canonical_kmers(seq: &[u8], k: usize) -> Vec<u64> {
    assert!(k >= 1 && k <= 32);
    let mask: u64 = if k == 32 { u64::MAX } else { (1u64 << (2 * k)) - 1 };
    let shift = 2 * (k as u32 - 1);
    let (mut fwd, mut rev, mut valid) = (0u64, 0u64, 0usize);
    let mut v = Vec::with_capacity(seq.len());
    for &b in seq {
        match encode_base(b) {
            Some(c) => {
                fwd = ((fwd << 2) | c) & mask;
                rev = (rev >> 2) | ((3 - c) << shift);
                valid += 1;
                if valid >= k {
                    v.push(fwd.min(rev));
                }
            }
            None => {
                valid = 0;
                fwd = 0;
                rev = 0;
            }
        }
    }
    v.sort_unstable();
    v.dedup();
    v
}

pub fn decode_kmer(code: u64, k: usize) -> String {
    (0..k)
        .map(|i| b"ACGT"[((code >> (2 * (k - 1 - i))) & 3) as usize] as char)
        .collect()
}

/// Reference (string) implementation used by tests.
pub fn revcomp_str(s: &str) -> String {
    s.bytes()
        .rev()
        .map(|b| match b {
            b'A' => 'T',
            b'C' => 'G',
            b'G' => 'C',
            b'T' => 'A',
            _ => panic!("non-ACGT"),
        })
        .collect()
}

/// Concatenate segments in increasing segment number with NO spacer.
pub fn concat_segments(mut segs: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
    segs.sort_by_key(|s| s.0);
    let mut out = Vec::new();
    for (_, s) in segs {
        out.extend_from_slice(&s);
    }
    out
}

// ---------------------------------------------------------------- distances

/// (|A n B|, |A u B|) for sorted deduplicated vectors.
pub fn inter_union(a: &[u64], b: &[u64]) -> (u64, u64) {
    let (mut i, mut j, mut inter) = (0, 0, 0u64);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            Ordering::Less => i += 1,
            Ordering::Greater => j += 1,
            Ordering::Equal => {
                inter += 1;
                i += 1;
                j += 1;
            }
        }
    }
    (inter, a.len() as u64 + b.len() as u64 - inter)
}

/// Mash-like distance D_M = -(1/k) ln(2J/(1+J)); None when J = 0 (undefined).
pub fn mash_distance(j: f64, k: usize) -> Option<f64> {
    if !(j > 0.0) {
        None
    } else {
        let d = -(1.0 / k as f64) * (2.0 * j / (1.0 + j)).ln();
        Some(if d == 0.0 { 0.0 } else { d }) // normalise -0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Q,
    Cov,
    Flu,
    Out,
}

impl Kind {
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Q => "Q",
            Kind::Cov => "S_cov",
            Kind::Flu => "S_flu",
            Kind::Out => "outgroup",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "Q" => Some(Kind::Q),
            "S_cov" => Some(Kind::Cov),
            "S_flu" => Some(Kind::Flu),
            "outgroup" => Some(Kind::Out),
            _ => None,
        }
    }
}

/// One row of a Method 3 membership table (genome, role, segment, FASTA accession).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MembershipRow {
    pub genome_id: String,
    pub kind: Kind,
    pub segment: u32,
    pub accession: String,
}

/// Frozen official Test 1 membership, in the recorded row order.
/// Roles and influenza segment-to-accession assignments must match this table
/// once the pinned FASTA hash has been verified.
pub const OFFICIAL_MEMBERSHIP: &[(&str, Kind, u32, &str)] = &[
    ("NC_045512.2", Kind::Q, 0, "NC_045512.2"),
    ("NC_002645.1", Kind::Cov, 0, "NC_002645.1"),
    ("NC_005831.2", Kind::Cov, 0, "NC_005831.2"),
    ("NC_006213.1", Kind::Cov, 0, "NC_006213.1"),
    ("NC_006577.2", Kind::Cov, 0, "NC_006577.2"),
    ("NC_004718.3", Kind::Cov, 0, "NC_004718.3"),
    ("NC_019843.3", Kind::Cov, 0, "NC_019843.3"),
    ("NC_026438.1", Kind::Flu, 1, "NC_026438.1"),
    ("NC_026438.1", Kind::Flu, 2, "NC_026435.1"),
    ("NC_026438.1", Kind::Flu, 3, "NC_026437.1"),
    ("NC_026438.1", Kind::Flu, 4, "NC_026433.1"),
    ("NC_026438.1", Kind::Flu, 5, "NC_026436.1"),
    ("NC_026438.1", Kind::Flu, 6, "NC_026434.1"),
    ("NC_026438.1", Kind::Flu, 7, "NC_026431.1"),
    ("NC_026438.1", Kind::Flu, 8, "NC_026432.1"),
    ("NC_026422.1", Kind::Flu, 1, "NC_026422.1"),
    ("NC_026422.1", Kind::Flu, 2, "NC_026423.1"),
    ("NC_026422.1", Kind::Flu, 3, "NC_026424.1"),
    ("NC_026422.1", Kind::Flu, 4, "NC_026425.1"),
    ("NC_026422.1", Kind::Flu, 5, "NC_026426.1"),
    ("NC_026422.1", Kind::Flu, 6, "NC_026429.1"),
    ("NC_026422.1", Kind::Flu, 7, "NC_026427.1"),
    ("NC_026422.1", Kind::Flu, 8, "NC_026428.1"),
    ("NC_007378.1", Kind::Flu, 1, "NC_007378.1"),
    ("NC_007378.1", Kind::Flu, 2, "NC_007375.1"),
    ("NC_007378.1", Kind::Flu, 3, "NC_007376.1"),
    ("NC_007378.1", Kind::Flu, 4, "NC_007374.1"),
    ("NC_007378.1", Kind::Flu, 5, "NC_007381.1"),
    ("NC_007378.1", Kind::Flu, 6, "NC_007382.1"),
    ("NC_007378.1", Kind::Flu, 7, "NC_007377.1"),
    ("NC_007378.1", Kind::Flu, 8, "NC_007380.1"),
    ("NC_007373.1", Kind::Flu, 1, "NC_007373.1"),
    ("NC_007373.1", Kind::Flu, 2, "NC_007372.1"),
    ("NC_007373.1", Kind::Flu, 3, "NC_007371.1"),
    ("NC_007373.1", Kind::Flu, 4, "NC_007366.1"),
    ("NC_007373.1", Kind::Flu, 5, "NC_007369.1"),
    ("NC_007373.1", Kind::Flu, 6, "NC_007368.1"),
    ("NC_007373.1", Kind::Flu, 7, "NC_007367.1"),
    ("NC_007373.1", Kind::Flu, 8, "NC_007370.1"),
    ("NC_007357.1", Kind::Flu, 1, "NC_007357.1"),
    ("NC_007357.1", Kind::Flu, 2, "NC_007358.1"),
    ("NC_007357.1", Kind::Flu, 3, "NC_007359.1"),
    ("NC_007357.1", Kind::Flu, 4, "NC_007362.1"),
    ("NC_007357.1", Kind::Flu, 5, "NC_007360.1"),
    ("NC_007357.1", Kind::Flu, 6, "NC_007361.1"),
    ("NC_007357.1", Kind::Flu, 7, "NC_007363.1"),
    ("NC_007357.1", Kind::Flu, 8, "NC_007364.1"),
    ("NC_004910.1", Kind::Flu, 1, "NC_004910.1"),
    ("NC_004910.1", Kind::Flu, 2, "NC_004911.1"),
    ("NC_004910.1", Kind::Flu, 3, "NC_004912.1"),
    ("NC_004910.1", Kind::Flu, 4, "NC_004908.1"),
    ("NC_004910.1", Kind::Flu, 5, "NC_004905.2"),
    ("NC_004910.1", Kind::Flu, 6, "NC_004909.1"),
    ("NC_004910.1", Kind::Flu, 7, "NC_004907.1"),
    ("NC_004910.1", Kind::Flu, 8, "NC_004906.1"),
    ("NC_002204.1", Kind::Flu, 1, "NC_002204.1"),
    ("NC_002204.1", Kind::Flu, 2, "NC_002205.1"),
    ("NC_002204.1", Kind::Flu, 3, "NC_002206.1"),
    ("NC_002204.1", Kind::Flu, 4, "NC_002207.1"),
    ("NC_002204.1", Kind::Flu, 5, "NC_002208.1"),
    ("NC_002204.1", Kind::Flu, 6, "NC_002209.1"),
    ("NC_002204.1", Kind::Flu, 7, "NC_002210.1"),
    ("NC_002204.1", Kind::Flu, 8, "NC_002211.1"),
    ("NC_140766.1", Kind::Out, 0, "NC_140766.1"),
];

/// Frozen official Test 1 combined FASTA SHA-256. Official scoring requires this digest,
/// not a replacement digest of a different file.
pub const OFFICIAL_FASTA_SHA256: &str = "787a51c247a3fa2195f75989a28783e6edbe3ff38c76117115a87349ababa0b3";

pub fn official_fasta_pin_ok(computed_sha256: &str, supplied_expected: &str) -> bool {
    computed_sha256.to_lowercase() == OFFICIAL_FASTA_SHA256
        && supplied_expected.to_lowercase() == OFFICIAL_FASTA_SHA256
}

pub fn parse_membership_tsv(text: &str) -> Result<Vec<MembershipRow>, String> {
    let mut rows = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            return Err(format!("bad membership line: {}", line));
        }
        let kind = Kind::parse(f[1]).ok_or_else(|| format!("bad kind {}", f[1]))?;
        let segment: u32 = f[2].parse().map_err(|_| "bad segment".to_string())?;
        rows.push(MembershipRow {
            genome_id: f[0].to_string(),
            kind,
            segment,
            accession: f[3].to_string(),
        });
    }
    Ok(rows)
}

/// Require the supplied table to match the frozen official accession-to-role
/// and accession-to-segment mapping, in the official row order. Swapping the
/// query and outgroup roles, or swapping influenza segment accessions, fails
/// closed.
pub fn verify_official_membership(rows: &[MembershipRow]) -> Result<(), String> {
    if rows.len() != OFFICIAL_MEMBERSHIP.len() {
        return Err(format!(
            "membership has {} data rows; frozen official membership has {}",
            rows.len(),
            OFFICIAL_MEMBERSHIP.len()
        ));
    }
    for (i, (got, &(gid, kind, segment, acc))) in rows.iter().zip(OFFICIAL_MEMBERSHIP.iter()).enumerate() {
        if got.genome_id != gid || got.kind != kind || got.segment != segment || got.accession != acc {
            return Err(format!(
                "accession-to-role/segment mapping does not match the frozen official membership at row {}: expected genome_id={} kind={} segment={} accession={}, got genome_id={} kind={} segment={} accession={}",
                i + 1,
                gid,
                kind.label(),
                segment,
                acc,
                got.genome_id,
                got.kind.label(),
                got.segment,
                got.accession
            ));
        }
    }
    Ok(())
}

pub fn load_official_membership(text: &str) -> Result<Vec<MembershipRow>, String> {
    let rows = parse_membership_tsv(text)?;
    verify_official_membership(&rows)?;
    Ok(rows)
}

#[derive(Clone, Debug)]
pub struct Genome {
    pub id: String,
    pub kind: Kind,
    pub seq: Vec<u8>,
    pub n_segments: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub inter: u64,
    pub union: u64,
    /// True if either k-mer set is empty. That comparison is undefined (not J = 0).
    pub either_empty: bool,
}

impl Pair {
    pub fn new(inter: u64, union: u64, size_a: usize, size_b: usize) -> Pair {
        Pair { inter, union, either_empty: size_a == 0 || size_b == 0 }
    }
    /// False when either set is empty (the frozen rule: the pair is undefined).
    pub fn defined(&self) -> bool {
        !self.either_empty
    }
    pub fn j(&self) -> Option<f64> {
        if !self.defined() || self.union == 0 {
            None
        } else {
            Some(self.inter as f64 / self.union as f64)
        }
    }
    pub fn dj(&self) -> Option<f64> {
        self.j().map(|j| 1.0 - j)
    }
    pub fn dm(&self, k: usize) -> Option<f64> {
        mash_distance(self.j()?, k)
    }
    /// Exact comparison of J values: Greater means self has larger J (smaller distance).
    /// Undefined (empty-set) pairs are ordered below every defined pair.
    pub fn cmp_j(&self, o: &Pair) -> Ordering {
        match (self.defined(), o.defined()) {
            (false, false) => Ordering::Equal,
            (false, true) => Ordering::Less,
            (true, false) => Ordering::Greater,
            (true, true) => {
                ((self.inter as u128) * (o.union as u128)).cmp(&((o.inter as u128) * (self.union as u128)))
            }
        }
    }
}

// ---------------------------------------------------------------- primary rule

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Agree,
    Disagree,
    Inconclusive,
}

impl Verdict {
    pub fn label(&self) -> &'static str {
        match self {
            Verdict::Agree => "AGREE",
            Verdict::Disagree => "DISAGREE",
            Verdict::Inconclusive => "INCONCLUSIVE",
        }
    }
}

/// Mean distance with J = 0 placeholders taken as L -> infinity.
#[derive(Clone, Debug)]
pub struct MeanDist {
    pub n: usize,
    pub n_placeholder: usize,
    pub finite_sum: f64,
}

impl MeanDist {
    pub fn finite_only_mean(&self) -> Option<f64> {
        let nf = self.n - self.n_placeholder;
        if nf == 0 { None } else { Some(self.finite_sum / nf as f64) }
    }
    /// The mean when there are no placeholders (Some), otherwise None (placeholder-dominated).
    pub fn value(&self) -> Option<f64> {
        if self.n_placeholder == 0 && self.n > 0 { Some(self.finite_sum / self.n as f64) } else { None }
    }
    pub fn cmp(&self, o: &MeanDist) -> Ordering {
        let a = (self.n_placeholder as u128) * (o.n as u128);
        let b = (o.n_placeholder as u128) * (self.n as u128);
        match a.cmp(&b) {
            Ordering::Equal => {
                let x = self.finite_sum / self.n as f64;
                let y = o.finite_sum / o.n as f64;
                x.partial_cmp(&y).unwrap_or(Ordering::Equal)
            }
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Primary {
    pub verdict: Verdict,
    pub reason: String,
    pub nearest: Vec<usize>, // indices into refs (len > 1 means tie)
    pub nearest_by: &'static str, // "D_M" or "D_J"
    pub d_cov: MeanDist,
    pub d_flu: MeanDist,
    pub ambiguous_case: bool,
}

/// Label or finite mean used for top-level d_cov / d_flu in METHOD3-SUMMARY.json.
/// A group with no eligible pairs is undefined, not "placeholder-dominated (0 of 0 ...)".
#[derive(Clone, Debug, PartialEq)]
pub enum MeanGroupSummary {
    Finite(f64),
    PlaceholderDominated { n_placeholder: usize, n: usize, finite_only_mean: Option<f64> },
    UndefinedNoEligiblePairs,
}

pub fn mean_group_summary(m: &MeanDist) -> MeanGroupSummary {
    if m.n == 0 {
        MeanGroupSummary::UndefinedNoEligiblePairs
    } else if let Some(v) = m.value() {
        MeanGroupSummary::Finite(v)
    } else {
        MeanGroupSummary::PlaceholderDominated {
            n_placeholder: m.n_placeholder,
            n: m.n,
            finite_only_mean: m.finite_only_mean(),
        }
    }
}

/// refs: (kind, pair-with-Q, ref set size). q_size: |Q set|.
pub fn primary_rule(q_size: usize, refs: &[(Kind, Pair, usize)], k: usize) -> Primary {
    let mut d_cov = MeanDist { n: 0, n_placeholder: 0, finite_sum: 0.0 };
    let mut d_flu = d_cov.clone();
    for (kind, p, size) in refs {
        let m = match kind {
            Kind::Cov => &mut d_cov,
            Kind::Flu => &mut d_flu,
            _ => continue,
        };
        // Empty-set pairs are undefined, not zero-overlap (J = 0) placeholders.
        if q_size == 0 || *size == 0 || p.either_empty {
            continue;
        }
        m.n += 1;
        match p.dm(k) {
            Some(d) => m.finite_sum += d,
            None => m.n_placeholder += 1,
        }
    }
    let mut res = Primary {
        verdict: Verdict::Inconclusive,
        reason: String::new(),
        nearest: vec![],
        nearest_by: "D_M",
        d_cov,
        d_flu,
        ambiguous_case: false,
    };
    if q_size == 0 || refs.iter().any(|r| r.2 == 0) || res.d_cov.n == 0 || res.d_flu.n == 0 {
        res.reason = "empty k-mer set (or empty membership set): INCONCLUSIVE".into();
        return res;
    }
    // nearest: max exact J
    let mut best: Vec<usize> = vec![0];
    for i in 1..refs.len() {
        match refs[i].1.cmp_j(&refs[best[0]].1) {
            Ordering::Greater => best = vec![i],
            Ordering::Equal => best.push(i),
            Ordering::Less => {}
        }
    }
    if refs[best[0]].1.inter == 0 {
        res.nearest_by = "D_J"; // all D_M undefined; D_J = 1 for all of them
    }
    res.nearest = best.clone();
    if best.len() > 1 {
        res.reason = format!("tie for nearest reference ({} genomes at equal {}): INCONCLUSIVE", best.len(), res.nearest_by);
        return res;
    }
    let nk = refs[best[0]].0;
    let mean_ord = res.d_cov.cmp(&res.d_flu);
    let agree = nk == Kind::Cov && mean_ord == Ordering::Less;
    let dis_flu = nk == Kind::Flu;
    let dis_mean = mean_ord == Ordering::Greater;
    let inc_out = nk == Kind::Out;
    let inc_mean_tie = mean_ord == Ordering::Equal;
    if agree {
        res.verdict = Verdict::Agree;
        res.reason = "nearest reference is in S_cov and d_cov < d_flu (strict): AGREE".into();
    } else if dis_flu || dis_mean {
        res.verdict = Verdict::Disagree;
        let mut why = vec![];
        if dis_flu { why.push("nearest reference is in S_flu"); }
        if dis_mean { why.push("d_flu < d_cov"); }
        res.reason = format!("{}: DISAGREE", why.join(" and "));
        res.ambiguous_case = inc_out || inc_mean_tie;
    } else {
        res.verdict = Verdict::Inconclusive;
        let mut why = vec![];
        if inc_out { why.push("nearest reference is the outgroup"); }
        if inc_mean_tie { why.push("d_cov equals d_flu (tie)"); }
        res.reason = format!("{}: INCONCLUSIVE", why.join(" and "));
    }
    res
}

// ---------------------------------------------------------------- NJ

#[derive(Clone, Debug)]
pub struct Tree {
    pub n_leaves: usize,
    pub n_nodes: usize,
    pub edges: Vec<(usize, usize, f64)>,
    pub q_ties: usize,
}

/// Saitou-Nei neighbor joining (Studier-Keppler Q). Leaves are nodes 0..n.
pub fn neighbor_joining(d: &[Vec<f64>]) -> Tree {
    let n = d.len();
    assert!(n >= 3);
    let mut dist: Vec<Vec<f64>> = d.to_vec();
    let mut active: Vec<usize> = (0..n).collect(); // node ids
    let mut idx_of: BTreeMap<usize, usize> = (0..n).map(|i| (i, i)).collect(); // node -> row
    let mut next = n;
    let mut edges = vec![];
    let mut q_ties = 0;
    while active.len() > 2 {
        let r = active.len();
        let rows: Vec<usize> = active.iter().map(|a| idx_of[a]).collect();
        let rsum: Vec<f64> = rows.iter().map(|&i| rows.iter().map(|&j| dist[i][j]).sum()).collect();
        let mut best = (0usize, 1usize, f64::INFINITY);
        let mut ties_here = 0;
        for a in 0..r {
            for b in (a + 1)..r {
                let q = (r as f64 - 2.0) * dist[rows[a]][rows[b]] - rsum[a] - rsum[b];
                let tol = 1e-12 * (1.0 + q.abs());
                if q < best.2 - tol {
                    best = (a, b, q);
                    ties_here = 0;
                } else if (q - best.2).abs() <= tol {
                    ties_here += 1;
                }
            }
        }
        q_ties += ties_here;
        let (a, b, _) = best;
        let (ia, ib) = (rows[a], rows[b]);
        let dab = dist[ia][ib];
        let la = 0.5 * dab + (rsum[a] - rsum[b]) / (2.0 * (r as f64 - 2.0));
        let lb = dab - la;
        let u = next;
        next += 1;
        edges.push((u, active[a], la));
        edges.push((u, active[b], lb));
        let new_row = dist.len();
        let mut row = vec![0.0; new_row + 1];
        for (c, &ic) in rows.iter().enumerate() {
            if c != a && c != b {
                row[ic] = 0.5 * (dist[ia][ic] + dist[ib][ic] - dab);
            }
        }
        for (i, rr) in dist.iter_mut().enumerate() {
            rr.push(row[i]);
        }
        dist.push(row);
        let (na, nb) = (active[a], active[b]);
        active.retain(|&x| x != na && x != nb);
        active.push(u);
        idx_of.insert(u, new_row);
    }
    let (x, y) = (active[0], active[1]);
    edges.push((x, y, dist[idx_of[&x]][idx_of[&y]]));
    Tree { n_leaves: n, n_nodes: next, edges, q_ties }
}

impl Tree {
    fn adj(&self) -> Vec<Vec<(usize, f64)>> {
        let mut adj = vec![vec![]; self.n_nodes];
        for &(a, b, l) in &self.edges {
            adj[a].push((b, l));
            adj[b].push((a, l));
        }
        adj
    }

    fn leaves_below(&self, adj: &[Vec<(usize, f64)>], node: usize, parent: usize) -> u64 {
        let mut stack = vec![(node, parent)];
        let mut m = 0u64;
        while let Some((v, p)) = stack.pop() {
            if v < self.n_leaves {
                m |= 1 << v;
            }
            for &(w, _) in &adj[v] {
                if w != p {
                    stack.push((w, v));
                }
            }
        }
        m
    }

    /// Clades of the tree rooted on the outgroup leaf edge: for every edge, the side
    /// that does not contain the outgroup (bitmask of leaf indices).
    pub fn clades_rooted_on(&self, out: usize) -> Vec<u64> {
        let adj = self.adj();
        let mut v = vec![];
        for &(a, b, _) in &self.edges {
            let side_b = self.leaves_below(&adj, b, a);
            let side_a = self.leaves_below(&adj, a, b);
            let m = if side_b & (1 << out) != 0 { side_a } else { side_b };
            if m != 0 {
                v.push(m);
            }
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    fn newick_sub(&self, adj: &[Vec<(usize, f64)>], v: usize, p: usize, names: &[String], s: &mut String) {
        if v < self.n_leaves {
            s.push_str(&names[v]);
            return;
        }
        s.push('(');
        let mut first = true;
        for &(w, l) in &adj[v] {
            if w == p {
                continue;
            }
            if !first {
                s.push(',');
            }
            first = false;
            self.newick_sub(adj, w, v, names, s);
            s.push_str(&format!(":{:.10}", l));
        }
        s.push(')');
    }

    /// Newick rooted at the midpoint of the outgroup leaf edge.
    pub fn newick_rooted(&self, out: usize, names: &[String]) -> String {
        let adj = self.adj();
        let (att, len) = adj[out][0];
        let mut sub = String::new();
        self.newick_sub(&adj, att, out, names, &mut sub);
        format!("({}:{:.10},{}:{:.10});", names[out], len / 2.0, sub, len / 2.0)
    }
}

#[derive(Clone, Debug)]
pub struct NjResult {
    pub verdict: Verdict,
    pub reason: String,
    pub q_cov_is_clade: bool,
    pub q_flu_is_clade: bool,
    pub smallest_q_clade: u64,
}

pub fn nj_topology(tree: &Tree, kinds: &[Kind]) -> NjResult {
    let out = kinds.iter().position(|k| *k == Kind::Out).expect("outgroup");
    let mask = |f: &dyn Fn(Kind) -> bool| -> u64 {
        kinds.iter().enumerate().filter(|(_, k)| f(**k)).fold(0u64, |m, (i, _)| m | (1 << i))
    };
    let qm = mask(&|k| k == Kind::Q);
    let qcov = mask(&|k| k == Kind::Q || k == Kind::Cov);
    let qflu = mask(&|k| k == Kind::Q || k == Kind::Flu);
    let clades = tree.clades_rooted_on(out);
    let q_cov_is_clade = clades.contains(&qcov);
    let q_flu_is_clade = clades.contains(&qflu);
    let smallest_q_clade = clades
        .iter()
        .filter(|&&c| c & qm != 0 && c != qm)
        .min_by_key(|c| c.count_ones())
        .copied()
        .unwrap_or(0);
    let (verdict, reason) = if q_cov_is_clade {
        (Verdict::Agree, "rooted NJ: {Q + S_cov} is a clade excluding S_flu and the outgroup: supports AGREE")
    } else if q_flu_is_clade {
        (Verdict::Disagree, "rooted NJ: {Q + S_flu} is a clade excluding S_cov: supports DISAGREE")
    } else {
        (Verdict::Disagree, "rooted NJ: Q groups with neither {Q + S_cov} nor {Q + S_flu} as a clade: supports DISAGREE")
    };
    NjResult { verdict, reason: reason.into(), q_cov_is_clade, q_flu_is_clade, smallest_q_clade }
}

// ---------------------------------------------------------------- whole analysis

#[derive(Clone, Debug)]
pub struct Analysis {
    pub k: usize,
    pub genomes: Vec<Genome>,
    pub set_sizes: Vec<usize>,
    pub pairs: Vec<Vec<Pair>>, // full symmetric
    pub q: usize,
    pub refs: Vec<usize>,
    pub primary: Primary,
    pub tree: Option<Tree>,
    pub nj: Option<NjResult>,
    pub nj_matrix: Vec<Vec<f64>>,
    pub verdict: Verdict,
    pub reason: String,
}

pub fn analyze(genomes: Vec<Genome>, k: usize) -> Analysis {
    let sets: Vec<Vec<u64>> = genomes.iter().map(|g| canonical_kmers(&g.seq, k)).collect();
    let n = genomes.len();
    let set_sizes: Vec<usize> = sets.iter().map(|s| s.len()).collect();
    let mut pairs = vec![vec![Pair { inter: 0, union: 0, either_empty: true }; n]; n];
    for i in 0..n {
        for j in 0..n {
            let (a, b) = inter_union(&sets[i], &sets[j]);
            pairs[i][j] = Pair::new(a, b, set_sizes[i], set_sizes[j]);
        }
    }
    let q = genomes.iter().position(|g| g.kind == Kind::Q).expect("query");
    let refs: Vec<usize> = (0..n).filter(|&i| i != q).collect();
    let rr: Vec<(Kind, Pair, usize)> = refs.iter().map(|&i| (genomes[i].kind, pairs[q][i], set_sizes[i])).collect();
    let primary = primary_rule(set_sizes[q], &rr, k);
    let any_empty = set_sizes.iter().any(|&s| s == 0);
    let mut nj_matrix = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            if i != j {
                // J = 0 on nonempty sets uses D_J = 1. An empty-set pair is undefined, not 1.
                nj_matrix[i][j] = if pairs[i][j].either_empty {
                    f64::NAN
                } else {
                    pairs[i][j].dm(k).unwrap_or(1.0)
                };
            }
        }
    }
    let (tree, nj) = if any_empty {
        (None, None)
    } else {
        let t = neighbor_joining(&nj_matrix);
        let kinds: Vec<Kind> = genomes.iter().map(|g| g.kind).collect();
        let r = nj_topology(&t, &kinds);
        (Some(t), Some(r))
    };
    let (verdict, reason) = combine(any_empty, &primary, nj.as_ref());
    Analysis { k, genomes, set_sizes, pairs, q, refs, primary, tree, nj, nj_matrix, verdict, reason }
}

pub fn combine(any_empty: bool, p: &Primary, nj: Option<&NjResult>) -> (Verdict, String) {
    if any_empty {
        return (Verdict::Inconclusive, "a genome has an empty canonical 21-mer set: INCONCLUSIVE".into());
    }
    if p.verdict == Verdict::Inconclusive {
        return (Verdict::Inconclusive, format!("primary rule INCONCLUSIVE ({}); topology does not override", p.reason));
    }
    let nj = nj.expect("nj");
    if nj.verdict == p.verdict {
        (p.verdict, format!("primary {} ({}); NJ topology concurs ({})", p.verdict.label(), p.reason, nj.reason))
    } else {
        (
            Verdict::Inconclusive,
            format!("INCONCLUSIVE (conflict): primary {} ({}) but {}", p.verdict.label(), p.reason, nj.reason),
        )
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn sha256_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let m = vec![b'a'; 1_000_000];
        assert_eq!(sha256_hex(&m), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn fasta_parse_keeps_case_and_first_token() {
        let r = parse_fasta(b">X.1 desc here\nACGT\nacgN\r\n>Y.2\nTT\n").unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].0, "X.1");
        assert_eq!(r[0].1, b"ACGTacgN".to_vec());
        assert_eq!(r[1].1, b"TT".to_vec());
    }
}

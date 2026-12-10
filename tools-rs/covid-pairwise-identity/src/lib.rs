//! covid-pairwise-identity: mean pairwise identity of an aligned FASTA file.
//! Port of `tools/test01_mean_pairwise_identity.py` (same file as
//! `results/test-01/run-logs/identity-gate-script.py`), with identical output.

/// Python `str.splitlines()` line boundaries.
fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\x0b'
            | '\x0c'
            | '\x1c'
            | '\x1d'
            | '\x1e'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Python `str.splitlines()` (no keepends).
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if is_line_break(c) {
            out.push(&text[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' {
                if let Some(&(j, '\n')) = it.peek() {
                    end = j + 1;
                    it.next();
                }
            }
            start = end;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Python `str.isspace()` for one character (used by `split()` / `strip()`).
pub fn py_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\x1c'..='\x1f')
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// exit 0, stdout line
    Mean(String),
    /// exit 2, stdout line
    NoPairs(String),
}

/// Python `sum()` over floats (CPython >= 3.12 Neumaier compensation).
fn py_sum(v: &[f64]) -> f64 {
    let (mut f, mut c) = (0.0f64, 0.0f64);
    for &x in v {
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

pub fn read_fa(text: &str) -> Result<Vec<(String, Vec<char>)>, String> {
    let mut seqs = Vec::new();
    let mut name: Option<String> = None;
    let mut buf = String::new();
    for line in splitlines(text) {
        if let Some(rest) = line.strip_prefix('>') {
            if let Some(n) = name.take() {
                seqs.push((n, buf.to_uppercase().chars().collect()));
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
        seqs.push((n, buf.to_uppercase().chars().collect()));
    }
    Ok(seqs)
}

/// Err(message) means Python's `SystemExit("message")` (stderr, exit 1).
pub fn mean_identity(text: &str) -> Result<Outcome, String> {
    let seqs = read_fa(text)?;
    let first = seqs.first().map(|s| s.1.len());
    if first.is_none() || seqs.iter().any(|s| Some(s.1.len()) != first) {
        return Err("alignment sequences have different lengths".into());
    }
    let skip = |c: char| c == '-' || c == 'N';
    let mut pairs = Vec::new();
    for i in 0..seqs.len() {
        for j in i + 1..seqs.len() {
            let (mut m, mut n) = (0u64, 0u64);
            for (&x, &y) in seqs[i].1.iter().zip(&seqs[j].1) {
                if skip(x) || skip(y) {
                    continue;
                }
                n += 1;
                if x == y {
                    m += 1;
                }
            }
            if n > 0 {
                pairs.push(m as f64 / n as f64);
            }
        }
    }
    if pairs.is_empty() {
        return Ok(Outcome::NoPairs("MEAN_PAIRWISE_IDENTITY=NA PAIRS=0".into()));
    }
    let mean = py_sum(&pairs) / pairs.len() as f64;
    Ok(Outcome::Mean(format!(
        "MEAN_PAIRWISE_IDENTITY={mean:.6} PAIRS={}",
        pairs.len()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splitlines_like_python() {
        assert_eq!(splitlines("a\r\nb\rc\n\nd"), vec!["a", "b", "c", "", "d"]);
        assert_eq!(splitlines("a\n"), vec!["a"]);
        assert!(splitlines("").is_empty());
    }
    #[test]
    fn identical_sequences() {
        assert_eq!(
            mean_identity(">x\nACGT\n>y\nacgt\n").unwrap(),
            Outcome::Mean("MEAN_PAIRWISE_IDENTITY=1.000000 PAIRS=1".into())
        );
    }
}

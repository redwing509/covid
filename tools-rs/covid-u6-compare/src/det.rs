//! Rule A of UNIT06-ENGINE-AGREEMENT.md (port of compare/compare_det.py).

use crate::csvread::rows;
use crate::pyfmt::{exp, parse};
use std::fmt::Write as _;

const KEYS: [(&str, f64); 13] = [
    ("A1_R", 1e-9),
    ("A1_abs", 1e-9),
    ("A1_into", 1e-9),
    ("A1_peak_rel", 1e-8),
    ("A1_surf_rel", 1e-8),
    ("A2_R", 1e-6),
    ("A2_abs", 1e-6),
    ("A2_into", 1e-6),
    ("A3_peak_rel", 1e-4),
    ("A4_e2_bal", 1e-9),
    ("A4_e3_bal", 1e-6),
    ("A4_e2_int", 1e-6),
    ("freq_rel", 1e-12),
];

/// Python's two-argument `max(a, b)`: returns `a` unless `b > a`.
fn pmax(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

struct State {
    worst: [f64; 13],
    /// (key index, failures) in first-failure order, like a Python dict.
    fails: Vec<(usize, Vec<(String, f64)>)>,
}

impl State {
    fn chk(&mut self, k: usize, val: f64, tol: f64, ctx: &str) {
        self.worst[k] = pmax(self.worst[k], val);
        // NaN counts as a failure, exactly like `not (val <= tol)` in Python.
        if val
            .partial_cmp(&tol)
            .is_none_or(|o| o == std::cmp::Ordering::Greater)
        {
            match self.fails.iter_mut().find(|(i, _)| *i == k) {
                Some((_, v)) => v.push((ctx.to_string(), val)),
                None => self.fails.push((k, vec![(ctx.to_string(), val)])),
            }
        }
    }
}

fn col<'a>(row: &'a [String], i: usize, ctx: &str) -> Result<&'a str, String> {
    row.get(i)
        .map(String::as_str)
        .ok_or_else(|| format!("IndexError: list index out of range ({ctx}, column {i})"))
}

fn num(row: &[String], i: usize, ctx: &str) -> Result<f64, String> {
    parse(col(row, i, ctx)?)
}

pub struct Outcome {
    pub report: String,
    pub stdout: String,
    pub ok: bool,
}

pub fn run(e1d: &str, e2d: &str, e3d: &str) -> Result<Outcome, String> {
    let mut st = State {
        worst: [0.0; 13],
        fails: Vec::new(),
    };
    let mut depth_mismatch: Vec<String> = Vec::new();
    let mut e2ge1_viol = 0usize;
    let mut nrows = 0usize;
    for s in 0..24 {
        let a = rows(&format!("{e1d}/tmm_s{s:02}.csv"))?;
        let b = rows(&format!("{e2d}/e2_tmm_s{s:02}.csv"))?;
        let c = rows(&format!("{e3d}/e3_tmm_s{s:02}.csv"))?;
        if !(a.len() == b.len() && b.len() == c.len() && c.len() == 366) {
            return Err(format!(
                "AssertionError: ({s}, {}, {}, {})",
                a.len(),
                b.len(),
                c.len()
            ));
        }
        for (i, ((x, y), z)) in a.iter().zip(&b).zip(&c).enumerate() {
            let pre = format!("s{s:02} row{i}");
            let ctx = format!(
                "{pre} f={} th={} {}",
                col(x, 0, &pre)?,
                col(x, 1, &pre)?,
                col(x, 2, &pre)?
            );
            nrows += 1;
            let (x1, y1) = (col(x, 1, &ctx)?, col(y, 1, &ctx)?);
            // Row matching by angle (Codex review of PR 6, t2009u, M2): compare numerically for engine 2 and
            // engine 3. The earlier string prefix match let "3" match "30" and skipped engine 3's angle.
            let z1 = col(z, 1, &ctx)?;
            if !(parse(x1)? == parse(y1)? && parse(x1)? == parse(z1)?) {
                return Err(format!(
                    "AssertionError: {ctx} (angle e1={x1} e2={y1} e3={z1})"
                ));
            }
            let (x2, y2, z2) = (col(x, 2, &ctx)?, col(y, 2, &ctx)?, col(z, 2, &ctx)?);
            if !(x2 == y2 && y2 == z2) {
                return Err("AssertionError".into());
            }
            let f1 = num(x, 0, &ctx)?;
            let fr = pmax(
                (f1 - num(y, 0, &ctx)?).abs() / f1,
                (f1 - num(z, 0, &ctx)?).abs() / f1,
            );
            st.chk(12, fr, 1e-12, &ctx);
            let (e1r, e1a1, e1a2, e1in, e1pk, e1dp, e1sf) = (
                num(x, 3, &ctx)?,
                num(x, 4, &ctx)?,
                num(x, 5, &ctx)?,
                num(x, 6, &ctx)?,
                num(x, 7, &ctx)?,
                num(x, 8, &ctx)?,
                num(x, 9, &ctx)?,
            );
            let (e2r, e2a1, e2a2, e2in, e2pg, e2dg, e2sf, e2pd, e2bal, e2ie) = (
                num(y, 3, &ctx)?,
                num(y, 4, &ctx)?,
                num(y, 5, &ctx)?,
                num(y, 6, &ctx)?,
                num(y, 7, &ctx)?,
                num(y, 8, &ctx)?,
                num(y, 9, &ctx)?,
                num(y, 10, &ctx)?,
                num(y, 12, &ctx)?,
                num(y, 13, &ctx)?,
            );
            let (e3r, e3a1, e3a2, e3in, e3pd, e3bal) = (
                num(z, 3, &ctx)?,
                num(z, 4, &ctx)?,
                num(z, 5, &ctx)?,
                num(z, 6, &ctx)?,
                num(z, 7, &ctx)?,
                num(z, 9, &ctx)?,
            );
            st.chk(0, (e1r - e2r).abs(), 1e-9, &ctx);
            st.chk(
                1,
                pmax((e1a1 - e2a1).abs(), (e1a2 - e2a2).abs()),
                1e-9,
                &ctx,
            );
            st.chk(2, (e1in - e2in).abs(), 1e-9, &ctx);
            if e1pk > 1e-30 {
                st.chk(3, (e1pk - e2pg).abs() / e1pk, 1e-8, &ctx);
            }
            if e1sf > 1e-30 {
                st.chk(4, (e1sf - e2sf).abs() / e1sf, 1e-8, &ctx);
            }
            if (e1dp - e2dg).abs() > 1e-9 {
                depth_mismatch.push(ctx.clone());
            }
            st.chk(5, (e1r - e3r).abs(), 1e-6, &ctx);
            st.chk(
                6,
                pmax((e1a1 - e3a1).abs(), (e1a2 - e3a2).abs()),
                1e-6,
                &ctx,
            );
            st.chk(7, (e1in - e3in).abs(), 1e-6, &ctx);
            if e2pd > 1e-30 {
                st.chk(8, (e2pd - e3pd).abs() / e2pd, 1e-4, &ctx);
            }
            if e2pd < e1pk * (1.0 - 1e-6) {
                e2ge1_viol += 1;
            }
            st.chk(9, e2bal, 1e-9, &ctx);
            st.chk(10, e3bal, 1e-6, &ctx);
            st.chk(11, e2ie, 1e-6, &ctx);
        }
    }
    // A1 requires the grid peak depth to be identical (ties excepted and listed). The outputs carry no tie
    // flag, so a tie cannot be demonstrated here; any depth mismatch fails rule A (Codex review of PR 6, M2).
    // The committed unit 6 data has 0 depth mismatches, so its report is unchanged.
    let ok = st.fails.is_empty() && e2ge1_viol == 0 && depth_mismatch.is_empty();
    let mut r = String::new();
    let _ = write!(
        r,
        "# Rule A (deterministic sweep), {nrows} rows\n\nOVERALL: **{}**\n\n| check | worst value | tolerance | failing rows |\n|---|---|---|---|\n",
        if ok { "PASS" } else { "FAIL" }
    );
    for (k, (name, tol)) in KEYS.iter().enumerate() {
        let nf = st
            .fails
            .iter()
            .find(|(i, _)| *i == k)
            .map_or(0, |(_, v)| v.len());
        let _ = writeln!(
            r,
            "| {name} | {} | {} | {nf} |",
            exp(st.worst[k], 3),
            exp(*tol, 0)
        );
    }
    let _ = writeln!(
        r,
        "\nengine 2 dense peak below engine 1 grid peak x (1-1e-6): {e2ge1_viol} rows"
    );
    let _ = writeln!(
        r,
        "engine 1 vs engine 2 grid peak depth mismatches (>1e-9 m): {}",
        depth_mismatch.len()
    );
    for (k, v) in &st.fails {
        let _ = writeln!(r, "\n## failures {} (first 10 of {})", KEYS[*k].0, v.len());
        let mut sorted: Vec<&(String, f64)> = v.iter().collect();
        // sorted(v, key=lambda t: -t[1]) is stable; NaN keys compare as equal-ish, keep order.
        sorted.sort_by(|p, q| {
            (-p.1)
                .partial_cmp(&-q.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (ctx, val) in sorted.into_iter().take(10) {
            let _ = writeln!(r, "- {ctx}: {}", exp(*val, 3));
        }
    }
    for m in depth_mismatch.iter().take(10) {
        let _ = writeln!(r, "- depth mismatch {m}");
    }
    let head: String = r.chars().take(3000).collect();
    Ok(Outcome {
        stdout: format!("{head}\n"),
        report: r,
        ok,
    })
}

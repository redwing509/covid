//! Rule B of UNIT06-ENGINE-AGREEMENT.md (port of compare/compare_mc.py).

use crate::csvread::rows;
use crate::pyfmt::{fixed, parse, signed_fixed, sum};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

type Runs = BTreeMap<i64, Vec<Vec<Vec<f64>>>>;

fn rd(p: &str) -> Result<Vec<Vec<f64>>, String> {
    rows(p)?
        .into_iter()
        .map(|row| row.iter().map(|v| parse(v)).collect())
        .collect()
}

/// `sorted(glob.glob(os.path.join(dir, prefix + "*.csv")))`.
fn glob_sorted(dir: &str, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.starts_with(prefix) && n.ends_with(".csv") && n.len() >= prefix.len() + 4)
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    let sep = if dir.ends_with('/') || dir.is_empty() {
        ""
    } else {
        "/"
    };
    names
        .into_iter()
        .map(|n| format!("{dir}{sep}{n}"))
        .collect()
}

fn load(d: &str, prefix: &str, ns: usize, stacks: &[i64]) -> Result<Runs, String> {
    let mut out = Runs::new();
    for &s in stacks {
        let fl = glob_sorted(d, &format!("{prefix}{s:02}_seed"));
        if fl.len() < ns {
            return Err(format!(
                "{d} stack {s}: found {} seed files, need {ns}",
                fl.len()
            ));
        }
        let v: Result<Vec<_>, _> = fl[..ns].iter().map(|f| rd(f)).collect();
        out.insert(s, v?);
    }
    Ok(out)
}

/// Input validation added after the Codex review of PR 6 (t2009u, M1). The Python original compares rows by
/// position and maps a zero or non-finite standard error to z = 0, so mismatched frequency grids, NaN values
/// or two constant seed populations with different means could give PASS. These checks reject such inputs
/// (exit 1, like any other input error). Valid inputs, including all committed unit 6 data, are unaffected.
fn validate_inputs(sets: &[(&str, &str, &Runs)], stacks: &[i64]) -> Result<(), String> {
    let mut reference: Option<(i64, Vec<f64>)> = None;
    for (eng, dir, runs) in sets {
        for &s in stacks {
            let Some(files) = runs.get(&s) else { continue };
            for (k, run) in files.iter().enumerate() {
                if run.len() != 61 {
                    return Err(format!(
                        "input error: {eng} {dir} stack {s} seed file {k}: {} frequency rows, expected 61",
                        run.len()
                    ));
                }
                for (fi, row) in run.iter().enumerate() {
                    if let Some(c) = row.iter().position(|v| !v.is_finite()) {
                        return Err(format!(
                            "input error: {eng} {dir} stack {s} seed file {k} freq row {fi} column {c}: non-finite value"
                        ));
                    }
                }
                let grid: Vec<f64> = run.iter().map(|r| r[0]).collect();
                match &reference {
                    None => reference = Some((s, grid)),
                    Some((rs, rg)) => {
                        if let Some(fi) = (0..61).find(|&fi| {
                            let (a, b) = (grid[fi], rg[fi]);
                            (a - b).abs() > 1e-12 * b.abs().max(a.abs())
                        }) {
                            return Err(format!(
                                "input error: {eng} {dir} stack {s} seed file {k}: frequency row {fi} is {} but the reference grid (stack {rs}) has {}",
                                grid[fi], rg[fi]
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn cell(run: &[Vec<f64>], fi: usize, col: usize) -> Result<f64, String> {
    run.get(fi)
        .and_then(|r| r.get(col))
        .copied()
        .ok_or_else(|| "IndexError: list index out of range".to_string())
}

fn stats(d: &Runs, s: i64, fi: usize, col: usize) -> Result<(f64, f64, usize), String> {
    let v: Vec<f64> = d[&s]
        .iter()
        .map(|run| cell(run, fi, col))
        .collect::<Result<_, _>>()?;
    let n = v.len();
    if n == 0 {
        return Err("ZeroDivisionError: division by zero".into());
    }
    if n == 1 {
        return Err("ZeroDivisionError: float division by zero".into());
    }
    // Codex re-check of PR 6 (t2009u): decide "constant" from the raw values, not from a computed sd, because
    // compensated summation can turn 20 copies of one value into a mean one ulp away and a spurious tiny sd.
    let constant = v.iter().all(|x| *x == v[0]);
    let m = if constant {
        v[0]
    } else {
        sum(v.iter().copied()) / n as f64
    };
    let sd = if constant {
        0.0
    } else {
        (sum(v.iter().map(|x| (x - m) * (x - m))) / (n - 1) as f64).sqrt()
    };
    Ok((m, sd, n))
}

struct Res {
    name: &'static str,
    n: usize,
    share: f64,
    mx: f64,
    mz: f64,
    maxrel: f64,
    worst: Option<(i64, usize)>,
    ok: bool,
}

#[allow(clippy::too_many_arguments)]
fn compare(
    a: &Runs,
    ca: [usize; 3],
    b: &Runs,
    cb: [usize; 3],
    name: &'static str,
    stacks: &[i64],
) -> Result<Res, String> {
    let mut zs = Vec::new();
    let mut maxrel = 0.0f64;
    let mut worst = None;
    for &s in stacks {
        for fi in 0..61 {
            for q in 0..3 {
                let (ma, sa, na) = stats(a, s, fi, ca[q])?;
                let (mb, sb, nb) = stats(b, s, fi, cb[q])?;
                let se = (sa * sa / na as f64 + sb * sb / nb as f64).sqrt();
                // se == 0: equal means -> z = 0 (as before); different means -> infinite z, which fails the rule.
                let z = if se > 0.0 {
                    (ma - mb) / se
                } else if ma == mb {
                    0.0
                } else {
                    f64::INFINITY
                };
                zs.push(z);
                if q == 1 && mb != 0.0 {
                    let rel = (ma - mb).abs() / mb.abs();
                    if rel > maxrel {
                        maxrel = rel;
                        worst = Some((s, fi));
                    }
                }
            }
        }
    }
    let n = zs.len();
    if n == 0 {
        return Err("ZeroDivisionError: division by zero".into());
    }
    let big = zs.iter().filter(|z| z.abs() > 3.5).count() as f64 / n as f64;
    let mz = sum(zs.iter().copied()) / n as f64;
    let mut mx = zs[0].abs();
    for z in &zs[1..] {
        if z.abs() > mx {
            mx = z.abs();
        }
    }
    let ok = big <= 0.01 && mx <= 7.0 && mz.abs() <= 0.3;
    Ok(Res {
        name,
        n,
        share: big,
        mx,
        mz,
        maxrel,
        worst,
        ok,
    })
}

pub struct Outcome {
    pub report: String,
    pub stdout: String,
    pub ok: bool,
}

pub fn run(
    e1d: &str,
    e2d: &str,
    e3d: &str,
    k2: usize,
    k3: usize,
    stacks: &[i64],
) -> Result<Outcome, String> {
    let mut d1 = Runs::new();
    for &s in stacks {
        let fl = glob_sorted(e1d, &format!("mc_s{s:02}_seed"));
        if fl.len() != 20 {
            return Err(format!("AssertionError: ({s}, {})", fl.len()));
        }
        let v: Result<Vec<_>, _> = fl.iter().map(|f| rd(f)).collect();
        d1.insert(s, v?);
    }
    let d2 = load(e2d, "e2_mc_s", k2, stacks)?;
    let d3 = load(e3d, "e3_mc_s", k3, stacks)?;
    validate_inputs(
        &[
            ("engine 1", e1d, &d1),
            ("engine 2", e2d, &d2),
            ("engine 3", e3d, &d3),
        ],
        stacks,
    )?;
    // column maps (0-based, after freq col 0)
    let c1_peak = [1, 2, 3];
    let c1_r = [4, 5, 6];
    let c2_peak = [1, 2, 3];
    let c2_r = [4, 5, 6];
    let c2_dense = [10, 11, 12];
    let c3_r = [1, 2, 3];
    let c3_dense = [4, 5, 6];
    let res = [
        compare(
            &d2,
            c2_peak,
            &d1,
            c1_peak,
            "B1 peak(grid): engine2 - engine1",
            stacks,
        )?,
        compare(&d2, c2_r, &d1, c1_r, "B1 R: engine2 - engine1", stacks)?,
        compare(&d3, c3_r, &d1, c1_r, "B2 R: engine3 - engine1", stacks)?,
        compare(
            &d3,
            c3_dense,
            &d2,
            c2_dense,
            "B3 dense peak: engine3 - engine2",
            stacks,
        )?,
        compare(&d3, c3_r, &d2, c2_r, "B3b R: engine3 - engine2", stacks)?,
    ];
    let ok = res.iter().all(|r| r.ok);
    let verdict = |b: bool| if b { "PASS" } else { "FAIL" };
    let mut r = String::new();
    let _ = write!(
        r,
        "# Rule B (Monte Carlo percentile curves)\n\nOVERALL: **{}**  (engine 2: {k2} seeds, engine 3: {k3} seeds, engine 1: 20 seeds)\n\n",
        verdict(ok)
    );
    r.push_str("| comparison | cells | share |z|>3.5 | max |z| | mean z | max rel diff of p50 | verdict |\n|---|---|---|---|---|---|---|\n");
    for x in &res {
        let w = match x.worst {
            Some((s, fi)) => format!("({s}, {fi})"),
            None => "None".into(),
        };
        let _ = writeln!(
            r,
            "| {} | {} | {} % | {} | {} | {} % (stack/freq {w}) | {} |",
            x.name,
            x.n,
            fixed(x.share * 100.0, 2),
            fixed(x.mx, 2),
            signed_fixed(x.mz, 3),
            fixed(x.maxrel * 100.0, 3),
            verdict(x.ok)
        );
    }
    Ok(Outcome {
        stdout: format!("{r}\n"),
        report: r,
        ok,
    })
}

/// `STACKS` env var parsing: `[int(x) for x in env.split(',')]`, default 0..23.
pub fn stacks_from_env(v: Option<String>) -> Result<Vec<i64>, String> {
    match v {
        None => Ok((0..24).collect()),
        Some(s) => s
            .split(',')
            .map(|x| {
                x.trim().parse::<i64>().map_err(|_| {
                    format!("ValueError: invalid literal for int() with base 10: '{x}'")
                })
            })
            .collect(),
    }
}

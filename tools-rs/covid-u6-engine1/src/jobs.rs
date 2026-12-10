//! `tmm_sweep` / `mc_uncertainty` of ccq/analytic_jobs.py and the tmm|mc|summary driver of
//! results/unit-06/engine1-reference/unit06_sar.py.

use std::fs;
use std::path::Path;
use std::time::Instant;

use covid_test01::py::{float_repr, J};

use crate::analytic::layered;
use crate::npy::geomspace;
use crate::tissue::{eps_phys, RHO_CONVENTIONAL_KG_M3};

pub const FMIN: f64 = 6e8;
pub const FMAX: f64 = 6e10;
pub const NF: usize = 61;

pub type Stack = Vec<(String, f64)>;

/// `STACKS` of ccq/refill.py (24 stacks).
pub fn stacks() -> Vec<Stack> {
    let mut v = Vec::new();
    for skin in [
        ("skin_wet", 0.001),
        ("skin_wet", 0.002),
        ("skin_dry", 0.0015),
    ] {
        for fat in [0.003, 0.01, 0.02, 0.035] {
            for ft in ["fat_not_infiltrated", "fat_infiltrated"] {
                v.push(vec![(skin.0.to_string(), skin.1), (ft.to_string(), fat)]);
            }
        }
    }
    v
}

fn s(x: &str) -> J {
    J::Str(x.to_string())
}

fn layers_json(st: &Stack) -> J {
    J::List(
        st.iter()
            .map(|(t, d)| J::List(vec![s(t), J::Float(*d)]))
            .collect(),
    )
}

pub fn layers_from_json(j: &J) -> Stack {
    j.as_list()
        .unwrap_or(&[])
        .iter()
        .map(|l| {
            let l = l.as_list().unwrap();
            (l[0].as_str().unwrap().to_string(), as_f64(&l[1]))
        })
        .collect()
}

pub fn as_f64(j: &J) -> f64 {
    match j {
        J::Float(f) => *f,
        J::Int(i) => *i as f64,
        _ => f64::NAN,
    }
}

pub fn tmm_specs() -> Vec<(String, J)> {
    stacks()
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let spec = J::Obj(vec![
                ("kind".into(), s("tmm_sweep")),
                ("layers".into(), layers_json(st)),
                ("last".into(), s("muscle")),
                ("fmin_hz".into(), J::Float(FMIN)),
                ("fmax_hz".into(), J::Float(FMAX)),
                ("nfreq".into(), J::Int(NF as i64)),
                (
                    "angles_deg".into(),
                    J::List(vec![J::Float(0.0), J::Float(30.0), J::Float(60.0)]),
                ),
                ("pols".into(), J::List(vec![s("TE"), s("TM")])),
            ]);
            (format!("tmm_s{i:02}"), spec)
        })
        .collect()
}

pub fn mc_specs() -> Vec<(String, J)> {
    let mut v = Vec::new();
    for (i, st) in stacks().iter().enumerate() {
        for seed in 0..20 {
            let spec = J::Obj(vec![
                ("kind".into(), s("mc_uncertainty")),
                ("layers".into(), layers_json(st)),
                ("last".into(), s("muscle")),
                ("fmin_hz".into(), J::Float(FMIN)),
                ("fmax_hz".into(), J::Float(FMAX)),
                ("nfreq".into(), J::Int(NF as i64)),
                ("samples".into(), J::Int(500)),
                ("rel_sd".into(), J::Float(0.1)),
                ("thick_sd".into(), J::Float(0.2)),
                ("seed".into(), J::Int(9_000_000 + 100 * i as i64 + seed)),
                ("pol".into(), s("TE")),
                ("angle_deg".into(), J::Float(0.0)),
            ]);
            v.push((format!("mc_s{i:02}_seed{seed:02}"), spec));
        }
    }
    v
}

/// Python csv module quoting (minimal quoting; comma, quote, CR or LF trigger quoting; `"` doubled).
fn csv_field(x: &str) -> String {
    if x.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", x.replace('"', "\"\""))
    } else {
        x.to_string()
    }
}

/// One csv row; the csv module's default lineterminator is `\r\n`.
fn csv_row(fields: &[String]) -> String {
    fields
        .iter()
        .map(|f| csv_field(f))
        .collect::<Vec<_>>()
        .join(",")
        + "\r\n"
}

/// Python `f"{x:g}"` (precision 6).
pub fn fmt_g(x: f64) -> String {
    let e = format!("{x:.5e}");
    let (m, ex) = e.split_once('e').unwrap();
    let ex: i32 = ex.parse().unwrap();
    let strip = |t: &str| -> String {
        if t.contains('.') {
            t.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            t.to_string()
        }
    };
    if !(-4..6).contains(&ex) {
        let sign = if ex < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", strip(m), sign, ex.abs())
    } else {
        strip(&format!("{:.*}", (5 - ex).max(0) as usize, x))
    }
}

fn basename(p: &str) -> String {
    p.split(['/', '\\']).next_back().unwrap_or(p).to_string()
}

pub fn freqs(spec: &J) -> Vec<f64> {
    geomspace(
        as_f64(spec.get("fmin_hz").unwrap()),
        as_f64(spec.get("fmax_hz").unwrap()),
        spec.get("nfreq").unwrap().as_i64().unwrap() as usize,
    )
}

#[derive(Clone)]
pub enum Cell {
    F(f64),
    S(String),
}
impl Cell {
    fn text(&self) -> String {
        match self {
            Cell::F(x) => float_repr(*x),
            Cell::S(t) => t.clone(),
        }
    }
    fn f(&self) -> f64 {
        match self {
            Cell::F(x) => *x,
            Cell::S(_) => f64::NAN,
        }
    }
}

pub fn tmm_sweep(spec: &J, out_path: &str) -> Result<J, String> {
    let lay = layers_from_json(spec.get("layers").unwrap());
    let last = spec.get("last").unwrap().as_str().unwrap().to_string();
    let angles: Vec<f64> = spec
        .get("angles_deg")
        .unwrap()
        .as_list()
        .unwrap()
        .iter()
        .map(as_f64)
        .collect();
    let pols: Vec<String> = spec
        .get("pols")
        .unwrap()
        .as_list()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect();
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    for f in freqs(spec) {
        let mut l = Vec::new();
        for (t, d) in &lay {
            l.push((eps_phys(t, f, 1.0, 1.0)?, *d));
        }
        let lastv = eps_phys(&last, f, 1.0, 1.0)?;
        for &th in &angles {
            for pol in &pols {
                let r = layered(f, &l, lastv, th, pol, 1.0, RHO_CONVENTIONAL_KG_M3);
                let mut row = vec![Cell::F(f), Cell::F(th), Cell::S(pol.clone()), Cell::F(r.r)];
                row.extend(r.absorbed_layers.iter().map(|&x| Cell::F(x)));
                row.extend([
                    Cell::F(r.into_last),
                    Cell::F(r.peak_sar_w_kg),
                    Cell::F(r.peak_sar_depth_m),
                    Cell::F(r.surface_sar_w_kg),
                    Cell::F(r.balance_err),
                    Cell::F(r.integral_err),
                ]);
                rows.push(row);
            }
        }
    }
    let mut hdr: Vec<String> = ["freq_hz", "angle_deg", "pol", "R"]
        .iter()
        .map(|x| x.to_string())
        .collect();
    hdr.extend(
        lay.iter()
            .map(|(t, d)| format!("abs_{t}_{}mm", fmt_g(d * 1e3))),
    );
    hdr.extend([
        format!("into_{last}"),
        "peak_sar_w_kg_per_w_m2".into(),
        "peak_depth_m".into(),
        "surface_sar_w_kg_per_w_m2".into(),
        "balance_err".into(),
        "integral_err".into(),
    ]);
    let csv_path = out_path.replace(".json", ".csv");
    let mut text = csv_row(&hdr);
    for r in &rows {
        text += &csv_row(&r.iter().map(Cell::text).collect::<Vec<_>>());
    }
    fs::write(&csv_path, text).map_err(|e| e.to_string())?;
    let arr: Vec<f64> = rows.iter().map(|r| r[r.len() - 5].f()).collect();
    let mut k = 0;
    for i in 1..arr.len() {
        if arr[i] > arr[k] {
            k = i;
        }
    }
    let max_bal = rows
        .iter()
        .map(|r| r[r.len() - 2].f())
        .fold(f64::NEG_INFINITY, f64::max);
    let at: Vec<J> = rows[k][..3]
        .iter()
        .map(|c| match c {
            Cell::F(x) => J::Float(*x),
            Cell::S(t) => J::Str(t.clone()),
        })
        .collect();
    Ok(J::Obj(vec![
        ("csv".into(), s(&basename(&csv_path))),
        ("rows".into(), J::Int(rows.len() as i64)),
        ("max_peak_sar".into(), J::Float(arr[k])),
        ("max_peak_sar_at".into(), J::List(at)),
        ("max_balance_err".into(), J::Float(max_bal)),
    ]))
}

fn round1(x: f64) -> f64 {
    // Python round(x, 1).
    format!("{x:.1}").parse().unwrap()
}

fn now_stamp() -> String {
    // time.strftime("%F %T") in local time, via the `date` command (no chrono dependency).
    std::process::Command::new("date")
        .args(["+%F %T"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
        .unwrap_or_default()
}

/// `json.dumps(v)` with the default separators (`", "` and `": "`): the format of the job files
/// (`json.dump(doc, f)` in unit06_sar.py). The file writer used to call `covid_test01::py::dumps`, which is
/// `indent=2`, so the files were not byte-identical to the Python's (Codex review of PR 6, S2).
pub fn dumps_compact(v: &J) -> String {
    let mut out = String::new();
    compact(v, &mut out);
    out
}

fn compact(v: &J, out: &mut String) {
    match v {
        J::Obj(o) => {
            out.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&covid_test01::py::dumps(&J::Str(k.clone())));
                out.push_str(": ");
                compact(x, out);
            }
            out.push('}');
        }
        J::List(l) => {
            out.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                compact(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&covid_test01::py::dumps(other)),
    }
}

/// `json.dumps(v, indent=1)`.
pub fn dumps_indent1(v: &J) -> String {
    let mut out = String::new();
    indent(v, 0, &mut out);
    out
}

fn indent(v: &J, level: usize, out: &mut String) {
    let pad = " ".repeat(level + 1);
    let pad0 = " ".repeat(level);
    match v {
        J::Obj(o) if !o.is_empty() => {
            out.push_str("{\n");
            for (i, (k, x)) in o.iter().enumerate() {
                out.push_str(&pad);
                out.push_str(&covid_test01::py::dumps(&J::Str(k.clone())));
                out.push_str(": ");
                indent(x, level + 1, out);
                out.push_str(if i + 1 < o.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad0);
            out.push('}');
        }
        J::List(l) if !l.is_empty() => {
            out.push_str("[\n");
            for (i, x) in l.iter().enumerate() {
                out.push_str(&pad);
                indent(x, level + 1, out);
                out.push_str(if i + 1 < l.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad0);
            out.push(']');
        }
        other => out.push_str(&covid_test01::py::dumps(other)),
    }
}

/// One `tmm` or `mc` job: compute, then write `<name>.json` (and the csv) the way the Python does, through a
/// temporary file. `ps` is the path of the json file. Public so the tests exercise this exact code path.
pub fn run_job(spec: &J, ps: &str) -> Result<(), String> {
    let t = Instant::now();
    let res = if spec.get("kind").and_then(J::as_str) == Some("tmm_sweep") {
        tmm_sweep(spec, ps)?
    } else {
        crate::mc::mc_uncertainty(spec, ps)?
    };
    let sec = round1(t.elapsed().as_secs_f64());
    let doc = J::Obj(vec![
        ("spec".into(), spec.clone()),
        ("result".into(), res),
        ("sec".into(), J::Float(sec)),
        ("model_only".into(), J::Bool(true)),
    ]);
    let tmp = format!("{ps}.tmp");
    fs::write(&tmp, dumps_compact(&doc)).map_err(|e| e.to_string())?;
    fs::rename(&tmp, ps).map_err(|e| e.to_string())?;
    Ok(())
}

/// `result.max_balance_err` of an existing TMM result file. A missing, unreadable or damaged file is an
/// error that names the file (Codex review of PR 6, S3), not a panic.
fn max_balance_err(dir: &str, name: &str) -> Result<f64, String> {
    let path = Path::new(dir).join(format!("{name}.json"));
    let shown = path.display();
    let txt = fs::read_to_string(&path).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let j =
        covid_test01::py::parse_json(&txt).map_err(|e| format!("{shown}: invalid JSON: {e}"))?;
    let v = j
        .get("result")
        .and_then(|r| r.get("max_balance_err"))
        .ok_or_else(|| format!("{shown}: missing result.max_balance_err"))?;
    match v {
        J::Float(_) | J::Int(_) => {
            let x = as_f64(v);
            // An energy-balance error is |1 - R - sum(absorbed) - transmitted|: finite and not negative. A negative
            // value could never trip the upper-bound gate, so it must not pass as "small".
            if x.is_finite() && x >= 0.0 {
                Ok(x)
            } else {
                Err(format!(
                    "{shown}: result.max_balance_err {} is not a finite non-negative number",
                    float_repr(x)
                ))
            }
        }
        _ => Err(format!("{shown}: result.max_balance_err is not a number")),
    }
}

pub fn run(args: &[String]) -> Result<i32, String> {
    if args.len() < 2 {
        return Err("IndexError: list index out of range".into());
    }
    let step = args[0].as_str();
    let out = args[1].as_str();
    if step == "chain" {
        return chain(out);
    }
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    if step == "tmm" || step == "mc" {
        let todo = if step == "tmm" {
            tmm_specs()
        } else {
            mc_specs()
        };
        println!("{} {} jobs {}", now_stamp(), step, todo.len());
        for (name, spec) in todo {
            let p = Path::new(out).join(format!("{name}.json"));
            let ps = p.to_string_lossy().to_string();
            if p.exists() {
                println!("{} {} skip", now_stamp(), name);
                continue;
            }
            run_job(&spec, &ps)?;
            println!("{} {} ok", now_stamp(), name);
        }
        println!("{}_DONE", step.to_uppercase());
    } else if step == "summary" {
        let (h, e) = (6.62607015e-34, 1.602176634e-19);
        let mut sm = vec![
            (
                "photon_energy_eV".to_string(),
                J::Obj(vec![
                    ("f_min".into(), J::Float(FMIN)),
                    ("E_min_eV".into(), J::Float(h * FMIN / e)),
                    ("f_max".into(), J::Float(FMAX)),
                    ("E_max_eV".into(), J::Float(h * FMAX / e)),
                ]),
            ),
            (
                "note".to_string(),
                s("SAR columns are W/kg per W/m^2 incident; model-only; engine 1 of 3"),
            ),
        ];
        let mut bal = Vec::new();
        for (n, _) in tmm_specs() {
            bal.push(max_balance_err(out, &n)?);
        }
        let mb = bal
            .iter()
            .copied()
            .fold(f64::NAN, |a, b| if a.is_nan() || b > a { b } else { a });
        sm.push(("tmm_max_balance_err".into(), J::Float(mb)));
        sm.push(("tmm_jobs".into(), J::Int(bal.len() as i64)));
        let done = mc_specs()
            .iter()
            .filter(|(n, _)| Path::new(out).join(format!("{n}.json")).exists())
            .count();
        sm.push(("mc_jobs_done".into(), J::Int(done as i64)));
        let txt = dumps_indent1(&J::Obj(sm));
        fs::write(Path::new(out).join("SUMMARY.json"), &txt).map_err(|e| e.to_string())?;
        println!("{txt}");
    }
    Ok(0)
}

fn date_tz() -> String {
    // date '+%F %T %Z'
    std::process::Command::new("date")
        .arg("+%F %T %Z")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
        .unwrap_or_default()
}

/// `run.sh` of the engine-1 reference: TMM sweep, gate (24 result files, energy-balance error
/// below 1e-6), Monte Carlo, summary. Exit codes as in run.sh: 3 TMM failed, 4 wrong file count,
/// 5 balance gate, 6 Monte Carlo failed.
fn chain(out: &str) -> Result<i32, String> {
    if run(&["tmm".into(), out.into()]).is_err() {
        println!("s1 FAIL");
        return Ok(3);
    }
    let n = fs::read_dir(out)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("tmm_s") && n.ends_with(".json")
        })
        .count();
    if n != 24 {
        println!("GATE FAIL tmm n={n}");
        return Ok(4);
    }
    let mut m = f64::NEG_INFINITY;
    for (name, _) in tmm_specs() {
        m = m.max(max_balance_err(out, &name)?);
    }
    println!("max_balance_err {}", float_repr(m));
    if m >= 1e-6 {
        println!("GATE FAIL balance");
        return Ok(5);
    }
    println!("GATE PASS s1 {}", date_tz());
    if run(&["mc".into(), out.into()]).is_err() {
        println!("s2 FAIL");
        return Ok(6);
    }
    let rc = match run(&["summary".into(), out.into()]) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    };
    println!("end rc={rc} {}", date_tz());
    Ok(0)
}

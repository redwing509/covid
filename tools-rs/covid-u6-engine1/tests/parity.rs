//! Parity of the Rust port against the original Python (`unit06_sar.py` + ccq) outputs.
//!
//! The golden files in `tests/fixtures/golden` were produced by the original Python on the `mail`
//! server (numpy 2.4.4, glibc 2.39, AVX2+FMA CPU): all 24 TMM sweeps, the seed-00 Monte Carlo run of
//! every stack, and a SUMMARY.json for exactly those files.
//!
//! * `COVID_U6_STRICT=1` (use it on a machine like mail): output must be byte-identical.
//! * default: numbers must agree to 1e-12 relative (+1e-15 absolute), because libm results (pow,
//!   cexp, csqrt, exp) can differ by one ulp between glibc versions; 8 of 8,808 TMM rows differ in
//!   the last digit of R on a glibc 2.41 box.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use covid_test01::py::{parse_json, J};
use covid_u6_engine1::jobs::{mc_specs, tmm_specs};

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden")
}

fn strict() -> bool {
    std::env::var("COVID_U6_STRICT")
        .map(|v| v == "1")
        .unwrap_or(false)
}

fn tempdir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("covid-u6-engine1-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs()) + 1e-15
}

fn cmp_json(a: &J, b: &J, path: &str, errs: &mut Vec<String>) {
    match (a, b) {
        (J::Obj(x), J::Obj(y)) => {
            let kx: Vec<&String> = x.iter().map(|(k, _)| k).filter(|k| *k != "sec").collect();
            let ky: Vec<&String> = y.iter().map(|(k, _)| k).filter(|k| *k != "sec").collect();
            if kx != ky {
                errs.push(format!("{path}: keys {kx:?} vs {ky:?}"));
                return;
            }
            for k in kx {
                cmp_json(
                    a.get(k).unwrap(),
                    b.get(k).unwrap(),
                    &format!("{path}.{k}"),
                    errs,
                );
            }
        }
        (J::List(x), J::List(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                cmp_json(p, q, &format!("{path}[{i}]"), errs);
            }
        }
        (J::Float(x), J::Float(y)) => {
            if !(if strict() {
                x.to_bits() == y.to_bits()
            } else {
                close(*x, *y)
            }) {
                errs.push(format!("{path}: {x:e} vs {y:e}"));
            }
        }
        (J::Int(x), J::Int(y)) if x == y => {}
        (J::Str(x), J::Str(y)) if x == y => {}
        (J::Bool(x), J::Bool(y)) if x == y => {}
        (J::Null, J::Null) => {}
        _ => errs.push(format!("{path}: different values")),
    }
}

fn cmp_csv(got: &str, want: &str, name: &str, errs: &mut Vec<String>) {
    if got == want {
        return;
    }
    if strict() {
        errs.push(format!("{name}: bytes differ"));
        return;
    }
    let (g, w): (Vec<&str>, Vec<&str>) =
        (got.split("\r\n").collect(), want.split("\r\n").collect());
    if g.len() != w.len() {
        errs.push(format!("{name}: {} vs {} lines", g.len(), w.len()));
        return;
    }
    for (i, (lg, lw)) in g.iter().zip(&w).enumerate() {
        let (fg, fw): (Vec<&str>, Vec<&str>) = (lg.split(',').collect(), lw.split(',').collect());
        if fg.len() != fw.len() {
            errs.push(format!("{name}:{i}: field count"));
            continue;
        }
        for (x, y) in fg.iter().zip(&fw) {
            if x == y {
                continue;
            }
            match (x.parse::<f64>(), y.parse::<f64>()) {
                (Ok(a), Ok(b)) if close(a, b) => {}
                _ => errs.push(format!("{name}:{i}: {x} vs {y}")),
            }
        }
    }
}

fn check_job(dir: &Path, name: &str, errs: &mut Vec<String>) {
    let g = golden();
    let got_csv = fs::read_to_string(dir.join(format!("{name}.csv"))).unwrap();
    let want_csv = fs::read_to_string(g.join(format!("{name}.csv"))).unwrap();
    cmp_csv(&got_csv, &want_csv, &format!("{name}.csv"), errs);
    let got = parse_json(&fs::read_to_string(dir.join(format!("{name}.json"))).unwrap()).unwrap();
    let want = parse_json(&fs::read_to_string(g.join(format!("{name}.json"))).unwrap()).unwrap();
    cmp_json(&got, &want, name, errs);
}

#[test]
fn tmm_sweeps_match_python() {
    let out = tempdir("tmm");
    let st = Command::new(env!("CARGO_BIN_EXE_covid-u6-engine1"))
        .args(["tmm", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(st.status.success());
    let stdout = String::from_utf8_lossy(&st.stdout);
    assert!(stdout.contains("tmm jobs 24"), "{stdout}");
    assert!(stdout.trim_end().ends_with("TMM_DONE"));
    let mut errs = Vec::new();
    for (name, _) in tmm_specs() {
        check_job(&out, &name, &mut errs);
    }
    assert!(
        errs.is_empty(),
        "{} differences, first: {:?}",
        errs.len(),
        &errs[..errs.len().min(5)]
    );
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn monte_carlo_seed00_matches_python() {
    let out = tempdir("mc");
    let mut errs = Vec::new();
    let mut n = 0;
    for (name, spec) in mc_specs() {
        if !name.ends_with("_seed00") {
            continue;
        }
        let p = out.join(format!("{name}.json"));
        let res = covid_u6_engine1::mc::mc_uncertainty(&spec, p.to_str().unwrap()).unwrap();
        let doc = J::Obj(vec![
            ("spec".into(), spec),
            ("result".into(), res),
            ("sec".into(), J::Float(0.0)),
            ("model_only".into(), J::Bool(true)),
        ]);
        fs::write(&p, covid_test01::py::dumps(&doc)).unwrap();
        check_job(&out, &name, &mut errs);
        n += 1;
    }
    assert_eq!(n, 24);
    assert!(
        errs.is_empty(),
        "{} differences, first: {:?}",
        errs.len(),
        &errs[..errs.len().min(5)]
    );
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn summary_matches_python() {
    let out = tempdir("summary");
    let g = golden();
    for (name, _) in tmm_specs().into_iter().chain(
        mc_specs()
            .into_iter()
            .filter(|(n, _)| n.ends_with("_seed00")),
    ) {
        fs::copy(
            g.join(format!("{name}.json")),
            out.join(format!("{name}.json")),
        )
        .unwrap();
    }
    let st = Command::new(env!("CARGO_BIN_EXE_covid-u6-engine1"))
        .args(["summary", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(st.status.success());
    let got = fs::read_to_string(out.join("SUMMARY.json")).unwrap();
    let want = fs::read_to_string(g.join("SUMMARY.json")).unwrap();
    assert_eq!(got, want);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn stack_table_matches_refill_py() {
    let specs = tmm_specs();
    assert_eq!(specs.len(), 24);
    assert_eq!(mc_specs().len(), 480);
    // spot check names and the seed formula 9_000_000 + 100 * i + seed
    assert_eq!(mc_specs()[41].0, "mc_s02_seed01");
    let spec = &mc_specs()[41].1;
    assert_eq!(spec.get("seed").unwrap().as_i64(), Some(9_000_201));
}

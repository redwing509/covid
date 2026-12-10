//! Parity of the Rust port against the original Python (`unit06_sar.py` + ccq) outputs.
//!
//! The golden files in `tests/fixtures/golden` were produced by the original Python on the `mail`
//! server (numpy 2.4.4, glibc 2.39, AVX2+FMA CPU): all 24 TMM sweeps, the seed-00 Monte Carlo run of
//! every stack, and a SUMMARY.json for exactly those files.
//!
//! * `COVID_U6_STRICT=1` (use it on a machine like mail): output must be byte-identical: the CSV files, and the
//!   JSON files as text after the `"sec"` timing value is normalized. The TMM test goes through the command-line
//!   binary; the Monte Carlo test calls `jobs::run_job`, the function the `mc` step runs for each job (it runs the
//!   seed-00 job of each stack, not all 480).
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
    let got_txt = fs::read_to_string(dir.join(format!("{name}.json"))).unwrap();
    let want_txt = fs::read_to_string(g.join(format!("{name}.json"))).unwrap();
    if strict() && normalize_sec(&got_txt) != normalize_sec(&want_txt) {
        errs.push(format!("{name}.json: bytes differ (after normalizing sec)"));
    }
    // Even where numbers may differ in the last digit, the text layout (separators, key order, strings) must
    // be the Python's: compare the text with every number replaced by N.
    if skeleton(&got_txt) != skeleton(&want_txt) {
        errs.push(format!("{name}.json: layout differs from the Python's"));
    }
    let got = parse_json(&got_txt).unwrap();
    let want = parse_json(&want_txt).unwrap();
    cmp_json(&got, &want, name, errs);
}

/// The JSON text with each number outside a string replaced by `N`.
fn skeleton(txt: &str) -> String {
    let mut out = String::new();
    let (mut in_str, mut esc, mut in_num) = (false, false, false);
    for c in txt.chars() {
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c.is_ascii_digit()
            || (in_num && matches!(c, '.' | 'e' | 'E' | '+' | '-'))
            || (!in_num && c == '-')
        {
            if !in_num {
                out.push('N');
            }
            in_num = true;
            continue;
        }
        in_num = false;
        if c == '"' {
            in_str = true;
        }
        out.push(c);
    }
    out
}

/// Replace the value of the `"sec": <number>` timing field, the only part of a job file that is not
/// reproducible, so that strict mode can compare the JSON text byte for byte.
fn normalize_sec(txt: &str) -> String {
    let key = "\"sec\": ";
    let i = txt.find(key).expect("sec field") + key.len();
    let n = txt[i..].find([',', '}']).expect("end of sec value");
    format!("{}0{}", &txt[..i], &txt[i + n..])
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
        covid_u6_engine1::jobs::run_job(&spec, p.to_str().unwrap()).unwrap();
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

fn copy_tmm_goldens(out: &Path) {
    let g = golden();
    for (name, _) in tmm_specs() {
        fs::copy(
            g.join(format!("{name}.json")),
            out.join(format!("{name}.json")),
        )
        .unwrap();
    }
}

#[test]
fn summary_and_chain_report_damaged_result_files() {
    let bin = env!("CARGO_BIN_EXE_covid-u6-engine1");
    for (tag, damage, needle) in [
        (
            "nofield",
            r#"{"spec": {}, "result": {}}"#,
            "missing result.max_balance_err",
        ),
        (
            "noresult",
            r#"{"spec": {}}"#,
            "missing result.max_balance_err",
        ),
        (
            "text",
            r#"{"result": {"max_balance_err": "x"}}"#,
            "is not a number",
        ),
        ("broken", "{not json", "invalid JSON"),
        (
            "negative",
            r#"{"result": {"max_balance_err": -1}}"#,
            "not a finite non-negative",
        ),
        (
            "neginf",
            r#"{"result": {"max_balance_err": -1e999}}"#,
            "not a finite non-negative",
        ),
        (
            "posinf",
            r#"{"result": {"max_balance_err": 1e999}}"#,
            "not a finite non-negative",
        ),
    ] {
        for step in ["summary", "chain"] {
            let out = tempdir(&format!("{step}-{tag}"));
            copy_tmm_goldens(&out);
            fs::write(out.join("tmm_s03.json"), damage).unwrap();
            let o = Command::new(bin)
                .args([step, out.to_str().unwrap()])
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&o.stderr);
            assert_eq!(o.status.code(), Some(1), "{step} {tag}: {err}");
            assert!(
                err.contains("tmm_s03.json") && err.contains(needle),
                "{step} {tag}: {err}"
            );
            assert!(!err.contains("panicked"), "{step} {tag}: {err}");
            let _ = fs::remove_dir_all(&out);
        }
    }
    // a missing file is named too
    let out = tempdir("summary-missing");
    copy_tmm_goldens(&out);
    fs::remove_file(out.join("tmm_s07.json")).unwrap();
    let o = Command::new(bin)
        .args(["summary", out.to_str().unwrap()])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(
        err.contains("tmm_s07.json") && err.contains("cannot read"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&out);
}

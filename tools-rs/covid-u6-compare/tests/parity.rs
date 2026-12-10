//! Parity tests: the Rust binary must reproduce, byte for byte, the report, stdout
//! and exit code that the original Python scripts produced on the same inputs
//! (golden files written from compare_det.py / compare_mc.py, now removed; see ../PARITY-FIXTURES.md).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn fixtures() -> PathBuf {
    crate_dir().join("tests/fixtures")
}
fn sweep(engine: u8) -> PathBuf {
    crate_dir().join(format!(
        "../../results/unit-06/outputs/engine{engine}-sweep"
    ))
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for e in fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        fs::copy(e.path(), dst.join(e.file_name())).unwrap();
    }
}

/// Same edits as the awk step of the (removed) regen-golden.sh that wrote the goldens.
fn perturb(spec: &Path, root: &Path) {
    for line in fs::read_to_string(spec).unwrap().lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let p: Vec<&str> = line.split('\t').collect();
        let (eng, file, row, col, val) = (p[0], p[1], p[2], p[3].parse::<usize>().unwrap(), p[4]);
        let path = root.join(eng).join(file);
        let text = fs::read_to_string(&path).unwrap();
        let mut out = String::new();
        for (i, l) in text.lines().enumerate() {
            let hit = if row == "*" {
                i >= 1
            } else {
                i == row.parse::<usize>().unwrap() + 1
            };
            if hit {
                let mut f: Vec<&str> = l.split(',').collect();
                f[col] = val;
                out.push_str(&f.join(","));
            } else {
                out.push_str(l);
            }
            out.push('\n');
        }
        fs::write(&path, out).unwrap();
    }
}

fn tmp(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn check(tag: &str, args: &[&str], stacks: Option<&str>, e: [&Path; 3], out: &Path) {
    let report = out.join(format!("{tag}.md"));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_covid-u6-compare"));
    cmd.arg(args[0]).args(e).arg(&report).args(&args[1..]);
    match stacks {
        Some(s) => cmd.env("STACKS", s),
        None => cmd.env_remove("STACKS"),
    };
    let o = cmd.output().unwrap();
    let g = fixtures().join("golden");
    let want_md = fs::read(g.join(format!("{tag}.md"))).unwrap();
    let want_out = fs::read(g.join(format!("{tag}.stdout"))).unwrap();
    let want_rc: i32 = fs::read_to_string(g.join(format!("{tag}.rc")))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        fs::read(&report).unwrap(),
        want_md,
        "{tag}: report differs from Python"
    );
    assert_eq!(o.stdout, want_out, "{tag}: stdout differs from Python");
    assert_eq!(
        o.status.code(),
        Some(want_rc),
        "{tag}: exit code differs from Python"
    );
}

#[test]
fn det_real_matches_python() {
    let out = tmp("det-real");
    check(
        "det-real",
        &["det"],
        None,
        [&fixtures().join("e1-tmm"), &sweep(2), &sweep(3)],
        &out,
    );
}

#[test]
fn det_fail_matches_python() {
    let root = tmp("det-fail");
    copy_dir(&fixtures().join("e1-tmm"), &root.join("e1"));
    copy_dir(&sweep(2), &root.join("e2"));
    copy_dir(&sweep(3), &root.join("e3"));
    perturb(&fixtures().join("perturb-det.tsv"), &root);
    check(
        "det-fail",
        &["det"],
        None,
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root,
    );
}

#[test]
fn mc_real_matches_python() {
    let m = fixtures().join("mc");
    let out = tmp("mc-real");
    check(
        "mc-real",
        &["mc"],
        Some("0"),
        [&m.join("e1"), &m.join("e2"), &m.join("e3")],
        &out,
    );
}

#[test]
fn mc_seed_subset_matches_python() {
    let m = fixtures().join("mc");
    let out = tmp("mc-k5k7");
    check(
        "mc-k5k7",
        &["mc", "5", "7"],
        Some("0"),
        [&m.join("e1"), &m.join("e2"), &m.join("e3")],
        &out,
    );
}

#[test]
fn mc_fail_matches_python() {
    let root = tmp("mc-fail");
    for e in ["e1", "e2", "e3"] {
        copy_dir(&fixtures().join("mc").join(e), &root.join(e));
    }
    perturb(&fixtures().join("perturb-mc.tsv"), &root);
    check(
        "mc-fail",
        &["mc"],
        Some("0"),
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root,
    );
}

#[test]
fn mc_missing_seeds_is_an_error() {
    let m = fixtures().join("mc");
    let out = tmp("mc-missing");
    let o = Command::new(env!("CARGO_BIN_EXE_covid-u6-compare"))
        .args(["mc"])
        .args([m.join("e1"), m.join("e2"), m.join("e3"), out.join("r.md")])
        .args(["21", "20"])
        .env("STACKS", "0")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("found 20 seed files, need 21"));
}

// ---- Regression tests for the Codex review of PR 6 (t2009u): M1 (rule B input validation) and M2 (rule A row matching, depth).

fn run_bin(
    args: &[&str],
    e: [&Path; 3],
    report: &Path,
    stacks: &str,
) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_covid-u6-compare"))
        .arg(args[0])
        .args(e)
        .arg(report)
        .args(&args[1..])
        .env("STACKS", stacks)
        .output()
        .unwrap();
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

fn csv_files(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().map(|x| x == "csv").unwrap_or(false))
        .collect();
    v.sort();
    v
}

/// Apply `f(row_index_without_header, fields)` to every data row of every CSV in `d`.
fn edit_rows(d: &Path, mut f: impl FnMut(usize, &mut Vec<String>)) {
    for p in csv_files(d) {
        let text = fs::read_to_string(&p).unwrap();
        let mut out = String::new();
        for (i, l) in text.lines().enumerate() {
            if i == 0 || l.is_empty() {
                out.push_str(l);
            } else {
                let mut fields: Vec<String> = l.split(',').map(str::to_string).collect();
                f(i - 1, &mut fields);
                out.push_str(&fields.join(","));
            }
            out.push('\n');
        }
        fs::write(&p, out).unwrap();
    }
}

fn mc_copy(name: &str) -> PathBuf {
    let root = tmp(name);
    for e in ["e1", "e2", "e3"] {
        copy_dir(&fixtures().join("mc").join(e), &root.join(e));
    }
    root
}

#[test]
fn m1_mc_constant_unequal_populations_fail() {
    let root = mc_copy("m1-const");
    // engine 1 and engine 2: every seed identical (sd = 0); engine 2 values doubled (means differ by 100 %).
    let e1_first = fs::read_to_string(&csv_files(&root.join("e1"))[0]).unwrap();
    for p in csv_files(&root.join("e1")) {
        fs::write(&p, &e1_first).unwrap();
    }
    let e2_first = fs::read_to_string(&csv_files(&root.join("e2"))[0]).unwrap();
    let mut lines: Vec<String> = e2_first.lines().map(str::to_string).collect();
    for l in lines.iter_mut().skip(1) {
        let f: Vec<&str> = l.split(',').collect();
        let mut g = vec![f[0].to_string()];
        for v in &f[1..] {
            g.push(format!("{:?}", 2.0 * v.parse::<f64>().unwrap()));
        }
        *l = g.join(",");
    }
    let doubled = lines.join("\n") + "\n";
    for p in csv_files(&root.join("e2")) {
        fs::write(&p, &doubled).unwrap();
    }
    let (rc, out, err) = run_bin(
        &["mc"],
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root.join("r.md"),
        "0",
    );
    assert_eq!(rc, Some(1), "stdout: {out} stderr: {err}");
    assert!(out.contains("OVERALL: **FAIL**"), "{out}");
}

#[test]
fn m1_mc_nan_is_an_input_error() {
    let root = mc_copy("m1-nan");
    let p = csv_files(&root.join("e2"))[0].clone();
    let text = fs::read_to_string(&p).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut f: Vec<String> = lines[3].split(',').map(str::to_string).collect();
    f[2] = "nan".into();
    lines[3] = f.join(",");
    fs::write(&p, lines.join("\n") + "\n").unwrap();
    let (rc, _, err) = run_bin(
        &["mc"],
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root.join("r.md"),
        "0",
    );
    assert_eq!(rc, Some(1));
    assert!(err.contains("non-finite value"), "{err}");
}

#[test]
fn m1_mc_shifted_frequency_grid_is_an_input_error() {
    let root = mc_copy("m1-grid");
    edit_rows(&root.join("e3"), |_, f| {
        let v: f64 = f[0].parse().unwrap();
        f[0] = format!("{:?}", v * 1.01);
    });
    let (rc, _, err) = run_bin(
        &["mc"],
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root.join("r.md"),
        "0",
    );
    assert_eq!(rc, Some(1));
    assert!(err.contains("frequency row"), "{err}");
}

fn det_copy(name: &str) -> PathBuf {
    let root = tmp(name);
    copy_dir(&fixtures().join("e1-tmm"), &root.join("e1"));
    copy_dir(&sweep(2), &root.join("e2"));
    copy_dir(&sweep(3), &root.join("e3"));
    root
}

#[test]
fn m2_det_engine3_angle_mismatch_is_an_error() {
    let root = det_copy("m2-angle");
    edit_rows(&root.join("e3"), |_, f| {
        if f[1] == "30" || f[1] == "30.0" {
            f[1] = "3".into();
        }
    });
    let (rc, _, err) = run_bin(
        &["det"],
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root.join("r.md"),
        "0",
    );
    assert_eq!(rc, Some(1));
    assert!(err.contains("angle e1="), "{err}");
}

#[test]
fn m2_det_depth_mismatch_fails_rule_a() {
    let root = det_copy("m2-depth");
    edit_rows(&root.join("e2"), |i, f| {
        if i == 4 {
            let v: f64 = f[8].parse().unwrap();
            f[8] = format!("{:?}", v + 0.001);
        }
    });
    let (rc, out, _) = run_bin(
        &["det"],
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root.join("r.md"),
        "0",
    );
    assert_eq!(rc, Some(1));
    assert!(out.contains("OVERALL: **FAIL**"), "{out}");
    assert!(
        out.contains("grid peak depth mismatches (>1e-9 m): 24"),
        "{out}"
    );
}

#[test]
fn m1_mc_adjacent_float_constants_fail() {
    // Codex re-check: 20 copies each of two adjacent floats whose compensated means collide.
    let root = mc_copy("m1-adjacent");
    let set_const = |d: &Path, val: &str| {
        for p in csv_files(d) {
            let text = fs::read_to_string(&p).unwrap();
            let mut out = String::new();
            for (i, l) in text.lines().enumerate() {
                if i == 0 {
                    out.push_str(l);
                } else {
                    let f: Vec<&str> = l.split(',').collect();
                    let mut g = vec![f[0].to_string()];
                    for _ in &f[1..] {
                        g.push(val.to_string());
                    }
                    out.push_str(&g.join(","));
                }
                out.push('\n');
            }
            fs::write(&p, out).unwrap();
        }
    };
    set_const(&root.join("e1"), "0.10020000000000001");
    set_const(&root.join("e2"), "0.10020000000000003");
    let (rc, out, err) = run_bin(
        &["mc"],
        [&root.join("e1"), &root.join("e2"), &root.join("e3")],
        &root.join("r.md"),
        "0",
    );
    assert_eq!(rc, Some(1), "stdout: {out} stderr: {err}");
    assert!(
        out.contains("| B1 peak(grid): engine2 - engine1 |"),
        "{out}"
    );
    let line = out
        .lines()
        .find(|l| l.starts_with("| B1 peak(grid)"))
        .unwrap();
    assert!(line.ends_with("| FAIL |"), "{line}");
}

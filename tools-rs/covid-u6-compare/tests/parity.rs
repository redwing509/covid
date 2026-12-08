//! Parity tests: the Rust binary must reproduce, byte for byte, the report, stdout
//! and exit code that the original Python scripts produced on the same inputs
//! (golden files written by tests/regen-golden.sh from compare_det.py / compare_mc.py).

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

/// Same edits as the awk step in regen-golden.sh.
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

//! Parity: for each fixture case, the Rust binary must leave exactly the same files (BLAST-SUMMARY.json,
//! TRIM-INFO.json, commands.log, FASTA work files, IQ-TREE copies), stdout, stderr and exit code as the
//! original tools/test01_run.py did (committed golden bundles, same fake tools; see ../PARITY-FIXTURES.md).
//! Paths are normalized to @ROOT@ / @CRATE@. The one intended difference: the identity-gate line in
//! commands.log names the Rust gate (`$ covid-pairwise-identity <aln>`) instead of `python3 identity-gate-script.py`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn copy_tree(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for e in fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy_tree(&p, &dst.join(e.file_name()));
        } else {
            fs::copy(&p, dst.join(e.file_name())).unwrap();
        }
    }
}

fn files(dir: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir.join(rel)) else {
        return;
    };
    for e in rd {
        let e = e.unwrap();
        let r = format!("{rel}/{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            if !r.ends_with("/blast-db") {
                files(dir, &r, out);
            }
        } else {
            out.push(r);
        }
    }
}

fn bundle(root: &Path, stdout: &str, stderr: &str, rc: i32) -> String {
    let (rs, cs) = (
        root.display().to_string(),
        crate_dir().display().to_string(),
    );
    let norm = |t: &str| t.replace(&rs, "@ROOT@").replace(&cs, "@CRATE@");
    let mut b = String::new();
    for (k, v) in [
        ("stdout", stdout.to_string()),
        ("stderr", stderr.to_string()),
        ("rc", format!("{rc}\n")),
    ] {
        b.push_str(&format!("=== {k}\n{}", norm(&v)));
    }
    let mut fl = Vec::new();
    files(root, "results", &mut fl);
    files(root, "data/raw/test-01/work", &mut fl);
    fl.sort();
    for f in fl {
        let t = fs::read_to_string(root.join(&f)).unwrap();
        let mut t = norm(&t);
        if !t.is_empty() && !t.ends_with('\n') {
            t.push('\n');
        }
        b.push_str(&format!("=== {f}\n{t}<<EOF>>\n"));
    }
    b
}

#[test]
fn every_case_matches_python() {
    let cr = crate_dir();
    let fx = cr.join("tests/fixtures");
    let mut n = 0;
    let mut names: Vec<_> = fs::read_dir(fx.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    for case in names {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("t01-{name}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        copy_tree(&fx.join("data"), &root.join("data"));
        let sel = fx
            .join("selection")
            .join(fs::read_to_string(case.join("selection")).unwrap().trim());
        let o = Command::new(env!("CARGO_BIN_EXE_covid-test01"))
            .arg(&sel)
            .arg(&root)
            .current_dir(&root)
            .env("FAKE_CASE", &case)
            .env("COVID_TOOLS_BIN", cr.join("tests/fake-bin"))
            .output()
            .unwrap();
        let got = bundle(
            &root,
            &String::from_utf8_lossy(&o.stdout),
            &String::from_utf8_lossy(&o.stderr),
            o.status.code().unwrap_or(-1),
        );
        let want = fs::read_to_string(fx.join("golden").join(format!("{name}.txt"))).unwrap();
        if got != want {
            let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.got.txt"));
            fs::write(&p, &got).unwrap();
            panic!("{name}: differs from Python; see {}", p.display());
        }
        n += 1;
    }
    assert_eq!(n, 20);
}

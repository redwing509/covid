//! Parity: for each fixture case (tests/fixtures/base plus the case's overlay/), the Rust binary must leave the
//! same files under results/test-01/q17 (SUMMARY.json, method2.json, method3.json, method3-pairs.json,
//! commands.log, TRIM-INFO.json, FASTA work files, IQ-TREE copies), the same stdout, stderr and exit code as the
//! original tools/q17_run.py did (committed golden bundles, same fake tools; see ../PARITY-FIXTURES.md).
//! Normalized on both sides: paths (@ROOT@/@CRATE@) and run timestamps (@NOW@). Intended differences: the
//! identity gate is `covid-pairwise-identity <aln>` (in-process) instead of `python3 identity-gate-script.py
//! <aln>`, and no copy of identity-gate-script.py is written.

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
            files(dir, &r, out);
        } else {
            out.push(r);
        }
    }
}

fn now_line(line: &str) -> String {
    for p in ["# Q-17 start ", "# Q-17 end "] {
        if let Some(rest) = line.strip_prefix(p) {
            let tail = rest
                .find(" verification=")
                .map(|i| &rest[i..])
                .unwrap_or("");
            return format!("{p}@NOW@{tail}");
        }
    }
    let k = "\"written_at\": \"";
    if let Some(i) = line.find(k) {
        let after = &line[i + k.len()..];
        if let Some(j) = after.find('"') {
            return format!("{}@NOW@{}", &line[..i + k.len()], &after[j..]);
        }
    }
    line.to_string()
}

fn bundle(root: &Path, case: &Path, stdout: &str, stderr: &str, rc: i32) -> String {
    let (rs, cs) = (
        root.display().to_string(),
        crate_dir().display().to_string(),
    );
    let norm = |t: &str| {
        let t = t.replace(&rs, "@ROOT@").replace(&cs, "@CRATE@");
        let mut o: String = t
            .split_inclusive('\n')
            .map(|l| {
                let (body, nl) = l.strip_suffix('\n').map(|b| (b, "\n")).unwrap_or((l, ""));
                now_line(body) + nl
            })
            .collect();
        if !o.is_empty() && !o.ends_with('\n') {
            o.push('\n');
        }
        o
    };
    let mut b = String::new();
    for (k, v) in [
        ("stdout", stdout.to_string()),
        ("stderr", stderr.to_string()),
        ("rc", format!("{rc}\n")),
    ] {
        b.push_str(&format!("=== {k}\n{}", norm(&v)));
    }
    let mut fl = Vec::new();
    files(root, "results/test-01/q17", &mut fl);
    fl.sort();
    for f in fl {
        let raw = fs::read(root.join(&f)).unwrap();
        let body = if f.ends_with("/method3-pairs.json") && !case.join("full-pairs").exists() {
            format!(
                "sha256={} bytes={}\n",
                covid_q17::sha256::hex(&raw),
                raw.len()
            )
        } else {
            norm(&String::from_utf8(raw).unwrap())
        };
        b.push_str(&format!("=== {f}\n{body}<<EOF>>\n"));
    }
    b
}

#[test]
fn every_case_matches_python() {
    let cr = crate_dir();
    let fx = cr.join("tests/fixtures");
    let mut names: Vec<_> = fs::read_dir(fx.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    let mut bad = Vec::new();
    for case in &names {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("q17-{name}"));
        let _ = fs::remove_dir_all(&root);
        copy_tree(&fx.join("base"), &root);
        if case.join("overlay").is_dir() {
            copy_tree(&case.join("overlay"), &root);
        }
        let o = Command::new(env!("CARGO_BIN_EXE_covid-q17"))
            .current_dir(&root)
            .env("Q17_ROOT", &root)
            .env_remove("Q17_RESULT_DIR")
            .env("FAKE_CASE", case)
            .env("COVID_TOOLS_BIN", cr.join("tests/fake-bin"))
            .output()
            .unwrap();
        let got = bundle(
            &root,
            case,
            &String::from_utf8_lossy(&o.stdout),
            &String::from_utf8_lossy(&o.stderr),
            o.status.code().unwrap_or(-1),
        );
        let want = fs::read_to_string(fx.join("golden").join(format!("{name}.txt"))).unwrap();
        if got != want {
            let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.got.txt"));
            fs::write(&p, &got).unwrap();
            bad.push(format!("{name} (see {})", p.display()));
        }
    }
    assert!(bad.is_empty(), "differs from Python: {bad:#?}");
    assert_eq!(names.len(), 44);
}

#[test]
fn clock_matches_c_library_format() {
    // `date` uses the same strftime format string and the C library, as the Python runner's `_now()` did
    // (strftime("%Y-%m-%d %I:%M %p %Z")). The minute can roll over between the two calls, so allow either side.
    let ours = covid_q17::clock::now();
    let date = Command::new("date").arg("+%Y-%m-%d %I:%M %p %Z").output();
    if let Ok(p) = date {
        let theirs = String::from_utf8_lossy(&p.stdout).trim().to_string();
        let ours2 = covid_q17::clock::now();
        assert!(theirs == ours || theirs == ours2, "{theirs} vs {ours}");
    }
}

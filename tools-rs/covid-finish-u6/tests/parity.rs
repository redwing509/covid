//! Corrected failure behaviour (Codex review of PR 6, t2009u, M3): the three failure cases
//! (compare-exit-2, compare-fails, rsync-fails) compare against corrected goldens; the shell script's own output
//! for them is kept in tests/fixtures/shell-golden/. The five successful cases still match the shell script.
//! Parity: for each case, covid-finish-u6 must leave the same FINISH.log, run-e2-mc contents, stdout, stderr
//! and exit code, and make the same ssh/rsync/sleep calls, as the original finish-unit06.sh (golden output
//! from tests/regen-golden.sh). Both use the same fake ssh, rsync, sleep and compare; the golden's
//! `python3 .../compare_mc.py` corresponds to `covid-u6-compare mc` here (the compare program itself is
//! tested in the covid-u6-compare crate). Log timestamps are normalized.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn stamp(line: &str) -> String {
    let b = line.as_bytes();
    let shape = |i: usize, c: u8| match c {
        b'd' => b[i].is_ascii_digit(),
        b'-' | b':' | b' ' => b[i] == c,
        _ => false,
    };
    let pat = b"dddd-dd-dd dd:dd:dd ";
    if b.len() > 24 && pat.iter().enumerate().all(|(i, &c)| shape(i, c)) {
        let rest = &line[20..];
        if let Some(k) = rest.find(' ') {
            return format!("@STAMP@ {}", &rest[k + 1..]);
        }
    }
    line.to_string()
}

fn bundle(root: &Path, out: &Path, state: &Path) -> String {
    let norm = |t: String| {
        let t = t
            .replace(&root.display().to_string(), "@DIR@")
            .replace(&crate_dir().display().to_string(), "@CRATE@");
        let mut o: String = t
            .split_inclusive('\n')
            .map(|l| {
                let (body, nl) = l.strip_suffix('\n').map(|b| (b, "\n")).unwrap_or((l, ""));
                stamp(body) + nl
            })
            .collect();
        if o.is_empty() && !t.is_empty() {
            o = t;
        }
        o
    };
    let rd = |p: PathBuf| fs::read_to_string(p).unwrap_or_default();
    let mut b = String::new();
    for f in ["stdout", "stderr", "rc"] {
        b.push_str(&format!("=== {f}\n{}", norm(rd(out.join(f)))));
    }
    b.push_str(&format!(
        "=== FINISH.log\n{}",
        norm(rd(root.join("FINISH.log")))
    ));
    let mut e2: Vec<String> = fs::read_dir(root.join("run-e2-mc"))
        .map(|r| {
            r.map(|e| e.unwrap().file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    e2.sort();
    b.push_str("=== run-e2-mc\n");
    for e in e2 {
        b.push_str(&format!("{e}\n"));
    }
    b.push_str(&format!("=== calls\n{}", norm(rd(state.join("calls.log")))));
    b
}

#[test]
fn every_case_matches_shell() {
    let cr = crate_dir();
    let fx = cr.join("tests/fixtures");
    let fake = cr.join("tests/fake-bin");
    let path = format!("{}:{}", fake.display(), std::env::var("PATH").unwrap());
    let mut names: Vec<_> = fs::read_dir(fx.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    let mut bad = Vec::new();
    for case in &names {
        let name = case.file_name().unwrap().to_string_lossy().to_string();
        let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fu6-{name}"));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("dir");
        let out = base.join("out");
        let state = base.join("state");
        fs::create_dir_all(root.join("run-e3-mc")).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::create_dir_all(&state).unwrap();
        let n: i64 = fs::read_to_string(case.join("e3-csvs"))
            .map(|s| s.trim().parse().unwrap())
            .unwrap_or(0);
        for i in 1..=n {
            fs::write(root.join(format!("run-e3-mc/x{i}.csv")), "").unwrap();
        }
        let o = Command::new(env!("CARGO_BIN_EXE_covid-finish-u6"))
            .env("PATH", &path)
            .env("FINISH_DIR", &root)
            .env("FINISH_POLL_SECS", "600")
            .env("COVID_U6_COMPARE", fake.join("fake-u6-compare"))
            .env("FAKE_CASE", case)
            .env("FAKE_STATE", &state)
            .output()
            .unwrap();
        fs::write(out.join("stdout"), &o.stdout).unwrap();
        fs::write(out.join("stderr"), &o.stderr).unwrap();
        fs::write(
            out.join("rc"),
            format!("{}\n", o.status.code().unwrap_or(-1)),
        )
        .unwrap();
        let got = bundle(&root, &out, &state);
        let want = fs::read_to_string(fx.join("golden").join(format!("{name}.txt"))).unwrap();
        if got != want {
            fs::write(base.join("got.txt"), &got).unwrap();
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "differs from the shell script: {bad:?}");
    assert_eq!(names.len(), 8);
}

//! Command-line behaviour added for the Codex review of PR 6 (S1, S3): resume checks the run
//! configuration and file completeness; bad arguments give a nonzero status and a message, not a panic.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_unit06-e3");
const X: &str = "e3";

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .env_remove("U06_ADOPT_EXISTING")
        .output()
        .unwrap()
}

fn tmp(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("{X}-cli-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    p
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

#[test]
fn bad_arguments_fail_with_a_message() {
    for (args, needle) in [
        (vec!["mc"], "OUT"),
        (vec!["mc", "o", "x", "1", "1"], "SEEDS 'x'"),
        (vec!["mc", "o", "1", "1.5", "1"], "SAMPLES '1.5'"),
        (vec!["mc", "o", "1", "1"], "THREADS"),
        (vec!["mc", "o", "1", "1", "1", "-3"], "SEED0 '-3'"),
        (vec!["mc", "o", "0", "1", "1"], "at least 1"),
        (vec!["mc", "o", "1", "0", "1"], "at least 1"),
        (vec!["mc", "o", "1", "1", "1", "1000"], "must not exceed"),
        (
            vec!["mc", "o", "2", "1", "1", "18446744073709551615"],
            "must not exceed",
        ),
        (vec!["mc", "o", "1001", "1", "1"], "must not exceed"),
        (vec!["sweep"], "OUT"),
        (vec!["sweep", "o", "z"], "stack 'z'"),
        (vec!["sweep", "o", "99"], "out of range"),
        (vec!["nonsense"], "usage"),
        (vec![], "usage"),
    ] {
        let o = run(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", err(&o));
        assert!(err(&o).contains(needle), "{args:?}: {}", err(&o));
        assert!(!err(&o).contains("panicked"), "{args:?}: {}", err(&o));
    }
}

#[test]
fn resume_checks_configuration_and_completeness() {
    let d = tmp("resume");
    let ds = d.to_str().unwrap();
    let o = run(&["mc", ds, "1", "2", "4"]);
    assert!(o.status.success(), "{}", err(&o));
    let cfg = d.join(format!("{X}_mc_config.txt"));
    assert!(cfg.exists());
    let f = d.join(format!("{X}_mc_s00_seed000.csv"));
    let good = fs::read(&f).unwrap();
    assert_eq!(fs::read_to_string(&f).unwrap().lines().count(), 62);

    // same settings: skipped, file untouched
    let mtime = fs::metadata(&f).unwrap().modified().unwrap();
    assert!(run(&["mc", ds, "1", "2", "4"]).status.success());
    assert_eq!(fs::metadata(&f).unwrap().modified().unwrap(), mtime);

    // another sample count: refused, nothing rewritten
    let o = run(&["mc", ds, "1", "3", "4"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        err(&o).contains("different settings") && err(&o).contains("samples=3"),
        "{}",
        err(&o)
    );
    assert_eq!(fs::read(&f).unwrap(), good);

    // truncated and garbage files are regenerated, not skipped
    for bad in [&good[..good.len() / 2], b"junk\n".as_slice()] {
        fs::write(&f, bad).unwrap();
        let o = run(&["mc", ds, "1", "2", "4"]);
        assert!(o.status.success(), "{}", err(&o));
        assert!(err(&o).contains("regenerating"), "{}", err(&o));
        assert_eq!(fs::read(&f).unwrap(), good);
    }

    // a directory from before the config record exists is refused unless adopted explicitly
    fs::remove_file(&cfg).unwrap();
    let o = run(&["mc", ds, "1", "2", "4"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("U06_ADOPT_EXISTING"), "{}", err(&o));
    let o = Command::new(BIN)
        .args(["mc", ds, "1", "2", "4"])
        .env("U06_ADOPT_EXISTING", "1")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(cfg.exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn concurrent_runs_are_refused_and_dead_owners_do_not_block() {
    let d = tmp("lock");
    fs::create_dir_all(&d).unwrap();
    let ds = d.to_str().unwrap();
    let lock = d.join(format!("{X}_mc.lock"));
    // another process holds the OS lock (here: this test process): the run is refused, before any config is written
    {
        let held = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock)
            .unwrap();
        held.lock().unwrap();
        let o = run(&["mc", ds, "1", "2", "4"]);
        assert_eq!(o.status.code(), Some(2));
        assert!(err(&o).contains("another Monte Carlo run"), "{}", err(&o));
        assert!(lock.exists());
        assert!(!d.join(format!("{X}_mc_config.txt")).exists());
    }
    // the holder is gone (lock released); a leftover lock file, even with a dead or garbage pid in it, does not block
    fs::write(&lock, "999999999").unwrap();
    let o = run(&["mc", ds, "1", "2", "4"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(d.join(format!("{X}_mc_config.txt")).exists());
    // a finished run releases the lock, so the next run can take it again
    let o = run(&["mc", ds, "1", "2", "4"]);
    assert!(o.status.success(), "{}", err(&o));
    let _ = fs::remove_dir_all(&d);
}

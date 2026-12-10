//! Rust port of results/unit-06/compare/finish-unit06.sh.
//!
//! Waits until engine 2 (vps3 `~/covid-unit06/e2`, mail `~/covid-unit06/e2b`) and engine 3 (`run-e3-mc`)
//! each have 480 CSV files, pulls engine 2 with rsync, runs `covid-u6-compare mc` (the Rust port of
//! compare_mc.py) and appends everything to FINISH.log.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const TARGET: i64 = 480;

pub struct Config {
    /// Working directory (`cd` target of the script).
    pub dir: PathBuf,
    /// Seconds between polls (the script's `sleep 600`).
    pub poll_secs: u64,
    /// The compare program (`covid-u6-compare`).
    pub compare: PathBuf,
}

impl Config {
    /// Defaults match the shell script; `FINISH_DIR`, `FINISH_POLL_SECS` and `COVID_U6_COMPARE` override them.
    pub fn from_env() -> Config {
        let compare = std::env::var_os("COVID_U6_COMPARE")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let sib = std::env::current_exe()
                    .ok()
                    .and_then(|e| e.parent().map(|p| p.join("covid-u6-compare")));
                match sib {
                    Some(p) if p.is_file() => p,
                    _ => PathBuf::from("covid-u6-compare"),
                }
            });
        Config {
            dir: std::env::var_os("FINISH_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/workspace/covid-unit06-engines")),
            poll_secs: std::env::var("FINISH_POLL_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(600),
            compare,
        }
    }
}

/// `date '+%F %T %Z'`
fn stamp() -> String {
    Command::new("date")
        .arg("+%F %T %Z")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim_end_matches('\n')
                .to_string()
        })
        .unwrap_or_default()
}

/// `ls DIR/*.csv 2>/dev/null | wc -l`
fn count_local(dir: &Path) -> i64 {
    fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.ends_with(".csv") && !n.starts_with('.')
                })
                .count() as i64
        })
        .unwrap_or(0)
}

/// `$(ssh -o ConnectTimeout=10 HOST 'ls PATTERN 2>/dev/null | wc -l' 2>/dev/null || echo 0)`
fn count_remote(host: &str, pattern: &str) -> i64 {
    let out = Command::new("ssh")
        .args([
            "-o",
            "ConnectTimeout=10",
            host,
            &format!("ls {pattern} 2>/dev/null | wc -l"),
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match out {
        Ok(o) if o.status.success() => {
            // bash arithmetic: a non-number counts as 0
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse()
                .unwrap_or(0)
        }
        _ => 0,
    }
}

fn append(log: &mut fs::File, s: &str) {
    let _ = log.write_all(s.as_bytes());
}

/// Runs the whole script; returns the exit code (the comparator's status, 3 if a sync step failed).
pub fn run(cfg: &Config) -> i32 {
    if let Err(e) = std::env::set_current_dir(&cfg.dir) {
        // bash: `cd` fails, prints an error, and the script carries on in the current directory.
        eprintln!("cd: {}: {e}", cfg.dir.display());
    }
    let open = || {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open("FINISH.log")
    };
    loop {
        let n3 = count_local(Path::new("run-e3-mc"));
        let n2 = count_remote("vps3", "~/covid-unit06/e2/*.csv")
            + count_remote("mail", "~/covid-unit06/e2b/*.csv");
        if let Ok(mut log) = open() {
            append(
                &mut log,
                &format!("{} e2={n2}/{TARGET} e3={n3}/{TARGET}\n", stamp()),
            );
        }
        if n2 >= TARGET && n3 >= TARGET {
            break;
        }
        // The script runs the `sleep` command; so do we.
        let _ = Command::new("sleep")
            .arg(cfg.poll_secs.to_string())
            .status();
    }
    // mkdir -p run-e2-mc && rsync -a vps3:... run-e2-mc/ && rsync -a mail:... run-e2-mc/
    let rsync = |src: &str| {
        Command::new("rsync")
            .args(["-a", src, "run-e2-mc/"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    // Changed after the Codex review of PR 6 (t2009u, M3). The shell original ignored rsync failures and
    // logged/returned rc=0 (its `$?` was the status of the `date` substitution). Now a failed mkdir or rsync
    // stops the run before the comparison (so stale local files are not compared), and the logged rc and the
    // exit code are the comparator's real status. Successful runs log and exit 0 exactly as before.
    let mut sync_ok = true;
    match fs::create_dir_all("run-e2-mc") {
        Ok(()) => {
            for src in ["vps3:covid-unit06/e2/", "mail:covid-unit06/e2b/"] {
                if !rsync(src) {
                    sync_ok = false;
                    if let Ok(mut l) = open() {
                        append(&mut l, &format!("{} rsync failed: {src}\n", stamp()));
                    }
                }
            }
        }
        Err(e) => {
            sync_ok = false;
            if let Ok(mut l) = open() {
                append(
                    &mut l,
                    &format!("{} mkdir run-e2-mc failed: {e}\n", stamp()),
                );
            }
        }
    }
    let rc;
    if !sync_ok {
        rc = 3;
    } else if let Ok(log) = open() {
        // compare >> FINISH.log 2>&1
        let err = log.try_clone();
        let st = Command::new(&cfg.compare)
            .args(["mc", "e1-results", "run-e2-mc", "run-e3-mc", "MC-REPORT.md"])
            .stdout(Stdio::from(log))
            .stderr(err.map(Stdio::from).unwrap_or_else(|_| Stdio::null()))
            .status();
        rc = match st {
            Ok(s) => s.code().unwrap_or(1),
            Err(e) => {
                if let Ok(mut l) = open() {
                    append(&mut l, &format!("{}: {e}\n", cfg.compare.display()));
                }
                127
            }
        };
    } else {
        rc = 1;
    }
    if let Ok(mut log) = open() {
        append(&mut log, &format!("{} finished rc={rc}\n", stamp()));
    }
    rc
}

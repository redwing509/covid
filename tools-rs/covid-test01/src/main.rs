use covid_test01::runner::{main_run, Paths};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Same pinned tool directory as the Python runner; COVID_TOOLS_BIN overrides it (used by the parity tests).
    let bindir = std::env::var("COVID_TOOLS_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/opt/covid-tools/bin"));
    match main_run(&argv, &Paths { bindir }) {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::from(1)
        }
    }
}

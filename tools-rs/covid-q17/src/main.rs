use covid_q17::runner::{main_run, Fail};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    // Same pinned tool directory as the Python runner; COVID_TOOLS_BIN overrides it (used by the parity tests).
    let bindir = std::env::var("COVID_TOOLS_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/opt/covid-tools/bin"));
    match main_run(&bindir) {
        Ok((out, rc)) => {
            print!("{out}");
            ExitCode::from(rc as u8)
        }
        Err(Fail::Exit(m)) | Err(Fail::Fatal(m)) => {
            eprintln!("{m}");
            ExitCode::from(1)
        }
    }
}

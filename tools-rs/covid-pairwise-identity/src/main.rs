use covid_pairwise_identity::{mean_identity, Outcome};
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: covid-pairwise-identity ALIGNMENT.fa");
        return ExitCode::from(1);
    };
    let text = match std::fs::read(&path).map(String::from_utf8) {
        Ok(Ok(t)) => t,
        Ok(Err(e)) => {
            eprintln!("UnicodeDecodeError: {path}: {e}");
            return ExitCode::from(1);
        }
        Err(e) => {
            eprintln!("FileNotFoundError: {path}: {e}");
            return ExitCode::from(1);
        }
    };
    match mean_identity(&text) {
        Ok(Outcome::Mean(line)) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Ok(Outcome::NoPairs(line)) => {
            println!("{line}");
            ExitCode::from(2)
        }
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::from(1)
        }
    }
}

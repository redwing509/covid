use covid_u6_compare::{det, mc};
use std::process::ExitCode;

const USAGE: &str = "usage: covid-u6-compare det E1_DIR E2_DIR E3_DIR REPORT.md\n       covid-u6-compare mc  E1_DIR E2_DIR E3_DIR REPORT.md [E2_SEEDS E3_SEEDS]   (env STACKS=0,1,...)";

fn real_main() -> Result<bool, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, rest) = args.split_first().ok_or(USAGE)?;
    if rest.len() < 4 {
        return Err(USAGE.into());
    }
    let (e1, e2, e3, rep) = (&rest[0], &rest[1], &rest[2], &rest[3]);
    let (report, stdout, ok) = match cmd.as_str() {
        "det" => {
            let o = det::run(e1, e2, e3)?;
            (o.report, o.stdout, o.ok)
        }
        "mc" => {
            let int = |i: usize| -> Result<usize, String> {
                rest.get(i).map_or(Ok(20), |s| {
                    s.trim()
                        .parse()
                        .map_err(|_| format!("invalid seed count '{s}'"))
                })
            };
            let stacks = mc::stacks_from_env(std::env::var("STACKS").ok())?;
            let o = mc::run(e1, e2, e3, int(4)?, int(5)?, &stacks)?;
            (o.report, o.stdout, o.ok)
        }
        _ => return Err(USAGE.into()),
    };
    std::fs::write(rep, &report).map_err(|e| format!("{rep}: {e}"))?;
    print!("{stdout}");
    Ok(ok)
}

fn main() -> ExitCode {
    match real_main() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

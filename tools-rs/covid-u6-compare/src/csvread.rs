//! Minimal reader equivalent to `csv.reader` + `next(r)` (header skipped) for the
//! plain numeric CSVs the engines write (no quoting).

use std::fs;

pub fn rows(path: &str) -> Result<Vec<Vec<String>>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Vec::new();
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for (i, line) in lines.iter().enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if i == 0 {
            continue;
        }
        if line.is_empty() {
            // csv.reader yields [] for a blank line in the middle; the text after a trailing newline yields nothing.
            if i != last {
                out.push(Vec::new());
            }
            continue;
        }
        if line.contains('"') {
            return Err(format!("{path}: quoted CSV fields are not supported"));
        }
        out.push(line.split(',').map(str::to_string).collect());
    }
    Ok(out)
}

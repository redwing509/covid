//! Parity: stdout, stderr and exit code must equal what the original Python
//! script produced on each fixture (the golden files are committed; see ../PARITY-FIXTURES.md).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn every_fixture_matches_python() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut cases = 0;
    for e in fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("fa") {
            continue;
        }
        let case = p.file_stem().unwrap().to_str().unwrap().to_string();
        let g = |ext: &str| fs::read(dir.join("golden").join(format!("{case}.{ext}"))).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_covid-pairwise-identity"))
            .arg(&p)
            .output()
            .unwrap();
        let rc: i32 = String::from_utf8(g("rc")).unwrap().trim().parse().unwrap();
        assert_eq!(o.stdout, g("stdout"), "{case}: stdout");
        assert_eq!(o.stderr, g("stderr"), "{case}: stderr");
        assert_eq!(o.status.code(), Some(rc), "{case}: exit code");
        cases += 1;
    }
    assert_eq!(cases, 9);
}

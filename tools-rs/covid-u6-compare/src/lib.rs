//! covid-u6-compare: Covid unit 6 engine-agreement checks.
//! Rust port of `results/unit-06/compare/compare_det.py` (rule A) and
//! `compare_mc.py` (rule B); output reports are byte-identical to the Python scripts.
pub mod csvread;
pub mod det;
pub mod mc;
pub mod pyfmt;

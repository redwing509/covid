// Prints float_repr for each f64 bit pattern given as hex on stdin (parity check helper).
use std::io::BufRead;
fn main() {
    for l in std::io::stdin().lock().lines() {
        let b = u64::from_str_radix(l.unwrap().trim(), 16).unwrap();
        println!("{}", covid_test01::py::float_repr(f64::from_bits(b)));
    }
}

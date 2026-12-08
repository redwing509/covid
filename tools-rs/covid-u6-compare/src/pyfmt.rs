//! Python-compatible number formatting and summation, so reports match the
//! original scripts byte for byte.

/// Python `format(v, ".{prec}e")`: mantissa then `e`, sign, at least two exponent digits.
pub fn exp(v: f64, prec: usize) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let s = format!("{v:.prec$e}");
    let (mant, e) = s.split_once('e').expect("rust exp format has e");
    let (sign, digits) = match e.strip_prefix('-') {
        Some(d) => ('-', d),
        None => ('+', e),
    };
    format!("{mant}e{sign}{digits:0>2}")
}

/// Python `format(v, ".{prec}f")`.
pub fn fixed(v: f64, prec: usize) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    format!("{v:.prec$}")
}

/// Python `format(v, "+.{prec}f")`.
pub fn signed_fixed(v: f64, prec: usize) -> String {
    let s = fixed(v, prec);
    if s.starts_with('-') {
        s
    } else {
        format!("+{s}")
    }
}

/// CPython >= 3.12 builtin `sum()` over floats (start 0): Neumaier compensated summation.
pub fn sum(it: impl IntoIterator<Item = f64>) -> f64 {
    let mut f = 0.0f64;
    let mut c = 0.0f64;
    for x in it {
        let t = f + x;
        if f.abs() >= x.abs() {
            c += (f - t) + x;
        } else {
            c += (x - t) + f;
        }
        f = t;
    }
    if c != 0.0 && c.is_finite() {
        f += c;
    }
    f
}

/// Python `float(str)`: accepts surrounding whitespace.
pub fn parse(s: &str) -> Result<f64, String> {
    let t = s.trim();
    let lower = t.to_ascii_lowercase();
    match lower.trim_start_matches(['+', '-']) {
        "inf" | "infinity" | "nan" => {}
        _ if t.contains('_') => return Err(format!("could not convert string to float: '{s}'")),
        _ => {}
    }
    t.parse::<f64>()
        .map_err(|_| format!("could not convert string to float: '{s}'"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exp_matches_python() {
        assert_eq!(exp(0.0, 3), "0.000e+00");
        assert_eq!(exp(1e-9, 0), "1e-09");
        assert_eq!(exp(1.23456e-12, 3), "1.235e-12");
        assert_eq!(exp(1.5e120, 3), "1.500e+120");
        assert_eq!(exp(-2.5e5, 2), "-2.50e+05");
    }
    #[test]
    fn fixed_matches_python() {
        assert_eq!(signed_fixed(0.1534, 3), "+0.153");
        assert_eq!(signed_fixed(-0.0001, 3), "-0.000");
        assert_eq!(fixed(0.27, 2), "0.27");
    }
    #[test]
    fn neumaier_sum() {
        assert_eq!(sum([0.1; 10]), 1.0);
        assert_eq!(sum([1e100, 1.0, -1e100]), 1.0);
        assert_eq!(sum(Vec::<f64>::new()), 0.0);
    }
}

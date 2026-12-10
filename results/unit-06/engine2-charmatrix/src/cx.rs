//! Minimal complex arithmetic (std only).
use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}
pub const fn c(re: f64, im: f64) -> C {
    C { re, im }
}
pub const ZERO: C = c(0.0, 0.0);
pub const ONE: C = c(1.0, 0.0);
pub const I: C = c(0.0, 1.0);

impl C {
    pub fn conj(self) -> C {
        c(self.re, -self.im)
    }
    pub fn abs2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn scale(self, s: f64) -> C {
        c(self.re * s, self.im * s)
    }
    pub fn exp(self) -> C {
        let m = self.re.exp();
        c(m * self.im.cos(), m * self.im.sin())
    }
    #[allow(dead_code)]
    pub fn ln(self) -> C {
        c(self.abs().ln(), self.im.atan2(self.re))
    }
    /// principal square root
    pub fn sqrt(self) -> C {
        let r = self.abs();
        if r == 0.0 {
            return ZERO;
        }
        let a = ((r + self.re.abs()) * 0.5).sqrt();
        if self.re >= 0.0 {
            c(a, self.im / (2.0 * a))
        } else {
            let im = if self.im >= 0.0 { a } else { -a };
            c(self.im.abs() / (2.0 * a), im)
        }
    }
    pub fn cos(self) -> C {
        // cos(x+iy) = cos x cosh y - i sin x sinh y
        c(
            self.re.cos() * self.im.cosh(),
            -self.re.sin() * self.im.sinh(),
        )
    }
    pub fn sin(self) -> C {
        c(
            self.re.sin() * self.im.cosh(),
            self.re.cos() * self.im.sinh(),
        )
    }
}
impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        c(self.re + o.re, self.im + o.im)
    }
}
impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        c(self.re - o.re, self.im - o.im)
    }
}
impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        c(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}
impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let d = o.abs2();
        c(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}
impl Neg for C {
    type Output = C;
    fn neg(self) -> C {
        c(-self.re, -self.im)
    }
}

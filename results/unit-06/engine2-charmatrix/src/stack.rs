//! Planar stack, plane wave, characteristic-matrix method (Born & Wolf style).
//! Convention exp(-i w t). State vector per interface: (u, v) with
//!   TE: u = E_y,  v = u'/i          (p = 1)
//!   TM: u = H_y,  v = u'/(i eps)    (p = eps)
//! Layer matrix over depth z (delta = kz z, Y = kz/p):  M = [[cos d, i sin d / Y], [i Y sin d, cos d]].
//! The outgoing-only substrate gives (u, v) = (1, Y_s); layer fronts follow from M^-1 (stable direction),
//! the incident amplitude A = (u0 + v0/Y0)/2 and r = (u0 - v0/Y0)/(u0 + v0/Y0) follow at the air side.
use crate::cx::*;
use crate::tissue::*;

pub struct Layer {
    pub eps: C,
    pub d: f64,
}

pub struct Solved {
    #[allow(dead_code)]
    pub f: f64,
    pub te: bool,
    pub k0: f64,
    pub kx: f64,
    pub cos_th: f64,
    pub eps: Vec<C>,        // layers..., substrate (no air)
    pub d: Vec<f64>,        // thicknesses of finite layers
    pub kz: Vec<C>,         // layers..., substrate
    pub y: Vec<C>,          // admittances, same indexing
    pub front: Vec<(C, C)>, // normalised (u,v) at the front of each layer; last entry = substrate start
    pub back: Vec<(C, C)>,  // normalised (u,v) at the back of each finite layer (= front of next)
    pub r: C,
}

fn root_up(z: C) -> C {
    let k = z.sqrt();
    if k.im < 0.0 {
        -k
    } else {
        k
    }
}

pub fn solve(f: f64, layers: &[Layer], last: C, theta_deg: f64, te: bool) -> Solved {
    let w = 2.0 * std::f64::consts::PI * f;
    let k0 = w / CLIGHT;
    let th = theta_deg.to_radians();
    let kx = k0 * th.sin();
    let n = layers.len();
    let mut eps: Vec<C> = layers.iter().map(|l| l.eps).collect();
    eps.push(last);
    let d: Vec<f64> = layers.iter().map(|l| l.d).collect();
    let kz: Vec<C> = eps
        .iter()
        .map(|e| root_up(e.scale(k0 * k0) - c(kx * kx, 0.0)))
        .collect();
    let y: Vec<C> = (0..=n)
        .map(|j| if te { kz[j] } else { kz[j] / eps[j] })
        .collect();
    // back-to-front
    let mut state = (ONE, y[n]); // substrate start
    let mut front = vec![(ZERO, ZERO); n + 1];
    let mut back = vec![(ZERO, ZERO); n];
    front[n] = state;
    for j in (0..n).rev() {
        back[j] = state;
        let dl = kz[j].scale(d[j]);
        let (cs, sn) = (dl.cos(), dl.sin());
        let (u, v) = state;
        // M^-1 = [[cos, -i sin/Y],[-i Y sin, cos]]
        let uf = cs * u - I * sn / y[j] * v;
        let vf = cs * v - I * y[j] * sn * u;
        state = (uf, vf);
        front[j] = state;
    }
    let y0 = c(k0 * th.cos(), 0.0); // air: eps = 1, p = 1 (TE) or 1 (TM)
    let (u0, v0) = state;
    let a = (u0 + v0 / y0).scale(0.5);
    let r = (u0 - v0 / y0) / (u0 + v0 / y0);
    for s in front.iter_mut() {
        *s = (s.0 / a, s.1 / a);
    }
    for s in back.iter_mut() {
        *s = (s.0 / a, s.1 / a);
    }
    Solved {
        f,
        te,
        k0,
        kx,
        cos_th: th.cos(),
        eps,
        d,
        kz,
        y,
        front,
        back,
        r,
    }
}

impl Solved {
    pub fn n(&self) -> usize {
        self.d.len()
    }
    /// normalised time-average z-flux (fraction of s0 cos(theta)) at a state
    pub fn flux(&self, s: (C, C)) -> f64 {
        (s.0.conj() * s.1).re / (self.k0 * self.cos_th)
    }
    /// state inside layer j at depth z from its front, evaluated from the back state (growing direction)
    pub fn state_in(&self, j: usize, z: f64) -> (C, C) {
        let (u, v) = self.back[j];
        let dl = self.kz[j].scale(self.d[j] - z);
        let (cs, sn) = (dl.cos(), dl.sin());
        (
            cs * u - I * sn / self.y[j] * v,
            cs * v - I * self.y[j] * sn * u,
        )
    }
    /// state in the substrate at depth z
    pub fn state_sub(&self, z: f64) -> (C, C) {
        let n = self.n();
        let (u, _) = self.front[n];
        let uu = u * (I * self.kz[n].scale(z)).exp();
        (uu, self.y[n] * uu)
    }
    /// local SAR (W/kg per W/m^2 incident intensity) in medium j (j = n for substrate)
    pub fn sar(&self, j: usize, s: (C, C)) -> f64 {
        let e2 = self.eps[j].im;
        let (u, v) = s;
        let inner = if self.te {
            u.abs2()
        } else {
            v.abs2() + self.kx * self.kx * u.abs2() / self.eps[j].abs2()
        };
        self.k0 * e2 * inner / RHO / if self.te { 1.0 } else { self.k0 * self.k0 }
    }
    pub fn tail_m(&self) -> f64 {
        let ik = self.kz[self.n()].im.max(1e-9);
        (5.0 / ik).min(0.5)
    }
}

fn linspace(a: f64, b: f64, n: usize, i: usize) -> f64 {
    if n == 1 {
        a
    } else {
        a + (b - a) * (i as f64) / ((n - 1) as f64)
    }
}

/// peak of the local SAR profile sampled on an (n_layer, n_tail)-point grid per medium.
/// Returns (peak, depth, surface_sar). n_layer=60, n_tail=200 reproduces engine 1's sampling.
pub fn peak_grid(s: &Solved, n_layer: usize, n_tail: usize) -> (f64, f64, f64) {
    let n = s.n();
    let mut best = -1.0f64;
    let mut depth = 0.0;
    let mut surf = 0.0;
    let mut zoff = 0.0;
    let mut first = true;
    for j in 0..n {
        for i in 0..n_layer {
            let z = linspace(0.0, s.d[j], n_layer, i);
            let val = s.sar(j, s.state_in(j, z));
            if first {
                surf = val;
                first = false;
            }
            if val > best {
                best = val;
                depth = zoff + z;
            }
        }
        zoff += s.d[j];
    }
    let tm = s.tail_m();
    for i in 0..n_tail {
        let z = linspace(0.0, tm, n_tail, i);
        let val = s.sar(n, s.state_sub(z));
        if val > best {
            best = val;
            depth = zoff + z;
        }
    }
    (best, depth, surf)
}

/// absorbed fraction in each finite layer from flux differences, fraction entering the substrate
pub fn fluxes(s: &Solved) -> (Vec<f64>, f64) {
    let n = s.n();
    let mut ab = Vec::with_capacity(n);
    for j in 0..n {
        ab.push(s.flux(s.front[j]) - s.flux(s.back[j]));
    }
    (ab, s.flux(s.front[n]))
}

/// independent check: integral of local power density in layer j (Simpson, m intervals) per s0 cos(theta)
pub fn layer_integral(s: &Solved, j: usize, m: usize) -> f64 {
    let m = if m % 2 == 1 { m + 1 } else { m };
    let h = s.d[j] / m as f64;
    let mut acc = 0.0;
    for i in 0..=m {
        let val = s.sar(j, s.state_in(j, h * i as f64)) * RHO;
        let wgt = if i == 0 || i == m {
            1.0
        } else if i % 2 == 1 {
            4.0
        } else {
            2.0
        };
        acc += wgt * val;
    }
    acc * h / 3.0 / s.cos_th
}

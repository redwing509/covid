//! Covid unit 6, engine 3: finite-difference frequency-domain (FDFD) solution of the 1-D Helmholtz
//! problem for a planar tissue stack, with exact outgoing (Sommerfeld) boundary conditions at the two
//! homogeneous half-spaces. No transfer matrix, no layer amplitudes, no shared code with engines 1 and 2.
//!   TE: u = E_y,  (u')' + (k0^2 eps - kx^2) u = 0
//!   TM: u = H_y,  (u'/eps)' + (k0^2 - kx^2/eps) u = 0      (unified: (u'/p)' + g u = 0, g = (k0^2 eps - kx^2)/p)
//! Convention exp(-i w t). Incident wave u = e^{i kz0 z}, so R = |u(0) - 1|^2.
//! Cole-Cole is evaluated in real arithmetic from the closed form of (j w tau)^(1-alpha).
use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

// ---------------------------------------------------------------- complex (tuple style)
#[derive(Clone, Copy, Debug)]
struct Z(f64, f64);
impl Z {
    fn add(self, o: Z) -> Z {
        Z(self.0 + o.0, self.1 + o.1)
    }
    fn sub(self, o: Z) -> Z {
        Z(self.0 - o.0, self.1 - o.1)
    }
    fn mul(self, o: Z) -> Z {
        Z(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: Z) -> Z {
        let d = o.0 * o.0 + o.1 * o.1;
        Z(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
    fn sc(self, s: f64) -> Z {
        Z(self.0 * s, self.1 * s)
    }
    fn n2(self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
    fn conj(self) -> Z {
        Z(self.0, -self.1)
    }
    fn sqrt_up(self) -> Z {
        // root with non-negative imaginary part, via polar form
        let m = self.n2().sqrt().sqrt();
        let a = 0.5 * self.1.atan2(self.0);
        let mut r = Z(m * a.cos(), m * a.sin());
        if r.1 < 0.0 {
            r = Z(-r.0, -r.1);
        }
        r
    }
}
const ONE: Z = Z(1.0, 0.0);
const IU: Z = Z(0.0, 1.0);

// ---------------------------------------------------------------- constants
const EPS0: f64 = 8.8541878188e-12;
const C0: f64 = 299_792_458.0;
const RHO: f64 = 1000.0;

// ---------------------------------------------------------------- tissue table (own copy of the published rows)
struct Tis {
    name: &'static str,
    ei: f64,
    de: [f64; 4],
    tau_si: [f64; 4],
    al: [f64; 4],
    sg: f64,
}
fn tis(name: &str) -> Tis {
    match name {
        "muscle" => Tis {
            name: "muscle",
            ei: 4.0,
            de: [50.0, 7000.0, 1.2e6, 2.5e7],
            tau_si: [7.23e-12, 353.68e-9, 318.31e-6, 2.274e-3],
            al: [0.10, 0.10, 0.10, 0.00],
            sg: 0.2,
        },
        "skin_dry" => Tis {
            name: "skin_dry",
            ei: 4.0,
            de: [32.0, 1100.0, 0.0, 0.0],
            tau_si: [7.23e-12, 32.48e-9, 0.0, 0.0],
            al: [0.0, 0.2, 0.0, 0.0],
            sg: 0.0002,
        },
        "skin_wet" => Tis {
            name: "skin_wet",
            ei: 4.0,
            de: [39.0, 280.0, 3.0e4, 3.0e4],
            tau_si: [7.96e-12, 79.58e-9, 1.59e-6, 1.592e-3],
            al: [0.10, 0.0, 0.16, 0.20],
            sg: 0.0004,
        },
        "fat_not_infiltrated" => Tis {
            name: "fat_not_infiltrated",
            ei: 2.5,
            de: [3.0, 15.0, 3.3e4, 1.0e7],
            tau_si: [7.96e-12, 15.92e-9, 159.15e-6, 7.958e-3],
            al: [0.20, 0.10, 0.05, 0.01],
            sg: 0.01,
        },
        "fat_infiltrated" => Tis {
            name: "fat_infiltrated",
            ei: 2.5,
            de: [9.0, 35.0, 3.3e4, 1.0e7],
            tau_si: [7.96e-12, 15.92e-9, 159.15e-6, 15.915e-3],
            al: [0.20, 0.10, 0.05, 0.01],
            sg: 0.035,
        },
        _ => panic!("tissue {name}"),
    }
}
/// (eps', eps'') with eps'' >= 0 for loss: closed real form of the 4-Cole-Cole sum.
fn eps_ri(t: &Tis, f: f64) -> (f64, f64) {
    let w = 2.0 * PI * f;
    let (mut re, mut im) = (t.ei, t.sg / (w * EPS0));
    for k in 0..4 {
        if t.de[k] == 0.0 {
            continue;
        }
        let beta = 1.0 - t.al[k];
        let mag = (w * t.tau_si[k]).powf(beta);
        let (dr, di) = (
            1.0 + mag * (PI * beta / 2.0).cos(),
            mag * (PI * beta / 2.0).sin(),
        );
        let den = dr * dr + di * di;
        re += t.de[k] * dr / den;
        im += t.de[k] * di / den;
    }
    (re, im)
}

// ---------------------------------------------------------------- the FD solve
struct Medium {
    eps: Z,
    d: f64,
}
struct Sol {
    r: f64,
    absl: Vec<f64>,
    into: f64,
    peak: f64,
    peak_z: f64,
    bal: f64,
    pl: Vec<f64>,
    pr: Vec<f64>,
    h: Vec<f64>,
    cm: Vec<usize>,
}

fn solve(
    f: f64,
    layers: &[Medium],
    last: Z,
    theta_deg: f64,
    te: bool,
    ppw: f64,
    refine: usize,
) -> Sol {
    let w = 2.0 * PI * f;
    let k0 = w / C0;
    let th = theta_deg.to_radians();
    let kx = k0 * th.sin();
    let cth = th.cos();
    let kzf = |e: Z| e.sc(k0 * k0).sub(Z(kx * kx, 0.0)).sqrt_up();
    let kz0 = Z(k0 * cth, 0.0);
    let kzs = kzf(last);
    let tail = (5.0 / kzs.1.max(1e-9)).min(0.5);
    // media list: layers then substrate tail
    let mut eps: Vec<Z> = layers.iter().map(|m| m.eps).collect();
    eps.push(last);
    let mut len: Vec<f64> = layers.iter().map(|m| m.d).collect();
    len.push(tail);
    let nm = eps.len();
    let mut ncell = Vec::with_capacity(nm);
    for m in 0..nm {
        let kz = kzf(eps[m]);
        let nc = (ppw * len[m] * kz.0.hypot(kz.1) / (2.0 * PI))
            .ceil()
            .max(30.0) as usize;
        ncell.push(nc * refine);
    }
    // per-cell arrays
    let mut cm = Vec::new(); // medium index of each cell
    let mut h = Vec::new();
    for m in 0..nm {
        for _ in 0..ncell[m] {
            cm.push(m);
            h.push(len[m] / ncell[m] as f64);
        }
    }
    let nc = cm.len();
    let nn = nc + 1;
    let p = |m: usize| if te { ONE } else { eps[m] };
    let g = |m: usize| eps[m].sc(k0 * k0).sub(Z(kx * kx, 0.0)).div(p(m));
    // tridiagonal system
    let mut lo = vec![Z(0.0, 0.0); nn];
    let mut di = vec![Z(0.0, 0.0); nn];
    let mut up = vec![Z(0.0, 0.0); nn];
    let mut rhs = vec![Z(0.0, 0.0); nn];
    for c in 0..nc {
        let cond = ONE.div(p(cm[c]).sc(h[c])); // 1/(h p)
        let mass = g(cm[c]).sc(0.5 * h[c]);
        // cell c couples nodes c and c+1
        di[c] = di[c].sub(cond).add(mass);
        di[c + 1] = di[c + 1].sub(cond).add(mass);
        up[c] = up[c].add(cond);
        lo[c + 1] = lo[c + 1].add(cond);
    }
    // left boundary: -Fl = -i kz0 (2 - u0)  ->  + i kz0 u0 on the diagonal, rhs  = + 2 i kz0 ... (see derivation)
    di[0] = di[0].add(IU.mul(kz0));
    rhs[0] = IU.mul(kz0).sc(2.0);
    // right boundary: + F_R = + i kzs u_N / p_s
    di[nn - 1] = di[nn - 1].add(IU.mul(kzs).div(p(nm - 1)));
    // Thomas
    let mut cp = vec![Z(0.0, 0.0); nn];
    let mut dp = vec![Z(0.0, 0.0); nn];
    cp[0] = up[0].div(di[0]);
    dp[0] = rhs[0].div(di[0]);
    for i in 1..nn {
        let m = di[i].sub(lo[i].mul(cp[i - 1]));
        cp[i] = up[i].div(m);
        dp[i] = rhs[i].sub(lo[i].mul(dp[i - 1])).div(m);
    }
    let mut u = vec![Z(0.0, 0.0); nn];
    u[nn - 1] = dp[nn - 1];
    for i in (0..nn - 1).rev() {
        u[i] = dp[i].sub(cp[i].mul(u[i + 1]));
    }
    let r = u[0].sub(ONE).n2();
    // fluxes F = u'/p per cell midpoint, then per node (second order): interior nodes average the two
    // adjacent cells, end nodes use the exact boundary relation.
    let fcell: Vec<Z> = (0..nc)
        .map(|c| u[c + 1].sub(u[c]).div(p(cm[c]).sc(h[c])))
        .collect();
    let mut fnode = vec![Z(0.0, 0.0); nn];
    fnode[0] = IU.mul(kz0).mul(Z(2.0, 0.0).sub(u[0]));
    fnode[nn - 1] = IU.mul(kzs).mul(u[nn - 1]).div(p(nm - 1));
    for i in 1..nn - 1 {
        // F' = -g u inside a cell, and g jumps at material interfaces, so an average of the two
        // neighbouring midpoint fluxes would be only first order there. Use the left-sided relation
        // F_i = F_{i-1/2} - (h/2) g u_i, which equals the right-sided one by the node equation.
        fnode[i] = fcell[i - 1].sub(g(cm[i - 1]).mul(u[i]).sc(0.5 * h[i - 1]));
    }
    // rho*SAR at a node, evaluated with the dielectric of cell c
    let pw = |c: usize, node: usize| -> f64 {
        let e2 = eps[cm[c]].1;
        if te {
            k0 * e2 * u[node].n2()
        } else {
            e2 * (fnode[node].n2() + kx * kx * u[node].n2() / eps[cm[c]].n2()) / k0
        }
    };
    let mut absl = vec![0.0; nm];
    let mut peak = 0.0f64;
    let mut peak_z = 0.0f64;
    let mut z = 0.0;
    let mut pl = Vec::with_capacity(nc);
    let mut pr = Vec::with_capacity(nc);
    for c in 0..nc {
        let (p0, p1) = (pw(c, c), pw(c, c + 1));
        pl.push(p0 / RHO);
        pr.push(p1 / RHO);
        absl[cm[c]] += 0.5 * h[c] * (p0 + p1) / cth;
        for (val, zz) in [(p0, z), (p1, z + h[c])] {
            let sar = val / RHO;
            if sar > peak {
                peak = sar;
                peak_z = zz;
            }
        }
        z += h[c];
    }
    let hh = h.clone();
    let cmm = cm.clone();
    // flux leaving through the far end (exact outgoing condition): Re(conj(u) v)/(k0 cos), v = Y_s u
    let ys = if te { kzs } else { kzs.div(eps[nm - 1]) };
    let end = u[nn - 1].n2() * ys.0 / (k0 * cth);
    let into = absl[nm - 1] + end;
    let layer_abs: Vec<f64> = absl[..nm - 1].to_vec();
    let bal = (1.0 - r - layer_abs.iter().sum::<f64>() - into).abs();
    let _ = Z::conj;
    Sol {
        r,
        absl: layer_abs,
        into,
        peak,
        peak_z,
        bal,
        pl,
        pr,
        h: hh,
        cm: cmm,
    }
}

/// two-grid solution with Richardson extrapolation of the O(h^2) quantities
fn solve_rich(f: f64, layers: &[Medium], last: Z, th: f64, te: bool, ppw: f64) -> Sol {
    let a = solve(f, layers, last, th, te, ppw, 1);
    let b = solve(f, layers, last, th, te, ppw, 2);
    let ex = |x: f64, y: f64| y + (y - x) / 3.0;
    // peak: coarse cell c <-> fine cells 2c (left end) and 2c+1 (right end), same positions.
    // Node values are extrapolated first; inside a medium the maximum node is refined by the vertex of the
    // parabola through its two neighbours (error O(h^4) in the sampling of a smooth maximum).
    let mut peak = 0.0f64;
    let mut peak_z = 0.0f64;
    let mut z = 0.0;
    let nc = a.pl.len();
    let mut c = 0;
    while c < nc {
        let m = a.cm[c];
        let mut c1 = c;
        while c1 < nc && a.cm[c1] == m {
            c1 += 1;
        }
        // nodes of this medium
        let mut vals: Vec<f64> = (c..c1).map(|k| ex(a.pl[k], b.pl[2 * k])).collect();
        vals.push(ex(a.pr[c1 - 1], b.pr[2 * (c1 - 1) + 1]));
        let mut zz = Vec::with_capacity(vals.len());
        let mut acc = z;
        for k in c..c1 {
            zz.push(acc);
            acc += a.h[k];
        }
        zz.push(acc);
        // argmax node of this medium, then a 3-node parabola (interior: centred; at a medium end: the
        // two nearest inward neighbours, accepted only if the vertex falls inside the first cell)
        let nv = vals.len();
        let mut im = 0;
        for i in 1..nv {
            if vals[i] > vals[im] {
                im = i;
            }
        }
        let (mut val, mut zp) = (vals[im], zz[im]);
        if nv >= 3 {
            let (i0, lo_ok) = if im == 0 {
                (1usize, true)
            } else if im == nv - 1 {
                (nv - 2, true)
            } else {
                (im, true)
            };
            let _ = lo_ok;
            let den = vals[i0 - 1] - 2.0 * vals[i0] + vals[i0 + 1];
            if den < 0.0 {
                let off = 0.5 * (vals[i0 - 1] - vals[i0 + 1]) / den; // vertex at node i0 + off (cells)
                let vv = vals[i0] - 0.25 * (vals[i0 - 1] - vals[i0 + 1]) * off;
                let pos = i0 as f64 + off;
                // accept the vertex when it lies within one cell of the argmax node and inside the medium
                if (pos - im as f64).abs() <= 1.0
                    && pos >= 0.0
                    && pos <= (nv - 1) as f64
                    && vv >= val
                {
                    let k = pos.floor() as usize;
                    let k = k.min(nv - 2);
                    val = vv;
                    zp = zz[k] + (pos - k as f64) * (zz[k + 1] - zz[k]);
                }
            }
        }
        if val > peak {
            peak = val;
            peak_z = zp;
        }
        z = acc;
        c = c1;
    }
    let absl: Vec<f64> = a
        .absl
        .iter()
        .zip(&b.absl)
        .map(|(x, y)| ex(*x, *y))
        .collect();
    let (r, into) = (ex(a.r, b.r), ex(a.into, b.into));
    let bal = (1.0 - r - absl.iter().sum::<f64>() - into).abs();
    Sol {
        r,
        absl,
        into,
        peak,
        peak_z,
        bal,
        pl: vec![],
        pr: vec![],
        h: vec![],
        cm: vec![],
    }
}

// ---------------------------------------------------------------- spec: stacks, grid
fn stacks() -> Vec<[(&'static str, f64); 2]> {
    let mut v = Vec::new();
    for skin in [
        ("skin_wet", 0.001),
        ("skin_wet", 0.002),
        ("skin_dry", 0.0015),
    ] {
        for fat in [0.003, 0.01, 0.02, 0.035] {
            for ft in ["fat_not_infiltrated", "fat_infiltrated"] {
                v.push([skin, (ft, fat)]);
            }
        }
    }
    v
}
fn freqs() -> Vec<f64> {
    let (a, b) = (6e8f64.ln(), 6e10f64.ln());
    (0..61)
        .map(|i| {
            if i == 0 {
                6e8
            } else if i == 60 {
                6e10
            } else {
                (a + (b - a) * i as f64 / 60.0).exp()
            }
        })
        .collect()
}
fn media(st: &[(&str, f64); 2], f: f64, se: [(f64, f64); 3], dsc: [f64; 2]) -> (Vec<Medium>, Z) {
    let mut v = Vec::new();
    for k in 0..2 {
        let (re, im) = eps_ri(&tis(st[k].0), f);
        v.push(Medium {
            eps: Z(re * se[k].0, im * se[k].1),
            d: st[k].1 * dsc[k],
        });
    }
    let (re, im) = eps_ri(&tis("muscle"), f);
    (v, Z(re * se[2].0, im * se[2].1))
}

fn sweep(out: &str, only: Option<usize>) -> Result<(), String> {
    use std::fmt::Write;
    std::fs::create_dir_all(out).map_err(|e| format!("cannot create {out}: {e}"))?;
    if let Some(o) = only {
        if o >= stacks().len() {
            return Err(format!(
                "stack index {o} out of range (0..{})",
                stacks().len() - 1
            ));
        }
    }
    for (si, st) in stacks().iter().enumerate() {
        if only.is_some_and(|o| o != si) {
            continue;
        }
        let mut csv = String::from("freq_hz,angle_deg,pol,R,abs_L1,abs_L2,into_last,peak_sar_dense,peak_depth_dense,balance_err,R_coarse_unextrapolated\n");
        for f in freqs() {
            let (lay, last) = media(st, f, [(1.0, 1.0); 3], [1.0, 1.0]);
            for th in [0.0, 30.0, 60.0] {
                for te in [true, false] {
                    let s = solve_rich(f, &lay, last, th, te, 200.0);
                    let c = solve(f, &lay, last, th, te, 200.0, 1);
                    writeln!(
                        csv,
                        "{:e},{},{},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e}",
                        f,
                        th,
                        if te { "TE" } else { "TM" },
                        s.r,
                        s.absl[0],
                        s.absl[1],
                        s.into,
                        s.peak,
                        s.peak_z,
                        s.bal,
                        c.r
                    )
                    .unwrap();
                }
            }
        }
        let p = format!("{out}/e3_tmm_s{si:02}.csv");
        std::fs::write(&p, csv).map_err(|e| format!("cannot write {p}: {e}"))?;
        eprintln!("wrote {p}");
    }
    Ok(())
}

// ---------------------------------------------------------------- MC with an own generator (splitmix64 + Box-Muller)
struct Gen(u64, Option<f64>);
impl Gen {
    fn u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn unif(&mut self) -> f64 {
        ((self.u64() >> 11) as f64 + 0.5) / 9007199254740992.0
    }
    fn normal(&mut self) -> f64 {
        if let Some(s) = self.1.take() {
            return s;
        }
        let (a, b) = (self.unif(), self.unif());
        let m = (-2.0 * a.ln()).sqrt();
        self.1 = Some(m * (2.0 * PI * b).sin());
        m * (2.0 * PI * b).cos()
    }
}
fn quant(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let x = q * (v.len() - 1) as f64;
    let (i, fr) = (x.floor() as usize, x - x.floor());
    if i + 1 < v.len() {
        v[i] * (1.0 - fr) + v[i + 1] * fr
    } else {
        v[i]
    }
}
const MC_HEADER: &str =
    "freq_hz,R_p5,R_p50,R_p95,dense_p5,dense_p50,dense_p95,depth_p5,depth_p50,depth_p95";
const MC_COLS: usize = 10;

/// Is `p` a complete engine 3 Monte Carlo file: the right header, one row per frequency of the grid, 10 finite
/// numbers per row and the first column on the frequency grid? Resume only skips files that pass this
/// (Codex review of PR 6, S1); a truncated or foreign file is regenerated.
fn mc_file_complete(p: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(p) else {
        return false;
    };
    let mut lines = text.lines();
    if lines.next() != Some(MC_HEADER) {
        return false;
    }
    let grid = freqs();
    let mut n = 0;
    for l in lines {
        let f: Vec<&str> = l.split(',').collect();
        if f.len() != MC_COLS || n >= grid.len() {
            return false;
        }
        let vals: Option<Vec<f64>> = f
            .iter()
            .map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite()))
            .collect();
        let Some(vals) = vals else { return false };
        if (vals[0] - grid[n]).abs() > 1e-12 * grid[n] {
            return false;
        }
        n += 1;
    }
    n == grid.len()
}

fn mc_one(out: &str, si: usize, seed: usize, samples: usize, ppw: f64) -> Result<(), String> {
    use std::fmt::Write;
    let p = format!("{out}/e3_mc_s{si:02}_seed{seed:03}.csv");
    if std::path::Path::new(&p).exists() {
        if mc_file_complete(&p) {
            return Ok(());
        }
        eprintln!("regenerating incomplete or invalid {p}");
    }
    let st = stacks()[si];
    let mut g = Gen(7_300_000 + 1000 * si as u64 + seed as u64, None);
    let mut csv = format!("{MC_HEADER}\n");
    for f in freqs() {
        let (mut rr, mut pk, mut dp) = (vec![], vec![], vec![]);
        for _ in 0..samples {
            let mut se = [(1.0, 1.0); 3];
            let mut ds = [1.0; 2];
            for k in 0..3 {
                se[k] = ((0.1 * g.normal()).exp(), (0.1 * g.normal()).exp());
                if k < 2 {
                    ds[k] = (st[k].1 * (1.0 + 0.2 * g.normal())).max(1e-5) / st[k].1;
                }
            }
            let (lay, last) = media(&st, f, se, ds);
            let s = solve(f, &lay, last, 0.0, true, ppw, 1);
            rr.push(s.r);
            pk.push(s.peak);
            dp.push(s.peak_z);
        }
        let mut row = format!("{:e}", f);
        for v in [&mut rr, &mut pk, &mut dp] {
            for q in [0.05, 0.5, 0.95] {
                write!(row, ",{:e}", quant(v, q)).unwrap();
            }
        }
        csv.push_str(&row);
        csv.push('\n');
    }
    let tmp = format!("{p}.tmp.{}", std::process::id());
    std::fs::write(&tmp, csv).map_err(|e| format!("cannot write {tmp}: {e}"))?;
    std::fs::rename(&tmp, &p).map_err(|e| format!("cannot rename {tmp}: {e}"))?;
    Ok(())
}

/// Settings that make two Monte Carlo files of the same stack and seed interchangeable. Written next to the
/// output; a rerun with different settings (for example another sample count) is refused instead of silently
/// mixing old and new files (Codex review of PR 6, S1).
fn mc_config(samples: usize, ppw: f64) -> String {
    format!("engine=unit06-e3\nsamples={samples}\nppw={ppw:e}\nrel_sd=1e-1\nthick_sd=2e-1\nnfreq={}\nfmin={:e}\nfmax={:e}\n", freqs().len(), freqs()[0], freqs()[freqs().len() - 1])
}

/// Exclusive use of an OUT directory for Monte Carlo runs. The lock is an operating-system file lock (`flock`) on
/// `e3_mc.lock`, taken with `File::try_lock`: it is released when the process ends, however it ends, so there are no
/// stale locks to take over and no window in which a second run can steal a live lock. The file holds the owner's
/// pid for the refusal message only; it stays in OUT, unlocked, after the run (removing it would reopen a race).
struct OutLock(#[allow(dead_code)] std::fs::File);

impl OutLock {
    fn acquire(out: &str) -> Result<OutLock, String> {
        use std::fs::{File, OpenOptions, TryLockError};
        use std::io::Write as _;
        let path = format!("{out}/e3_mc.lock");
        let mut f: File = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| format!("cannot open {path}: {e}"))?;
        match f.try_lock() {
            Ok(()) => {
                let _ = f.set_len(0);
                let _ = write!(f, "{}", std::process::id());
                Ok(OutLock(f))
            }
            Err(TryLockError::WouldBlock) => {
                let pid = std::fs::read_to_string(&path).unwrap_or_default();
                Err(format!(
                    "another Monte Carlo run (pid {}) is using {out}; lock file {path}",
                    pid.trim()
                ))
            }
            Err(TryLockError::Error(e)) => Err(format!("cannot lock {path}: {e}")),
        }
    }
}

/// Largest seed offset per stack: the RNG seed is base + 1000 * stack + seed, so seeds from 1000 up would reuse
/// the streams of the next stack, and a huge SEED0 would overflow.
const MAX_SEED_END: usize = 1000;

fn check_seed_range(seeds: usize, seed0: usize) -> Result<(), String> {
    match seed0.checked_add(seeds) {
        Some(end) if end <= MAX_SEED_END => Ok(()),
        _ => Err(format!(
            "SEED0 + SEEDS must not exceed {MAX_SEED_END} (seed streams of stacks would overlap)"
        )),
    }
}

fn check_mc_config(out: &str, cfg: &str) -> Result<(), String> {
    let path = format!("{out}/e3_mc_config.txt");
    match std::fs::read_to_string(&path) {
        Ok(old) => {
            if old == cfg {
                return Ok(());
            }
            return Err(format!(
                "{path} records different settings from this run.\n--- recorded\n{old}--- this run\n{cfg}Use a new OUT directory, or delete the old files first."
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("cannot read {path}: {e}")),
    }
    let legacy = std::fs::read_dir(out)
        .map_err(|e| format!("cannot read {out}: {e}"))?
        .filter_map(|e| e.ok())
        .any(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("e3_mc_s") && n.ends_with(".csv")
        });
    if legacy
        && std::env::var("U06_ADOPT_EXISTING")
            .map(|v| v != "1")
            .unwrap_or(true)
    {
        return Err(format!(
            "{out} already has Monte Carlo files but no e3_mc_config.txt, so their settings are unknown.\nIf they were made with these settings, rerun with U06_ADOPT_EXISTING=1 to record them; otherwise use a new OUT directory."
        ));
    }
    let tmp = format!("{path}.tmp.{}", std::process::id());
    std::fs::write(&tmp, cfg).map_err(|e| format!("cannot write {tmp}: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("cannot rename {tmp}: {e}"))
}

fn mc(out: &str, seeds: usize, samples: usize, threads: usize, seed0: usize) -> Result<(), String> {
    if seeds == 0 || samples == 0 || threads == 0 {
        return Err("SEEDS, SAMPLES and THREADS must each be at least 1".into());
    }
    check_seed_range(seeds, seed0)?;
    std::fs::create_dir_all(out).map_err(|e| format!("cannot create {out}: {e}"))?;
    let _lock = OutLock::acquire(out)?;
    check_mc_config(out, &mc_config(samples, 200.0))?;
    let failed = std::sync::Mutex::new(None::<String>);
    let jobs: Vec<(usize, usize)> = (0..stacks().len())
        .flat_map(|s| (seed0..seed0 + seeds).map(move |k| (s, k)))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= jobs.len() {
                    break;
                }
                if let Err(e) = mc_one(out, jobs[i].0, jobs[i].1, samples, 200.0) {
                    *failed.lock().unwrap() = Some(e);
                    next.store(jobs.len(), Ordering::SeqCst);
                    break;
                }
                eprintln!(
                    "done stack {} seed {} ({}/{})",
                    jobs[i].0,
                    jobs[i].1,
                    i + 1,
                    jobs.len()
                );
            });
        }
    });
    match failed.into_inner().unwrap() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn gate() -> bool {
    let refs = [
        ("skin_dry", 402.0, 46.7, 0.69),
        ("skin_dry", 900.0, 41.4, 0.87),
        ("skin_dry", 2000.0, 38.6, 1.26),
        ("skin_dry", 2450.0, 38.0, 1.46),
        ("skin_dry", 6000.0, 34.9, 3.88),
        ("skin_dry", 10000.0, 31.3, 8.0),
        ("fat_not_infiltrated", 402.0, 5.58, 0.04),
        ("fat_not_infiltrated", 900.0, 5.46, 0.05),
        ("fat_not_infiltrated", 2000.0, 5.33, 0.09),
        ("fat_not_infiltrated", 2450.0, 5.28, 0.10),
        ("fat_not_infiltrated", 6000.0, 4.94, 0.31),
        ("fat_not_infiltrated", 10000.0, 4.60, 0.58),
        ("muscle", 402.0, 57.1, 0.80),
        ("muscle", 900.0, 55.0, 0.94),
        ("muscle", 2000.0, 53.3, 1.45),
        ("muscle", 2450.0, 52.7, 1.74),
        ("muscle", 6000.0, 48.2, 5.19),
        ("muscle", 10000.0, 42.8, 10.6),
    ];
    let mut ok = true;
    for (t, mhz, er, sg) in refs {
        let f = mhz * 1e6;
        let (re, im) = eps_ri(&tis(t), f);
        let sig = 2.0 * PI * f * EPS0 * im;
        let (de, ds) = ((re - er).abs() / er, (sig - sg).abs() / sg);
        let pass = de < 0.006 && ds < 0.08;
        println!(
            "{t} {mhz} MHz: eps {re:.3} vs {er} ({:.2}%), sigma {sig:.4} vs {sg} ({:.2}%) {}",
            de * 100.0,
            ds * 100.0,
            if pass { "PASS" } else { "FAIL" }
        );
        ok &= pass;
    }
    println!("TABLE_GATE {}", if ok { "PASS" } else { "FAIL" });
    ok
}

const USAGE: &str =
    "usage: unit06-e3 sweep OUT [stack] | mc OUT SEEDS SAMPLES THREADS [SEED0] | gate | photon";

fn arg<T: std::str::FromStr>(a: &[String], i: usize, name: &str) -> Result<T, String> {
    let v = a
        .get(i)
        .ok_or_else(|| format!("missing argument {name}\n{USAGE}"))?;
    v.parse()
        .map_err(|_| format!("invalid {name} '{v}'\n{USAGE}"))
}

fn real_main(a: &[String]) -> Result<i32, String> {
    match a.get(1).map(|s| s.as_str()) {
        Some("sweep") => {
            let out: String = arg(a, 2, "OUT")?;
            let only = if a.len() > 3 {
                Some(arg::<usize>(a, 3, "stack")?)
            } else {
                None
            };
            sweep(&out, only)?;
        }
        Some("mc") => {
            let out: String = arg(a, 2, "OUT")?;
            let seed0 = if a.len() > 6 {
                arg::<usize>(a, 6, "SEED0")?
            } else {
                0
            };
            mc(
                &out,
                arg(a, 3, "SEEDS")?,
                arg(a, 4, "SAMPLES")?,
                arg(a, 5, "THREADS")?,
                seed0,
            )?;
        }
        Some("gate") => {
            if !gate() {
                return Ok(2);
            }
        }
        Some("photon") => {
            // E = h f with the exact SI values
            let (h, e) = (6.62607015e-34_f64, 1.602176634e-19_f64);
            println!(
                "{{\"E_min_eV\": {:e}, \"E_max_eV\": {:e}}}",
                h * 6e8 / e,
                h * 6e10 / e
            );
        }
        _ => return Err(USAGE.into()),
    }
    let _ = tis("muscle").name;
    Ok(0)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match real_main(&a) {
        Ok(0) => {}
        Ok(rc) => std::process::exit(rc),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}

//! Covid unit 6, engine 2 (characteristic matrix). std-only. See README / agreement doc.
mod cx;
mod rng;
mod stack;
mod tissue;

use cx::*;
use rng::Rng;
use stack::*;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use tissue::*;

const FMIN: f64 = 6e8;
const FMAX: f64 = 6e10;
const NF: usize = 61;

fn freqs() -> Vec<f64> {
    let (a, b) = (FMIN.log10(), FMAX.log10());
    (0..NF)
        .map(|i| if i == 0 { FMIN } else if i == NF - 1 { FMAX } else { 10f64.powf(a + (b - a) * i as f64 / (NF - 1) as f64) })
        .collect()
}

fn build(st: &([(&'static Tissue, f64); 2], &'static str), f: f64) -> (Vec<Layer>, C) {
    let layers = st.0.iter().map(|(t, d)| Layer { eps: eps_phys(t, f), d: *d }).collect();
    (layers, eps_phys(by_name(st.1), f))
}

fn sweep(out: &str, only: Option<usize>) {
    std::fs::create_dir_all(out).unwrap();
    let st = stacks();
    for (si, s) in st.iter().enumerate() {
        if let Some(o) = only {
            if o != si {
                continue;
            }
        }
        let mut csv = String::new();
        let h1 = format!("{}_{}mm", s.0[0].0.name, s.0[0].1 * 1e3);
        let h2 = format!("{}_{}mm", s.0[1].0.name, s.0[1].1 * 1e3);
        writeln!(csv, "freq_hz,angle_deg,pol,R,abs_L1({h1}),abs_L2({h2}),into_last,peak_sar_grid60,peak_depth_grid60,surface_sar,peak_sar_dense,peak_depth_dense,balance_err,integral_err").unwrap();
        for f in freqs() {
            let (layers, last) = build(s, f);
            for th in [0.0, 30.0, 60.0] {
                for te in [true, false] {
                    let sv = solve(f, &layers, last, th, te);
                    let (ab, into) = fluxes(&sv);
                    let (pg, dg, surf) = peak_grid(&sv, 60, 200);
                    let (pd, dd, _) = peak_grid(&sv, 2000, 4000);
                    let bal = (1.0 - sv.r.abs2() - ab.iter().sum::<f64>() - into).abs();
                    let mut ie = 0.0f64;
                    for j in 0..sv.n() {
                        ie = ie.max((layer_integral(&sv, j, 4000) - ab[j]).abs());
                    }
                    writeln!(csv, "{:e},{},{},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e}", f, th, if te { "TE" } else { "TM" },
                        sv.r.abs2(), ab[0], ab[1], into, pg, dg, surf, pd, dd, bal, ie).unwrap();
                }
            }
        }
        let p = format!("{out}/e2_tmm_s{si:02}.csv");
        std::fs::write(&p, csv).unwrap();
        eprintln!("wrote {p}");
    }
}

fn pct(v: &mut Vec<f64>, q: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = q * (v.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    v[lo] + (v[hi] - v[lo]) * (idx - lo as f64)
}

fn mc_one(out: &str, si: usize, seed: usize, samples: usize, rel_sd: f64, thick_sd: f64) {
    let p = format!("{out}/e2_mc_s{si:02}_seed{seed:03}.csv");
    if std::path::Path::new(&p).exists() {
        return;
    }
    let st = stacks();
    let s = &st[si];
    let mut rng = Rng::new(9_100_000 + 1000 * si as u64 + seed as u64);
    let mut csv = String::from("freq_hz,peak_sar_p5,peak_sar_p50,peak_sar_p95,R_p5,R_p50,R_p95,depth_p5,depth_p50,depth_p95,dense_p5,dense_p50,dense_p95\n");
    for f in freqs() {
        let base: Vec<C> = s.0.iter().map(|(t, _)| eps_phys(t, f)).collect();
        let bl = eps_phys(by_name(s.1), f);
        let (mut pk, mut rr, mut dp, mut pdn) = (vec![], vec![], vec![], vec![]);
        for _ in 0..samples {
            let mut layers = Vec::with_capacity(2);
            for (k, (_, d)) in s.0.iter().enumerate() {
                let se = (rel_sd * rng.normal()).exp();
                let ss = (rel_sd * rng.normal()).exp();
                let dd = (d * (1.0 + thick_sd * rng.normal())).max(1e-5);
                layers.push(Layer { eps: c(base[k].re * se, base[k].im * ss), d: dd });
            }
            let se = (rel_sd * rng.normal()).exp();
            let ss = (rel_sd * rng.normal()).exp();
            let sv = solve(f, &layers, c(bl.re * se, bl.im * ss), 0.0, true);
            let (pg, dg, _) = peak_grid(&sv, 60, 200);
            let (pd, _, _) = peak_grid(&sv, 240, 400);
            pk.push(pg);
            rr.push(sv.r.abs2());
            dp.push(dg);
            pdn.push(pd);
        }
        let mut row = format!("{:e}", f);
        for v in [&mut pk, &mut rr, &mut dp, &mut pdn] {
            for q in [0.05, 0.5, 0.95] {
                write!(row, ",{:e}", pct(v, q)).unwrap();
            }
        }
        csv.push_str(&row);
        csv.push('\n');
    }
    let tmp = format!("{p}.tmp");
    std::fs::write(&tmp, csv).unwrap();
    std::fs::rename(&tmp, &p).unwrap();
}

fn mc(out: &str, seeds: usize, samples: usize, threads: usize, seed0: usize) {
    std::fs::create_dir_all(out).unwrap();
    let jobs: Vec<(usize, usize)> = (0..stacks().len()).flat_map(|s| (seed0..seed0 + seeds).map(move |k| (s, k))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= jobs.len() {
                    break;
                }
                let (s, k) = jobs[i];
                mc_one(out, s, k, samples, 0.1, 0.2);
                eprintln!("done stack {s} seed {k} ({}/{})", i + 1, jobs.len());
            });
        }
    });
}

fn summary() {
    // Photon energy E = h f, exact SI constants.
    let (h, e) = (6.62607015e-34_f64, 1.602176634e-19_f64);
    println!("{{\"E_min_eV\": {:e}, \"E_max_eV\": {:e}}}", h * FMIN / e, h * FMAX / e);
}

/// external reference: dielectric table check (opened: Chen et al. 2018 IET MAP Table 2, Gabriel 4-Cole-Cole)
fn gate() -> bool {
    // (tissue, MHz, eps_r, sigma S/m)
    let refs = [
        ("skin_dry", 402.0, 46.7, 0.69), ("skin_dry", 900.0, 41.4, 0.87), ("skin_dry", 2000.0, 38.6, 1.26), ("skin_dry", 2450.0, 38.0, 1.46),
        ("skin_dry", 6000.0, 34.9, 3.88), ("skin_dry", 10000.0, 31.3, 8.0),
        ("fat_not_infiltrated", 402.0, 5.58, 0.04), ("fat_not_infiltrated", 900.0, 5.46, 0.05), ("fat_not_infiltrated", 2000.0, 5.33, 0.09),
        ("fat_not_infiltrated", 2450.0, 5.28, 0.10), ("fat_not_infiltrated", 6000.0, 4.94, 0.31), ("fat_not_infiltrated", 10000.0, 4.60, 0.58),
        ("muscle", 402.0, 57.1, 0.80), ("muscle", 900.0, 55.0, 0.94), ("muscle", 2000.0, 53.3, 1.45), ("muscle", 2450.0, 52.7, 1.74),
        ("muscle", 6000.0, 48.2, 5.19), ("muscle", 10000.0, 42.8, 10.6),
    ];
    let mut ok = true;
    for (t, mhz, er, sg) in refs {
        let f = mhz * 1e6;
        let e = eps_phys(by_name(t), f);
        let sig = 2.0 * std::f64::consts::PI * f * EPS0 * e.im;
        let de = (e.re - er).abs() / er;
        // reference sigma is rounded to 2 or 3 significant digits
        let ds = (sig - sg).abs() / sg;
        let pass = de < 0.006 && ds < 0.08;
        println!("{t} {mhz} MHz: eps {:.3} vs {er} ({:.2}%), sigma {:.4} vs {sg} ({:.2}%) {}", e.re, de * 100.0, sig, ds * 100.0, if pass { "PASS" } else { "FAIL" });
        ok &= pass;
    }
    println!("TABLE_GATE {}", if ok { "PASS" } else { "FAIL" });
    ok
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("sweep") => sweep(&a[2], a.get(3).map(|x| x.parse().unwrap())),
        Some("mc") => mc(&a[2], a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), a.get(6).map(|x| x.parse().unwrap()).unwrap_or(0)),
        Some("summary") => summary(),
        Some("gate") => {
            if !gate() {
                std::process::exit(2)
            }
        }
        _ => eprintln!("usage: unit06-e2 sweep OUT [stack] | mc OUT SEEDS SAMPLES THREADS [SEED0] | summary | gate"),
    }
}

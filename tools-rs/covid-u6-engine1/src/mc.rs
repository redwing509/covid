//! `mc_uncertainty` of ccq/analytic_jobs.py: lognormal scaling of every tissue's eps' and eps'' and
//! Gaussian jitter of layer thickness, then p5/p50/p95 of peak SAR, R and peak depth per frequency.

use std::fs;

use covid_test01::py::{float_repr, J};

use crate::analytic::layered;
use crate::jobs::{as_f64, freqs, layers_from_json};
use crate::npy::percentile3;
use crate::rng::Pcg64;
use crate::tissue::{eps_phys, RHO_CONVENTIONAL_KG_M3};

pub fn mc_uncertainty(spec: &J, out_path: &str) -> Result<J, String> {
    let seed = spec.get("seed").and_then(|s| s.as_i64()).ok_or("seed")? as u64;
    let mut rng = Pcg64::new(seed);
    let n = spec
        .get("samples")
        .and_then(|s| s.as_i64())
        .ok_or("samples")? as usize;
    let rel_sd = as_f64(spec.get("rel_sd").ok_or("rel_sd")?);
    let thick_sd = as_f64(spec.get("thick_sd").ok_or("thick_sd")?);
    let layers = layers_from_json(spec.get("layers").ok_or("layers")?);
    let last = spec
        .get("last")
        .and_then(|s| s.as_str())
        .ok_or("last")?
        .to_string();
    let angle = spec.get("angle_deg").map(as_f64).unwrap_or(0.0);
    let pol = spec
        .get("pol")
        .and_then(|s| s.as_str())
        .unwrap_or("TE")
        .to_string();
    let mut out: Vec<[f64; 10]> = Vec::new();
    for f in freqs(spec) {
        let mut peak = Vec::with_capacity(n);
        let mut rr = Vec::with_capacity(n);
        let mut depth = Vec::with_capacity(n);
        for _ in 0..n {
            let mut l = Vec::new();
            for (t, d) in &layers {
                // se, ss = np.exp(rng.normal(0, rel_sd, 2))
                let (z0, z1) = (rng.normal(0.0, rel_sd), rng.normal(0.0, rel_sd));
                let (se, ss) = (z0.exp(), z1.exp());
                let e = eps_phys(t, f, se, ss)?;
                // Python `max(x, 1e-5)`
                let th = (d * (1.0 + rng.normal(0.0, thick_sd))).max(1e-5);
                l.push((e, th));
            }
            let (z0, z1) = (rng.normal(0.0, rel_sd), rng.normal(0.0, rel_sd));
            let (se, ss) = (z0.exp(), z1.exp());
            let lastv = eps_phys(&last, f, se, ss)?;
            let r = layered(f, &l, lastv, angle, &pol, 1.0, RHO_CONVENTIONAL_KG_M3);
            peak.push(r.peak_sar_w_kg);
            rr.push(r.r);
            depth.push(r.peak_sar_depth_m);
        }
        let (a, b, c) = (percentile3(&peak), percentile3(&rr), percentile3(&depth));
        out.push([f, a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]]);
    }
    let csv_path = out_path.replace(".json", ".csv");
    let mut text = String::from(
        "freq_hz,peak_sar_p5,peak_sar_p50,peak_sar_p95,R_p5,R_p50,R_p95,depth_p5,depth_p50,depth_p95\r\n",
    );
    for row in &out {
        text += &(row
            .iter()
            .map(|x| float_repr(*x))
            .collect::<Vec<_>>()
            .join(",")
            + "\r\n");
    }
    fs::write(&csv_path, text).map_err(|e| e.to_string())?;
    Ok(J::Obj(vec![
        (
            "csv".into(),
            J::Str(
                csv_path
                    .split(['/', '\\'])
                    .next_back()
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
        ("freqs".into(), J::Int(out.len() as i64)),
        ("samples_per_freq".into(), J::Int(n as i64)),
    ]))
}

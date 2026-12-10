//! 4-Cole-Cole dielectric model, Gabriel, Lau & Gabriel, Phys. Med. Biol. 41 (1996) 2271, eq. (4),
//! evaluated through complex ln/exp for the fractional power. Table 1 rows are DATA (pinned
//! table, same published numbers as engine 1's table; see the agreement doc for the shared-data caveat).
use crate::cx::*;

pub const EPS0: f64 = 8.8541878188e-12; // CODATA 2022
pub const CLIGHT: f64 = 299_792_458.0; // exact SI
pub const RHO: f64 = 1000.0; // conventional density, labelled assumption

pub struct Tissue {
    pub name: &'static str,
    pub einf: f64,
    pub de: [f64; 4],
    pub tau: [f64; 4],
    pub alpha: [f64; 4],
    pub sigma: f64,
}

const PS: f64 = 1e-12;
const NS: f64 = 1e-9;
const US: f64 = 1e-6;
const MS: f64 = 1e-3;

pub const MUSCLE: Tissue = Tissue {
    name: "muscle",
    einf: 4.0,
    de: [50.0, 7000.0, 1.2e6, 2.5e7],
    tau: [7.23 * PS, 353.68 * NS, 318.31 * US, 2.274 * MS],
    alpha: [0.10, 0.10, 0.10, 0.0],
    sigma: 0.2,
};
pub const SKIN_DRY: Tissue = Tissue {
    name: "skin_dry",
    einf: 4.0,
    de: [32.0, 1100.0, 0.0, 0.0],
    tau: [7.23 * PS, 32.48 * NS, 0.0, 0.0],
    alpha: [0.0, 0.2, 0.0, 0.0],
    sigma: 0.0002,
};
pub const SKIN_WET: Tissue = Tissue {
    name: "skin_wet",
    einf: 4.0,
    de: [39.0, 280.0, 3.0e4, 3.0e4],
    tau: [7.96 * PS, 79.58 * NS, 1.59 * US, 1.592 * MS],
    alpha: [0.10, 0.0, 0.16, 0.20],
    sigma: 0.0004,
};
pub const FAT_NI: Tissue = Tissue {
    name: "fat_not_infiltrated",
    einf: 2.5,
    de: [3.0, 15.0, 3.3e4, 1.0e7],
    tau: [7.96 * PS, 15.92 * NS, 159.15 * US, 7.958 * MS],
    alpha: [0.20, 0.10, 0.05, 0.01],
    sigma: 0.01,
};
pub const FAT_I: Tissue = Tissue {
    name: "fat_infiltrated",
    einf: 2.5,
    de: [9.0, 35.0, 3.3e4, 1.0e7],
    tau: [7.96 * PS, 15.92 * NS, 159.15 * US, 15.915 * MS],
    alpha: [0.20, 0.10, 0.05, 0.01],
    sigma: 0.035,
};

/// eps in the exp(-i w t) convention: eps' + i eps'' (eps'' > 0 for loss).
pub fn eps_phys(t: &Tissue, f: f64) -> C {
    let w = 2.0 * std::f64::consts::PI * f;
    // exp(+jwt) convention value: einf + sum de/(1+(j w tau)^(1-a)) + sigma/(j w eps0)
    let mut e = c(t.einf, 0.0);
    for k in 0..4 {
        if t.de[k] == 0.0 {
            continue;
        }
        // (j w tau)^(1-a) = exp((1-a) (ln(w tau) + j pi/2))
        let lg = c((w * t.tau[k]).ln(), std::f64::consts::FRAC_PI_2).scale(1.0 - t.alpha[k]);
        e = e + c(t.de[k], 0.0) / (ONE + lg.exp());
    }
    e = e + c(t.sigma, 0.0) / c(0.0, w * EPS0);
    // convert: conj for exp(-i w t)
    e.conj()
}

pub fn by_name(n: &str) -> &'static Tissue {
    match n {
        "muscle" => &MUSCLE,
        "skin_dry" => &SKIN_DRY,
        "skin_wet" => &SKIN_WET,
        "fat_not_infiltrated" => &FAT_NI,
        "fat_infiltrated" => &FAT_I,
        _ => panic!("unknown tissue {n}"),
    }
}

/// The 24 stacks of unit 6 (3 skins x 4 fat thicknesses x 2 fat types), spec order.
pub fn stacks() -> Vec<([(&'static Tissue, f64); 2], &'static str)> {
    let mut v = Vec::new();
    for (skin, ds) in [(&SKIN_WET, 0.001), (&SKIN_WET, 0.002), (&SKIN_DRY, 0.0015)] {
        for df in [0.003, 0.01, 0.02, 0.035] {
            for fat in [&FAT_NI, &FAT_I] {
                v.push(([(skin, ds), (fat, df)], "muscle"));
            }
        }
    }
    v
}

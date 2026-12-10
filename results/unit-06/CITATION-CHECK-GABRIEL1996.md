# Covid unit 6: Gabriel 1996 citation check (opened source)

Checked 7 Dec 2026, about 2:25 PM PST, by Grok Bot (controller).

## Citation as used in the unit
"Gabriel, Lau and Gabriel, Phys. Med. Biol. 41 (1996) 2271, eq. (4) and Table 1"
(`UNIT06-ENGINE-AGREEMENT.md` line 20; `engine2-charmatrix/src/tissue.rs` line 1).

## Source opened
- Publisher PDF copy: https://mriquestions.com/uploads/3/4/5/7/34572113/s_gabriel_1996_phys._med._biol._41_003.pdf
  (saved locally as `gabriel1996.pdf`, SHA-256 `ec17adbeaf6e9195600698d5c978c985c72c134baa3803c3d7a7a5a6cf5c3767`; text via `pdftotext -layout` in `g.txt`).
- Crossref record for DOI 10.1088/0031-9155/41/11/003 (publisher page https://iopscience.iop.org/article/10.1088/0031-9155/41/11/003/meta lists the same Table 1).

Opened header: "Phys. Med. Biol. 41 (1996) 2271–2293. ... The dielectric properties of biological tissues: III.
Parametric models for the dielectric spectrum of tissues. S Gabriel, R W Lau and C Gabriel, Physics Department,
King's College, Strand, London WC2R 2LS, UK." Crossref: same title, pages 2271-2293, 1996, same three authors.

**Citation verdict: MATCH.** Suggested fuller form (optional nit): add the page range 2271–2293, the subtitle
"III. Parametric models for the dielectric spectrum of tissues", and DOI 10.1088/0031-9155/41/11/003.

## Equation
Opened eq. (4): eps_hat(omega) = eps_inf + sum_n Delta_eps_n / (1 + (j omega tau_n)^(1 - alpha_n)) + sigma_i / (j omega eps0).
Both engines implement this sum (engine 2 via complex ln/exp, engine 3 via the real closed form). MATCH.

## Table 1 rows (opened table, PDF page 21)
| row | eps_inf | de1 | tau1 (ps) | a1 | de2 | tau2 (ns) | a2 | de3 | tau3 (us) | a3 | de4 | tau4 (ms) | a4 | sigma |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Muscle | 4.0 | 50.0 | 7.23 | 0.10 | 7000 | 353.68 | 0.10 | 1.2e6 | 318.31 | 0.10 | 2.5e7 | 2.274 | 0.00 | 0.2000 |
| Skin (dry) | 4.0 | 32.0 | 7.23 | 0.00 | 1100 | 32.48 | 0.20 | 0.0 | - | - | 0.0 | - | - | 0.0002 |
| Skin (wet) | 4.0 | 39.0 | 7.96 | 0.10 | 280 | 79.58 | 0.00 | 3.0e4 | 1.59 | 0.16 | 3.0e4 | 1.592 | 0.20 | 0.0004 |
| Fat (not infiltrated) | 2.5 | 3.0 | 7.96 | 0.20 | 15 | 15.92 | 0.10 | 3.3e4 | 159.15 | 0.05 | 1.0e7 | 7.958 | 0.01 | 0.0100 |
| Fat (infiltrated) | 2.5 | 9.0 | 7.96 | 0.20 | 35 | 15.92 | 0.10 | 3.3e4 | 159.15 | 0.05 | 1.0e7 | 15.915 | 0.01 | 0.0350 |

Engine 2 (`engine2-charmatrix/src/tissue.rs`) and engine 3 (`engine3-fdfd/src/main.rs`) typed copies: all 5 rows
identical to the opened Table 1, including the two previously open rows:
- **Skin (wet): MATCH** (4.0; 39.0/7.96 ps/0.10; 280/79.58 ns/0.00; 3.0e4/1.59 us/0.16; 3.0e4/1.592 ms/0.20; 0.0004).
- **Fat (infiltrated): MATCH** (2.5; 9.0/7.96 ps/0.20; 35/15.92 ns/0.10; 3.3e4/159.15 us/0.05; 1.0e7/15.915 ms/0.01; 0.0350).

Convention: the paper uses exp(+j omega t), so eps'' is negative for loss; the engines store the conjugate
(eps'' > 0). This is a sign convention only, not a value difference.

Not checked here: the external Chen et al. 2018 IET MAP Table 2 reference used by the TABLE_GATE (already recorded
as opened earlier in the agreement doc).

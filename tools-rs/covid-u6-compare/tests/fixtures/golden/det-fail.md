# Rule A (deterministic sweep), 8784 rows

OVERALL: **FAIL**

| check | worst value | tolerance | failing rows |
|---|---|---|---|
| A1_R | 2.047e-01 | 1e-09 | 1 |
| A1_abs | 3.664e-15 | 1e-09 | 0 |
| A1_into | 3.053e-15 | 1e-09 | 0 |
| A1_peak_rel | 2.998e-14 | 1e-08 | 0 |
| A1_surf_rel | 3.041e-14 | 1e-08 | 0 |
| A2_R | 8.207e-09 | 1e-06 | 0 |
| A2_abs | 4.340e-09 | 1e-06 | 0 |
| A2_into | 4.491e-09 | 1e-06 | 0 |
| A3_peak_rel | 9.892e-01 | 1e-04 | 1 |
| A4_e2_bal | 1.000e-02 | 1e-09 | 13 |
| A4_e3_bal | 5.750e-09 | 1e-06 | 1 |
| A4_e2_int | 2.434e-12 | 1e-06 | 0 |
| freq_rel | 1.667e-09 | 1e-12 | 1 |

engine 2 dense peak below engine 1 grid peak x (1-1e-6): 1 rows
engine 1 vs engine 2 grid peak depth mismatches (>1e-9 m): 1

## failures freq_rel (first 10 of 1)
- s00 row0 f=600000000.0 th=0.0 TE: 1.667e-09

## failures A1_R (first 10 of 1)
- s03 row10 f=647865097.396626 th=60.0 TE: 2.047e-01

## failures A3_peak_rel (first 10 of 1)
- s05 row20 f=755355247.0765 th=30.0 TE: 9.892e-01

## failures A4_e3_bal (first 10 of 1)
- s09 row40 f=950935915.476667 th=60.0 TE: nan

## failures A4_e2_bal (first 10 of 13)
- s11 row12 f=699548640.707899 th=0.0 TE: 1.000e-02
- s11 row4 f=600000000.0 th=60.0 TE: 9.000e-03
- s11 row7 f=647865097.396626 th=0.0 TM: 8.000e-03
- s11 row9 f=647865097.396626 th=30.0 TM: 7.000e-03
- s11 row10 f=647865097.396626 th=60.0 TE: 6.000e-03
- s11 row11 f=647865097.396626 th=60.0 TM: 5.000e-03
- s11 row2 f=600000000.0 th=30.0 TE: 4.000e-03
- s11 row5 f=600000000.0 th=60.0 TM: 4.000e-03
- s11 row8 f=647865097.396626 th=30.0 TE: 4.000e-03
- s11 row13 f=699548640.707899 th=0.0 TM: 4.000e-03
- depth mismatch s07 row30 f=880679560.573241 th=0.0 TE

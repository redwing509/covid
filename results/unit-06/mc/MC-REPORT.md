# Rule B (Monte Carlo percentile curves)

OVERALL: **PASS**  (engine 2: 20 seeds, engine 3: 20 seeds, engine 1: 20 seeds)

| comparison | cells | share |z|>3.5 | max |z| | mean z | max rel diff of p50 | verdict |
|---|---|---|---|---|---|---|
| B1 peak(grid): engine2 - engine1 | 4392 | 0.39 % | 4.80 | -0.030 | 3.520 % (stack/freq (22, 15)) | PASS |
| B1 R: engine2 - engine1 | 4392 | 0.39 % | 4.91 | -0.011 | 4.536 % (stack/freq (4, 6)) | PASS |
| B2 R: engine3 - engine1 | 4392 | 0.25 % | 4.53 | -0.069 | 4.664 % (stack/freq (4, 6)) | PASS |
| B3 dense peak: engine3 - engine2 | 4392 | 0.18 % | 4.48 | +0.146 | 0.799 % (stack/freq (16, 40)) | PASS |
| B3b R: engine3 - engine2 | 4392 | 0.27 % | 4.41 | -0.153 | 1.336 % (stack/freq (6, 5)) | PASS |

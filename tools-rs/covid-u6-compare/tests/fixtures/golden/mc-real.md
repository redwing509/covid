# Rule B (Monte Carlo percentile curves)

OVERALL: **PASS**  (engine 2: 20 seeds, engine 3: 20 seeds, engine 1: 20 seeds)

| comparison | cells | share |z|>3.5 | max |z| | mean z | max rel diff of p50 | verdict |
|---|---|---|---|---|---|---|
| B1 peak(grid): engine2 - engine1 | 183 | 0.00 % | 3.32 | -0.055 | 0.722 % (stack/freq (0, 26)) | PASS |
| B1 R: engine2 - engine1 | 183 | 0.55 % | 3.51 | +0.063 | 0.731 % (stack/freq (0, 26)) | PASS |
| B2 R: engine3 - engine1 | 183 | 0.55 % | 3.56 | -0.017 | 0.551 % (stack/freq (0, 19)) | PASS |
| B3 dense peak: engine3 - engine2 | 183 | 0.00 % | 2.52 | +0.079 | 0.239 % (stack/freq (0, 44)) | PASS |
| B3b R: engine3 - engine2 | 183 | 0.00 % | 2.73 | -0.183 | 0.247 % (stack/freq (0, 24)) | PASS |

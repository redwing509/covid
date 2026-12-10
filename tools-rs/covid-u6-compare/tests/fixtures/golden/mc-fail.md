# Rule B (Monte Carlo percentile curves)

OVERALL: **FAIL**  (engine 2: 20 seeds, engine 3: 20 seeds, engine 1: 20 seeds)

| comparison | cells | share |z|>3.5 | max |z| | mean z | max rel diff of p50 | verdict |
|---|---|---|---|---|---|---|
| B1 peak(grid): engine2 - engine1 | 183 | 0.00 % | 3.32 | -0.047 | 19816.693 % (stack/freq (0, 5)) | PASS |
| B1 R: engine2 - engine1 | 183 | 0.55 % | 3.51 | +0.057 | 3.843 % (stack/freq (0, 9)) | PASS |
| B2 R: engine3 - engine1 | 183 | 31.69 % | 602.42 | -1.528 | 118.140 % (stack/freq (0, 23)) | FAIL |
| B3 dense peak: engine3 - engine2 | 183 | 0.00 % | 2.52 | +0.074 | 852.021 % (stack/freq (0, 7)) | PASS |
| B3b R: engine3 - engine2 | 183 | 33.33 % | 2875.97 | +2.134 | 117.882 % (stack/freq (0, 23)) | FAIL |

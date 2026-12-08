# Rule B (Monte Carlo percentile curves)

OVERALL: **PASS**  (engine 2: 5 seeds, engine 3: 7 seeds, engine 1: 20 seeds)

| comparison | cells | share |z|>3.5 | max |z| | mean z | max rel diff of p50 | verdict |
|---|---|---|---|---|---|---|
| B1 peak(grid): engine2 - engine1 | 183 | 0.55 % | 3.52 | -0.028 | 0.789 % (stack/freq (0, 44)) | PASS |
| B1 R: engine2 - engine1 | 183 | 0.00 % | 3.12 | +0.028 | 1.060 % (stack/freq (0, 28)) | PASS |
| B2 R: engine3 - engine1 | 183 | 0.00 % | 3.33 | -0.011 | 0.537 % (stack/freq (0, 19)) | PASS |
| B3 dense peak: engine3 - engine2 | 183 | 0.00 % | 3.13 | -0.075 | 0.592 % (stack/freq (0, 44)) | PASS |
| B3b R: engine3 - engine2 | 183 | 0.00 % | 2.93 | -0.053 | 0.755 % (stack/freq (0, 28)) | PASS |

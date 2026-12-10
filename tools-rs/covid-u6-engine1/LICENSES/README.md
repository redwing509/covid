# Third-party notices for covid-u6-engine1

Added 9 Dec 2026 after the Codex review of Covid PR 6 (must-fix M4). The crate's own code is MIT (see the
repository LICENSE). Parts are ported from NumPy and carry NumPy's and its upstream authors' terms, copied
verbatim below from the NumPy 2.5.5 wheel's license files:

| file | covers | upstream |
|---|---|---|
| `numpy-LICENSE.txt` | NumPy itself (BSD-3-Clause, plus bundled components) | numpy/numpy LICENSE.txt |
| `numpy-random-LICENSE.md` | numpy/random (SeedSequence, bit generators), NCSA / BSD-3-Clause | numpy/random/LICENSE.md |
| `numpy-random-distributions-LICENSE.md` | ziggurat normal tables (`src/zig.rs`), NumPy BSD-3-Clause + Julia MIT | numpy/random/src/distributions/LICENSE.md |
| `pcg64-LICENSE.md` | PCG64 (`src/rng.rs`), PCG MIT (Melissa O'Neill) + NumPy BSD-3-Clause | numpy/random/src/pcg64/LICENSE.md |
| `seedsequence-LICENSE.txt` | SeedSequence (`src/rng.rs`), MIT (Melissa E. O'Neill 2015, NumPy Developers 2019) | header of numpy/random/bit_generator.pyx |

Ported files: `src/rng.rs` (SeedSequence, PCG64, ziggurat normal) and `src/zig.rs` (ziggurat tables).

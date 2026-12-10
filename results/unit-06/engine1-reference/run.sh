#!/bin/bash
# Covid unit 6 gated chain (t1747u). s1 TMM sweep -> gate (24 jsons, energy balance err < 1e-6) -> s2 MC -> s3 summary.
# Runs the Rust port tools-rs/covid-u6-engine1 (`chain`), which does these steps with the same messages and exit
# codes (3 TMM failed, 4 wrong file count, 5 balance gate, 6 Monte Carlo failed). The Python driver this script called
# was removed from the repository (git history at 8486c49). COVID_U6_ENGINE1 overrides the binary (default: covid-u6-engine1 on PATH).
set -u
D=/opt/covid-tools/unit06-sar; O=$D/results; cd "$D" || exit 1
exec "${COVID_U6_ENGINE1:-covid-u6-engine1}" chain "$O"

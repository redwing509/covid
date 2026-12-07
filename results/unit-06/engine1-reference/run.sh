#!/bin/bash
# Covid unit 6 gated chain (t1747u). s1 TMM sweep -> gate (24 jsons, energy balance err < 1e-6) -> s2 MC -> s3 summary.
set -u
D=/opt/covid-tools/unit06-sar; PY=/opt/cancer-tools/envs/rf/bin/python; O=$D/results; cd $D
$PY unit06_sar.py tmm $O 2 || { echo "s1 FAIL"; exit 3; }
n=$(ls $O/tmm_s*.json | wc -l); [ "$n" -eq 24 ] || { echo "GATE FAIL tmm n=$n"; exit 4; }
$PY - <<P || { echo "GATE FAIL balance"; exit 5; }
import json,glob; m=max(json.load(open(p))["result"]["max_balance_err"] for p in glob.glob("$O/tmm_s*.json")); print("max_balance_err",m); assert m<1e-6
P
echo "GATE PASS s1 $(date '+%F %T %Z')"
$PY unit06_sar.py mc $O 2 || { echo "s2 FAIL"; exit 6; }
$PY unit06_sar.py summary $O; echo "end rc=$? $(date '+%F %T %Z')"

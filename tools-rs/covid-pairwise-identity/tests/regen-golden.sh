#!/bin/bash
# Writes tests/fixtures/golden/<case>.{stdout,stderr,rc} by running the ORIGINAL Python script on each fixture.
set -uo pipefail
cd "$(dirname "$0")/.."
PY=../../tools/test01_mean_pairwise_identity.py
for f in tests/fixtures/*.fa; do
  c=$(basename "$f" .fa)
  python3 "$PY" "$f" > "tests/fixtures/golden/$c.stdout" 2> "tests/fixtures/golden/$c.stderr"; echo $? > "tests/fixtures/golden/$c.rc"
  echo "$c rc=$(cat tests/fixtures/golden/$c.rc) $(cat tests/fixtures/golden/$c.stdout)"
done

#!/bin/bash
# Regenerates tests/fixtures/golden/* by running the ORIGINAL Python scripts on the fixtures.
# Run from the crate dir. Needs python3 (standard library only). The Rust tests then must match these files byte for byte.
set -euo pipefail
cd "$(dirname "$0")/.."
PY=../../results/unit-06/compare
OUT=tests/fixtures/golden
F=tests/fixtures
S2=../../results/unit-06/outputs/engine2-sweep
S3=../../results/unit-06/outputs/engine3-sweep
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
perturb() { # spec srcroot(e1 e2 e3 dirs) -> copies + edits under $T/<name>
  local spec=$1 name=$2 e1=$3 e2=$4 e3=$5
  mkdir -p "$T/$name"; cp -r "$e1" "$T/$name/e1"; cp -r "$e2" "$T/$name/e2"; cp -r "$e3" "$T/$name/e3"
  grep -v '^#' "$spec" | while IFS=$'\t' read -r eng file row col val; do
    f="$T/$name/$eng/$file"
    awk -F, -v OFS=, -v r="$row" -v c=$((col+1)) -v v="$val" '(r=="*" && NR>1) || NR==r+2 {$c=v}1' "$f" > "$f.new" && mv "$f.new" "$f"
  done
}
run() { local tag=$1; shift; set +e; "$@" > "$OUT/$tag.stdout"; echo $? > "$OUT/$tag.rc"; set -e; }
run det-real python3 $PY/compare_det.py $F/e1-tmm $S2 $S3 "$OUT/det-real.md"
perturb $F/perturb-det.tsv det $F/e1-tmm $S2 $S3
run det-fail python3 $PY/compare_det.py "$T/det/e1" "$T/det/e2" "$T/det/e3" "$OUT/det-fail.md"
STACKS=0 run mc-real python3 $PY/compare_mc.py $F/mc/e1 $F/mc/e2 $F/mc/e3 "$OUT/mc-real.md"
STACKS=0 run mc-k5k7 python3 $PY/compare_mc.py $F/mc/e1 $F/mc/e2 $F/mc/e3 "$OUT/mc-k5k7.md" 5 7
perturb $F/perturb-mc.tsv mc $F/mc/e1 $F/mc/e2 $F/mc/e3
STACKS=0 run mc-fail python3 $PY/compare_mc.py "$T/mc/e1" "$T/mc/e2" "$T/mc/e3" "$OUT/mc-fail.md"
head -n 3 "$OUT"/*.md | grep OVERALL

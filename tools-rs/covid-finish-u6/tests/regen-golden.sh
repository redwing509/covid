#!/bin/bash
# Writes tests/fixtures/golden/<case>.txt by running the ORIGINAL finish-unit06.sh on each case with fake
# ssh, rsync, sleep and covid-u6-compare (which runs the shared fake-compare). Only edit: the cd target comes from
# FINISH_DIR and the 600 s sleep is fake.
# Output goes to tests/fixtures/shell-golden/ (the shell script's behaviour). tests/fixtures/golden/ holds the
# expected covid-finish-u6 output; since the M3 fix its three failure cases differ from the shell, so this script
# does not write there.
set -uo pipefail
cd "$(dirname "$0")/.."
CR=$PWD
PYSRC=../../results/unit-06/compare/finish-unit06.sh
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
sed -e 's|^cd /workspace/covid-unit06-engines$|cd "$FINISH_DIR"|' "$PYSRC" > "$T/finish.sh"
grep -q 'cd "$FINISH_DIR"' "$T/finish.sh" || { echo "patch failed"; exit 1; }
mkdir -p tests/fixtures/shell-golden
for c in tests/fixtures/cases/*/; do
  name=$(basename "$c")
  root="$T/dir"; rm -rf "$root"; mkdir -p "$root/run-e3-mc"
  for i in $(seq "$(cat "$c/e3-csvs" 2>/dev/null || echo 0)"); do touch "$root/run-e3-mc/x$i.csv"; done
  state="$T/state"; rm -rf "$state"; mkdir -p "$state"
  ( cd "$root" && PATH="$CR/tests/fake-bin:$PATH" FINISH_DIR="$root" FAKE_CASE="$CR/${c%/}" FAKE_STATE="$state" \
      timeout 60 bash "$T/finish.sh" > "$T/stdout" 2> "$T/stderr"; echo $? > "$T/rc" )
  ( cd "$root" && { for l in FINISH.log; do echo "=== $l"; sed -E 's/^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2} [A-Z]+ /@STAMP@ /' "$l"; done
      echo "=== run-e2-mc"; ls run-e2-mc 2>/dev/null | sort
      echo "=== calls"; cat "$state/calls.log"; } > "$T/files" )
  { echo "=== stdout"; cat "$T/stdout"; echo "=== stderr"; cat "$T/stderr"; echo "=== rc"; cat "$T/rc"; cat "$T/files"; } \
    | sed -e "s|$root|@DIR@|g" -e "s|$CR|@CRATE@|g" > "tests/fixtures/shell-golden/$name.txt"
done

#!/bin/bash
# Writes tests/fixtures/golden/<case>.txt by running the ORIGINAL tools/test01_run.py on each fixture case
# with the fake tools in tests/fake-bin. The only edit to the Python copy: the pinned tool dir and the
# identity-gate script path come from env vars (COVID_TOOLS_BIN, IDENT_SCRIPT) instead of fixed paths.
set -uo pipefail
cd "$(dirname "$0")/.."
CR=$PWD
PYSRC=../../tools/test01_run.py
IDENT=$(realpath ../../results/test-01/run-logs/identity-gate-script.py)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
sed -e 's|bindir = Path("/opt/covid-tools/bin")|bindir = Path(os.environ["COVID_TOOLS_BIN"])|' \
    -e 's|ident_script = Path("/workspace/covid/results/test-01/run-logs/identity-gate-script.py")|ident_script = Path(os.environ["IDENT_SCRIPT"])|' \
    "$PYSRC" > "$T/test01_run.py"
grep -q 'os.environ\["COVID_TOOLS_BIN"\]' "$T/test01_run.py" && grep -q 'os.environ\["IDENT_SCRIPT"\]' "$T/test01_run.py" || { echo "patch failed"; exit 1; }
mkdir -p tests/fixtures/golden
for c in tests/fixtures/cases/*/; do
  name=$(basename "$c")
  root="$T/root"; rm -rf "$root"; mkdir -p "$root"; cp -r tests/fixtures/data "$root/"
  sel="$CR/tests/fixtures/selection/$(cat "$c/selection")"
  ( cd "$root" && FAKE_CASE="$CR/$c" COVID_TOOLS_BIN="$CR/tests/fake-bin" IDENT_SCRIPT="$IDENT" \
      python3 "$T/test01_run.py" "$sel" "$root" > "$T/stdout" 2> "$T/stderr"; echo $? > "$T/rc" )
  # Python tracebacks end with the exception line; keep only that (the Rust port prints the message only).
  if grep -q '^Traceback' "$T/stderr"; then tail -n 1 "$T/stderr" > "$T/stderr.x"; mv "$T/stderr.x" "$T/stderr"; fi
  tests/bundle.sh "$root" "$T" "$CR" "python3 $IDENT" > "tests/fixtures/golden/$name.txt"
  echo "$name rc=$(cat "$T/rc") $(head -n 1 "$T/stdout")"
done

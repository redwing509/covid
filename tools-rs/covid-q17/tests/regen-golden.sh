#!/bin/bash
# Writes tests/fixtures/golden/<case>.txt by running the ORIGINAL tools/q17_run.py on each fixture case
# (tests/fixtures/base plus the case's overlay/) with the fake tools in tests/fake-bin. The only edit to the
# Python copy: the pinned tool dir comes from COVID_TOOLS_BIN instead of /opt/covid-tools/bin.
set -uo pipefail
cd "$(dirname "$0")/.."
CR=$PWD
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkdir "$T/py"
cp ../../tools/test01_run.py "$T/py/"
sed -e 's|bindir = Path("/opt/covid-tools/bin")|bindir = Path(os.environ["COVID_TOOLS_BIN"])|' ../../tools/q17_run.py > "$T/py/q17_run.py"
grep -q 'os.environ\["COVID_TOOLS_BIN"\]' "$T/py/q17_run.py" || { echo "patch failed"; exit 1; }
mkdir -p tests/fixtures/golden
for c in tests/fixtures/cases/*/; do
  name=$(basename "$c")
  root="$T/root"; rm -rf "$root"; mkdir -p "$root"
  cp -r tests/fixtures/base/. "$root/"
  [ -d "$c/overlay" ] && cp -r "$c/overlay/." "$root/"
  mkdir -p "$root/tools"; cp ../../tools/test01_mean_pairwise_identity.py "$root/tools/"
  ( cd "$root" && Q17_ROOT="$root" FAKE_CASE="$CR/$c" COVID_TOOLS_BIN="$CR/tests/fake-bin" \
      python3 "$T/py/q17_run.py" > "$T/stdout" 2> "$T/stderr"; echo $? > "$T/rc" )
  # Python tracebacks end with the exception line; keep only that (the Rust port prints the message only).
  if grep -q '^Traceback' "$T/stderr"; then tail -n 1 "$T/stderr" > "$T/stderr.x"; mv "$T/stderr.x" "$T/stderr"; fi
  rm -rf "$root/tools"
  tests/bundle.sh "$root" "$T" "$CR" "$CR/$c" > "tests/fixtures/golden/$name.txt"
  echo "$name rc=$(cat "$T/rc") $(grep -E "\"(method2_verdict|method3_primary|method3_nj|method3_verdict|method2_attempt)\"" "$T/stdout" | tr -d " ,\n") $(head -c 120 "$T/stderr")"
done

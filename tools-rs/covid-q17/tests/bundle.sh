#!/bin/bash
# bundle.sh ROOT OUTDIR CRATE_DIR CASE_DIR: prints stdout/stderr/rc from OUTDIR and every file the Q-17 runner wrote
# under ROOT/results/test-01/q17, normalized: ROOT/crate paths -> @ROOT@/@CRATE@, run timestamps -> @NOW@, and
# the Python identity-gate command (python3 .../identity-gate-script.py) -> covid-pairwise-identity.
# identity-gate-script.py (the Python runner's copy of the gate script) is left out; method3-pairs.json is
# recorded as its SHA-256 unless CASE_DIR/full-pairs exists.
root=$1 out=$2 cr=$3 case=$4
norm() {
  sed -E -e "s|$root|@ROOT@|g" -e "s|$cr|@CRATE@|g" \
    -e 's/^(# Q-17 (start|end) )[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2} [AP]M [A-Za-z0-9+-]*/\1@NOW@/' \
    -e 's/("written_at": ")[^"]*"/\1@NOW@"/' \
    -e 's#^\$ nice -n 19 [^ ]*python3[^ ]* [^ ]*identity-gate-script\.py #$ covid-pairwise-identity #' \
    -e 's#[^ ]*python3[^ ]* [^ ]*identity-gate-script\.py #covid-pairwise-identity #g'
}
for f in stdout stderr rc; do echo "=== $f"; norm < "$out/$f"; done
q=results/test-01/q17
( cd "$root" && find $q -type f ! -name identity-gate-script.py 2>/dev/null | LC_ALL=C sort ) | while read -r p; do
  echo "=== $p"
  if [ "${p##*/}" = method3-pairs.json ] && [ ! -e "$case/full-pairs" ]; then
    echo "sha256=$(sha256sum < "$root/$p" | cut -d' ' -f1) bytes=$(wc -c < "$root/$p")"
  else
    norm < "$root/$p"; [ -s "$root/$p" ] && [ -n "$(tail -c1 "$root/$p")" ] && echo
  fi
  echo "<<EOF>>"
done

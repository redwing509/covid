#!/bin/bash
# bundle.sh ROOT OUTDIR CRATE_DIR [IDENT_PREFIX]: prints every output file under ROOT (except BLAST db), plus
# stdout/stderr/rc from OUTDIR, with ROOT and the crate path replaced by placeholders.
root=$1 out=$2 cr=$3 ident=${4:-}
norm() { sed -e "s|$root|@ROOT@|g" -e "s|$cr|@CRATE@|g" ${ident:+-e "s|^\\\$ [^ ]*python3[^ ]* [^ ]*identity-gate-script.py |\$ covid-pairwise-identity |"}; }
for f in stdout stderr rc; do echo "=== $f"; norm < "$out/$f"; done
( cd "$root" && find results data/raw/test-01/work -type f ! -path '*/blast-db/*' 2>/dev/null | LC_ALL=C sort ) | while read -r p; do
  echo "=== $p"; norm < "$root/$p"; [ -s "$root/$p" ] && [ -n "$(tail -c1 "$root/$p")" ] && echo; echo "<<EOF>>"
done

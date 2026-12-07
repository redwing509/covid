#!/bin/bash
# Waits for the engine 2 (vps3 seeds 0-9, mail seeds 10-19) and engine 3 (box) Monte-Carlo runs, then pulls engine 2 output and runs compare_mc.py.
# Writes /workspace/covid-unit06-engines/MC-REPORT.md and FINISH.log. No network side effects besides ssh read/rsync from vps3.
cd /workspace/covid-unit06-engines
while true; do
  n3=$(ls run-e3-mc/*.csv 2>/dev/null | wc -l)
  n2a=$(ssh -o ConnectTimeout=10 vps3 'ls ~/covid-unit06/e2/*.csv 2>/dev/null | wc -l' 2>/dev/null || echo 0)
  n2b=$(ssh -o ConnectTimeout=10 mail 'ls ~/covid-unit06/e2b/*.csv 2>/dev/null | wc -l' 2>/dev/null || echo 0)
  n2=$((n2a+n2b))
  echo "$(date '+%F %T %Z') e2=$n2/480 e3=$n3/480" >> FINISH.log
  if [ "$n2" -ge 480 ] && [ "$n3" -ge 480 ]; then break; fi
  sleep 600
done
mkdir -p run-e2-mc && rsync -a vps3:covid-unit06/e2/ run-e2-mc/ && rsync -a mail:covid-unit06/e2b/ run-e2-mc/
python3 wt/results/unit-06/compare/compare_mc.py e1-results run-e2-mc run-e3-mc MC-REPORT.md >> FINISH.log 2>&1
echo "$(date '+%F %T %Z') finished rc=$?" >> FINISH.log

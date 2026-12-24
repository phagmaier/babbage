#!/usr/bin/env bash
set -euo pipefail

tar -xzf /download.tar.gz
cd Babbage
cp /checks/download/override.cfg .
for visit in first_visit second_visit training_visit; do
  timeout 90 xvfb-run -a -s "-screen 0 1920x1080x24" \
    ./Babbage.x86_64 --audio-driver Dummy -- "$visit" 2>&1 | tee ../visit.log
  grep -q "^Download check passed: $visit" ../visit.log
done

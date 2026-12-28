#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
treatments=${1:?"treatments, for example 1 or 2,3"}
out=${2:-target/out/faces}
set_=${3:-samples}
work=target/out/portraits/$set_
python=tools/bin/venv/bin/python
modes=()
[[ $treatments == *1* ]] && modes+=(photo)
[[ $treatments == *[23]* ]] && modes+=(drawn)
rm -rf "$work"
mkdir -p "$work/parts"
if [ "$set_" = samples ]; then "$python" tools/portraits/people.py "$work/parts" 1 samples; else "$python" tools/portraits/people.py "$work/parts" 38; fi
for part in "$work"/parts/part*.json; do
  nice "${BLENDER:-blender}" -b --factory-startup --python-exit-code 1 --python tools/portraits/render.py -- "$part" "$work/renders" "$(IFS=,; echo "${modes[*]}")"
  nice "$python" tools/portraits/style.py "$work/renders" "$out" "$treatments"
  [ "$set_" = samples ] || rm -r "$work/renders"
done

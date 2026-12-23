#!/usr/bin/env bash
cd "$(dirname "$0")/../.."
BLENDER=${BLENDER:-$HOME/.local/opt/blender/blender}
mkdir -p data/raw/human/parts data/raw/human/renders
tools/bin/venv/bin/python tools/portraits/eyes.py
python3 tools/portraits/people.py data/raw/human/parts 2
for i in 0 1; do
  (for try in 1 2 3 4 5; do NI_SAMPLES=16 nice -n 3 "$BLENDER" -b --factory-startup --python tools/portraits/render.py -- "data/raw/human/parts/part$i.json" data/raw/human/renders >"data/raw/human/part$i.log" 2>&1 && break; sleep 3; done) &
done
wait

#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
out=${1:-target/out/rooms/assets}
work=target/out/rooms/renders
python=${NI_PYTHON:-tools/bin/venv/bin/python}
python3 -I tools/rooms/fetch.py
"$python" tools/rooms/chart.py data/raw/rooms/map.png
nice "${BLENDER:-blender}" -b --factory-startup --disable-autoexec --python-exit-code 1 --python tools/rooms/render.py -- "$work"
"$python" tools/rooms/finish.py "$work" "$out"
"$python" tools/rooms/cut.py client/assets/cast "$out"

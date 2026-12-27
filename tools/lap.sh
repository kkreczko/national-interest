#!/bin/bash
name=${1:?usage: tools/lap.sh <name of the lap>}
here=$(git rev-parse --show-toplevel) || exit 9
main=$(cd "$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
logs="$main/target/lap"
godot="$main/tools/bin/godot"
server="$here/target/shared/release/ni-server"
mkdir -p "$logs"
[ -f "$main/tools/bin/limits" ] && . "$main/tools/bin/limits"
threads=${NI_THREADS:-4}
export NI_PRIORITY=${NI_LAP_NICE:-10}
cd "$here" || exit 9
calm() { until awk -v most="${NI_CALM:-8}" '{exit !($1 < most)}' /proc/loadavg; do sleep 10; done; }
bash "$main/tools/build.sh" test --release ${PK:---workspace} --no-fail-fast > "$logs/$name.test.log" 2>&1
echo "tests rc $?"
grep "test result" "$logs/$name.test.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "passed", p+0, "failed", f+0, "ignored", i+0}'
grep -E "^test .* FAILED|panicked" "$logs/$name.test.log" | head -20
bash "$main/tools/build.sh" build --release -p ni-server > "$logs/$name.build.log" 2>&1
echo "build rc $?"
calm
RAYON_NUM_THREADS=$threads nice -n "$NI_PRIORITY" python3 tools/smoke.py "$server" 3 > "$logs/$name.smoke-pol.log" 2>&1
echo "smoke POL rc $?"
calm
RAYON_NUM_THREADS=$threads nice -n "$NI_PRIORITY" python3 tools/smoke.py "$server" 3 TWN > "$logs/$name.smoke-twn.log" 2>&1
echo "smoke TWN rc $?"
calm
RAYON_NUM_THREADS=$threads nice -n "$NI_PRIORITY" "$godot" --headless --path client --import > "$logs/$name.import.log" 2>&1
echo "import rc $?"
echo "import errors: $(grep -i error "$logs/$name.import.log" | grep -vc "error\.ogg")"

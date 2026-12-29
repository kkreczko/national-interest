#!/bin/bash
set=full
case "$1" in quick|full) set=$1; shift ;; esac
name=${1:-$set}
if [ "$set" = full ] && [ -z "$1" ]; then echo "usage: tools/lap.sh [quick|full] <name of the lap>"; exit 9; fi
here=$(git rev-parse --show-toplevel) || exit 9
main=$(cd "$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
logs="$main/target/lap"
godot="$main/tools/bin/godot"
server="$here/target/shared/release/ni-server"
mkdir -p "$logs/passed"
[ -f "$main/tools/bin/limits" ] && . "$main/tools/bin/limits"
threads=${NI_THREADS:-4}
export NI_PRIORITY=${NI_LAP_NICE:-10}
export NI_LANE=lap
cd "$here" || exit 9
tip=$(git rev-parse HEAD)
bad=0
took() { echo "$1 rc $2"; [ "$2" = 0 ] || bad=1; }
calm() { until awk -v most="${NI_CALM:-8}" '{exit !($1 < most)}' /proc/loadavg; do sleep 10; done; }
started=$(date +%s)
echo "$set set on $(git rev-parse --short HEAD)"
left=$(python3 tools/strip_comments.py --check crates client tools 2>&1 | tail -1)
echo "comments: $left"
[ "$left" = "to remove: 0 comment lines in 0 files" ] || bad=1
faults=$(python3 tools/sources_check.py 2>&1 | tail -1)
echo "sources: $faults"
case "$faults" in *"faults: 0") ;; *) bad=1 ;; esac
base=$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)
marks=$(git log "$base..HEAD" --format='%an|%B' | grep -ciE "co-authored|claude|anthropic|generated with")
others=$(git log "$base..HEAD" --format='%an' | sort -u | grep -vc "^$(git config user.name)$")
echo "attribution: $marks, other authors: $others"
[ "$marks" = 0 ] && [ "$others" = 0 ] || bad=1
: > "$logs/$name.test.log"
if [ "$set" = quick ]; then
  bash "$here/tools/build.sh" check --workspace --tests --examples > "$logs/$name.check.log" 2>&1
  took check $?
  for crate in crates/*/; do
    crate=$(basename "$crate")
    pick="--lib"
    for file in crates/"$crate"/tests/*.rs; do
      [ -f "$file" ] || continue
      test=$(basename "$file" .rs)
      grep -qx "$crate/$test" tools/slow_tests.txt 2>/dev/null || pick="$pick --test $test"
    done
    [ -f "crates/$crate/src/lib.rs" ] || pick=${pick#--lib}
    [ -n "${pick// /}" ] || continue
    bash "$here/tools/build.sh" test --release -p "$crate" $pick --no-fail-fast >> "$logs/$name.test.log" 2>&1 || bad=1
  done
  echo "tests done"
else
  bash "$here/tools/build.sh" test --release ${PK:---workspace} --no-fail-fast > "$logs/$name.test.log" 2>&1
  took tests $?
fi
grep "test result" "$logs/$name.test.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "passed", p+0, "failed", f+0, "ignored", i+0}'
grep -E "^test .* FAILED|panicked|^error" "$logs/$name.test.log" | head -20
grep -q "test result: FAILED\|^error" "$logs/$name.test.log" && bad=1
bash "$here/tools/build.sh" build --release -p ni-server > "$logs/$name.build.log" 2>&1
took build $?
calm
RAYON_NUM_THREADS=$threads nice -n "$NI_PRIORITY" python3 tools/smoke.py "$server" 3 > "$logs/$name.smoke-pol.log" 2>&1
took "smoke POL" $?
if [ "$set" = full ]; then
  calm
  RAYON_NUM_THREADS=$threads nice -n "$NI_PRIORITY" python3 tools/smoke.py "$server" 3 TWN > "$logs/$name.smoke-twn.log" 2>&1
  took "smoke TWN" $?
fi
calm
RAYON_NUM_THREADS=$threads nice -n "$NI_PRIORITY" "$godot" --headless --path client --import > "$logs/$name.import.log" 2>&1
took import $?
errors=$(grep -i error "$logs/$name.import.log" | grep -vc "error\.ogg")
echo "import errors: $errors"
[ "$errors" = 0 ] || bad=1
if [ "$set" = full ]; then
  python3 - "$logs/$name.test.log" tools/slow_tests.txt <<'PY'
import re, sys
slow = set(open(sys.argv[2]).read().split())
at = None
for line in open(sys.argv[1]):
    found = re.search(r"Running tests/(\w+)\.rs \(target/shared/release/build/([a-z\-]+)/", line)
    if found:
        at = found.group(2) + "/" + found.group(1)
        continue
    if "Running" in line:
        at = None
        continue
    found = re.match(r"test result: .* finished in ([\d.]+)s", line)
    if found and at:
        if float(found.group(1)) >= 30 and at not in slow:
            print("slow and not on the list:", at, found.group(1))
        at = None
PY
fi
if [ -n "$(git status --porcelain --untracked-files=no)" ] || [ "$(git rev-parse HEAD)" != "$tip" ]; then echo "the tree changed during the set: no mark"; bad=1; fi
echo "minutes: $(( ($(date +%s) - started) / 60 ))"
if [ "$bad" = 0 ]; then
  echo "$tip" > "$logs/passed/quick-$tip"
  [ "$set" = full ] && echo "$tip" > "$logs/passed/full-$tip"
  echo "$set set passed on $(git rev-parse --short HEAD)"
else
  echo "$set set FAILED on $(git rev-parse --short HEAD)"
fi
exit $bad

#!/bin/bash
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
main=$(cd "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
here=$(git rev-parse --show-toplevel 2>/dev/null || echo "$main")
case "$here" in "$main"/*|"$main") ;; *) here=$main ;; esac
mkdir -p "$main/target" "$here/target"
limits="$main/tools/bin/limits"
[ -f "$limits" ] && . "$limits"
builds=${NI_BUILDS:-1}
runs=${NI_RUNS:-1}
export NI_CONFIG="${NI_CONFIG:-$here/target/out/config-home}"
export CARGO_TARGET_DIR="$here/target/shared" CARGO_BUILD_JOBS="${JOBS:-${NI_JOBS:-4}}" RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-${NI_THREADS:-4}}"
build=(systemd-run --user --scope --quiet -p MemoryMax="${NI_BUILD_MEMORY:-6G}" -p MemorySwapMax=1G nice -n "${NI_PRIORITY:-${NI_NICE:-10}}")
run=(systemd-run --user --scope --quiet -p MemoryMax="${NI_RUN_MEMORY:-4G}" -p MemorySwapMax=1G nice -n "${NI_PRIORITY:-${NI_NICE:-10}}")
head=()
plain=1
for a in "$@"; do
  [ "$a" = "--" ] && break
  [ "$a" = "--no-run" ] && plain=0
  head+=("$a")
done
seat() {
  local kind=$1 count=$2 i line mine first
  if [ -n "${NI_LANE:-}" ]; then kind="$NI_LANE.$kind"; count=1; fi
  line="$main/target/line/$kind"
  mkdir -p "$line"
  exec {gate}>"$line.gate"
  flock "$gate"
  mine=$(( $(cat "$line.last" 2>/dev/null || echo 0) + 1 ))
  echo "$mine" > "$line.last"
  echo $$ > "$line/.$mine" && mv "$line/.$mine" "$line/$mine"
  exec {gate}>&-
  while :; do
    [ -e "$line/$mine" ] || { echo $$ > "$line/.$mine" && mv "$line/.$mine" "$line/$mine"; }
    first=
    for i in $(ls "$line" | sort -n); do
      if kill -0 "$(cat "$line/$i" 2>/dev/null)" 2>/dev/null; then first=$i; break; fi
      rm -f "$line/$i"
    done
    if [ "$first" = "$mine" ]; then
      for i in $(seq 1 "$count"); do
        exec {fd}>"$main/target/$kind.$i.lock"
        if flock -n "$fd"; then rm -f "$line/$mine"; return; fi
        exec {fd}>&-
      done
    fi
    sleep 1
  done
}
leave() { exec {fd}>&-; }
case "${1:-}:$plain" in
  test:1|bench:1)
    seat build "$builds"
    "${build[@]}" cargo "${head[@]}" --no-run
    leave
    seat run "$runs"
    exec "${run[@]}" cargo "$@" ;;
  run:1)
    seat build "$builds"
    "${build[@]}" cargo build "${head[@]:1}"
    leave
    seat run "$runs"
    exec "${run[@]}" cargo "$@" ;;
  *)
    seat build "$builds"
    exec "${build[@]}" cargo "$@" ;;
esac

#!/bin/bash
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
main=$(cd "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
here=$(git rev-parse --show-toplevel 2>/dev/null || echo "$main")
case "$here" in "$main"/*|"$main") ;; *) here=$main ;; esac
mkdir -p "$main/target" "$here/target"
export CARGO_TARGET_DIR="$here/target/shared" CARGO_BUILD_JOBS="${JOBS:-4}" RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-4}"
lock="$main/target/build.lock"
build=(systemd-run --user --scope --quiet -p MemoryMax=6G -p MemorySwapMax=1G nice -n 10)
run=(systemd-run --user --scope --quiet -p MemoryMax=4G -p MemorySwapMax=1G nice -n 10)
head=()
plain=1
for a in "$@"; do
  [ "$a" = "--" ] && break
  [ "$a" = "--no-run" ] && plain=0
  head+=("$a")
done
seat() {
  exec {fd}>"$main/target/run.lock"
  flock "$fd"
}
case "${1:-}:$plain" in
  test:1|bench:1)
    flock "$lock" "${build[@]}" cargo "${head[@]}" --no-run
    seat
    exec "${run[@]}" cargo "$@" ;;
  run:1)
    flock "$lock" "${build[@]}" cargo build "${head[@]:1}"
    seat
    exec "${run[@]}" cargo "$@" ;;
  *)
    exec flock "$lock" "${build[@]}" cargo "$@" ;;
esac

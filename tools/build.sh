#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
main=$(cd "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
here=$(git rev-parse --show-toplevel 2>/dev/null || echo "$main")
case "$here" in "$main"/*|"$main") ;; *) here=$main ;; esac
mkdir -p "$main/target" "$here/target"
export CARGO_TARGET_DIR="$here/target/shared" CARGO_BUILD_JOBS="${JOBS:-6}"
exec flock "$main/target/build.lock" systemd-run --user --scope --quiet -p MemoryMax=7G -p MemorySwapMax=1G nice -n 10 cargo "$@"

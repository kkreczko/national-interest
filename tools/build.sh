#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$root/target"
export CARGO_TARGET_DIR="$root/target/shared" CARGO_BUILD_JOBS="${JOBS:-6}"
exec flock "$root/target/build.lock" systemd-run --user --scope --quiet -p MemoryMax=7G -p MemorySwapMax=1G nice -n 10 cargo "$@"

#!/usr/bin/env bash
root=$(cd "$(dirname "$0")/.." && pwd)
export CARGO_TARGET_DIR="$root/target/check" CARGO_BUILD_JOBS="${JOBS:-3}" CARGO_PROFILE_DEV_DEBUG=0
exec systemd-run --user --scope --quiet -p MemoryMax=3G -p MemorySwapMax=1G nice -n 5 cargo check "$@"

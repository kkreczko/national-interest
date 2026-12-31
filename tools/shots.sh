#!/bin/bash
set -eu
size=${1:?usage: tools/shots.sh <width>x<height> <output folder> [scene]}
out=$(mkdir -p "${2:?output folder}" && cd "$2" && pwd)
scene=${3:-res://dev/shots.tscn}
root=$(cd "$(dirname "$0")/.." && pwd)
main=$(cd "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
command -v sway >/dev/null || { echo "sway is needed for a private screen" >&2; exit 1; }
room=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/ni-shots.XXXXXX")
chmod 700 "$room"
home=${NI_HOME:-$root/target/out/shots-home}
mkdir -p "$home/data" "$home/config"
cat > "$room/config" <<END
xwayland disable
output HEADLESS-1 resolution $size position 0 0
default_border none
default_floating_border none
for_window [app_id=".*"] floating enable, move position 0 0
END
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE -u SWAYSOCK XDG_RUNTIME_DIR="$room" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway --unsupported-gpu -c "$room/config" > "$room/log" 2>&1 &
screen=$!
game=
finish() {
  trap - EXIT INT TERM
  if [ -n "$game" ]; then
    kill "$game" 2>/dev/null || true
    wait "$game" 2>/dev/null || true
  fi
  kill "$screen" 2>/dev/null || true
  wait "$screen" 2>/dev/null || true
  rm -rf "$room"
}
trap finish EXIT
trap 'finish; exit 130' INT TERM
for _ in $(seq 100); do
  [ -S "$room/wayland-1" ] && break
  sleep 0.1
done
[ -S "$room/wayland-1" ] || { cat "$room/log" >&2; echo "the private screen did not start" >&2; exit 1; }
env -u DISPLAY -u WAYLAND_SOCKET -u HYPRLAND_INSTANCE_SIGNATURE -u SWAYSOCK DBUS_SESSION_BUS_ADDRESS=disabled: XDG_RUNTIME_DIR="$room" WAYLAND_DISPLAY=wayland-1 \
  XDG_DATA_HOME="$home/data" NI_CONFIG="${NI_CONFIG:-$home/config}" NI_SIZE="$size" NI_SHOTS="$out" NI_DONE="$room/done" RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-4}" \
  nice -n 10 "$main/tools/bin/godot" --display-driver wayland --audio-driver Dummy --path "$root/client" "$scene" &
game=$!
code=0
left=50
while kill -0 "$game" 2>/dev/null; do
  sleep 0.1
  [ -s "$room/done" ] || continue
  left=$((left - 1))
  [ "$left" -gt 0 ] || { kill "$game" 2>/dev/null || true; break; }
done
wait "$game" || code=$?
[ -s "$room/done" ] && code=$(cat "$room/done")
game=
exit "$code"

#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
godot=${GODOT:-$root/tools/bin/godot}
build=${BUILD:-$(git -C "$root" rev-list --count HEAD)}
feed=${FEED:-}
bins=${BINS:-$root/target/shared/release}
winbins=${WINBINS:-}
out=${OUT:-$root/target/dist}
commit=$(git -C "$root" rev-parse --short HEAD)
day=$(git -C "$root" log -1 --format=%cs)
rm -rf "$out"
mkdir -p "$out"
"$godot" --headless --path "$root/client" --import >/dev/null 2>&1 || true

stage() {
  dir=$1
  mkdir -p "$dir/data"
  for d in "$root"/data/*; do
    case "$(basename "$d")" in raw) ;; *) cp -r "$d" "$dir/data/" ;; esac
  done
  mkdir -p "$dir/map"
  cp -r "$root/client/map/data" "$dir/map/data"
  cp "$root/client/assets/icon.svg" "$root/tools/installer/icon.ico" "$root/tools/installer/NOTICE.txt" "$root/LICENSE.md" "$dir/"
  mkdir -p "$dir/licences"
  cp "$root"/client/assets/fonts/OFL-*.txt "$dir/licences/"
  printf '{"build": %s, "commit": "%s", "date": "%s", "feed": "%s"}\n' "$build" "$commit" "$day" "$feed" > "$dir/build.json"
}

linux=$out/stage/linux
stage "$linux"
"$godot" --headless --path "$root/client" --export-release Linux "$linux/NationalInterest.x86_64"
test -s "$linux/NationalInterest.x86_64"
cp "$bins/ni-server" "$bins/national-interest" "$linux/"
strip --strip-debug "$linux/ni-server" "$linux/national-interest"
chmod +x "$linux/NationalInterest.x86_64" "$linux/ni-server" "$linux/national-interest"
test -s "$linux/NationalInterest.pck"
files="\"linux\": $(python3 "$root/tools/package_parts.py" "$linux" "$out" linux)"
echo "$build NationalInterest-linux-x86_64.zip $(sha256sum "$out/NationalInterest-linux-x86_64.zip" | cut -d' ' -f1)" > "$out/linux.txt"
sed "s|@FEED@|$feed|" "$root/tools/installer/install-linux.sh" > "$out/install-linux.sh"

if [ -n "$winbins" ]; then
  windows=$out/stage/windows
  stage "$windows"
  "$godot" --headless --path "$root/client" --export-release Windows "$windows/NationalInterest.exe"
  test -s "$windows/NationalInterest.exe"
  cp "$winbins/ni-server.exe" "$winbins/national-interest.exe" "$windows/"
  test -s "$windows/NationalInterest.pck"
  files="$files, \"windows\": $(python3 "$root/tools/package_parts.py" "$windows" "$out" windows)"
  if command -v makensis >/dev/null 2>&1; then
    makensis -V2 -DBUILD="$build" -DSRC="$windows" -DOUT="$out/NationalInterest-Setup.exe" "$root/tools/installer/windows.nsi"
  fi
fi

notes=$(printf '%s' "${NOTES:-}" | python3 -c 'import json, sys; print(json.dumps([l.strip() for l in sys.stdin.read().splitlines() if l.strip()][:30]))')
printf '{"build": %s, "commit": "%s", "date": "%s", "notes": %s, "files": {%s}}\n' "$build" "$commit" "$day" "$notes" "$files" > "$out/manifest.json"
rm -rf "$out/stage"
ls -la "$out"

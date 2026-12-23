#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
godot="$root/tools/bin/godot"
out="$root/target/package/national-interest"
cd "$root"
CARGO_PROFILE_RELEASE_LTO=thin tools/build.sh build --release -p ni-server
mkdir -p "$out/data"
"$godot" --headless --path "$root/client" --import
"$godot" --headless --path "$root/client" --export-release Linux "$out/national-interest"
cp "$root/target/shared/release/ni-server" "$out/ni-server"
strip --strip-debug "$out/ni-server"
for d in "$root"/data/*; do
  case "$(basename "$d")" in raw) ;; *) cp -r "$d" "$out/data/" ;; esac
done
cp "$root/README.md" "$root/client/assets/icon.svg" "$out/"
cat > "$out/national-interest.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=National Interest
Exec=$out/national-interest
Icon=$out/icon.svg
Categories=Game;StrategyGame;
EOF
tar -C "$root/target/package" -czf "$root/target/package/national-interest-linux-x86_64.tar.gz" national-interest
du -sh "$out" "$root/target/package/national-interest-linux-x86_64.tar.gz"

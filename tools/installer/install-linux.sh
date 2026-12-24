#!/bin/sh
set -eu
feed="${NI_FEED:-@FEED@}"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
home="${NI_HOME:-$share/national-interest}"
entry="$share/applications/national-interest.desktop"
link="$HOME/.local/bin/national-interest"

if [ "${1:-}" = "--uninstall" ]; then
  rm -rf "$home" "$entry" "$link"
  echo "National Interest has been removed. Saves and settings stay in ~/.config/national-interest and ~/.local/share/godot/app_userdata/National Interest."
  exit 0
fi

for tool in curl unzip sha256sum; do
  command -v "$tool" >/dev/null 2>&1 || { echo "This installer needs $tool." >&2; exit 1; }
done
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$feed/linux.txt" -o "$tmp/linux.txt"
read -r build file sum < "$tmp/linux.txt"
case "$build" in ''|*[!0-9]*) echo "The download server answered with something unexpected." >&2; exit 1 ;; esac
echo "Downloading National Interest, build $build"
curl -fL --progress-bar "$feed/$file" -o "$tmp/game.zip"
echo "$sum  $tmp/game.zip" | sha256sum -c - >/dev/null || { echo "The download is damaged. Nothing was installed." >&2; exit 1; }
mkdir -p "$home/versions"
rm -rf "$home/versions/$build"
unzip -q "$tmp/game.zip" -d "$home/versions/$build"
chmod +x "$home/versions/$build/NationalInterest.x86_64" "$home/versions/$build/ni-server" "$home/versions/$build/national-interest"
cp "$home/versions/$build/national-interest" "$home/national-interest.fresh"
mv -f "$home/national-interest.fresh" "$home/national-interest"
cp "$home/versions/$build/icon.svg" "$home/icon.svg"
if [ -f "$home/current" ] && [ "$(cat "$home/current")" != "$build" ]; then
  echo "$build" > "$home/pending"
else
  echo "$build" > "$home/current"
fi
mkdir -p "$share/applications" "$HOME/.local/bin"
cat > "$entry" <<EOF
[Desktop Entry]
Type=Application
Name=National Interest
Comment=Turn-based grand strategy about running a state
Exec="$home/national-interest"
Icon=$home/icon.svg
Categories=Game;StrategyGame;
Terminal=false
EOF
ln -sf "$home/national-interest" "$link"
echo "Installed in $home. Start it from the applications menu or with: national-interest"
echo "The game updates itself. To remove it: sh install-linux.sh --uninstall"

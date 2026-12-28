#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
raw=data/raw/human
packs=https://files.makehumancommunity.org/asset_packs
rooms=https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/2k
mkdir -p "$raw/dl" "$raw/packs" "$raw/mh" "$raw/rooms"
get() { [ -s "$raw/dl/$1" ] || { curl -A curl -fsSL --retry 3 -o "$raw/dl/$1.part" "$2" && mv "$raw/dl/$1.part" "$raw/dl/$1"; }; }
get makehuman.tar.gz https://github.com/makehumancommunity/makehuman/archive/refs/heads/master.tar.gz
for p in makehuman_system_assets hair01 glasses01 suits01 suits02 shirts01; do
  get "${p}_cc0.zip" "$packs/$p/${p}_cc0.zip"
  unzip -qo "$raw/dl/${p}_cc0.zip" -d "$raw/packs"
done
tar xzf "$raw/dl/makehuman.tar.gz" -C "$raw/mh"
ln -sfn makehuman-master/makehuman "$raw/mh/makehuman"
for r in paul_lobe_haus reading_room large_corridor; do
  get "$r.hdr" "$rooms/${r}_2k.hdr"
  cp "$raw/dl/$r.hdr" "$raw/rooms/$r.hdr"
done

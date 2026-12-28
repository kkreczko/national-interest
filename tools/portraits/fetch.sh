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
heads=${NI_HEADS:-$HOME/.local/opt/gnm/gnm_head.npz}
mkdir -p "$(dirname "$heads")"
[ -s "$heads" ] || { curl -A curl -fsSL --retry 3 -o "$heads.part" https://huggingface.co/google/gnm-v4/resolve/main/v4_0/gnm_head.npz && mv "$heads.part" "$heads"; }
echo "89bfb586614cf9baf7afbbe552877d6e96ea9d1877117fb8d01ebca0b0a2fc44  $heads" | sha256sum -c --quiet
NI_HEADS=$heads tools/bin/venv/bin/python tools/portraits/bones.py

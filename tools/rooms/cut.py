import functools
import glob
import io
import json
import math
import os
import random
import sys
import zipfile
from concurrent.futures import ProcessPoolExecutor

import cv2
import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "portraits"))
import style

LOOK = json.load(open(os.path.join(HERE, "rooms.json")))
CUT, RENDER, REAL = LOOK["cut"], style.LOOK["render"], style.LOOK["real"]
STAMP = (2026, 1, 1, 0, 0, 0)


def mean(name):
    px = style.panorama(name).astype(np.float64)
    high = np.cos((np.arange(len(px)) + 0.5) / len(px) * math.pi - math.pi / 2)[:, None, None]
    for _ in range(4):
        m = (px * high).sum((0, 1)) / (high.sum() * px.shape[1])
        px = np.minimum(px, m.max() * REAL["glare"])
    return m


@functools.lru_cache(8)
def behind(name):
    c = RENDER
    x = style.plate({"room": name, "mean": mean(name)}, (960, 1200), c)
    x = x + (style.blur(x, 21) - x) * c["bloom"]
    level = (x @ style.LUMA)[..., None]
    y = style.filmic(x)
    y = y * (1 - c["soft"]) + np.clip(x / np.maximum(level, 1e-5) * style.filmic(level), 0, 1) * c["soft"]
    grey = (y @ style.LUMA)[..., None]
    y = style.srgb(style.shrink((grey + (y - grey) * c["colour"]).astype(np.float32), tuple(c["size"])))
    return np.clip(y + c["sharpen"] * (y - style.blur(y, 0.8)), 0, 1)


def room_of(name):
    return random.Random("room " + name[:-2]).choice(REAL["rooms"])[0]


def outside(mask):
    _, label = cv2.connectedComponents(mask.astype(np.uint8), connectivity=4)
    side = int(len(mask) * CUT["sides"])
    seen = set(np.unique(label[0])) | set(np.unique(label[:side, 0])) | set(np.unique(label[:side, -1]))
    return np.isin(label, list(seen - {0})) & (mask > 0)


def matte(im, back):
    away = np.abs(style.blur(im, 0.7) - style.blur(back, 0.7)).max(-1)
    bare = outside(away < CUT["same"])
    bare = outside(cv2.morphologyEx(bare.astype(np.uint8), cv2.MORPH_OPEN, np.ones((5, 5), np.uint8)))
    _, label, stats, _ = cv2.connectedComponentsWithStats((~bare).astype(np.uint8))
    solid = (label == 1 + np.argmax(stats[1:, 4])).astype(np.uint8)
    inner = cv2.erode(solid, np.ones((3, 3), np.uint8), iterations=CUT["rim"]).astype(np.float32)
    near = im
    for s in (12, 6, 3):
        w = style.blur(inner, s)
        near = np.where((w > 0.02)[..., None], style.blur(im * inner[..., None], s) / np.maximum(w, 1e-4)[..., None], near)
    v = near - back
    a = ((im - back) * v).sum(-1) / np.maximum((v * v).sum(-1), 0.004)
    a = np.clip((a - 0.04) / 0.9, 0, 1) * solid
    return np.where(inner > 0, 1, a).astype(np.float32)


def load(path):
    return np.asarray(Image.open(path).convert("RGB"), np.float32) / 255


def work(path):
    name = os.path.basename(path)[:-5]
    room = room_of(name)
    a = matte(load(path), behind(room))
    steps = CUT["steps"] - 1
    f = io.BytesIO()
    Image.fromarray((np.round(a * steps) / steps * 255).astype(np.uint8), "L").save(f, "WEBP", lossless=True, quality=100, method=6)
    corner = np.abs(load(path) - behind(room)).max(-1)[:40]
    return name, room, f.getvalue(), float(np.median(np.minimum(corner[:, :40], corner[:, -40:]))), float(a.mean()), float(((a > 0.02) & (a < 0.98)).mean())


def main(cast, out):
    os.makedirs(out, exist_ok=True)
    with ProcessPoolExecutor(int(os.environ.get("NI_WORKERS", 6))) as pool:
        done = list(pool.map(work, sorted(glob.glob(os.path.join(cast, "*.webp")))))
    with zipfile.ZipFile(os.path.join(out, "cut.zip"), "w") as z:
        for name, room, data, *_ in done:
            z.writestr(zipfile.ZipInfo(f"{room}/{name}.webp", STAMP), data)
    for room in sorted({d[1] for d in done}):
        small = style.shrink(behind(room), (240, 300))
        Image.fromarray((small * 255 + 0.5).astype(np.uint8)).save(os.path.join(out, f"behind_{room}.webp"), "WEBP", lossless=True, method=6)
    print(json.dumps({"heads": len(done), "farthest": sorted((round(d[3], 4), d[0]) for d in done)[-5:], "least": sorted((round(d[4], 3), d[0]) for d in done)[:8], "most": sorted((round(d[4], 3), d[0]) for d in done)[-8:], "torn": sorted((round(d[5], 4), d[0]) for d in done)[-12:]}))


if __name__ == "__main__":
    cv2.setNumThreads(1)
    main(sys.argv[1], sys.argv[2])

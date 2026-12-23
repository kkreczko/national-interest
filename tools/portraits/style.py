import concurrent.futures
import glob
import os
import sys

import cv2
import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "client/assets/people")
RENDERS = os.path.join(ROOT, "data/raw/human/renders")
LUMA = np.array([0.114, 0.587, 0.299], np.float32)
INK = np.array([0.13, 0.10, 0.09], np.float32)


def blur(a, s):
    return cv2.GaussianBlur(a, (0, 0), s)


def srgb(a):
    return np.clip(a, 0, 1) ** (1 / 2.2)


def within(a, mask, s):
    m = blur(mask, s)
    return blur(a * (mask[..., None] if a.ndim == 3 else mask), s) / np.maximum(m[..., None] if a.ndim == 3 else m, 1e-3)


def step(x, a, w):
    t = np.clip((x - a + w) / (2 * w), 0, 1)
    return t * t * (3 - 2 * t)


def fat(mask, r):
    return cv2.dilate(mask, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * r + 1, 2 * r + 1)))


def tidy(mask, least):
    out = mask.copy()
    for side in (1, 0):
        n, label, stats, _ = cv2.connectedComponentsWithStats((out == side).astype(np.uint8), connectivity=4)
        small = np.isin(label, [i for i in range(1, n) if stats[i, cv2.CC_STAT_AREA] < least])
        out[small] = 1 - side
    return out


def draw(path):
    data = np.load(path)
    get = lambda k: np.nan_to_num(data[k].astype(np.float32), posinf=1e3, neginf=0)
    color, alpha = get("color"), get("alpha")
    lit = (get("direct") + get("bounce")) @ LUMA
    normal, depth, kind = get("normal"), get("depth"), get("kind")
    kind = np.round(kind)
    both = np.isin(kind, (1, 2))
    fur, face = blur((kind == 2).astype(np.float32), 5.5), blur((kind == 1).astype(np.float32), 5.5)
    thick = fur / np.maximum(fur + face, 1e-3)
    furry = tidy(np.where(both, thick > 0.5, kind == 2).astype(np.uint8), 1100)
    kind = np.where(both, np.where(furry > 0, 2, 1), kind)
    is_ = lambda *k: np.isin(kind, k).astype(np.float32)
    skin, hair, cloth, brow, lash, eye, glass, hat = [is_(k) for k in range(1, 9)]
    base = srgb(color / np.maximum(alpha, 0.05)[..., None])
    flat = base.copy()
    bare = skin * (np.round(get("kind")) == 1)
    tone = within(base, bare, 26) if bare.any() else base
    mean = base[bare > 0].mean(0) if bare.any() else np.zeros(3)
    light = float(mean @ LUMA)
    mean = mean * np.array([0.96, 1.0, 1.04]) + 0.05 * (1 - light)
    flat = np.where(skin[..., None] > 0, mean + (tone - mean) * 0.45, flat)
    raw = (np.round(get("kind")) == 2).astype(np.float32)
    if raw.any():
        tint = base[raw > 0].mean(0)
        rough = np.clip(blur(raw, 9) / np.maximum(blur(raw + (np.round(get("kind")) == 1), 9), 1e-3), 0, 1) * skin
        flat = flat + (tint * 0.75 + flat * 0.25 - flat) * (rough * 0.75)[..., None]
        flat = np.where(hair[..., None] > 0, within(base, raw, 5), flat)
    for m, s in ((cloth, 1.1), (hat, 3), (brow, 3)):
        flat = np.where(m[..., None] > 0, within(base, m, s), flat)
    smooth = np.zeros_like(lit)
    for m, s in ((skin, 5.0), (hair, 3.2), (cloth, 4.0), (hat, 4.0), (glass, 1.0), (eye, 6.0), (brow, 4.0), (lash, 2.0)):
        smooth = np.where(m > 0, within(lit, m, s), smooth)
    dark = 1 - step(smooth, 0.95, 0.10)
    deep = 1 - step(smooth, 0.32, 0.05)
    glow = step(smooth, 3.0, 0.16)
    shade = np.array([0.80, 0.70, 0.70], np.float32)
    out = flat * (1 - dark[..., None] * (1 - shade)) * (1 - deep[..., None] * (1 - np.array([0.84, 0.72, 0.68])))
    out = out + (np.array([0.86, 0.95, 1.0]) - out) * (glow * np.where(skin > 0, 0.20, 0.12))[..., None]
    streak = np.clip((base @ LUMA) - within(base @ LUMA, raw, 4), -1, 1) * raw if raw.any() else 0
    out = out * (1 + np.where(hair > 0, np.clip(streak * 2.2, -0.32, 0.30), 0))[..., None]
    white = np.array([0.90, 0.95, 0.97])
    look = np.where((base @ LUMA)[..., None] > 0.72, white, base)
    out = np.where(eye[..., None] > 0, look * (1 - 0.16 * dark[..., None]), out)
    out = np.where((brow + lash)[..., None] > 0, np.minimum(flat * 0.8, 0.9), out)
    y, x = np.nonzero(eye > 0)
    if len(y):
        cy = y.mean()
        yy, xx = np.mgrid[0:kind.shape[0], 0:kind.shape[1]]
        w = max(np.ptp(x), 60)
        for cx in (x.min() + w * 0.02, x.max() - w * 0.02):
            b = np.exp(-(((xx - cx) / (w * 0.30)) ** 2 + ((yy - cy - w * 0.52) / (w * 0.22)) ** 2))
            out = out + (np.array([0.42, 0.45, 0.85]) * (0.5 + light * 0.5) - out) * (b * skin * 0.17)[..., None]
    line = np.zeros_like(lit)
    for m, r in ((skin, 1), (hair, 1), (cloth, 1), (hat, 1), (eye, 2)):
        e = cv2.morphologyEx((blur(m, 1.0) > 0.5).astype(np.uint8), cv2.MORPH_GRADIENT, np.ones((3, 3), np.uint8)).astype(np.float32)
        line = np.maximum(line, fat(e, r))
    z = np.where(alpha > 0.5, np.minimum(depth, 60), 60).astype(np.float32)
    near = cv2.erode(z, np.ones((3, 3), np.uint8))
    line = np.maximum(line, fat(((z - near > 0.10) & (kind != 2)).astype(np.float32), 1))
    n = np.stack([blur(normal[..., i], 1.2) for i in range(3)], -1)
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-3)
    bend = sum(1 - (n * np.roll(n, (dy, dx), (0, 1))).sum(-1) for dy, dx in ((2, 0), (0, 2), (2, 2), (2, -2)))
    crease = np.clip((bend - 0.30) * 4.5, 0, 1) * np.where((cloth + skin + hat) > 0, 1, 0) * (blur(eye, 7) < 0.06)
    line = np.maximum(line, crease * 0.9)
    if skin.any():
        g = base @ LUMA
        wrinkle = np.clip((within(g, bare, 5) - blur(g, 1.3)) / max(light, 0.2) * 9 - 0.42, 0, 1) * skin * (blur(1 - bare, 5) < 0.12)
        line = np.maximum(line, wrinkle * 0.75)
    solid = (blur(alpha, 1.2) > 0.5).astype(np.uint8)
    rim = fat(cv2.morphologyEx(solid, cv2.MORPH_GRADIENT, np.ones((3, 3), np.uint8)).astype(np.float32), 2)
    line = np.maximum(line * solid, rim)
    line = np.clip(blur(line, 0.8) * 1.35, 0, 1)[..., None]
    out = np.clip(out, 0, 1) * (1 - line) + INK * line
    a = np.maximum(solid.astype(np.float32), rim)[..., None]
    out = np.concatenate([out * a, a], -1)
    h, w = lit.shape
    out = cv2.resize(out, (w // 2, h // 2), interpolation=cv2.INTER_AREA)
    out[..., :3] /= np.maximum(out[..., 3:], 1e-3)
    return (np.clip(out, 0, 1) * 255).astype(np.uint8)


def work(path):
    out = os.path.join(OUT, os.path.basename(path)[:-4] + ".webp")
    if os.path.exists(out) and os.path.getmtime(out) > os.path.getmtime(path):
        return
    cv2.imwrite(out, draw(path), [cv2.IMWRITE_WEBP_QUALITY, 88])


if __name__ == "__main__":
    cv2.setNumThreads(1)
    os.makedirs(OUT, exist_ok=True)
    paths = sorted(glob.glob(RENDERS + "/*.npz"))
    with concurrent.futures.ProcessPoolExecutor(int(sys.argv[1]) if len(sys.argv) > 1 else 4) as pool:
        list(pool.map(work, paths, chunksize=8))
    print(len(paths), len(glob.glob(OUT + "/*.webp")))

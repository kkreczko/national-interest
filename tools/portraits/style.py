import concurrent.futures
import functools
import glob
import json
import os
import sys

import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
LOOK = json.load(open(os.path.join(HERE, "treatments.json")))
LUMA = np.array([0.2126, 0.7152, 0.0722], np.float32)


def rgb(text):
    return np.array([int(text[i:i + 2], 16) for i in (0, 2, 4)], np.float32) / 255


def blur(a, s):
    return cv2.GaussianBlur(a, (0, 0), s) if s > 0 else a


def srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= 0.0031308, 12.92 * a, 1.055 * a ** (1 / 2.4) - 0.055).astype(np.float32)


def linear(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4).astype(np.float32)


def ease(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def within(a, mask, s):
    m = blur(mask, s)
    if a.ndim == 3:
        return blur(a * mask[..., None], s) / np.maximum(m, 1e-3)[..., None]
    return blur(a * mask, s) / np.maximum(m, 1e-3)


def slope(m):
    return np.hypot(cv2.Sobel(m, cv2.CV_32F, 1, 0, scale=1 / 8), cv2.Sobel(m, cv2.CV_32F, 0, 1, scale=1 / 8))


def edge(m):
    return np.clip(0.5 + (m - 0.5) / np.maximum(slope(m), 1e-4), 0, 1)


def stroke(m, width):
    g = slope(m)
    away = np.abs(m - 0.5) / np.maximum(g, 1e-4)
    return np.clip(width / 2 + 0.5 - away, 0, 1) * (g > 0.004)


def tidy(mask, least):
    out = mask.astype(np.uint8)
    for side in (1, 0):
        n, label, stats, _ = cv2.connectedComponentsWithStats((out == side).astype(np.uint8), connectivity=4)
        small = [i for i in range(1, n) if stats[i, cv2.CC_STAT_AREA] < least]
        out[np.isin(label, small)] = 1 - side
    return out.astype(np.float32)


def closed(mask, s, least, level=0.5):
    return blur(tidy(blur(mask, s) > level, least), s * 0.6)


def over(out, color, a):
    return out + (color - out) * np.asarray(a, np.float32)[..., None]


def shrink(a, size):
    return cv2.resize(a, size, interpolation=cv2.INTER_AREA)


def load(path):
    with np.load(path) as f:
        d = {k: np.nan_to_num(f[k].astype(np.float32), posinf=1e3, neginf=0) for k in f.files if k != "about"}
        return d, json.loads(str(f["about"]))


ROOMS = os.path.join(os.path.dirname(os.path.dirname(HERE)), "data/raw/human/rooms")


@functools.lru_cache(8)
def panorama(name):
    return cv2.imread(os.path.join(ROOMS, name + ".hdr"), cv2.IMREAD_UNCHANGED)[..., ::-1].astype(np.float32)


def plate(about, size, c):
    a = panorama(about["room"]) / np.array(about["mean"], np.float32)
    a = cv2.resize(np.minimum(a, 12.0), (2048, 1024), interpolation=cv2.INTER_AREA)
    h, w = a.shape[:2]
    n = 200
    tall, wide = n, n * size[0] // size[1]
    y, x = np.mgrid[0:tall, 0:wide].astype(np.float32)
    half = np.tan(np.radians(c["angle"] / 2))
    across, up = (x / (tall - 1) - 0.5 * wide / tall) * 2 * half, (0.5 - y / (tall - 1)) * 2 * half
    lon = np.degrees(np.arctan(across)) + c["view"][about["room"]]
    lat = np.degrees(np.arctan(up / np.sqrt(1 + across ** 2))) + c["tilt"]
    out = cv2.remap(np.hstack([a, a[:, :w // 2]]), ((lon % 360) / 360 * w).astype(np.float32), ((0.5 - lat / 180) * h).astype(np.float32), cv2.INTER_LINEAR)
    r = int(c["bokeh"] * n)
    yy, xx = np.mgrid[-r:r + 1, -r:r + 1]
    disc = (np.hypot(xx, yy) <= r).astype(np.float32)
    out = blur(cv2.filter2D(out, -1, disc / disc.sum(), borderType=cv2.BORDER_REFLECT), n * 0.012)
    grey = (out @ LUMA)[..., None]
    out = grey + (out - grey) * c["tone"]
    out = out / np.median(grey) * c["level"]
    out = np.minimum(out, c["top"]) * 0.5 + np.minimum(out, c["level"] * 1.6) * 0.5
    return cv2.resize(out, tuple(size), interpolation=cv2.INTER_CUBIC)


def filmic(x):
    a, b, c, d, e = 2.51, 0.03, 2.43, 0.59, 0.14
    x = x * 0.62
    return np.clip(x * (a * x + b) / (x * (c * x + d) + e), 0, 1)


def rendered(path, size):
    d, about = load(path)
    c = LOOK["render"]
    b = d["beauty"]
    a = np.clip(b[..., 3:], 0, 1)
    x = np.maximum(b[..., :3], 0) * c["exposure"]
    x = x + plate(about, (x.shape[1], x.shape[0]), c) * (1 - a)
    x = x + (blur(x, 14 * x.shape[1] / 640) - x) * c["bloom"]
    y = filmic(x)
    whole = filmic((x @ LUMA)[..., None])
    y = y * (1 - c["soft"]) + np.clip(x / np.maximum((x @ LUMA)[..., None], 1e-5) * whole, 0, 1) * c["soft"]
    grey = (y @ LUMA)[..., None]
    y = grey + (y - grey) * c["colour"]
    y = shrink(y, size) if (x.shape[1], x.shape[0]) != tuple(size) else y
    out = srgb(y)
    out = out + c["sharpen"] * (out - blur(out, 0.8))
    r = np.random.default_rng(sum(map(ord, about["id"])))
    grain = blur(r.normal(0, 1, out.shape[:2]).astype(np.float32), 0.6)[..., None]
    return np.clip(out + grain * c["grain"] * (1 - np.abs(2 * out - 1) * 0.6), 0, 1)


class Parts:
    def __init__(self, path):
        self.d, self.about = load(path)
        d = self.d
        self.scale = d["base"].shape[1] / 960
        k = self.scale
        self.alpha = np.clip(d["beauty"][..., 3], 0, 1)
        self.raw = {n: np.clip(d[f][..., i], 0, 1) for n, (f, i) in {"skin": ("base", 0), "hair": ("base", 1), "cloth": ("base", 2), "hat": ("extra", 0), "glass": ("extra", 1), "gold": ("extra", 2), "brow": ("mark", 0), "lash": ("mark", 1), "eye": ("mark", 2)}.items()}
        r = self.raw
        self.solid = closed(self.alpha, 3 * k, 900 * k * k)
        cover = blur(r["hair"], 7 * k)
        self.hair = closed(closed(r["hair"], 4.5 * k, 3000 * k * k, 0.70 if self.about["beard"] == "stubble" else 0.40), 7 * k, 3000 * k * k)
        self.fuzz = closed((cover > 0.10).astype(np.float32), 8 * k, 4000 * k * k)
        self.cloth = closed(r["cloth"], 3 * k, 900 * k * k)
        self.hat = closed(np.clip(r["hat"] + r["gold"], 0, 1), 3 * k, 900 * k * k)
        self.gold = blur(r["gold"], 1.2 * k)
        self.glass = blur(r["glass"], 0.9 * k)
        self.brow = closed(np.clip(r["brow"] * 1.2, 0, 1), 2.4 * k, 160 * k * k, 0.42)
        self.eye = closed(np.clip(r["eye"] + r["lash"] * 0.35, 0, 1), 2.2 * k, 120 * k * k, 0.42)
        self.skin = np.clip(r["skin"] + r["brow"] + r["lash"] + r["eye"], 0, 1)

    def tone(self, mask):
        c = self.d["color"] / np.maximum(self.alpha, 0.05)[..., None]
        sure = mask > 0.95
        return srgb(np.median(c[sure], 0)) if sure.sum() > 50 else np.full(3, 0.4, np.float32)


def shapes(p, mask, value, s, share, least):
    k = p.scale
    if mask.max() < 0.9:
        return np.zeros_like(mask)
    smooth = within(value, (mask > 0.9).astype(np.float32), s * k)
    v = smooth[mask > 0.9]
    low, high = np.percentile(v, 4), np.percentile(v, 96)
    shape = blur(smooth, 2 * k) < low + (high - low) * share
    return closed(shape.astype(np.float32), 3 * k, least * k * k)


def lambert(p):
    k = p.scale
    n = p.d["normal"]
    n = np.stack([blur(n[..., i], 6 * k) for i in range(3)], -1)
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-3)
    yaw = np.radians(p.about["yaw"])
    x, y, z = LOOK["modes"]["drawn"]["key"]["at"]
    x *= 1 if yaw > 0 else -1
    to = np.array([x * np.cos(yaw) - y * np.sin(yaw), x * np.sin(yaw) + y * np.cos(yaw), z], np.float32)
    return n @ (to / np.linalg.norm(to))


def valleys(p):
    k = p.scale
    n = p.d["normal"]
    yaw = np.radians(p.about["yaw"])
    x = blur(n[..., 0] * float(np.cos(yaw)) + n[..., 1] * float(np.sin(yaw)), 3.4 * k)
    y = blur(n[..., 2], 3.4 * k)
    return -(cv2.Sobel(x, cv2.CV_32F, 1, 0, scale=1 / 8) - cv2.Sobel(y, cv2.CV_32F, 0, 1, scale=1 / 8)) * k


def thread(mask, length, width):
    n, label, stats, _ = cv2.connectedComponentsWithStats(mask.astype(np.uint8), connectivity=8)
    keep = [i for i in range(1, n) if np.hypot(stats[i, cv2.CC_STAT_WIDTH], stats[i, cv2.CC_STAT_HEIGHT]) >= length]
    m = np.isin(label, keep).astype(np.uint8)
    thin = np.zeros_like(m)
    cross = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))
    for _ in range(40):
        if not m.any():
            break
        e = cv2.erode(m, cross)
        thin |= m & (1 - cv2.dilate(e, cross))
        m = e
    away = cv2.distanceTransform(1 - thin, cv2.DIST_L2, 5) if thin.any() else np.full(mask.shape, 99, np.float32)
    return np.clip(width / 2 + 0.5 - away, 0, 1)


def palette(p, mask, colors, apart=13):
    k = p.scale
    c = srgb(p.d["color"] / np.maximum(p.alpha, 0.05)[..., None])
    sure = (mask > 0.9).astype(np.float32)
    if sure.sum() < 500:
        return c, []
    lab = cv2.cvtColor(np.clip(within(c, sure, 4 * k), 0, 1), cv2.COLOR_RGB2LAB)
    data = lab[sure > 0]
    cv2.setRNGSeed(7)
    _, _, mid = cv2.kmeans(data[:: max(1, len(data) // 20000)].copy(), colors, None, (3, 40, 0.5), 4, cv2.KMEANS_PP_CENTERS)
    kept = []
    for m in mid[np.argsort(mid[:, 0])]:
        if all(np.linalg.norm(m - q) > apart for q in kept):
            kept.append(m)
    area = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * round(13 * k) + 1,) * 2)
    size = min(2 * round(9 * k) + 1, 255)
    while True:
        label = np.linalg.norm(lab[:, :, None] - np.array(kept, np.float32)[None, None], axis=3).argmin(-1).astype(np.uint8)
        label = cv2.medianBlur(cv2.medianBlur(label, size), size)
        inside = [(label == i) & (sure > 0) for i in range(len(kept))]
        wide = [cv2.erode(((label == i) | (sure == 0)).astype(np.uint8), area)[m].mean() if m.sum() > 400 * k * k else 0 for i, m in enumerate(inside)]
        thin = int(np.argmin(wide))
        if len(kept) == 1 or wide[thin] > 0.10:
            break
        near = min((i for i in range(len(kept)) if i != thin), key=lambda i: np.linalg.norm(kept[i] - kept[thin]))
        a, b = inside[thin].sum() + 1, inside[near].sum() + 1
        kept[near] = (kept[near] * b + kept[thin] * a) / (a + b)
        kept.pop(thin)
    flat = cv2.cvtColor(np.array(kept, np.float32)[None], cv2.COLOR_LAB2RGB)[0]
    share = np.stack([blur((label == i).astype(np.float32), 2 * k) for i in range(len(kept))], -1)
    seams = [m for m in np.moveaxis(share, -1, 0)] if len(kept) > 1 else []
    share = np.stack([edge(m) for m in np.moveaxis(share, -1, 0)], -1)
    return (share[..., None] * flat).sum(2) / np.maximum(share.sum(-1), 1e-3)[..., None], seams


def irises(p):
    k = p.scale
    lum = p.d["color"] @ LUMA
    n, label, stats, _ = cv2.connectedComponentsWithStats((p.eye > 0.5).astype(np.uint8))
    found = []
    for i in sorted(range(1, n), key=lambda i: -stats[i, cv2.CC_STAT_AREA])[:2]:
        m = (label == i) & (p.raw["eye"] > 0.8)
        if m.sum() < 60:
            continue
        v = lum[m]
        dark = m & (lum < np.percentile(v, 92) * 0.55)
        if dark.sum() < 20:
            continue
        y, x = np.nonzero(dark)
        left, right = np.percentile(x, 3), np.percentile(x, 97)
        found.append(((left + right) / 2, np.median(y), (right - left) / 2))
    if len(found) == 2:
        r = sorted(f[2] for f in found)
        r = min(max(r), r[0] * 1.15)
        found = [(x, y, r) for x, y, _ in found]
    return found


def drawn(path, size, ground=True):
    p = Parts(path)
    c, k = LOOK["drawing"], p.scale
    ink, shade = rgb(c["ink"]), np.array(c["shade"], np.float32)
    light = (p.d["direct"] + p.d["bounce"]) @ LUMA
    line = np.zeros_like(light)
    out = np.zeros((*light.shape, 3), np.float32) 
    skin = p.tone(p.raw["skin"]) ** c["skin_gamma"]
    side = lambert(p)
    top = np.percentile(light[p.raw["skin"] > 0.9], 95) if (p.raw["skin"] > 0.9).any() else 1.0
    dim = shapes(p, (p.skin > 0.6).astype(np.float32), side * 0.75 + 0.25 * np.clip(light / top, 0, 1), 9, 0.42, 9000)
    pale = float(skin @ LUMA)
    out = out + skin
    out = over(out, skin * np.array(c["skin"], np.float32), edge(dim))
    lips = np.clip(blur(p.d["lips"][..., 0] + p.d["lips"][..., 1], 2.0 * k), 0, 1)
    red = np.clip(skin * np.array([0.90, 0.68, 0.70] if p.about["male"] < 0.5 else [0.92, 0.80, 0.80]), 0, 1)
    out = over(out, red * (1 - 0.18 * edge(dim)[..., None]), edge(ease(lips, 0.10, 0.62)) * 0.8)
    upper, lower = (blur(p.d["lips"][..., i], 2.2 * k) for i in (0, 1))
    here = ease(cv2.GaussianBlur(np.minimum(upper, lower), (0, 0), 1.5 * k), 0.10, 0.22)
    line = np.maximum(line, stroke(0.5 + (upper - lower) / np.maximum(upper + lower, 0.05) / 2, c["line"] * k * 0.95) * here)
    if (p.fuzz > 0.5).any() and p.about["beard"] == "stubble":
        out = over(out, rgb(LOOK["hair"][p.about["hair_color"]]) * 0.6 + skin * 0.4, edge(p.fuzz) * 0.40)
    eye = edge(p.eye)
    white = np.array([0.93, 0.94, 0.95], np.float32) * (0.80 + 0.20 * pale)
    yy, xx = np.mgrid[0:light.shape[0], 0:light.shape[1]].astype(np.float32)
    open_ = eye.copy()
    out = over(out, white, open_)
    for x, y, r in irises(p):
        away = np.hypot(xx - x, yy - y)
        disc = lambda radius, dx=0.0, dy=0.0: np.clip(radius + 0.5 - np.hypot(xx - x - dx, yy - y - dy), 0, 1) * open_
        out = over(out, ink, disc(r * 1.08))
        out = over(out, rgb(LOOK["eyes"][p.about["eyes"]]), disc(r * 0.86))
        out = over(out, ink * 0.6, disc(r * 0.46))
        out = over(out, np.ones(3, np.float32), disc(max(r * 0.24, 2.2 * k), -r * 0.34, -r * 0.36))
    m = blur(p.eye, 1.2 * k)
    rising = ease(-cv2.Sobel(m, cv2.CV_32F, 0, 1, ksize=5), -0.05, 0.4)
    top = ease(cv2.Sobel(blur(p.eye, 3 * k), cv2.CV_32F, 0, 1, ksize=5), 0.02, 0.10)
    line = np.maximum(line, stroke(m, c["line"] * k * 1.9) * top)
    line = np.maximum(line, stroke(m, c["line"] * k * 0.7) * (1 - top) * 0.55)
    hue = rgb(LOOK["hair"][p.about["hair_color"]])
    out = over(out, np.minimum(hue * 0.72, 0.62), edge(p.brow))
    fold = valleys(p)
    face = (p.raw["skin"] > 0.9).astype(np.float32)
    calm = (blur(p.eye, 16 * k) < 0.05) & (blur(p.brow, 6 * k) < 0.25)
    strong = 0.034 if p.about["age"] > 60 else 0.044
    line = np.maximum(line, thread((fold > strong) & (cv2.erode(face, np.ones((5, 5))) > 0) & calm, 52 * k, c["line"] * k * 0.75) * 0.9)
    cloth, seams = palette(p, p.raw["cloth"], 4)
    a = edge(p.cloth)
    fall = shapes(p, p.raw["cloth"], light, 13, 0.40, 5000)
    dress = cloth * (1 - edge(fall)[..., None] * (1 - shade))
    out = out * (1 - a[..., None]) + dress * a[..., None]
    line = line * (1 - a)
    for w in seams:
        line = np.maximum(line, stroke(w, c["line"] * k * 0.8) * (blur(p.raw["cloth"], 5 * k) > 0.96))
    a = edge(p.hair)
    if a.any():
        glow = p.d["beauty"][..., :3] @ LUMA
        furry = (p.hair > 0.6).astype(np.float32)
        dark = shapes(p, furry, glow, 16, 0.34, 7000)
        bright = shapes(p, furry, -glow, 14, 0.26, 5000)
        tint = over(over(np.zeros_like(out) + hue, hue * shade, edge(dark)), np.minimum(hue * 1.10 + 0.07, 0.97), edge(bright))
        out = out * (1 - a[..., None]) + tint * a[..., None]
        line = line * (1 - a)
    a = edge(p.hat)
    if a.any():
        hat, seams = palette(p, p.raw["hat"], 3, 9)
        dark = shapes(p, p.raw["hat"], light, 11, 0.38, 4000)
        hat = hat * (1 - edge(dark)[..., None] * (1 - shade))
        out = out * (1 - a[..., None]) + hat * a[..., None]
        line = line * (1 - a)
        for w in seams:
            line = np.maximum(line, stroke(w, c["line"] * k * 0.8) * (blur(p.raw["hat"], 4 * k) > 0.94))
        line = np.maximum(line, thread((fold > 0.05) & (p.raw["hat"] > 0.9), 70 * k, c["line"] * k * 0.8))
        out = over(out, np.array([0.83, 0.66, 0.32], np.float32), edge(p.gold))
        line = np.maximum(line, stroke(p.gold, c["line"] * k * 0.6))
    z = np.where(p.alpha > 0.6, np.minimum(p.d["depth"], 40), 40)
    z = cv2.medianBlur(z.astype(np.float32), 5)
    rims = np.max([stroke(m, c["line"] * k) for m in (p.hair, p.cloth, p.hat)] + [stroke(m, c["line"] * k) for m in seams], 0)
    reach = max(1, round(2 * k))
    jump = cv2.dilate(z, np.ones((2 * reach + 1,) * 2)) - z
    quiet = (p.hair < 0.4) & (p.eye < 0.05) & (blur(p.raw["glass"], 4 * k) < 0.05) & (p.alpha > 0.95) & (blur(p.raw["lash"], 5 * k) < 0.02) & (blur(rims, 4 * k) < 0.06)
    line = np.maximum(line, thread((jump > 0.09) & (jump < 20) & quiet, 40 * k, c["line"] * k))
    for m in (p.hair, p.cloth, p.hat):
        line = np.maximum(line, stroke(m, c["line"] * k) * (blur(p.solid, 1) > 0.5))
    g = edge(p.glass)
    line = np.maximum(line * (1 - g), 0)
    if g.any():
        frame = p.tone(p.raw["glass"])
        out = over(out, np.minimum(frame, 0.35) if frame.mean() < 0.6 else frame, g)
        line = np.maximum(line, stroke(p.glass, c["line"] * k * 0.55) * (frame.mean() >= 0.6))
    out = over(np.clip(out, 0, 1), ink, np.clip(line, 0, 1))
    rim = stroke(p.solid, c["outline"] * k)
    out = over(out, ink, rim)
    a = np.maximum(edge(p.solid), rim)
    if ground:
        out = over(np.zeros_like(out) + rgb(c["ground"]), 0, a) + out * a[..., None]
        return np.clip(shrink(out, size), 0, 1)
    out = shrink(np.dstack([out * a[..., None], a]), size)
    out[..., :3] /= np.maximum(out[..., 3:], 1e-3)
    return np.clip(out, 0, 1)


def sign(path, size):
    p = Parts(path)
    c, k = LOOK["sign"], p.scale
    h, w = p.alpha.shape
    ground = rgb(c["grounds"].get(p.about["id"], c["other"]))
    bright = ground + (1 - ground) * c["light"]
    dark = ground * c["dark"]
    steps = np.array([dark, ground * 0.60, ground * 0.45 + bright * 0.55, bright])
    tone = lambda t: np.array([np.interp(t, c["ramp"], steps[:, i]) for i in range(3)], np.float32)
    pale = float(p.tone(p.raw["skin"]) @ LUMA)
    level = float(np.interp(pale, c["skin"][0], c["skin"][1]))
    round_ = lambda m, s, least=6000: closed(m, s * k, least * k * k)
    out = np.zeros((h, w, 3), np.float32) + tone(level)
    side = shapes(p, (p.skin > 0.6).astype(np.float32), lambert(p), 17, c["share"], 26000)
    out = over(out, tone(level * c["shadow"]), edge(side))
    if p.about["beard"] == "stubble":
        out = over(out, tone(level * 0.6), edge(p.fuzz) * 0.7)
    seam = np.zeros((h, w), np.float32)
    sun = p.d["color"] @ LUMA

    def lay(mask, t, s):
        nonlocal out, seam
        m = round_(mask, s)
        a = edge(m)
        if a.max() < 0.9:
            return
        out = over(out, tone(t), a)
        seam = np.maximum(seam * (1 - a), stroke(m, c["line"] * k))

    shirt = (srgb(within(sun, (p.raw["cloth"] > 0.9).astype(np.float32), 5 * k)) > 0.55).astype(np.float32) * (p.raw["cloth"] > 0.5)
    lay(p.raw["cloth"], c["cloth"][0], 5)
    lay(shirt, c["cloth"][1], 5)
    hue = float(rgb(LOOK["hair"][p.about["hair_color"]]) @ LUMA)
    lay(p.hair, float(np.interp(hue, c["hair"][0], c["hair"][1])), 5)
    hat = np.clip(p.raw["hat"] + p.raw["gold"], 0, 1)
    shell = float(np.median(srgb(sun[p.raw["hat"] > 0.95]))) if (p.raw["hat"] > 0.95).sum() > 100 else 0.0
    lay(hat, float(np.interp(shell, c["hat"][0], c["hat"][1])), 5)
    if (hat > 0.5).any():
        apart = within(srgb(sun), (hat > 0.9).astype(np.float32), 3 * k)
        if p.about["extra"] in ("cap", "ghutra"):
            lay((apart < shell * 0.62) * hat, c["hat"][1][0] * 0.4, 3)
        lay(p.raw["gold"], 1.0, 2)
    out = over(out, ground, np.clip(seam, 0, 1))
    glass = blur(p.raw["glass"], 1.6 * k)
    glass = cv2.dilate((glass > 0.16).astype(np.uint8), cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * round(1.6 * k) + 1,) * 2)).astype(np.float32)
    out = over(out, dark if level > 0.5 else bright, edge(blur(glass, 1.6 * k)))
    solid = edge(round_(p.alpha, 6))
    rim = stroke(round_(p.alpha, 6), c["line"] * k)
    out = over(np.zeros_like(out) + ground, out, solid)
    top = int(np.nonzero((p.alpha > 0.5).sum(1) > 12 * k)[0][0])
    y, x = np.nonzero(p.raw["eye"] > 0.5)
    mid, low = float(x.mean()), float(y.mean())
    head = p.solid[: int(low)] > 0.5
    mid = 0.35 * mid + 0.65 * float(np.nonzero(head.any(0))[0].mean())
    span = max(c["span"] * w, (low - top) * 2.35)
    m = np.array([[span / 960, 0, mid - span / 2], [0, span / 960, top - span * c["above"]]], np.float32)
    out = cv2.warpAffine(out, m, (960, 960), flags=cv2.INTER_LINEAR | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REPLICATE)
    yy, xx = np.mgrid[0:960, 0:960].astype(np.float32)
    away = np.hypot(xx - 479.5, yy - 479.5)
    out = over(out, ground * 0.72, np.clip(away - 480 + c["ring"], 0, 1))
    a = np.clip(480 - away, 0, 1)
    out = shrink(np.dstack([out * a[..., None], a]), size)
    out[..., :3] /= np.maximum(out[..., 3:], 1e-3)
    return np.clip(out, 0, 1)


TREATMENTS = {"1": ("photo", rendered), "2": ("drawn", drawn), "3": ("drawn", sign)}


def work(job):
    path, out, name, size = job
    image = TREATMENTS[name][1](path, size)
    order = [2, 1, 0] + ([3] if image.shape[2] == 4 else [])
    cv2.imwrite(out, (image[..., order] * 255 + 0.5).astype(np.uint8))


if __name__ == "__main__":
    cv2.setNumThreads(2)
    renders, out, names = sys.argv[1], sys.argv[2], sys.argv[3].split(",")
    jobs = []
    for name in names:
        os.makedirs(os.path.join(out, name), exist_ok=True)
        for path in sorted(glob.glob(os.path.join(renders, TREATMENTS[name][0], "*.npz"))):
            jobs.append((path, os.path.join(out, name, os.path.basename(path)[:-4] + ".png"), name, (320, 320) if name == "3" else (320, 400)))
    with concurrent.futures.ProcessPoolExecutor(int(os.environ.get("NI_WORKERS", 3))) as pool:
        list(pool.map(work, jobs))
    print(len(jobs))

import concurrent.futures
import functools
import glob
import json
import os
import sys

import cv2
import numpy as np
from PIL import Image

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
    skin = d["base"][..., 0] > 0.9
    if skin.sum() > 500:
        x = x * np.clip((c["meter"] / np.percentile((x @ LUMA)[skin], 60)) ** c["follow"], 0.7, 1.6)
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
        self.wide = d["base"].shape[1] / self.about["margin"]
        self.scale = self.wide / 960
        k = self.scale
        self.alpha = np.clip(d["beauty"][..., 3], 0, 1)
        self.raw = {n: np.clip(d[f][..., i], 0, 1) for n, (f, i) in {"skin": ("base", 0), "hair": ("base", 1), "cloth": ("base", 2), "hat": ("extra", 0), "glass": ("extra", 1), "gold": ("extra", 2), "brow": ("mark", 0), "lash": ("mark", 1), "eye": ("mark", 2), "stubble": ("beard", 0)}.items()}
        r = self.raw
        self.solid = closed(self.alpha, 3 * k, 900 * k * k)
        cover = blur(np.clip(r["hair"] + r["stubble"], 0, 1), 7 * k)
        self.hair = closed(closed(r["hair"], 4.5 * k, 3000 * k * k, 0.40), 7 * k, 3000 * k * k)
        self.fuzz = closed((cover > 0.10).astype(np.float32), 8 * k, 4000 * k * k)
        self.cloth = closed(r["cloth"], 3 * k, 900 * k * k)
        self.hat = closed(np.clip(r["hat"] + r["gold"] * (self.about["male"] > 0.5), 0, 1), 3 * k, 900 * k * k)
        self.gold = blur(r["gold"], 1.2 * k)
        self.glass = blur(r["glass"], 0.9 * k)
        self.brow = closed(np.clip(r["brow"] * 1.2, 0, 1), 2.4 * k, 160 * k * k, 0.42)
        self.eye = closed(np.clip(r["eye"] + r["lash"] * 0.35, 0, 1), 2.2 * k, 120 * k * k, 0.42)
        self.skin = np.clip(r["skin"] + r["stubble"] + r["brow"] + r["lash"] + r["eye"], 0, 1)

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


OK_A = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
OK_B = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])


def oklab(c):
    return OK_B @ np.cbrt(OK_A @ linear(np.asarray(c, float)))


def display(lab):
    return srgb(np.linalg.inv(OK_A) @ (np.linalg.inv(OK_B) @ lab) ** 3)


def inks(colour):
    t = LOOK["sign"]["tint"]
    lab = oklab(rgb(colour))
    g = min(max(lab[0], t["least"]), t["most"])
    shade = g * t["shade"] if g >= t["turn"] else g + t["lift"]
    level = (g * t["deep"], shade, g, max(g, shade) + (t["bright"] - max(g, shade)) * t["between"], t["bright"])
    return np.array([display(np.array([l, lab[1] * k, lab[2] * k])) for l, k in zip(level, t["chroma"])], np.float32)


def tinted(chart, colour):
    steps, tone = inks(colour), chart[..., 0]
    return np.dstack([np.interp(tone, LOOK["sign"]["ramp"], steps[:, i]) for i in range(3)] + [chart[..., 1]]).astype(np.float32)


def star(yy, xx, r):
    a = np.arctan2(xx, -yy)
    k = np.pi / 5
    a = np.abs((a + k) % (2 * k) - k)
    d = np.hypot(xx, yy)
    inner = 0.45
    x, y = d * np.sin(a), d * np.cos(a)
    bx, by = inner * np.sin(k), inner * np.cos(k)
    return r * (((y - 1) * bx - x * (by - 1)) / np.hypot(bx, by - 1))


def chevrons(yy, xx, r):
    y = yy + 0.12 - np.abs(xx) * 0.75
    bars = np.minimum(np.abs(y + 0.28), np.abs(y - 0.40)) - 0.21
    return r * np.maximum(bars, np.abs(xx) - 0.80)


def badge(shape, side):
    n, c, r = 960, 762.0, 190.0
    yy, xx = np.mgrid[0:n, 0:n].astype(np.float32)
    away = np.hypot(xx - c, yy - c)
    glyph = shape((yy - c) / 132, (xx - c) / 132, 132)
    ground = LOOK["sign"]["ramp"][2]
    tone = np.where(away < r - 26, 1.0, ground) * 1.0
    tone = tone + (0.0 - tone) * np.clip(0.5 - glyph, 0, 1)
    a = np.clip(r - away, 0, 1)
    out = shrink(np.dstack([tone * a, a]).astype(np.float32), (side, side))
    out[..., 0] /= np.maximum(out[..., 1], 1e-3)
    return np.clip(out, 0, 1)


BADGES = {"star": star, "chevrons": chevrons}


def sign(path, size):
    p = Parts(path)
    c, k = LOOK["sign"], p.scale
    h, w = p.alpha.shape
    ground = c["ramp"][2]
    tone = lambda t: np.array([t], np.float32)
    pale = float(p.tone(p.raw["skin"]) @ LUMA)
    level = float(np.interp(pale, c["skin"][0], c["skin"][1]))
    round_ = lambda m, s, least=6000: closed(m, s * k, least * k * k)
    out = np.zeros((h, w, 1), np.float32) + tone(level)
    side = shapes(p, (p.skin > 0.6).astype(np.float32), lambert(p), 17, c["share"], 26000)
    out = over(out, tone(level * c["shadow"][0] if level > 0.72 else c["shadow"][1]), edge(side))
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
    woman = p.about["male"] < 0.5
    hat = np.clip(p.raw["hat"] + p.raw["gold"] * (not woman), 0, 1)
    shell = float(np.median(srgb(sun[p.raw["hat"] > 0.95]))) if (p.raw["hat"] > 0.95).sum() > 100 else 0.0
    shade = float(np.interp(shell, c["hat"][0], c["hat"][1]))
    ground, clear = c["ramp"][2], c["apart"]
    lay(hat, shade if abs(shade - ground) > clear else ground + (clear if shade > ground else -clear), 5)
    if (hat > 0.5).any():
        apart = within(srgb(sun), (hat > 0.9).astype(np.float32), 3 * k)
        if p.about["extra"] in ("cap", "ghutra"):
            lay((apart < shell * 0.62) * hat, c["hat"][1][0] * 0.4, 3)
        if not woman:
            lay(p.raw["gold"], 1.0, 2)
    out = over(out, tone(ground), np.clip(seam, 0, 1))
    if woman:
        out = over(out, tone(0.0), edge(blur(p.raw["gold"], 2 * k)))
    lens = p.d["lips"][..., 2]
    if p.about["glasses"] and (lens > 0.5).any():
        rims = closed((lens > 0.5).astype(np.float32), 5 * k, 1500 * k * k)
        wires = np.maximum(stroke(rims, c["glasses"] * k), edge(blur(cv2.dilate((p.raw["glass"] > 0.35).astype(np.float32), np.ones((3, 3), np.uint8), iterations=max(int(2 * k), 1)), 1.2 * k)))
        out = over(out, tone(0.0), np.clip(wires, 0, 1))
    solid = edge(round_(p.alpha, 6))
    out = over(np.zeros_like(out) + ground, out, solid)
    top = int(np.nonzero((p.alpha > 0.5).sum(1) > 12 * k)[0][0])
    y, x = np.nonzero(p.raw["eye"] > 0.5)
    mid, low = float(x.mean()), float(y.mean())
    head = p.solid[: int(low)] > 0.5
    mid = 0.35 * mid + 0.65 * float(np.nonzero(head.any(0))[0].mean())
    span = max(c["span"] * p.wide, (low - top) * 2.52)
    m = np.array([[span / 960, 0, mid - span / 2], [0, span / 960, top - span * c["above"]]], np.float32)
    out = cv2.warpAffine(out, m, (960, 960), flags=cv2.INTER_LINEAR | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REPLICATE)
    yy, xx = np.mgrid[0:960, 0:960].astype(np.float32)
    away = np.hypot(xx - 479.5, yy - 479.5)
    a = np.clip(480 - away, 0, 1)
    out = out.reshape(960, 960)
    out = shrink(np.dstack([out * a, a]), size)
    out[..., 0] /= np.maximum(out[..., 1], 1e-3)
    return np.clip(out, 0, 1)


TREATMENTS = {"1": ("photo", rendered), "3": ("drawn", sign)}


def stored(tones, out):
    Image.fromarray((tones * 255 + 0.5).astype(np.uint8), "LA").convert("RGBA").save(out, "WEBP", lossless=True, quality=100, method=6, exact=True)


def work(job):
    path, out, name, size = job
    image = TREATMENTS[name][1](path, size)
    if image.shape[2] == 2:
        stored(image, out)
        return
    Image.fromarray((image * 255 + 0.5).astype(np.uint8)).save(out, "WEBP", quality=LOOK["render"]["quality"], method=6)


if __name__ == "__main__":
    cv2.setNumThreads(2)
    renders, out, names = sys.argv[1], sys.argv[2], sys.argv[3].split(",")
    jobs = []
    for name in names:
        os.makedirs(os.path.join(out, name), exist_ok=True)
        for path in sorted(glob.glob(os.path.join(renders, TREATMENTS[name][0], "*.npz"))):
            jobs.append((path, os.path.join(out, name, os.path.basename(path)[:-4] + ".webp"), name, (320, 320) if name == "3" else tuple(LOOK["render"]["size"])))
    if "3" in names:
        for name, shape in BADGES.items():
            os.makedirs(os.path.join(out, "3", "badges"), exist_ok=True)
            stored(badge(shape, LOOK["sign"]["side"]), os.path.join(out, "3", "badges", name + ".webp"))
    with concurrent.futures.ProcessPoolExecutor(int(os.environ.get("NI_WORKERS", 3))) as pool:
        list(pool.map(work, jobs))
    print(len(jobs))

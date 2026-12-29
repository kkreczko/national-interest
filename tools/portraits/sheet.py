import json
import os
import sys

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import style

LOOK = json.load(open(os.path.join(HERE, "treatments.json")))
HEADS, BEYOND = LOOK["samples"], LOOK["beyond"]
PAPER, INK = (246, 247, 248), (40, 44, 50)
LARGE = ["latin_m19_1", "easia_m02_1", "sasia_f02_1"]


def sized(image, width):
    w, h = image.size
    a = np.asarray(image.convert("RGBA")).astype(np.float32) / 255
    a[..., :3] *= a[..., 3:]
    a = cv2.resize(a, (width, round(width * h / w)), interpolation=cv2.INTER_AREA)
    a[..., :3] /= np.maximum(a[..., 3:], 1e-3)
    return Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")


def chart(path):
    return np.asarray(Image.open(path).convert("LA")).astype(np.float32) / 255


def marked(tones, sign):
    a = sign[..., 1:]
    solid = np.maximum(tones[..., 1:], a)
    return np.dstack([tones[..., :1] * (1 - a) + sign[..., :1] * a, solid])


def tint(folder, head, colour, side, sign=None):
    tones = chart(os.path.join(folder, "3", head + ".webp"))
    if sign:
        tones = marked(tones, chart(os.path.join(folder, "3", "badges", sign + ".webp")))
    image = style.tinted(tones, colour)
    return sized(Image.fromarray((np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA"), side)


def sheet(folder, first, renders, colours, out):
    pad, gap, label = 24, 12, 26
    found = lambda at, h: Image.open(next(p for p in (os.path.join(at, h + e) for e in (".webp", ".png")) if os.path.exists(p)))
    old, new = lambda h: found(first, h), lambda h: found(os.path.join(folder, "1"), h)
    rows = []
    if first:
        rows += [("before and now, 320 px", [i for h in HEADS[k:k + 3] for i in (old(h), new(h))], 320, 320 + gap) for k in range(0, len(HEADS), 3)]
    else:
        rows += [("320 px", [new(h) for h in HEADS[k:k + 6]], 320, 320 + gap) for k in (0, 6)]
    rows += [("beyond the twelve, 320 px", [new(h) for h in BEYOND[k:k + 6]], 320, 320 + gap) for k in range(0, len(BEYOND), 6)]
    if renders:
        large = [style.rendered(os.path.join(renders, "photo", h + ".npz"), (640, 800)) for h in LARGE]
        rows.append(("now, 640 px", [Image.fromarray((i * 255 + 0.5).astype(np.uint8)) for i in large], 640, 640 + gap * 2))
    for c in colours:
        rows.append((f"3 on {c}, 96 px", [tint(folder, h, c, 96) for h in HEADS], 96, (320 + gap) // 2))
        signs = [None] * 8 + ["star", "star", "chevrons", "chevrons"]
        rows.append((f"3 on {c}, 40 px, the last four with a badge of office", [tint(folder, h, c, 40, s) for h, s in zip(HEADS, signs)], 40, (320 + gap) // 2))
    width = pad * 2 + 6 * 320 + 5 * gap
    ready = [(t, [sized(i, side) for i in images], step) for t, images, side, step in rows]
    page = Image.new("RGB", (width, pad * 2 + sum(r[1][0].height + gap + label for r in ready)), PAPER)
    draw, font, y = ImageDraw.Draw(page), ImageFont.load_default(15), pad
    for text, images, step in ready:
        draw.text((pad, y), text, INK, font)
        y += label
        for i, im in enumerate(images):
            page.paste(im, (pad + i * step, y), im)
        y += images[0].height + gap
    page.save(out)


if __name__ == "__main__":
    folder, out, colours = sys.argv[1:4]
    first, renders = [*sys.argv[4:], None, None][:2]
    sheet(folder, first, renders, [c for c in colours.split(",") if c], out)

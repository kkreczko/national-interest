import json
import os
import sys

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
PEOPLE = os.path.join(HERE, "../../client/assets/people")
HEADS = json.load(open(os.path.join(HERE, "treatments.json")))["samples"]
PAPER, INK = (246, 247, 248), (40, 44, 50)
SMALL = {"0": (0.13, 0.02, 0.87, 0.76), "1": (0.07, 0.04, 0.93, 0.90), "2": (0.07, 0.04, 0.93, 0.90), "3": None}
NAMES = {"0": "as in the client today", "1": "render with a portrait light", "2": "drawn line and flat tones", "3": "sign on a coloured ground"}


def picture(folder, name, head):
    if name != "0":
        return Image.open(os.path.join(folder, name, head + ".png")).convert("RGBA")
    face = Image.open(os.path.join(PEOPLE, head + ".webp")).convert("RGBA")
    out = Image.new("RGBA", face.size, (123, 134, 124, 255))
    ImageDraw.Draw(out).rectangle((0, face.height // 2, face.width, face.height), fill=(110, 120, 111, 255))
    out.alpha_composite(face)
    return out


def sized(image, width, frame):
    w, h = image.size
    if width < 56 and h > w:
        image = image.crop([round(k * (h if i % 2 else w)) for i, k in enumerate(frame)])
    a = np.asarray(image).astype(np.float32) / 255
    a[..., :3] *= a[..., 3:]
    size = (width, round(width * h / w))
    a = cv2.resize(a, size, interpolation=cv2.INTER_AREA)
    a[..., :3] /= np.maximum(a[..., 3:], 1e-3)
    return Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")


def sheet(folder, name):
    rows = [(name, 320, HEADS[:6]), (name, 320, HEADS[6:]), (name, 96, HEADS)]
    beside = [n for n in "12" if name == "3" and os.path.isdir(os.path.join(folder, n))]
    rows += [(n, 96, HEADS) for n in beside] + [(name, 40, HEADS)] + [(n, 40, HEADS) for n in beside]
    pad, gap, label = 24, 12, 26
    ready = [[sized(picture(folder, n, h), side, SMALL[n]) for h in heads] for n, side, heads in rows]
    width = pad * 2 + 6 * 320 + 5 * gap
    height = pad + sum(r[0].height + gap + label for r in ready) + pad
    out = Image.new("RGB", (width, height), PAPER)
    draw, font = ImageDraw.Draw(out), ImageFont.load_default(15)
    y = pad
    for (n, side, _), images in zip(rows, ready):
        draw.text((pad, y), f"{n}: {NAMES[n]}, {side} px", INK, font)
        y += label
        step = 320 + gap if side == 320 else (320 + gap) // 2 if side == 96 else 40 + gap * 2
        for i, im in enumerate(images):
            out.paste(im, (pad + i * step, y), im)
        y += images[0].height + gap
    out.save(os.path.join(folder, f"sheet{name}.png"))


if __name__ == "__main__":
    for n in sys.argv[2].split(","):
        sheet(sys.argv[1], n)

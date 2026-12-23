import math
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "client/assets/ui")
SHEET, CARD, RULE, TEXT = (212, 208, 188), (199, 194, 172), (128, 120, 94), (30, 35, 42)
NIGHT, NIGHT_LINE, BRASS, IVORY, SEAL = (24, 30, 38), (62, 70, 78), (176, 140, 72), (232, 226, 206), (150, 42, 28)
S = 4
rng = np.random.default_rng(7)


def grain(img, amount=5.0):
    a = np.asarray(img).astype(np.float32)
    n = rng.normal(0, 1, a.shape[:2])
    soft = np.asarray(Image.fromarray(((np.roll(n, 1, 0) + n) * 20 + 128).clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))).astype(np.float32) - 128
    a[..., :3] = (a[..., :3] + (soft * 0.25 + n * 0.5)[..., None] * amount * 0.4).clip(0, 255)
    return Image.fromarray(a.astype(np.uint8), img.mode)


def notched(w, h, inset, cut):
    x0, y0, x1, y1 = inset, inset, w - inset, h - inset
    p = []
    for cx, cy, a0 in ((x1, y0, 180), (x1, y1, 90), (x0, y1, 0), (x0, y0, 270)):
        for i in range(13):
            a = math.radians(a0 + i * 90 / 12)
            p.append((cx + math.cos(a) * cut, cy - math.sin(a) * cut))
    return p


def plate(name, size, fill, lines, cut=7, margin=0, hatch=None, alpha=255, texture=2.0):
    w, h = size
    im = Image.new("RGBA", (w * S, h * S), (*lines[0][1], 0) if lines else (*fill, 0))
    d = ImageDraw.Draw(im)
    shape = notched(w * S, h * S, margin * S + 2, cut * S) if cut else [(margin * S, margin * S), ((w - margin) * S, margin * S), ((w - margin) * S, (h - margin) * S), (margin * S, (h - margin) * S)]
    d.polygon(shape, fill=(*fill, alpha))
    if hatch:
        mask = Image.new("L", im.size, 0)
        ImageDraw.Draw(mask).polygon(shape, fill=255)
        ink = Image.new("RGBA", im.size, (0, 0, 0, 0))
        k = ImageDraw.Draw(ink)
        for y in range(0, h * S, hatch[1] * S):
            k.line([(0, y), (w * S, y)], fill=(*hatch[0], hatch[2]), width=S)
        im.alpha_composite(Image.composite(ink, Image.new("RGBA", im.size, (0, 0, 0, 0)), mask))
        d = ImageDraw.Draw(im)
    for inset, color, width in lines:
        q = notched(w * S, h * S, (margin + inset) * S + 2, max(cut - inset * 0.35, 2) * S) if cut else [((margin + inset) * S, (margin + inset) * S), ((w - margin - inset) * S, (margin + inset) * S), ((w - margin - inset) * S, (h - margin - inset) * S), ((margin + inset) * S, (h - margin - inset) * S)]
        d.line(q + [q[0], q[1]], fill=(*color, 255), width=int(width * S), joint="curve")
    im = im.resize((w, h), Image.LANCZOS)
    if texture:
        im = grain(im, texture)
    im.save(os.path.join(OUT, name + ".png"))


def rosette(size, petals, rings, color, alpha, width=1):
    im = Image.new("RGBA", (size * S, size * S), (*color, 0))
    d = ImageDraw.Draw(im)
    c = size * S / 2
    for k in range(rings):
        r0 = c * (0.50 + 0.46 * k / max(rings - 1, 1))
        p = []
        for i in range(721):
            a = math.tau * i / 720
            r = r0 * (0.86 + 0.13 * math.cos(petals * a + k * math.tau / rings))
            p.append((c + math.cos(a) * r, c + math.sin(a) * r))
        d.line(p, fill=(*color, alpha), width=int(width * S * 0.8))
    return im.resize((size, size), Image.LANCZOS)


def sheet():
    n, m = 512, 44
    im = Image.new("RGBA", (n * 2, n * 2), (*SHEET, 255))
    d = ImageDraw.Draw(im)
    for inset, color, w in ((0, NIGHT, 10), (7, RULE, 2), (15, RULE, 2), (18, TEXT, 2)):
        d.rectangle([inset * 2, inset * 2, n * 2 - 1 - inset * 2, n * 2 - 1 - inset * 2], outline=(*color, 255), width=w)
    im = im.resize((n, n), Image.LANCZOS)
    r = rosette(34, 8, 4, TEXT, 200)
    for x, y in ((6, 6), (n - 40, 6), (6, n - 40), (n - 40, n - 40)):
        ImageDraw.Draw(im).ellipse([x + 2, y + 2, x + 31, y + 31], fill=(*SHEET, 255))
        im.alpha_composite(r, (x, y))
    grain(im, 3.4).save(os.path.join(OUT, "sheet.png"))
    side = Image.new("RGBA", (256, 256), (*SHEET, 255))
    k = ImageDraw.Draw(side)
    k.rectangle([248, 0, 249, 255], fill=(*RULE, 255))
    k.rectangle([251, 0, 255, 255], fill=(*NIGHT, 255))
    grain(side, 3.4).save(os.path.join(OUT, "drawer.png"))


def weave(name, w, h, base, color, amp, edge):
    im = Image.new("RGBA", (w * S, h * S), (*base, 255))
    d = ImageDraw.Draw(im)
    for k in range(9):
        p = [(x, h * S * (0.5 + amp * math.sin(math.tau * (x / (w * S)) * 4 + k * math.tau / 9) * math.cos(math.tau * x / (w * S)))) for x in range(0, w * S + 1, 4)]
        d.line(p, fill=(*color, 255), width=S)
    if edge:
        d.rectangle([0, (h - 5) * S, w * S, (h - 3) * S], fill=(*BRASS, 255))
        d.rectangle([0, (h - 1.6) * S, w * S, h * S], fill=(*BRASS, 255))
    grain(im.resize((w, h), Image.LANCZOS), 2.0).save(os.path.join(OUT, name + ".png"))


def medal(name, fill, line, inner):
    n = 60
    im = Image.new("RGBA", (n * S, n * S), (*line, 0))
    d = ImageDraw.Draw(im)
    c = n * S / 2
    p = []
    for i in range(720):
        a = math.tau * i / 720
        r = (n / 2 - 2.2 + 0.9 * math.cos(36 * a)) * S
        p.append((c + math.cos(a) * r, c + math.sin(a) * r))
    d.polygon(p, fill=(*fill, 255))
    d.line(p + p[:2], fill=(*line, 255), width=int(1.3 * S))
    d.ellipse([5.5 * S, 5.5 * S, (n - 5.5) * S, (n - 5.5) * S], outline=(*inner, 255), width=int(0.9 * S))
    im.resize((n, n), Image.LANCZOS).save(os.path.join(OUT, name + ".png"))


def main():
    os.makedirs(OUT, exist_ok=True)
    sheet()
    weave("band", 512, 64, NIGHT, (33, 41, 50), 0.42, True)
    weave("rail", 256, 256, NIGHT, (30, 37, 46), 0.45, False)
    plate("card", (96, 96), CARD, [(0, RULE, 1.4)], 7)
    plate("button", (64, 48), (205, 200, 179), [(0, TEXT, 1.3), (3, RULE, 0.8)], 6)
    plate("button_hover", (64, 48), (222, 217, 197), [(0, TEXT, 1.6), (3, SEAL, 0.9)], 6)
    plate("button_down", (64, 48), (44, 55, 66), [(0, TEXT, 1.4), (3, BRASS, 0.9)], 6, hatch=((58, 70, 82), 3, 130))
    plate("button_off", (64, 48), (203, 198, 178), [(0, RULE, 1.0)], 6)
    plate("primary", (64, 48), (38, 48, 58), [(0, TEXT, 1.4), (3, BRASS, 1.0)], 6, hatch=((54, 65, 77), 3, 130))
    plate("primary_hover", (64, 48), (54, 68, 82), [(0, TEXT, 1.4), (3, (214, 178, 100), 1.0)], 6, hatch=((72, 88, 102), 3, 130))
    plate("seal", (96, 48), SEAL, [(0, (70, 16, 10), 1.6), (3, (226, 170, 120), 1.0)], 7, hatch=((172, 58, 42), 3, 150))
    plate("seal_hover", (96, 48), (176, 56, 38), [(0, (70, 16, 10), 1.6), (3, (246, 214, 160), 1.2)], 7, hatch=((196, 78, 58), 3, 150))
    plate("field", (48, 40), (224, 220, 203), [(0, RULE, 1.2)], 0, texture=1.0)
    plate("field_focus", (48, 40), (232, 229, 214), [(0, SEAL, 1.8)], 0, texture=1.0)
    plate("dark", (96, 64), (29, 36, 45), [(0, BRASS, 1.2), (3, NIGHT_LINE, 0.9)], 7)
    plate("dark_button", (64, 48), (38, 46, 55), [(0, NIGHT_LINE, 1.2)], 6)
    plate("dark_hover", (64, 48), (56, 66, 77), [(0, BRASS, 1.3)], 6)
    plate("frame", (48, 48), (0, 0, 0), [(0, TEXT, 2.2), (3, BRASS, 1.0)], 0, alpha=0, texture=0)
    medal("medal", (30, 37, 46), NIGHT_LINE, (46, 55, 64))
    medal("medal_hover", (48, 58, 69), BRASS, (84, 92, 98))
    medal("medal_on", SEAL, (226, 178, 110), (206, 110, 80))


main()

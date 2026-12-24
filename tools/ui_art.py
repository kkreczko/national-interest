import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "client/assets/ui")
SHEET, CARD, RULE, TEXT = (212, 208, 188), (199, 194, 172), (128, 120, 94), (30, 35, 42)
NIGHT, NIGHT_LINE, BRASS, IVORY, SEAL = (24, 30, 38), (62, 70, 78), (176, 140, 72), (232, 226, 206), (150, 42, 28)
S = 4
rng = np.random.default_rng(7)
LOOK = {
    "weave": (33, 41, 50), "weave_rail": (30, 37, 46), "button": (205, 200, 179), "button_hover": (222, 217, 197), "down": (44, 55, 66), "down_hatch": (58, 70, 82), "off": (203, 198, 178),
    "primary": (38, 48, 58), "primary_hatch": (54, 65, 77), "primary_hover": (54, 68, 82), "primary_hover_hatch": (72, 88, 102), "primary_line": (214, 178, 100),
    "seal_edge": (70, 16, 10), "seal_line": (226, 170, 120), "seal_hatch": (172, 58, 42), "seal_hover": (176, 56, 38), "seal_hover_line": (246, 214, 160), "seal_hover_hatch": (196, 78, 58),
    "field": (224, 220, 203), "field_focus": (232, 229, 214), "dark": (29, 36, 45), "dark_button": (38, 46, 55), "dark_hover": (56, 66, 77),
    "medal": (30, 37, 46), "medal_ring": (46, 55, 64), "medal_hover": (48, 58, 69), "medal_hover_ring": (84, 92, 98), "medal_on_line": (226, 178, 110), "medal_on_ring": (206, 110, 80),
}
SURFACE = ""
SKINS = {
    "gilded": {"SHEET": (232, 217, 176), "CARD": (222, 203, 153), "RULE": (173, 128, 44), "NIGHT": (52, 20, 26), "NIGHT_LINE": (120, 74, 40), "BRASS": (224, 178, 74), "SEAL": (138, 24, 40), "SURFACE": "damask",
               "weave": (84, 38, 34), "weave_rail": (72, 30, 32), "button": (226, 204, 146), "button_hover": (240, 222, 168), "off": (218, 202, 158), "down": (92, 34, 38), "down_hatch": (118, 52, 48), "primary": (84, 26, 34), "primary_hatch": (110, 44, 44), "primary_hover": (112, 38, 44), "primary_hover_hatch": (138, 60, 54), "field": (242, 230, 198), "field_focus": (248, 239, 214),
               "dark": (58, 24, 28), "dark_button": (74, 32, 34), "dark_hover": (102, 48, 42), "medal": (72, 30, 32), "medal_ring": (150, 106, 48), "medal_hover": (104, 48, 40), "medal_hover_ring": (206, 160, 76)},
    "marble": {"SHEET": (224, 227, 230), "CARD": (210, 215, 220), "RULE": (132, 143, 154), "NIGHT": (38, 46, 58), "NIGHT_LINE": (88, 102, 118), "BRASS": (176, 189, 202), "SEAL": (56, 84, 114), "SURFACE": "veins",
               "weave": (50, 60, 74), "weave_rail": (46, 55, 68), "button": (214, 219, 224), "button_hover": (234, 237, 240), "off": (212, 216, 220), "down": (62, 76, 92), "down_hatch": (78, 93, 110), "primary": (52, 66, 82), "primary_hatch": (68, 84, 102), "primary_hover": (72, 90, 110), "primary_hover_hatch": (90, 109, 130), "primary_line": (210, 220, 230),
               "seal_edge": (24, 40, 58), "seal_line": (170, 194, 216), "seal_hatch": (72, 102, 134), "seal_hover": (74, 106, 140), "seal_hover_line": (214, 228, 242), "seal_hover_hatch": (92, 126, 160), "field": (236, 239, 242), "field_focus": (244, 246, 248),
               "dark": (44, 54, 68), "dark_button": (56, 68, 84), "dark_hover": (78, 94, 114), "medal": (50, 60, 74), "medal_ring": (92, 106, 122), "medal_hover": (74, 88, 106), "medal_hover_ring": (140, 156, 172), "medal_on_line": (190, 208, 226), "medal_on_ring": (112, 142, 172)},
    "tent": {"SHEET": (205, 196, 160), "CARD": (192, 182, 143), "RULE": (116, 108, 70), "NIGHT": (42, 48, 32), "NIGHT_LINE": (86, 92, 62), "BRASS": (170, 156, 98), "SEAL": (120, 66, 34), "SURFACE": "canvas",
             "weave": (54, 61, 41), "weave_rail": (50, 57, 38), "button": (196, 187, 148), "button_hover": (213, 204, 166), "off": (196, 188, 154), "down": (66, 74, 48), "down_hatch": (82, 90, 60), "primary": (58, 66, 42), "primary_hatch": (74, 82, 54), "primary_hover": (78, 87, 56), "primary_hover_hatch": (96, 105, 70), "primary_line": (196, 182, 122),
             "seal_edge": (58, 30, 14), "seal_line": (206, 164, 112), "seal_hatch": (142, 84, 48), "seal_hover": (144, 82, 44), "seal_hover_line": (232, 200, 150), "seal_hover_hatch": (164, 102, 60), "field": (216, 208, 174), "field_focus": (226, 219, 188),
             "dark": (46, 53, 35), "dark_button": (58, 66, 44), "dark_hover": (80, 89, 60), "medal": (52, 59, 39), "medal_ring": (88, 95, 64), "medal_hover": (76, 84, 56), "medal_hover_ring": (136, 138, 94), "medal_on_line": (214, 176, 122), "medal_on_ring": (170, 112, 68)},
    "cell": {"SHEET": (219, 214, 203), "CARD": (209, 203, 190), "RULE": (150, 142, 128), "NIGHT": (50, 46, 43), "NIGHT_LINE": (80, 75, 70), "BRASS": (156, 146, 130), "SEAL": (92, 84, 76), "SURFACE": "plain",
             "weave": (50, 46, 43), "weave_rail": (50, 46, 43), "button": (212, 206, 193), "button_hover": (226, 221, 209), "off": (212, 207, 196), "down": (84, 78, 72), "down_hatch": (84, 78, 72), "primary": (72, 67, 62), "primary_hatch": (72, 67, 62), "primary_hover": (94, 88, 81), "primary_hover_hatch": (94, 88, 81), "primary_line": (190, 182, 168),
             "seal_edge": (56, 51, 46), "seal_line": (150, 142, 130), "seal_hatch": (92, 84, 76), "seal_hover": (114, 105, 95), "seal_hover_line": (200, 192, 178), "seal_hover_hatch": (114, 105, 95), "field": (228, 224, 214), "field_focus": (236, 232, 223),
             "dark": (58, 54, 50), "dark_button": (70, 65, 60), "dark_hover": (92, 86, 80), "medal": (58, 54, 50), "medal_ring": (58, 54, 50), "medal_hover": (82, 76, 71), "medal_hover_ring": (82, 76, 71), "medal_on_line": (170, 162, 148), "medal_on_ring": (92, 84, 76)},
}


def grain(img, amount=5.0):
    a = np.asarray(img).astype(np.float32)
    n = rng.normal(0, 1, a.shape[:2])
    soft = np.asarray(Image.fromarray(((np.roll(n, 1, 0) + n) * 20 + 128).clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))).astype(np.float32) - 128
    a[..., :3] = (a[..., :3] + (soft * 0.25 + n * 0.5)[..., None] * amount * 0.4).clip(0, 255)
    return Image.fromarray(a.astype(np.uint8), img.mode)


def noise(n, cells):
    g = np.tile(np.random.default_rng(cells * 31 + n).normal(0, 1, (cells, cells)), (3, 3))
    im = Image.fromarray((g * 40 + 128).clip(0, 255).astype(np.uint8)).resize((n * 3, n * 3), Image.BICUBIC)
    return (np.asarray(im).astype(np.float32)[n:2 * n, n:2 * n] - 128) / 40


def surface(im, strength=1.0, margin=0):
    if SURFACE in ("", "plain"):
        return im
    a = np.asarray(im).astype(np.float32)
    h, w = a.shape[:2]
    n = max(h, w) - 2 * margin
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    if SURFACE == "veins":
        t = noise(n, 4) * 0.9 + noise(n, 8) * 0.4 + noise(n, 16) * 0.18
        wave = np.abs(np.sin((x + y) / n * math.tau + t * 2.1))
        add = -34 * np.exp(-wave * 16) - 9 * np.exp(-wave * 3) + 5 * noise(n, 4)
    elif SURFACE == "canvas":
        add = 5.0 * np.sin(x * math.pi / 2) * np.sin(y * math.pi / 2) + 3.5 * ((x.astype(int) // 2 + y.astype(int) // 2) % 2) + 4 * noise(n, 8)
    else:
        q = n / round(n / 58)
        k = 64 / q
        u, v = ((x % q) - q / 2) * k, ((y % q) - q / 2) * k
        r, f = np.hypot(u, v), np.arctan2(v, u)
        u2, v2 = (((x + q / 2) % q) - q / 2) * k, (((y + q / 2) % q) - q / 2) * k
        r2, f2 = np.hypot(u2, v2), np.arctan2(v2, u2)
        add = -11 * np.exp(-((r - 20 - 7 * np.cos(4 * f)) / 1.6) ** 2) - 9 * np.exp(-((r - 8) / 1.4) ** 2) - 10 * np.exp(-((r2 - 12 - 5 * np.cos(4 * f2 + math.pi)) / 1.5) ** 2)
    add = np.roll(np.tile(add, (3, 3)), (margin, margin), (0, 1))[:h, :w]
    a[..., :3] = (a[..., :3] + add[..., None] * strength).clip(0, 255)
    return Image.fromarray(a.astype(np.uint8), im.mode)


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
    if SURFACE and name == "card":
        im = surface(im, 0.45, 14)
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
    im = surface(im.resize((n, n), Image.LANCZOS), 1.0, m)
    r = rosette(34, 8, 4, BRASS if SURFACE == "damask" else TEXT, 255 if SURFACE == "damask" else 200)
    for x, y in ((6, 6), (n - 40, 6), (6, n - 40), (n - 40, n - 40)) if SURFACE != "plain" else ():
        ImageDraw.Draw(im).ellipse([x + 2, y + 2, x + 31, y + 31], fill=(*SHEET, 255))
        im.alpha_composite(r, (x, y))
    grain(im, 3.4).save(os.path.join(OUT, "sheet.png"))
    p = {"": 246, "veins": 512}.get(SURFACE, 256)
    side = Image.new("RGBA", (p + 10, p if SURFACE else 256), (*SHEET, 255))
    side.paste(surface(side.crop((0, 0, p, p)), 0.6 if SURFACE == "veins" else 1.0), (0, 0))
    k = ImageDraw.Draw(side)
    k.rectangle([p + 2, 0, p + 3, p + 9], fill=(*RULE, 255))
    k.rectangle([p + 5, 0, p + 9, p + 9], fill=(*NIGHT, 255))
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


def draw():
    os.makedirs(OUT, exist_ok=True)
    k = LOOK
    hot = (222, 176, 90) if SURFACE == "damask" else SEAL
    sheet()
    weave("band", 512, 64, NIGHT, k["weave"], 0.42, True)
    weave("rail", 256, 256, NIGHT, k["weave_rail"], 0.45, False)
    plate("card", (96, 96), CARD, [(0, RULE, 1.4)], 7)
    plate("button", (64, 48), k["button"], [(0, TEXT, 1.3), (3, RULE, 0.8)], 6)
    plate("button_hover", (64, 48), k["button_hover"], [(0, TEXT, 1.6), (3, hot, 0.9)], 6)
    plate("button_down", (64, 48), k["down"], [(0, TEXT, 1.4), (3, BRASS, 0.9)], 6, hatch=(k["down_hatch"], 3, 130))
    plate("button_off", (64, 48), k["off"], [(0, RULE, 1.0)], 6)
    plate("primary", (64, 48), k["primary"], [(0, TEXT, 1.4), (3, BRASS, 1.0)], 6, hatch=(k["primary_hatch"], 3, 130))
    plate("primary_hover", (64, 48), k["primary_hover"], [(0, TEXT, 1.4), (3, k["primary_line"], 1.0)], 6, hatch=(k["primary_hover_hatch"], 3, 130))
    plate("seal", (96, 48), SEAL, [(0, k["seal_edge"], 1.6), (3, k["seal_line"], 1.0)], 7, hatch=(k["seal_hatch"], 3, 150))
    plate("seal_hover", (96, 48), k["seal_hover"], [(0, k["seal_edge"], 1.6), (3, k["seal_hover_line"], 1.2)], 7, hatch=(k["seal_hover_hatch"], 3, 150))
    plate("field", (48, 40), k["field"], [(0, RULE, 1.2)], 0, texture=1.0)
    plate("field_focus", (48, 40), k["field_focus"], [(0, SEAL, 1.8)], 0, texture=1.0)
    plate("dark", (96, 64), k["dark"], [(0, BRASS, 1.2), (3, NIGHT_LINE, 0.9)], 7)
    plate("dark_button", (64, 48), k["dark_button"], [(0, NIGHT_LINE, 1.2)], 6)
    plate("dark_hover", (64, 48), k["dark_hover"], [(0, BRASS, 1.3)], 6)
    plate("frame", (48, 48), (0, 0, 0), [(0, TEXT, 2.2), (3, BRASS, 1.0)], 0, alpha=0, texture=0)
    medal("medal", k["medal"], NIGHT_LINE, k["medal_ring"])
    medal("medal_hover", k["medal_hover"], BRASS, k["medal_hover_ring"])
    medal("medal_on", SEAL, k["medal_on_line"], k["medal_on_ring"])


def main():
    global OUT
    base = OUT
    if "skins" not in sys.argv[1:]:
        draw()
    plain = dict(LOOK)
    for name, x in SKINS.items():
        OUT = os.path.join(base, name)
        LOOK.clear()
        LOOK.update(plain)
        for k, v in x.items():
            if k.isupper():
                globals()[k] = v
            else:
                LOOK[k] = v
        draw()


main()

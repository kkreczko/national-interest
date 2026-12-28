import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage as nd
from map_common import *
from map_rasters import read_index

FONTS = ROOT / "client/assets/fonts"
FACES = {"bold": ("Vollkorn-Variable.ttf", 700), "italic": ("Vollkorn-Italic-Variable.ttf", 500)}
LOOKS = {
    "a": {"bold": ("FiraSans-Medium.ttf", 0), "italic": ("FiraSans-Regular.ttf", 0)},
    "b": {"bold": ("BarlowCondensed-SemiBold.ttf", 0), "italic": ("Barlow-Medium.ttf", 0)},
    "c": {"bold": ("Jost-Heavy.ttf", 0), "italic": ("Jost-Medium.ttf", 0)},
    "d": {"bold": ("Jost-Medium.ttf", 0), "italic": ("Jost-Book.ttf", 0)},
}
EM, SPREAD, OVER = 80, 10, 4
EXTRA = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .,'’-–()/&ĄĆĘŁŃÓŚŹŻąćęłńóśźżÇĞİÖŞÜçğıöşüÄäßÀÁÂÃÅÆÈÉÊËÌÍÎÏÐÑÒÔÕØÙÚÛÝàáâãåæèéêëìíîïðñòôõøùúûýČčĎďĚěŇňŘřŠšŤťŮůŽžĂăȚțȘșŐőŰűĀāĒēĪīŌōŪūĻļĶķĢģŅņŲųĖė"
SEAS = {"satl": 150, "sepac": 150, "nwpac": 130, "nepac": 130, "spac": 130, "swindian": 130, "arabian": 60, "bengal": 54, "philippine": 60, "scs": 34, "caribbean": 34, "gom": 40, "tasman": 60, "coral": 44, "labrador": 56, "useast": 70, "arctic": 60, "barents": 34, "norwegian": 32, "northsea": 19, "baltic": 12, "biscay": 17, "westmed": 16, "tyrrhenian": 13, "adriatic": 7, "ionian": 14, "eastmed": 17, "aegean": 8, "black": 26, "caspian": 17, "redsea": 14, "gulf": 13, "okhotsk": 46, "japan": 30, "ecs": 24, "yellow": 20, "bering": 60, "alaska": 50, "brazil": 60, "guinea": 46, "canary": 60, "guiana": 60, "timor": 26, "java": 22, "southaus": 70, "bothnia": 9, "iceland": 34, "laccadive": 34, "siam": 18, "hawaii": 80, "stlawrence": 15, "channel": 6, "irish": 6}
ANGLES = np.radians(np.array([0, 8, -8, 16, -16, 25, -25, 35, -35, 46, -46, 58, -58, 71, -71, 85, -85]))
TURNS = np.array([0, .35, -.35, .7, -.7])
STEPS = np.linspace(-.5, .5, 11)


def font(face, size):
    f = ImageFont.truetype(str(FONTS / FACES[face][0]), size)
    if FACES[face][1]:
        f.set_variation_by_axes([FACES[face][1]])
    return f


def width(text, face, spacing):
    f = FONT[face]
    return (sum(f.getlength(c) for c in text) / 1000) + spacing * (len(text) - 1)


FONT = {k: font(k, 1000) for k in FACES}


def glyphs(sets, name="glyphs"):
    cells = []
    for face, chars in sets.items():
        f = font(face, EM * OVER)
        for c in sorted(chars):
            x0, y0, x1, y1 = f.getbbox(c, anchor="ls")
            adv = f.getlength(c) / (EM * OVER)
            if x1 <= x0:
                cells.append((face, c, adv, None, 0, 0))
                continue
            pad = SPREAD * OVER
            w = int(np.ceil((x1 - x0 + 2 * pad) / OVER)) * OVER
            h = int(np.ceil((y1 - y0 + 2 * pad) / OVER)) * OVER
            im = Image.new("L", (w, h))
            ImageDraw.Draw(im).text((pad - x0, pad - y0), c, 255, font=f, anchor="ls")
            m = np.asarray(im) > 127
            d = nd.distance_transform_edt(m) - nd.distance_transform_edt(~m)
            d = d.reshape(h // OVER, OVER, w // OVER, OVER).mean((1, 3)) / OVER
            cells.append((face, c, adv, np.clip(127.5 + d / SPREAD * 127.5, 0, 255).astype(np.uint8), (x0 - pad) / OVER / EM, (y0 - pad) / OVER / EM))
    order = sorted((i for i in range(len(cells)) if cells[i][3] is not None), key=lambda i: -cells[i][3].shape[0])
    W, x, y, row, spots = 2048, 0, 0, 0, {}
    for i in order:
        h, w = cells[i][3].shape
        if x + w > W:
            x, y, row = 0, y + row + 1, 0
        spots[i] = (x, y)
        x, row = x + w + 1, max(row, h)
    H = (y + row + 3) // 4 * 4
    sheet = np.zeros((H, W), np.uint8)
    out = {f: {} for f in sets}
    for i, (face, c, adv, im, bx, by) in enumerate(cells):
        if im is None:
            out[face][c] = [round(adv, 4)]
            continue
        x, y = spots[i]
        h, w = im.shape
        sheet[y:y + h, x:x + w] = im
        out[face][c] = [round(adv, 4), x, y, w, h, round(bx, 4), round(by, 4)]
    save_bin(name + ".bin", sheet)
    save_json(name + ".json", {"size": [W, H], "em": EM, "spread": SPREAD, "faces": out})


def curve(cx, cy, angle, turn, length, t):
    k = np.where(np.abs(turn) < 1e-5, 1e-5, turn)
    a = angle + k * t
    r = length / k
    ex, ey = cx + r * (np.sin(a) - np.sin(angle)), cy - r * (np.cos(a) - np.cos(angle))
    lift = r * (1 - np.cos(k * .5)) * .5
    return ex + np.sin(angle) * lift, ey - np.cos(angle) * lift


def fit(mask, aspect, cap, slack=.38):
    dist = nd.distance_transform_edt(np.pad(mask, 1))[1:-1, 1:-1]
    h, w = mask.shape
    peak = dist.max()
    ys, xs = np.nonzero(dist > peak * .3)
    if len(ys) > 220:
        pick = np.linspace(0, len(ys) - 1, 220).astype(int)
        ys, xs = ys[pick], xs[pick]
    C = xs[:, None, None, None] + .5
    R = ys[:, None, None, None] + .5
    A = ANGLES[None, :, None, None]
    T = TURNS[None, None, :, None]
    S = STEPS[None, None, None, :]

    def room(size, length):
        px, py = curve(C, R, A, T, length, S)
        ix, iy = np.floor(px).astype(int), np.floor(py).astype(int)
        ok = (ix >= 0) & (iy >= 0) & (ix < w) & (iy < h)
        d = np.where(ok, dist[np.clip(iy, 0, h - 1), np.clip(ix, 0, w - 1)], 0)
        return (d >= size * slack).mean(-1)

    best = None
    size = min(peak / slack, cap, math.hypot(h, w) / aspect)
    floor = 0
    while size > .3 and size > floor:
        ok = room(size, size * aspect) > .99
        if ok.any():
            score = np.where(ok, 1 - .28 * np.abs(A[..., 0]) - .06 * np.abs(T[..., 0]) + .1 * dist[ys, xs][:, None, None] / peak, -9) * size
            i = np.unravel_index(np.argmax(score), score.shape)
            if best is None or score[i] > best[0]:
                best = (score[i], size, i)
            floor = max(floor, size * .62)
        size *= .9
    if best is None:
        return None
    _, size, (c, a, t) = best
    size *= .8
    length = size * aspect
    for grow in np.linspace(2.7, 1, 18):
        px, py = curve(xs[c] + .5, ys[c] + .5, ANGLES[a], TURNS[t], size * aspect * grow, STEPS)
        ix, iy = np.floor(px).astype(int), np.floor(py).astype(int)
        ok = (ix >= 0) & (iy >= 0) & (ix < w) & (iy < h)
        if (np.where(ok, dist[np.clip(iy, 0, h - 1), np.clip(ix, 0, w - 1)], 0) >= size * .3).all():
            length *= grow
            break
    return xs[c] + .5, ys[c] + .5, ANGLES[a], TURNS[t], size, length


def mask_of(index, table, ids, merge, limit):
    lo = np.min([table[i][0] for i in ids if i in table], axis=0)
    hi = np.max([table[i][1] for i in ids if i in table], axis=0)
    crop = np.isin(index[lo[0]:hi[0], lo[1]:hi[1]], ids)
    step = max(1, int(np.ceil(max(crop.shape) / limit)))
    small = crop[:crop.shape[0] // step * step, :crop.shape[1] // step * step].reshape(crop.shape[0] // step, step, -1, step).mean((1, 3)) > .4 if step > 1 else crop
    small = np.pad(small, 4)
    joined = nd.binary_closing(small, iterations=merge) if merge else small
    parts, n = nd.label(joined, np.ones((3, 3)))
    if n == 0:
        return None
    sizes = nd.sum_labels(small, parts, range(1, n + 1))
    return parts == 1 + int(np.argmax(sizes)), step, lo[1] - 4 * step, lo[0] - 4 * step


def boxes(index):
    return {i + 1: ((s[0].start, s[1].start), (s[0].stop, s[1].stop)) for i, s in enumerate(nd.find_objects(index.astype(np.int32))) if s}


def place(ids, names, face, upper, spacing, world, wt, europe, et, inside):
    src, table, ox, oy, k = (europe, et, RECT[0], RECT[1], (RECT[2] - RECT[0]) / europe.shape[1]) if inside else (world, wt, 0, 0, 1)
    got = mask_of(src, table, ids, 2, 150)
    out = {}
    for lang, text in names.items():
        text = text.upper() if upper else text
        r = fit(got[0], width(text, face, spacing) + .3, 1e9) if got else None
        if r is None:
            continue
        x, y, a, t, s, length = r
        q = got[1] * k
        out[lang] = [round(float(v), 4) for v in (ox + (got[2] * k) + x * q, oy + (got[3] * k) + y * q, a, t, s * q, length * q)]
    return out


def breaks(text):
    words = text.split(" ")
    out = []
    for m in range(1 << (len(words) - 1)):
        lines = [words[0]]
        for i, w in enumerate(words[1:]):
            if m >> i & 1:
                lines.append(w)
            else:
                lines[-1] += " " + w
        if len(lines) < 4:
            out.append(lines)
    return out


def seas(lang):
    reach = load_bin("reach.bin", np.uint8, (-1, 2048)).astype(np.float32)
    taken = [(*(float(v) for v in world_xy(lon, lat)), 330 * s * .5, 330 * s * .45) for _, lon, lat, s in MONSTERS]
    out = [{} for _ in NETWORK["basins"]]
    for i in sorted(range(len(out)), key=lambda i: -SEAS.get(NETWORK["basins"][i]["id"], 0)):
        b = NETWORK["basins"][i]
        want = SEAS.get(b["id"], 0)
        if not want:
            continue
        x, y = (float(v) for v in world_xy(b["lon"], b["lat"]))
        best = None
        for lines in breaks(b["name_" + lang]):
            wide = [width(t, "italic", .16) for t in lines]
            for size in want * np.geomspace(1.15, .4, 12):
                for dx, dy in OFFSETS:
                    cx, cy = x + dx * want * 2.2, y + dy * want * 1.8
                    score = size / want - .16 * math.hypot(dx, dy) - .05 * len(lines) - .03 * (max(wide) - min(wide)) / max(wide)
                    if best and score <= best[0]:
                        continue
                    hw, hh = max(wide) * size / 2, len(lines) * size * .55
                    if any(abs((cx - a + WORLD_W / 2) % WORLD_W - WORLD_W / 2) < hw + c and abs(cy - e) < hh + d for a, e, c, d in taken):
                        continue
                    px = np.concatenate([cx + np.linspace(-.5, .5, 13) * w * size for w in wide])
                    py = np.repeat([cy + (k - (len(lines) - 1) / 2) * size * 1.05 for k in range(len(lines))], 13)
                    iy = np.clip((py / 4).astype(int), 0, reach.shape[0] - 1)
                    if (reach[iy, (px % WORLD_W / 4).astype(int)] > size * .5).all():
                        best = (score, cx % WORLD_W, cy, size, lines, hw, hh)
        if best:
            _, cx, cy, size, lines, hw, hh = best
            taken.append((cx, cy, hw * 1.05, hh * 1.05))
            out[i] = {lang: [round(cx, 2), round(cy, 2), round(float(size), 3), lines]}
        else:
            print("no room for", lang, b["id"])
    return out


OFFSETS = [(dx, dy) for dx in np.linspace(-1.6, 1.6, 17) for dy in np.linspace(-1.6, 1.6, 17)]


def main(parts):
    if "glyphs" in parts:
        upper = set(EXTRA.upper()) | {c for r in COUNTRIES for c in (r["name_pl"] + r["name_en"]).upper()}
        mixed = set(EXTRA) | {c for r in REGIONS + NETWORK["basins"] for c in r["name_pl"] + r["name_en"]}
        glyphs({"bold": {c for c in upper if len(c) == 1}, "italic": mixed})
    if "looks" in parts:
        mixed = set(EXTRA) | {c for r in COUNTRIES + REGIONS + NETWORK["basins"] for c in r["name_pl"] + r["name_en"]}
        for look, faces in LOOKS.items():
            FACES.update(faces)
            glyphs({"bold": mixed, "italic": mixed}, "glyphs_" + look)
    if "places" in parts:
        world, europe = read_index("regions.png"), read_index("regions_europe.png")
        wt, et = boxes(world), boxes(europe)
        whole = lambda ids: all(i in et and et[i][0][0] > 0 and et[i][0][1] > 0 and et[i][1][0] < europe.shape[0] and et[i][1][1] < europe.shape[1] for i in ids)
        owner = {}
        for i, r in enumerate(REGIONS):
            owner.setdefault(r["iso3"], []).append(i + 1)
        lands = [place(owner[c["iso3"]], {"pl": c["name_pl"], "en": c["name_en"]}, "bold", True, .1, world, wt, europe, et, whole(owner[c["iso3"]])) for c in COUNTRIES]
        areas = [place([i + 1], {"pl": r["name_pl"], "en": r["name_en"]}, "italic", False, .03, world, wt, europe, et, whole([i + 1])) for i, r in enumerate(REGIONS)]
        save_json("names.json", {"countries": lands, "regions": areas, "seas": []})
        print(sum(not a for a in lands), "without a name", sum(not a for a in areas))
    if "seas" in parts:
        table = json.load(open(OUT / "names.json"))
        table["seas"] = [a | b for a, b in zip(seas("pl"), seas("en"))]
        save_json("names.json", table)


if __name__ == "__main__":
    main(sys.argv[1:] or ["glyphs", "looks", "places", "seas"])

import json, math, pathlib, struct, zlib
import numpy as np, shapely
from PIL import Image
from shapely.geometry import box

Image.MAX_IMAGE_PIXELS = None
ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data/raw"
SRC = ROOT / "client/map"
OUT = SRC / "data"
CUT = -168.5
MAP = json.load(open(SRC / "map.json"))
WORLD_W, WORLD_H = MAP["world"]["width"], MAP["world"]["height"]
RECT = MAP["europe"]["rect"]
REGIONS = json.load(open(ROOT / "data/world/regions.json"))
COUNTRIES = json.load(open(ROOT / "data/world/countries.json"))
NETWORK = json.load(open(ROOT / "data/world/network.json"))
MONSTERS = [(32, -47, 33, 1), (33, -30, -28, 1), (34, -140, 38, 1), (35, 78, -28, 1), (32, 172, 22, 1), (34, -118, -30, 1), (33, 155, 38, 1), (36, -37, 47, 1.25), (36, 95, -47, 1.2), (32, 62, 3, .9), (35, -150, -12, 1), (32, -8, 62.5, .55), (33, -5, 73, .8)]
HALVES = [box(-181, -90, CUT, 90), box(CUT, -90, 181, 90)]


def miller(lat):
    return 1.25 * np.log(np.tan(np.pi / 4 + .4 * np.radians(np.clip(lat, -85, 85))))


def world_xy(lon, lat):
    w = MAP["world"]
    lon = np.asarray(lon, float)
    x = np.radians(np.where(lon < CUT, lon + 360, lon))
    y = miller(np.asarray(lat, float))
    return (x - w["x0"]) / (w["x1"] - w["x0"]) * WORLD_W, (w["y1"] - y) / (w["y1"] - w["y0"]) * WORLD_H


def lonlat(x, y):
    w = MAP["world"]
    lon = np.degrees(np.asarray(x) / WORLD_W * (w["x1"] - w["x0"]) + w["x0"])
    my = w["y1"] - np.asarray(y) / WORLD_H * (w["y1"] - w["y0"])
    return np.where(lon > 180, lon - 360, lon), np.degrees(2.5 * (np.arctan(np.exp(.8 * my)) - np.pi / 4))


def project(geom):
    x0, _, x1, _ = geom.bounds
    parts = [geom] if x0 >= CUT or x1 <= CUT else [p for p in (geom.intersection(h) for h in HALVES) if not p.is_empty]
    out = []
    for p in parts:
        left = p.bounds[2] <= CUT + 1e-9
        out.append(shapely.transform(p, lambda a, s=left: np.c_[world_xy(a[:, 0] + 360 if s else np.maximum(a[:, 0], CUT), a[:, 1])]))
    return out


def shapefile(name):
    base = RAW / "biome" / name / name
    dbf = open(str(base) + ".dbf", "rb").read()
    count, head, size = struct.unpack("<IHH", dbf[4:12])
    fields, at, off = [], 32, 1
    while dbf[at] != 13:
        fields.append((dbf[at:at + 11].split(b"\0")[0].decode().lower(), off, dbf[at + 16]))
        off += dbf[at + 16]
        at += 32
    shp = open(str(base) + ".shp", "rb").read()
    out, at = [], 100
    for i in range(count):
        length = struct.unpack(">I", shp[at + 4:at + 8])[0] * 2
        body = shp[at + 8:at + 8 + length]
        at += 8 + length
        kind = struct.unpack("<I", body[:4])[0]
        if kind == 0:
            continue
        parts, points = struct.unpack("<II", body[36:44])
        starts = list(struct.unpack(f"<{parts}I", body[44:44 + 4 * parts])) + [points]
        xy = np.frombuffer(body, "<f8", points * 2, 44 + 4 * parts).reshape(-1, 2)
        rec = dbf[head + i * size:head + (i + 1) * size]
        props = {n: rec[o:o + w].decode("utf8", "replace").strip() for n, o, w in fields}
        out.append((kind % 10, [xy[a:b] for a, b in zip(starts, starts[1:])], props))
    return out


def polygon(rings):
    def area(r):
        return float(np.sum(r[:-1, 0] * r[1:, 1] - r[1:, 0] * r[:-1, 1]))
    shells = [shapely.Polygon(r) for r in rings if len(r) > 3 and area(r) < 0]
    holes = [shapely.Polygon(r) for r in rings if len(r) > 3 and area(r) >= 0]
    g = shapely.union_all([shapely.make_valid(s) for s in shells])
    return g.difference(shapely.union_all([shapely.make_valid(h) for h in holes])) if holes else g


def save_bin(name, array):
    OUT.mkdir(parents=True, exist_ok=True)
    data = zlib.compress(np.ascontiguousarray(array).tobytes(), 9)
    (OUT / name).write_bytes(data)
    print(name, array.shape, array.dtype, round(len(data) / 1e6, 2), "MB")


def load_bin(name, kind, shape):
    return np.frombuffer(zlib.decompress((OUT / name).read_bytes()), kind).reshape(shape)


def save_json(name, value):
    OUT.mkdir(parents=True, exist_ok=True)
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    (OUT / name).write_text(text, encoding="utf8")
    print(name, round(len(text) / 1e6, 2), "MB")

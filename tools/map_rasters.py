import sys
from concurrent.futures import ThreadPoolExecutor
import numpy as np, shapely
from PIL import Image
from rasterio import features
from scipy import ndimage as nd
import geo
from map_common import *

SUB, TILE, PAD = 4, 512, 32
COAST_K, REGION_K, COUNTRY_K = 5.0, 4.0, 10.0


def read_index(name):
    a = np.asarray(Image.open(SRC / name))
    return a[..., 1].astype(np.uint16) * 256 + a[..., 2]


def read_height(name):
    a = np.asarray(Image.open(SRC / name)).astype(np.float32)
    h = a[..., 0] * 256 + a[..., 1] - 12000
    sea = h < 0
    deep = nd.gaussian_filter(np.where(sea, h, 0), 2.5) / np.maximum(nd.gaussian_filter(sea.astype(np.float32), 2.5), 1e-3)
    return np.where(sea, np.minimum(deep, -2), h)


def unsigned(d, k):
    return np.clip(d / (d + k) * 255 + .5, 0, 255).astype(np.uint8)


def signed(d, k):
    return np.clip(127.5 + d / (np.abs(d) + k) * 127.5 + .5, 0, 255).astype(np.uint8)


def edges(a, valid):
    m = np.zeros(a.shape, bool)
    x = (a[:, 1:] != a[:, :-1]) & valid[:, 1:] & valid[:, :-1]
    y = (a[1:] != a[:-1]) & valid[1:] & valid[:-1]
    m[:, 1:] |= x
    m[:, :-1] |= x
    m[1:] |= y
    m[:-1] |= y
    return m


def distance(mask, step):
    if not mask.any():
        return np.full(mask.shape, 1e4, np.float32)
    return nd.distance_transform_edt(~mask).astype(np.float32) * step


class Fields:
    def __init__(self, geoms, lakes, index, rect, name):
        self.h, self.w = index.shape
        self.rect, self.name, self.index = rect, name, index
        self.scale = self.w / (rect[2] - rect[0])
        view = shapely.box(rect[0] - 40, rect[1] - 40, rect[2] + 40, rect[3] + 40)
        count = np.bincount(index.ravel(), minlength=len(geoms) + 1)
        self.shapes = []
        for i, parts in enumerate(geoms):
            for p in parts:
                if p.intersects(view):
                    self.shapes.append((p.buffer(1.2 / self.scale) if count[i + 1] < 12 else p, i + 1, p.area))
        self.shapes.sort(key=lambda t: -t[2])
        self.tree = shapely.STRtree([s[0] for s in self.shapes])
        self.lakes = [l for l in lakes if l.intersects(view)]
        self.lake_tree = shapely.STRtree(self.lakes)
        iso = [r["iso3"] for r in REGIONS]
        ids = {k: n + 1 for n, k in enumerate(sorted(set(iso)))}
        self.country = np.array([0] + [ids[k] for k in iso], np.uint16)

    def coarse(self):
        q = 4
        idx = self.index[::q, ::q]
        wrap = self.name == "world"
        pad = 64 if wrap else 0
        idx = np.pad(idx, ((0, 0), (pad, pad)), mode="wrap" if wrap else "edge")
        land = idx > 0
        step = q / self.scale
        cut = slice(pad, idx.shape[1] - pad) if pad else slice(None)
        coast = distance(~land, step) - distance(land, step)
        country = distance(edges(self.country[idx], land), step)
        return [Image.fromarray(a[:, cut]) for a in (coast, country)]

    def tile(self, ty, tx):
        y1, x1 = min(ty + TILE, self.h), min(tx + TILE, self.w)
        h, w = (y1 - ty + 2 * PAD) * SUB, (x1 - tx + 2 * PAD) * SUB
        k = 1 / (self.scale * SUB)
        ox, oy = self.rect[0] + (tx - PAD) / self.scale, self.rect[1] + (ty - PAD) / self.scale
        area = shapely.box(ox, oy, ox + w * k, oy + h * k)
        place = lambda g: shapely.transform(g, lambda a: (a - [ox, oy]) / k)
        hits = sorted(self.tree.query(area, predicate="intersects"))
        shapes = [(place(self.shapes[i][0]), self.shapes[i][1]) for i in hits]
        ids = features.rasterize(shapes, out_shape=(h, w), dtype="uint16") if shapes else np.zeros((h, w), np.uint16)
        land = ids > 0
        borders = distance(edges(ids, land), k)
        country = distance(edges(self.country[ids], land), k)
        ponds = [(place(self.lakes[i]), 1) for i in self.lake_tree.query(area, predicate="intersects")]
        if ponds:
            land &= features.rasterize(ponds, out_shape=(h, w), dtype="uint8") == 0
        coast = distance(~land, k) - distance(land, k)
        cut = slice(PAD * SUB, -PAD * SUB)
        mean = lambda a: a[cut, cut].reshape(y1 - ty, SUB, x1 - tx, SUB).mean((1, 3))
        return ty, tx, mean(coast), mean(borders), mean(country)

    def run(self):
        coast, country = self.coarse()
        field = np.zeros((self.h, self.w, 2), np.uint8)
        glow = np.zeros((self.h // 2, self.w // 2), np.uint8)
        near = 20 / self.scale
        fade = lambda d: np.clip((d - near * .6) / (near * .4), 0, 1)
        jobs = [(y, x) for y in range(0, self.h, TILE) for x in range(0, self.w, TILE)]
        with ThreadPoolExecutor(4) as pool:
            for ty, tx, c, b, n in pool.map(lambda j: self.tile(*j), jobs):
                h, w = c.shape
                view = (tx * coast.width / self.w, ty * coast.height / self.h, (tx + w) * coast.width / self.w, (ty + h) * coast.height / self.h)
                far, wide = (np.asarray(a.resize((w, h), Image.BICUBIC, box=view)) for a in (coast, country))
                t = fade(np.abs(c))
                field[ty:ty + h, tx:tx + w, 0] = signed(c * (1 - t) + far * t, COAST_K)
                field[ty:ty + h, tx:tx + w, 1] = unsigned(np.minimum(b, 5), REGION_K)
                t = fade(n)
                n = unsigned(n * (1 - t) + wide * t, COUNTRY_K)[:h // 2 * 2, :w // 2 * 2]
                glow[ty // 2:ty // 2 + h // 2, tx // 2:tx // 2 + w // 2] = n.reshape(h // 2, 2, w // 2, 2).mean((1, 3))
        save_bin(f"field_{self.name}.bin", field)
        save_bin(f"glow_{self.name}.bin", halve(glow))


def shade(photo, rect, size, full, corner):
    w, h = size
    xs = rect[0] + (np.arange(w) + .5) / w * (rect[2] - rect[0])
    ys = rect[1] + (np.arange(h) + .5) / h * (rect[3] - rect[1])
    lon, _ = lonlat(xs, np.zeros(w))
    _, lat = lonlat(np.zeros(h), ys)
    ph = photo.shape[0]
    cols = np.mod((lon + 180) / 360 * full[0] - .5, full[0]) - corner[0]
    rows = np.clip((90 - lat) / 180 * full[1] - .5 - corner[1], 0, ph - 1)
    gy, gx = np.meshgrid(rows, cols, indexing="ij")
    return np.dstack([nd.map_coordinates(photo[..., c], [gy, gx], order=1, mode="grid-wrap") for c in range(3)])


def biome():
    photo = RAW / "biome/world.200407.3x21600x10800.jpg"
    trails = [shapely.LineString(p).buffer(.17) for n in ("ne_10m_rivers_europe", "ne_10m_rivers_lake_centerlines") for _, r, _ in shapefile(n) for q in r for p in (np.asarray(l.coords) for g in project(shapely.LineString(q)) for l in shapely.get_parts(g) if l.geom_type == "LineString")]
    trails += [shapely.LineString(np.reshape(l["pts"], (-1, 2))).buffer(.12) for l in MAP["roads"] if l["c"] == 1]
    glaciers = [p for k, r, _ in shapefile("ne_10m_glaciated_areas") for p in project(shapely.make_valid(polygon(r)))]
    towns = [p for k, r, _ in shapefile("ne_10m_urban_areas") for p in project(shapely.make_valid(polygon(r)))]
    for name, rect, size, reduce in (("world", [0, 0, WORLD_W, WORLD_H], (4096, 2035), 2), ("europe", RECT, (4096, 3144), 1)):
        full, corner = (21600 // reduce, 10800 // reduce), (0, 0)
        img = Image.open(photo)
        if reduce > 1:
            img.draft("RGB", full)
            src = img.resize(full, Image.BOX)
        else:
            corner = (int((MAP["europe"]["lon0"] + 180) * 60) - 8, int((90 - MAP["europe"]["lat1"]) * 60) - 8)
            src = img.crop((*corner, int((MAP["europe"]["lon1"] + 180) * 60) + 8, int((90 - MAP["europe"]["lat0"]) * 60) + 8))
        del img
        rgb = shade(np.asarray(src).astype(np.float32) / 255, rect, size, full, corner)
        rgb = nd.gaussian_filter(rgb, (.6, .6, 0))
        r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
        lum = .3 * r + .59 * g + .11 * b
        arid = np.clip((r - g + .02) / .13, 0, 1) * np.clip((lum - .12) / .3, 0, 1)
        forest = np.clip((.27 - lum) / .15, 0, 1) * np.clip((g - r + .035) / .06, 0, 1) * np.clip((g - b + .02) / .06, 0, 1)
        sx, sy = size[0] / (rect[2] - rect[0]), size[1] / (rect[3] - rect[1])
        put = lambda shapes: features.rasterize([(shapely.transform(s, lambda a: (a - [rect[0], rect[1]]) * [sx, sy]), 255) for s in shapes], out_shape=(size[1], size[0]), dtype="uint8").astype(np.float32) / 255
        ice = nd.gaussian_filter(put(glaciers), 1.2)
        ice = np.maximum(ice, np.clip((lum - .62) / .2, 0, 1) * np.clip((b - r + .12) / .1, 0, 1))
        town = nd.gaussian_filter(put(towns), .8)
        forest *= np.clip(1 - town * 1.6, 0, 1) * (1 - .92 * put(trails))
        save_bin(f"biome_{name}.bin", (np.dstack([arid, forest, ice, town]) * 255 + .5).astype(np.uint8))


def runs(index, name):
    starts, ids, rows = [], [], [0]
    for row in index:
        cut = np.flatnonzero(np.diff(row)) + 1
        starts.append(np.r_[0, cut])
        ids.append(row[np.r_[0, cut]])
        rows.append(rows[-1] + len(cut) + 1)
    s, i = np.concatenate(starts).astype(np.int32), np.concatenate(ids).astype(np.int32)
    save_bin(f"pick_{name}.bin", np.concatenate([np.array(rows, np.int32), s, i]))


def halve(a):
    a = np.pad(a, ((0, a.shape[0] % 2), (0, 0)), "edge").astype(np.uint16)
    return ((a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2] + 2) >> 2).astype(np.uint8)


def reach(world):
    land = np.pad(world[::4, ::4] > 0, ((0, 0), (128, 128)), mode="wrap")
    save_bin("reach.bin", np.clip(distance(land, 4)[:, 128:-128], 0, 255).astype(np.uint8))


def main(parts):
    world, europe = read_index("regions.png"), read_index("regions_europe.png")
    whole = [0, 0, WORLD_W, WORLD_H]
    if "index" in parts:
        save_bin("index_world.bin", np.dstack([world & 255, world >> 8]).astype(np.uint8))
        save_bin("index_europe.bin", np.dstack([europe & 255, europe >> 8]).astype(np.uint8))
        reach(world)
        runs(world, "world")
        runs(europe, "europe")
    if "height" in parts:
        for n, f in (("world", "height.png"), ("europe", "height_europe.png")):
            save_bin(f"height_{n}.bin", (read_height(f) / 1000).astype(np.float16))
    if "biome" in parts:
        biome()
    if "fields" in parts:
        _, geoms, _ = geo.load()
        parts_of = [[p for p in project(shapely.segmentize(g, .5))] for g in geoms]
        water = [p for k, r, a in shapefile("ne_10m_lakes") if float(a.get("scalerank") or 9) <= 9 for p in project(shapely.make_valid(polygon(r)))]
        Fields(parts_of, water, world, whole, "world").run()
        Fields(parts_of, water, europe, RECT, "europe").run()


if __name__ == "__main__":
    main(sys.argv[1:] or ["index", "height", "biome", "fields"])

import json, pathlib
import numpy as np
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
ROOT = pathlib.Path(__file__).resolve().parents[3]
REGIONS = json.load(open(ROOT / "data/world/regions.json"))
COUNTRIES = {c["iso3"]: c["ind"] for c in json.load(open(ROOT / "data/world/countries.json"))}
CLIMATE = json.load(open(ROOT / "data/climate/regions.json"))
MAP = json.load(open(ROOT / "client/map/map.json"))
N = len(REGIONS)
W = MAP["world"]


def index(path):
    a = np.asarray(Image.open(path)).astype(np.int64)
    return (a[..., 0] << 16 | a[..., 1] << 8 | a[..., 2]) - 1


def lattice(a, h, w):
    y = np.minimum(np.arange(h) * a.shape[0] // h, a.shape[0] - 1)
    x = np.minimum(np.arange(w) * a.shape[1] // w, a.shape[1] - 1)
    return a[y][:, x]


reg = index(ROOT / "client/map/regions.png")
H, L = reg.shape
rows = W["y1"] - (np.arange(H) + .5) / H * (W["y1"] - W["y0"])
lat = 2.5 * (np.arctan(np.exp(.8 * rows)) - np.pi / 4)
kmx = (W["x1"] - W["x0"]) / L * 6371 * np.cos(lat)
kmy = np.abs(np.gradient(lat)) * 6371

raw = np.asarray(Image.open(ROOT / "client/map/height.png")).astype(np.int32)
high = lattice(raw[..., 0] * 256 + raw[..., 1] - MAP["relief"]["offset"], H, L).astype(np.float64)
river = lattice(np.asarray(Image.open(ROOT / "client/map/water.png"))[..., 0], H, L)
photo = lattice(np.asarray(Image.open(ROOT / "data/raw/biome/world.200407.3x21600x10800.jpg").resize((8192, 4096), Image.BILINEAR)), 4096, 8192).astype(np.float64)
cols = np.degrees((np.arange(L) + .5) / L * (W["x1"] - W["x0"]) + W["x0"])
px = (((cols + 180) % 360) / 360 * 8192).astype(int) % 8192
py = np.clip((90 - np.degrees(lat)) / 180 * 4096, 0, 4095).astype(int)
photo = photo[py][:, px]
green = photo[..., 1] - photo.mean(-1)
dark = 255 - photo.mean(-1)
wood = green * 3 + dark * .6

land = reg >= 0
gy, gx = np.gradient(high)
slope = np.hypot(gx / kmx[:, None], gy / kmy[:, None])
area = (kmx * kmy)[:, None] * np.ones((1, L))
count = np.bincount(reg[land], area[land], N)
mean = lambda f: np.bincount(reg[land], (f * area)[land], N) / np.maximum(count, 1e-9)
rough = mean(np.minimum(slope, 200.0))
level = mean(wood)
rivers = mean((river > 60).astype(float))

forest = np.zeros(N)
by = {}
for i, r in enumerate(REGIONS): by.setdefault(r["iso3"], []).append(i)
spread = level[count > 0].std()
for iso, v in by.items():
    v = np.array(v)
    share = min(max(COUNTRIES[iso]["forest"], .002), .97)
    size = np.array([REGIONS[i]["area_km2"] for i in v])
    lo, hi = -12.0, 12.0
    for _ in range(50):
        mid = (lo + hi) / 2
        f = 1 / (1 + np.exp(-(mid + 2.2 * (level[v] - level[v].mean()) / spread)))
        if (f * size).sum() / size.sum() > share: hi = mid
        else: lo = mid
    forest[v] = f

span, water, climb = {}, {}, {}


def border(a, b, km, wet, steep):
    m = (a >= 0) & (b >= 0) & (a != b)
    lo, hi = np.minimum(a[m], b[m]), np.maximum(a[m], b[m])
    key = lo * N + hi
    for store, value in ((span, km[m]), (water, km[m] * wet[m]), (climb, km[m] * steep[m])):
        u, inv = np.unique(key, return_inverse=True)
        for k, x in zip(u, np.bincount(inv, value)): store[k] = store.get(k, 0) + x


near = river > 40
for s in (1, 2, 3, 4): near = near | np.roll(river > 40, s, 0) | np.roll(river > 40, -s, 0) | np.roll(river > 40, s, 1) | np.roll(river > 40, -s, 1)
near = near.astype(float)
border(reg[:, :-1], reg[:, 1:], (kmy[:, None] * np.ones((1, L - 1))) * .7, near[:, 1:], slope[:, 1:])
border(reg[:-1], reg[1:], (kmx[1:, None] * np.ones((1, L))) * .7, near[1:], slope[1:])

out = []
for i, r in enumerate(REGIONS):
    d = r["population"] / max(r["area_km2"], 1)
    rg = rough[i] if count[i] > 0 else CLIMATE[i]["elev"] / 60
    town = min(1.0, (d / 2600) ** .55 * (.35 + .65 * r["urban"]))
    out.append({"id": r["id"], "hills": round(float(1 - np.exp(-rg / 14)), 3), "forest": round(float(forest[i]), 3), "town": round(float(town), 3), "river": round(float(min(1.0, .5 * CLIMATE[i]["river"] + 6 * rivers[i])), 3), "low": CLIMATE[i]["low"]})
edges = [[REGIONS[k // N]["id"], REGIONS[k % N]["id"], round(float(v)), round(float(water[k] / v), 2), round(float(1 - np.exp(-climb[k] / v / 14)), 2)] for k, v in sorted(span.items()) if v >= 4]
json.dump({"regions": out, "borders": edges}, open(ROOT / "data/military/terrain.json", "w"), ensure_ascii=False, separators=(",", ":"))
print(len(out), len(edges))

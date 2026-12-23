import csv, datetime, io, json, math, pathlib, zipfile
import numpy as np, rasterio
from numcodecs import get_codec
from PIL import Image
from scipy.spatial import cKDTree
from scipy.stats import norm, rankdata

Image.MAX_IMAGE_PIXELS = None
ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW, OUT = ROOT / "data/raw/climate", ROOT / "data/climate"
REGIONS = json.load(open(ROOT / "data/world/regions.json"))
N = len(REGIONS)
MAP = json.load(open(ROOT / "client/map/map.json"))["world"]
MODES, NORM, YEARS = 48, (1991, 2020), (1981, 2025)
BASINS = [("indyjski północny", (5, 27), (45, 100), 15, 5, 1.7, [0, 0, 0, .06, .24, .12, 0, 0, .02, .16, .28, .12]),
          ("indyjski południowy", (-30, -8), (30, 75), 18, 5, 1.6, [.27, .25, .2, .08, 0, 0, 0, 0, 0, 0, .04, .16]),
          ("australijski", (-30, -8), (105, 180), 18, 5, 2.6, [.26, .27, .24, .08, 0, 0, 0, 0, 0, 0, .02, .13])]


def unit(lat, lon):
    a, b = np.radians(lat), np.radians(lon)
    return np.stack([np.cos(a) * np.cos(b), np.cos(a) * np.sin(b), np.sin(a)], -1)


def pixels():
    a = np.asarray(Image.open(ROOT / "client/map/regions.png")).astype(np.int64)[2::4, 2::4]
    idx = (a[..., 0] << 16 | a[..., 1] << 8 | a[..., 2]) - 1
    y, x = np.nonzero(idx >= 0)
    lon = np.degrees((x * 4 + 2.5) / MAP["width"] * (MAP["x1"] - MAP["x0"]) + MAP["x0"])
    my = MAP["y1"] - (y * 4 + 2.5) / MAP["height"] * (MAP["y1"] - MAP["y0"])
    lat = np.degrees(2.5 * (np.arctan(np.exp(.8 * my)) - np.pi / 4))
    lon = np.where(lon > 180, lon - 360, lon)
    reg = idx[y, x]
    seen = set(reg.tolist())
    lost = [i for i in range(N) if i not in seen]
    reg = np.concatenate([reg, lost]).astype(int)
    lat = np.concatenate([lat, [REGIONS[i]["lat"] for i in lost]])
    lon = np.concatenate([lon, [REGIONS[i]["lon"] for i in lost]])
    return reg, lat, lon, np.cos(np.radians(lat)) ** 2


REG, LAT, LON, AREA = pixels()
FULL = np.bincount(REG, AREA, N)


class Grid:
    def __init__(self, name):
        self.root = RAW / name
        self.meta = json.loads((self.root / "zmetadata.json").read_text())["metadata"]
        self.lat, self.lon, days = (self.decode(k, (self.root / f"{k}.0").read_bytes()) for k in ("lat", "lon", "time"))
        start = datetime.date.fromisoformat(self.meta["time/.zattrs"]["units"].split()[2])
        self.dates = [start + datetime.timedelta(days=int(d)) for d in days]
        self.cache = {}

    def decode(self, field, body):
        z = self.meta[field + "/.zarray"]
        a = np.frombuffer(get_codec(z["compressor"]).decode(body), z["filters"][-1]["astype"] if z["filters"] else z["dtype"])
        for f in reversed(z["filters"] or []): a = get_codec(f).decode(a)
        return a.reshape(z["chunks"])

    def cell(self, field, y, x):
        _, cy, cx = self.meta[field + "/.zarray"]["chunks"]
        k = (field, y // cy, x // cx)
        if k not in self.cache: self.cache[k] = self.decode(field, (self.root / field / f"{k[1]}.{k[2]}").read_bytes())
        return self.cache[k][:, y % cy, x % cx].astype(float)

    def near(self, lat, lon):
        sy, sx = self.lat[1] - self.lat[0], self.lon[1] - self.lon[0]
        y = np.clip(np.rint((np.asarray(lat) - self.lat[0]) / sy).astype(int), 0, len(self.lat) - 1)
        return y, np.rint((np.asarray(lon) - self.lon[0]) / sx).astype(int) % len(self.lon)

    def series(self, *fields):
        y, x = self.near(LAT, LON)
        keys, back = np.unique(np.stack([REG, y, x]), axis=1, return_inverse=True)
        weight = np.bincount(back.ravel(), AREA)
        out = [np.zeros((len(self.dates), N)) for _ in fields]
        for f, o in zip(fields, out):
            for (r, cy, cx), w in zip(keys.T, weight): o[:, r] += self.cell(f, cy, cx) * (w / FULL[r]) * .5
            for r, d in enumerate(REGIONS):
                cy, cx = self.near(d["city_lat"], d["city_lon"])
                o[:, r] += self.cell(f, int(cy), int(cx)) * .5
        keep = [i for i, d in enumerate(self.dates) if YEARS[0] <= d.year <= YEARS[1]]
        years = [self.dates[i].year for i in keep]
        full = [i for i, y in zip(keep, years) if years.count(y) == 12]
        return [self.dates[i].year for i in full], [o[full].reshape(-1, 12, N) for o in out]


def weather():
    g = Grid("merra2")
    years, (t, p, w) = g.series("T2M", "PRECTOTCORR", "WS50M")
    years = np.array(years[::12])
    base = (years >= NORM[0]) & (years <= NORM[1])
    assert np.isfinite(t).all() and np.isfinite(p).all() and np.isfinite(w).all()
    world = t.mean((1, 2))
    world = np.poly1d(np.polyfit(years, world, 2))(years)
    slope = np.array([[np.polyfit(world, t[:, m, r], 1)[0] for r in range(N)] for m in range(12)])
    warm = np.clip(slope.mean(0), .3, 3)
    clean = t - t[base].mean(0) - slope * (world - world[base].mean())[:, None, None]
    clean -= clean.mean(0)
    zt = clean / np.maximum(clean.std(0, ddof=1), 1e-6)
    p = np.maximum(p, 0)
    zp = norm.ppf((np.apply_along_axis(rankdata, 0, p) - .5) / len(years))
    zp /= zp.std(0)
    x = np.concatenate([zt, zp], 2).reshape(-1, 2 * N)
    u, s, v = np.linalg.svd(x, full_matrices=False)
    pc = u[:, :MODES] * s[:MODES]
    sd = pc.std(0)
    lag = np.clip([np.corrcoef(pc[1:, k], pc[:-1, k])[0, 1] for k in range(MODES)], 0, .97)
    load = v[:MODES] * sd[:, None]
    share = (load ** 2).sum(0)
    rest = x - pc @ v[:MODES]
    rest_lag = [np.median([np.corrcoef(rest[1:, k], rest[:-1, k])[0, 1] for k in range(a, a + N)]) for a in (0, N)]
    e = np.stack([np.corrcoef(rest[:, k], rest[:, k - 1])[0, 1] for k in range(1, N)])
    print("wyjaśniona wariancja T", share[:N].mean().round(3), "P", share[N:].mean().round(3), "lag modów", lag[:8].round(2), "lag reszty", np.round(rest_lag, 3), "sąsiad reszty", e.mean().round(3))
    sun = Grid("srb").series("ALLSKY_SFC_SW_DWN")[1][0] * .0864
    return dict(t=t[base].mean(0).T, ts=clean.std(0, ddof=1).T, p=p[base].mean(0).T, ps=(p.std(0, ddof=1) / np.maximum(p.mean(0), .02)).T, w=w[base].mean(0).T, ws=(w.std(0, ddof=1) / w.mean(0)).T,
                s=np.nanmean(sun, 0).T, ss=(np.nanstd(sun, 0) / np.maximum(np.nanmean(sun, 0), .5)).T), warm, load, lag, rest_lag, (t, p)


def relief():
    with rasterio.open(ROOT / "data/raw/relief/etopo60.tif") as f:
        a = f.read(1)
        row, col = rasterio.transform.rowcol(f.transform, LON, LAT)
    h = a[np.clip(row, 0, a.shape[0] - 1), np.clip(col, 0, a.shape[1] - 1)].astype(float)
    h = np.maximum(h, 0)
    return np.bincount(REG, h * AREA, N) / FULL, np.bincount(REG, (h < 10) * AREA, N) / FULL


def rivers():
    out = np.zeros(N)
    tree = cKDTree(unit(LAT, LON))
    for f in json.load(open(ROOT / "data/raw/ne/ne_50m_rivers_lake_centerlines.geojson"))["features"]:
        g = f["geometry"]
        if not g: continue
        for line in g["coordinates"] if g["type"] == "MultiLineString" else [g["coordinates"]]:
            a = np.array(line)[:, :2]
            for p, q in zip(a, a[1:]):
                km = float(np.linalg.norm(unit(q[1], q[0]) - unit(p[1], p[0])) * 6371)
                d, i = tree.query(unit((p[1] + q[1]) / 2, (p[0] + q[0]) / 2))
                if d * 6371 < 40: out[REG[i]] += km * max(1.2 - .15 * f["properties"]["scalerank"], .2)
    return 1 - np.exp(-out / np.array([.9 * math.sqrt(r["area_km2"]) + 40 for r in REGIONS]))


def quakes():
    pts, tree = unit(LAT, LON), cKDTree(unit(LAT, LON))
    rate, top = np.zeros(N), np.full(N, 6.0)
    first, last = 1965, 2024
    for f in sorted((RAW / "usgs").glob("*.csv")):
        for e in csv.DictReader(io.StringIO(f.read_text())):
            if float(e["depth"] or 33) > 70: continue
            p, m = unit(float(e["latitude"]), float(e["longitude"])), float(e["mag"])
            near = tree.query_ball_point(p, 200 / 6371)
            if not near: continue
            d = np.linalg.norm(pts[near] - p, axis=1) * 6371
            k = np.exp(-(d / 60) ** 2 / 2) * AREA[near]
            if k.sum() <= 0: continue
            hit = math.exp(-(d.min() / 45) ** 2 / 2)
            rate += np.bincount(REG[near], k / k.sum() * hit, N)
            i = REG[near][d.argmin()]
            if d.min() < 80: top[i] = max(top[i], m - d.min() / 160)
    rate = rate * 10 ** -.5 / (last - first + 1)
    calm = np.array([r["area_km2"] for r in REGIONS]) / 1e6 * 4e-3
    return rate + calm, np.clip(top + .3, 6.2, 9.1)


def tracks():
    for name in ("atlantic", "nepac"):
        track, key = [], None
        for line in (RAW / f"hurdat/{name}.txt").read_text().splitlines():
            c = [x.strip() for x in line.split(",")]
            if len(c) < 8:
                if track: yield track
                track, year = [], int(c[0][-4:])
            elif year >= 1980 and int(c[6]) > 0:
                when = datetime.datetime.strptime(c[0] + c[1], "%Y%m%d%H%M")
                track.append((when, float(c[4][:-1]) * (1 if c[4][-1] == "N" else -1), float(c[5][:-1]) * (1 if c[5][-1] == "E" else -1), float(c[6])))
        if track: yield track
    with zipfile.ZipFile(RAW / "jma/bst_all.zip") as z: text = z.read(z.namelist()[0]).decode("ascii", "replace")
    track = []
    for line in text.splitlines():
        if line.startswith("66666"):
            if track: yield track
            track = []
            continue
        c = line.split()
        if len(c) < 7: continue
        year = int(c[0][:2]) + (1900 if int(c[0][:2]) > 50 else 2000)
        wind = float(c[6]) / .88
        if 1980 <= year <= 2025 and wind > 0: track.append((datetime.datetime(year, int(c[0][2:4]), int(c[0][4:6]), int(c[0][6:8])), float(c[3]) / 10, float(c[4]) / 10, wind))
    if track: yield track


def cyclones():
    tree = cKDTree(unit(LAT, LON))
    count, month, winds = np.zeros(N), np.zeros((N, 12)), [[] for _ in range(N)]
    for t in tracks():
        best = {}
        for a, b in zip(t, t[1:]):
            hours = (b[0] - a[0]).total_seconds() / 3600
            if not 0 < hours <= 24 or max(a[3], b[3]) < 60: continue
            dl = (b[2] - a[2] + 180) % 360 - 180
            for k in np.linspace(0, 1, max(int(hours), 1), endpoint=False):
                kt = a[3] + (b[3] - a[3]) * k
                if kt < 64: continue
                for i in set(REG[tree.query_ball_point(unit(a[1] + (b[1] - a[1]) * k, a[2] + dl * k), 65 / 6371)].tolist()):
                    if kt > best.get(i, (0,))[0]: best[i] = (kt, a[0].month - 1)
        for i, (kt, m) in best.items(): count[i] += 1; month[i, m] += 1; winds[i].append(kt)
    years = 2025 - 1980 + 1
    rate, excess, guess = count / years, np.array([np.mean(w) - 64 if w else 0 for w in winds]), np.zeros(N, bool)
    area = np.array([r["area_km2"] for r in REGIONS])
    for name, la, lo, mid, spread, total, season in BASINS:
        k = np.array([math.exp(-((abs(r["lat"]) - mid) / spread) ** 2 / 2) * min(math.sqrt(a) / 300, 1.6) if r["coastal"] and la[0] <= r["lat"] <= la[1] and lo[0] <= r["lon"] <= lo[1] and rate[i] < .02 else 0 for i, (r, a) in enumerate(zip(REGIONS, area))])
        if name.endswith("północny"): k = np.array([v * (.25 if r["lon"] < 74 else 1.5 if r["lon"] > 82 else 1) for v, r in zip(k, REGIONS)])
        if name.startswith("indyjski połud"): k = np.array([v * (2 if r["lon"] > 43 else .6) for v, r in zip(k, REGIONS)])
        for i in np.nonzero(k > .03)[0]: rate[i], excess[i], month[i], guess[i] = k[i] / k.sum() * total, 24, season, True
    smooth = month + .15 * (np.roll(month, 1, 1) + np.roll(month, -1, 1))
    season = smooth / np.maximum(smooth.sum(1, keepdims=True), 1e-9)
    keep = rate > .01
    return np.where(keep, rate, 0), np.where(keep, np.clip(excess, 8, 60), 0), season, guess & keep


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    table, warm, load, lag, rest_lag, (t, p) = weather()
    high, low = relief()
    river = rivers()
    quake, top = quakes()
    storm, excess, season, guess = cyclones()
    r3 = lambda a, n=3: [round(float(v), n) for v in a]
    rows = []
    for i, r in enumerate(REGIONS):
        d = dict(id=r["id"], t=r3(table["t"][i], 1), ts=r3(table["ts"][i], 2), p=r3(table["p"][i], 2), ps=r3(table["ps"][i], 2), w=r3(table["w"][i], 1), ws=r3(table["ws"][i], 2), s=r3(table["s"][i], 1), ss=r3(table["ss"][i], 2),
                 warm=round(float(warm[i]), 2), elev=round(float(high[i])), low=round(float(low[i]), 3), river=round(float(river[i]), 2), quake=float(f"{quake[i]:.3g}"), quake_max=round(float(top[i]), 1))
        if storm[i] > 0: d |= dict(storm=round(float(storm[i]), 3), storm_kt=round(float(excess[i])), storm_season=r3(season[i], 2))
        if guess[i]: d["storm_est"] = True
        rows.append(d)
    (OUT / "regions.json").write_text("[\n" + ",\n".join(json.dumps(d, ensure_ascii=False, separators=(",", ":")) for d in rows) + "\n]\n")
    modes = np.rint(load * 100).astype(int)
    (OUT / "patterns.json").write_text(json.dumps(dict(lag=r3(lag), rest=r3(rest_lag), temp=modes[:, :N].tolist(), rain=modes[:, N:].tolist()), separators=(",", ":")) + "\n")
    print("suma trzęsień M6+ na rok", quake.sum().round(1), "uderzeń huraganów w regiony na rok", storm.sum().round(1), "w tym szacunek", storm[guess].sum().round(1))
    for k in ("POL-MZ", "BGD-DH", "EGY-CA", "BRA-AM", "JPN-KT", "AUS-NS", "USA-FL", "CHL-CE", "RUS-SI", "IND-BR"):
        d = next((d for d in rows if d["id"] == k), None)
        if d: print(k, d["t"], [round(v * 30.4) for v in d["p"]], {q: d.get(q) for q in ("warm", "elev", "low", "river", "quake", "quake_max", "storm", "storm_kt")})
    for f in sorted(OUT.glob("*.json")): print(f.name, f.stat().st_size // 1000, "kB")


main()

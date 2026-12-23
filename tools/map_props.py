import collections, csv, math, zlib
import numpy as np, shapely
from scipy import ndimage as nd
from map_common import *
from map_paths import NODE, densify

HOUSE, BLOCK, OFFICE, TOWER, CHURCH, LANDMARK, FACTORY, COAL, GAS, NUCLEAR, HYDRO, WIND, SOLAR, OIL, CRANE, QUAY, HANGAR, RADAR = range(18)
CELL = 32
PLANTS = {"coal": COAL, "gas": GAS, "oil": OIL, "nuclear": NUCLEAR, "hydro": HYDRO, "wind": WIND, "solar": SOLAR}
FUEL = {"Coal": "coal", "Petcoke": "coal", "Gas": "gas", "Oil": "oil", "Nuclear": "nuclear", "Hydro": "hydro", "Wind": "wind", "Solar": "solar"}
RNG = np.random.default_rng(2027)


def load(name, shape, dtype=np.uint8):
    return np.frombuffer(zlib.decompress((OUT / name).read_bytes()), dtype).reshape(shape)


class Ground:
    def __init__(self):
        self.world, self.europe = load("field_world.bin", (4070, 8192, 2)), load("field_europe.bin", (6288, 8192, 2))
        self.height = load("height_world.bin", (3052, 6144), np.float16).astype(np.float32)
        self.biome = load("biome_world.bin", (2035, 4096, 4))
        self.iw, self.ie = load("index_world.bin", (4070, 8192, 2)), load("index_europe.bin", (6288, 8192, 2))
        lines = []
        for name in ("ne_10m_rivers_europe", "ne_10m_rivers_lake_centerlines"):
            for _, parts, a in shapefile(name):
                if float(a.get("scalerank") or 9) <= 9:
                    lines += [l for p in parts for g in project(shapely.LineString(p)) for l in shapely.get_parts(g) if l.geom_type == "LineString"]
        self.rivers = self.pieces(lines)
        self.roads = self.pieces([shapely.LineString(np.reshape(l["pts"], (-1, 2))) for l in MAP["roads"]])

    def pieces(self, lines):
        a, b = [], []
        for l in lines:
            c = np.asarray(l.coords)
            a.append(c[:-1])
            b.append(c[1:])
        return shapely.STRtree(shapely.linestrings(np.stack([np.vstack(a), np.vstack(b)], 1)))

    def far(self, tree, x, y, d):
        ok = np.ones(len(x), bool)
        hit = tree.query(shapely.points(x, y), predicate="dwithin", distance=d)
        ok[hit[0]] = False
        return ok

    def inside(self, x, y):
        return (x > RECT[0] + 1) & (x < RECT[2] - 1) & (y > RECT[1] + 1) & (y < RECT[3] - 1)

    def pick(self, a, b, x, y):
        k = 8192 / (RECT[2] - RECT[0])
        w = a[np.clip(y.astype(int), 0, 4069), x.astype(int) % 8192]
        ex, ey = np.clip(((x - RECT[0]) * k).astype(int), 0, 8191), np.clip(((y - RECT[1]) * k).astype(int), 0, 6287)
        return np.where(self.inside(x, y)[:, None], b[ey, ex], w)

    def coast(self, x, y):
        v = (self.pick(self.world, self.europe, x, y)[:, 0].astype(float) - 127.5) / 127.5
        return v * 5 / (1.0001 - np.abs(v))

    def region(self, x, y):
        v = self.pick(self.iw, self.ie, x, y).astype(int)
        return v[:, 0] + v[:, 1] * 256 - 1

    def nature(self, x, y):
        return self.biome[np.clip((y / 2).astype(int), 0, 2034), (x / 2).astype(int) % 4096] / 255.


class Props:
    def __init__(self):
        self.rows, self.kinds = [], []

    def add(self, kind, x, y, size, height=None, turn=0., region=0, tone=0., style=0., lift=0.):
        x, y = np.atleast_1d(x).astype(float), np.atleast_1d(y).astype(float)
        n = len(x)
        f = lambda v: np.broadcast_to(np.asarray(v, float), n)
        s, h, a = f(size), f(size if height is None else height), f(turn)
        c, d = np.cos(a), np.sin(a)
        z = np.zeros(n)
        self.rows.append(np.stack([c * s, z, d * s, x, z, h, z, f(lift), -d * s, z, c * s, y, f(region), f(tone), f(style), RNG.uniform(size=n)], 1))
        self.kinds.append(np.full(n, kind))

    def save(self):
        r, k = np.vstack(self.rows), np.concatenate(self.kinds)
        cx, cy = (r[:, 3] // CELL).astype(int) % (WORLD_W // CELL), (r[:, 11] // CELL).astype(int)
        order = np.lexsort((k, cx, cy))
        r, k, cx, cy = r[order], k[order], cx[order], cy[order]
        key = cy.astype(np.int64) * 100000 + cx * 100 + k
        cut = np.r_[0, np.flatnonzero(np.diff(key)) + 1, len(key)]
        save_bin("props.bin", r.astype(np.float32))
        save_json("props.json", {"cell": CELL, "runs": [[int(cx[a]), int(cy[a]), int(k[a]), int(a), int(b - a)] for a, b in zip(cut, cut[1:])]})
        print(len(r), "obiektów", collections.Counter(k.tolist()))


def style_of(iso, lat):
    c = next(c for c in COUNTRIES if c["iso3"] == iso)
    north = {"SWE", "NOR", "FIN", "DNK", "ISL", "EST", "LVA", "LTU", "GBR", "IRL", "NLD", "BEL"}
    if iso in north:
        return 1
    if c["continent"] in ("Europe", "Europa"):
        return 0
    return 2 if abs(lat) < 36 and c["continent"] not in ("South America", "Ameryka Południowa") else 3


def city(out, ground, x, y, pop, region, style, capital, rich):
    radius = .3 * (pop / 1e5) ** .37
    step = min(.105, .066 + .012 * radius)
    n = int(radius * 1.35 / step) + 1
    gx, gy = np.meshgrid(np.arange(-n, n + 1), np.arange(-n, n + 1))
    gx, gy = gx.ravel(), gy.ravel()
    street = (gx % 4 != 0) & (gy % 5 != 0)
    turn = RNG.uniform(0, np.pi)
    c, d = math.cos(turn), math.sin(turn)
    wob = 1 + .3 * np.sin(np.arctan2(gy, gx) * 3 + RNG.uniform(0, 6)) * RNG.uniform(.3, 1)
    dist = np.hypot(gx, gy) * step / radius / wob
    keep = street & (dist < 1.25) & (RNG.uniform(size=len(gx)) < np.clip(1.35 - dist * .95, 0, 1) ** 1.2)
    if capital:
        keep &= np.hypot(gx, gy) * step > .17
    gx, gy, dist = gx[keep], gy[keep], dist[keep]
    px = x + (gx * c - gy * d) * step + RNG.normal(0, step * .07, len(gx))
    py = y + (gx * d + gy * c) * step + RNG.normal(0, step * .07, len(gx))
    ok = (ground.coast(px, py) > .05) & ground.far(ground.rivers, px, py, .1) & ground.far(ground.roads, px, py, .042)
    px, py, dist = px[ok], py[ok], dist[ok]
    if capital:
        q = np.array([[0, 0], [.1, 0], [-.1, .05], [0, .12], [.15, .1], [-.18, 0], [0, -.2], [.25, 0], [-.3, .2]])
        good = ground.coast(x + q[:, 0], y + q[:, 1]) > .1
        j = int(np.argmax(good))
        out.add(LANDMARK, x + q[j, 0], y + q[j, 1], .16, .16, turn, region, 0, style)
    if not len(px):
        return radius
    u = RNG.uniform(size=len(px))
    big = np.clip(math.log10(max(pop, 1e4)) - 5, 0, 2.3)
    core = np.clip(1 - dist * 1.5, 0, 1)
    tower = u < core ** 1.4 * .16 * big * (.35 + rich)
    office = ~tower & (u < core * .33 * big)
    block = ~tower & ~office & (u < .22 + .3 * big * (1 - dist * .55))
    house = ~(tower | office | block)
    face = turn + RNG.integers(0, 4, len(px)) * np.pi / 2
    tone = RNG.uniform(size=len(px))
    for kind, m, w, lo, hi in ((TOWER, tower, .056, .15 + .05 * big, .2 + .13 * big), (OFFICE, office, .06, .07, .1 + .035 * big), (BLOCK, block, .056, .038, .062), (HOUSE, house, .046, .034, .046)):
        if m.any():
            out.add(kind, px[m], py[m], w * step / .07 * RNG.uniform(.88, 1.08, m.sum()), RNG.uniform(lo, hi, m.sum()), face[m], region, tone[m], style)
    for _ in range(1 + int(big)):
        i = RNG.integers(len(px))
        if style in (0, 1, 3) and pop > 4e4:
            out.add(CHURCH, px[i], py[i], .06, .075, turn, region, RNG.uniform(), style)
    return radius


def ring(ground, taken, x, y, lo, hi, gap, region=None, water=.12, tries=260):
    a, r = RNG.uniform(0, 2 * np.pi, tries), np.sort(RNG.uniform(lo, hi, tries))
    px, py = x + np.cos(a) * r, y + np.sin(a) * r
    ok = (ground.coast(px, py) > water) & ground.far(ground.rivers, px, py, .14) & ground.far(ground.roads, px, py, .09)
    if region is not None:
        ok &= ground.region(px, py) == region
    for i in np.flatnonzero(ok):
        near = taken.get((int(px[i] // 8), int(py[i] // 8)), [])
        if all(math.hypot(px[i] - q[0], py[i] - q[1]) > gap + q[2] for q in near):
            mark(taken, px[i], py[i], gap)
            return float(px[i]), float(py[i])
    return None


def mark(taken, x, y, r):
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            taken.setdefault((int(x // 8) + dx, int(y // 8) + dy), []).append((x, y, r))


def plants(out, ground, taken, town):
    best = collections.defaultdict(list)
    with open(RAW / "energy/power_plants.csv", encoding="utf8") as f:
        rows = [(FUEL[r["primary_fuel"]], float(r["longitude"]), float(r["latitude"]), float(r["capacity_mw"])) for r in csv.DictReader(f) if r["primary_fuel"] in FUEL and float(r["latitude"]) > -56.5]
    x, y = world_xy(np.array([r[1] for r in rows]), np.array([r[2] for r in rows]))
    owner = ground.region(x, y)
    for (fuel, _, _, mw), px, py, o in zip(rows, x, y, owner):
        if o >= 0:
            best[(int(o), fuel)].append((mw, float(px), float(py)))
    table = []
    for i, r in enumerate(REGIONS):
        for fuel, kind in PLANTS.items():
            mw = r["plants_mw"].get(fuel, 0)
            if mw < (150 if fuel != "nuclear" else 50):
                continue
            count = min(4, 1 + int(mw / {"nuclear": 4000, "coal": 5000, "gas": 6000, "oil": 5000, "hydro": 5000, "wind": 2500, "solar": 3000}[fuel]))
            spots = sorted(best[(i, fuel)], reverse=True)[:count]
            for j in range(count):
                at = spots[j][1:] if j < len(spots) else town[i]
                spread = 1.2 if j < len(spots) else 6 + 4 * j
                got = ring(ground, taken, *at, .0, spread, .32, i) or ring(ground, taken, *town[i], .5, 14, .3, i)
                if not got:
                    continue
                gx, gy = got
                turn = RNG.uniform(0, 6.28)
                table.append([i, kind, round(gx, 3), round(gy, 3), round(mw / count)])
                if fuel == "wind":
                    k = min(9, 3 + int(mw / count / 400))
                    q = np.array([(a - 1, b - 1) for a in range(3) for b in range(3)], float)[:k] * .2
                    out.add(kind, gx + q[:, 0] + RNG.normal(0, .02, k), gy + q[:, 1] + RNG.normal(0, .02, k), .2, .2, .6, i, RNG.uniform(size=k), 0)
                elif fuel == "solar":
                    q = np.array([(a - 1, b - .5) for a in range(3) for b in range(2)], float) * [.17, .15]
                    out.add(kind, gx + q[:, 0], gy + q[:, 1], .15, .15, 0, i, 0, 0)
                elif fuel == "hydro":
                    out.add(kind, gx, gy, .3, .3, turn, i, 0, 0)
                else:
                    out.add(kind, gx, gy, .3, .3, turn, i, 0, 0)
    return table


def main():
    ground, out, taken = Ground(), Props(), {}
    print("teren", flush=True)
    town = [tuple(float(v) for v in world_xy(r["city_lon"], r["city_lat"])) for r in REGIONS]
    rich = {c["iso3"]: min(1., c["ind"]["gdp_pc_ppp"] / 45000) for c in COUNTRIES}
    where, cities = {c["iso3"]: c for c in COUNTRIES}, []
    for c in sorted(MAP["cities"], key=lambda c: -c["pop"]):
        i = NODE[c["region"]]
        iso, (_, lat) = REGIONS[i]["iso3"], lonlat(c["x"], c["y"])
        near = [q for q in taken.get((int(c["x"] // 8), int(c["y"] // 8)), []) if math.hypot(q[0] - c["x"], q[1] - c["y"]) < q[2] * .8]
        if near and not c.get("capital"):
            r = .05
        else:
            r = city(out, ground, c["x"], c["y"], max(c["pop"], 2e4), i, style_of(iso, float(lat)), bool(c.get("capital")), rich[iso])
        mark(taken, c["x"], c["y"], r)
        cities.append([i, c["name_pl"], c["name_en"], c["pop"], round(c["x"], 2), round(c["y"], 2), int(bool(c.get("capital"))), round(r, 2)])
    print("miasta", flush=True)
    names = {(c["name_en"], NODE[c["region"]]) for c in MAP["cities"]}
    small = json.load(open(RAW / "ne/ne_10m_populated_places_simple.geojson"))["features"]
    px, py = world_xy(*np.array([f["geometry"]["coordinates"][:2] for f in small]).T)
    ids = ground.region(px, py.clip(0, WORLD_H - 1))
    for f, x, y, i in zip(small, px, py, ids):
        if i < 0 or any(math.hypot(q[0] - x, q[1] - y) < q[2] + .5 for q in taken.get((int(x // 8), int(y // 8)), [])):
            continue
        r = city(out, ground, float(x), float(y), max(2e4, min(2e5, f["properties"]["pop_max"])), int(i), style_of(REGIONS[i]["iso3"], float(f["geometry"]["coordinates"][1])), False, 0)
        mark(taken, float(x), float(y), r)
    w, h = RECT[2] - RECT[0], RECT[3] - RECT[1]
    x, y = RECT[0] + 2 + RNG.uniform(size=60000) * (w - 4), RECT[1] + 2 + RNG.uniform(size=60000) * (h - 4)
    nat, ids = ground.nature(x, y), ground.region(x, y)
    keep = (ids >= 0) & (nat[:, 1] < .45) & (nat[:, 2] < .1) & (nat[:, 0] < .75) & (ground.coast(x, y) > .2)
    hamlets = 0
    for a, b, i in zip(x[keep], y[keep], ids[keep]):
        if hamlets > 9000 or any(math.hypot(q[0] - a, q[1] - b) < q[2] + 1.1 for q in taken.get((int(a // 8), int(b // 8)), [])):
            continue
        k = RNG.integers(4, 8)
        t = RNG.uniform(0, np.pi)
        s = (np.arange(k) - k / 2) * .062
        o = np.where(np.arange(k) % 2, .034, -.034)
        qx, qy = a + s * math.cos(t) - o * math.sin(t), b + s * math.sin(t) + o * math.cos(t)
        ok = ground.far(ground.rivers, qx, qy, .08)
        if ok.any():
            out.add(HOUSE, qx[ok], qy[ok], .042, .036, t + np.pi / 2, i, RNG.uniform(size=ok.sum()), style_of(REGIONS[i]["iso3"], float(lonlat(a, b)[1])))
            mark(taken, a, b, .15)
            hamlets += 1
    print("wsie", hamlets, flush=True)
    table = plants(out, ground, taken, town)
    size = {c[0]: 0 for c in cities}
    for c in cities:
        size[c[0]] = max(size[c[0]], c[7])
    for i, r in enumerate(REGIONS):
        c = where[r["iso3"]]
        industry = c["ind"]["va_ind"] * c["ind"]["gdp_musd"] * r["gdp_share"]
        for _ in range(int(np.clip(1 + math.log10(max(industry, 1)) * 1.6 - 5, 0, 5))):
            got = ring(ground, taken, *town[i], size.get(i, .3) * .95, size.get(i, .3) + 1.6, .16, i)
            if got:
                out.add(FACTORY, *got, .2, .2, RNG.integers(0, 4) * np.pi / 2 + .2, i, RNG.uniform(), 0)
                table.append([i, FACTORY, round(got[0], 3), round(got[1], 3), 0])
        force = c["ind"]["mil_personnel"] * r["area_km2"] ** .3
        if r["id"].endswith("-00") and c["ind"]["mil_personnel"] < 4000:
            continue
        for _ in range(1 + int(c["ind"]["mil_personnel"] > 4e5)):
            got = ring(ground, taken, *town[i], 1.6 + size.get(i, .3), 9, .42, i) if force > 0 else None
            if got:
                t = RNG.uniform(0, np.pi)
                q = np.array([(-.13, -.07), (0, -.07), (.13, -.07)])
                out.add(HANGAR, got[0] + q[:, 0] * math.cos(t) - q[:, 1] * math.sin(t), got[1] + q[:, 0] * math.sin(t) + q[:, 1] * math.cos(t), .11, .11, -t, i, 0, 0)
                out.add(RADAR, got[0] - .13 * math.sin(t), got[1] + .13 * math.cos(t), .12, .12, -t, i, 0, 0)
                table.append([i, HANGAR, round(got[0], 3), round(got[1], 3), 0])
    net = json.load(open(OUT / "net.json"))
    for k, (x, y, a) in net["ports"].items():
        i = int(k)
        t = -a + np.pi / 2
        n = 1 + int(REGIONS[i]["population"] > 2e6)
        dx, dy = math.cos(a), math.sin(a)
        off = (np.arange(n) - (n - 1) / 2) * .22
        out.add(QUAY, x - dy * off, y + dx * off, .2, .2, t, i, RNG.uniform(size=n), 0)
        out.add(CRANE, x - dy * off + dx * .05, y + dx * off + dy * .05, .13, .13, t, i, RNG.uniform(size=n), 0)
        table.append([i, CRANE, round(x, 3), round(y, 3), 0])
    out.save()
    symbols(ground)
    owner = collections.defaultdict(list)
    regions = [[r["id"], r["iso3"], r["name_pl"], r["name_en"], r["city_pl"], r["city_en"], *(round(v, 2) for v in town[i]), int(r["population"]), round(r["area_km2"]), r.get("occupied_by") or ""] for i, r in enumerate(REGIONS)]
    save_json("atlas.json", {"size": [WORLD_W, WORLD_H], "europe": RECT, "regions": regions, "countries": [[c["iso3"], c["name_pl"], c["name_en"], c["color"], NODE.get(c["capital_region"], 0)] for c in COUNTRIES],
        "region_labels": [[l["x"], l["y"], l["r"]] for l in MAP["region_labels"]], "country_labels": [[l["x"], l["y"], l["r"], l["w"]] for l in MAP["country_labels"]], "cities": cities, "sites": table,
        "seas": [[b["name_pl"], b["name_en"], *(round(float(v), 1) for v in world_xy(b["lon"], b["lat"]))] for b in NETWORK["basins"]]})


class Scatter:
    def __init__(self):
        self.rows, self.grid = [], {}

    def free(self, x, y, r):
        k = 40
        for a in range(int((x - r) // k) - 1, int((x + r) // k) + 2):
            for b in range(int((y - r) // k) - 1, int((y + r) // k) + 2):
                for q in self.grid.get((a, b), ()):
                    if math.hypot((x - q[0]) * .8, (y - q[1]) * 1.25) < r + q[2]:
                        return False
        return True

    def take(self, x, y, r):
        self.grid.setdefault((int(x // 40), int(y // 40)), []).append((x, y, r))


def symbols(ground):
    q = 4
    h = nd.zoom(ground.height, (WORLD_H / q / 3052, WORLD_W / q / 6144), order=1)
    land = np.maximum(h, 0)
    rough = nd.uniform_filter(nd.maximum_filter(land, 9) - nd.minimum_filter(land, 9), 5)
    top = nd.gaussian_filter(land, 1.5)
    names = json.load(open(OUT / "names.json"))["countries"]
    sea = [("compass", 36, -330, 0), (32, -47, 33, 1), (33, -30, -28, 1), (34, -140, 38, 1), (35, 78, -28, 1), (32, 172, 22, 1), (34, -118, -30, 1), (33, 155, 38, 1), (36, -37, 47, 1.25), (36, 95, -47, 1.2), (32, 62, 3, .9), (35, -150, -12, 1), (32, -8, 62.5, .55), (33, -5, 73, .8)]
    rows = []
    for item in sea:
        if item[0] == "compass":
            continue
        cell, lon, lat, s = item
        x, y = (float(v) for v in world_xy(lon, lat))
        rows.append([x, y, 330 * s, cell, 2])
    for level, unit, count in ((0, 74., 260000), (1, 25., 700000)):
        grid = Scatter()
        lines = []
        for n in names:
            for x, y, a, t, s, length in n.values():
                if s > unit * .45:
                    m = max(2, int(length / unit * 3))
                    for u in np.linspace(-.5, .5, m):
                        grid.take(x + math.cos(a) * u * length, y + math.sin(a) * u * length, min(s, unit * 2.4) * .3)
        for r in rows:
            grid.take(r[0], r[1], r[2] * .34)
        x, y = RNG.uniform(0, WORLD_W, count), RNG.uniform(10, WORLD_H - 10, count)
        coast = ground.coast(x, y)
        ix, iy = np.minimum((x / q).astype(int), h.shape[1] - 1), np.minimum((y / q).astype(int), h.shape[0] - 1)
        ro, el, nat = rough[iy, ix], top[iy, ix], ground.nature(x, y)
        _, lat = lonlat(x, y)
        peak = (ro > (1.05 if level == 0 else .8)) & (coast > unit * .22)
        order = np.flatnonzero(peak)
        order = order[np.argsort(-(ro + el * .35)[order])]
        for i in order:
            s = unit * float(np.clip(.62 + ro[i] * .16 + el[i] * .05, .6, 1.35))
            if grid.free(x[i], y[i], s * .3):
                grid.take(x[i], y[i], s * .3)
                rows.append([x[i], y[i], s, RNG.integers(0, 8), level])
        rest = np.flatnonzero((coast > unit * .3) & ~peak)
        for i in rest:
            a, f, ice, _ = nat[i]
            if ice > .4:
                continue
            if f > .55 and RNG.uniform() < f:
                kind, s = (24 if abs(lat[i]) < 17 else 16 if lat[i] > 53 or (lat[i] > 46 and RNG.uniform() < .4) else 20) + RNG.integers(0, 4), unit * RNG.uniform(.5, .66)
            elif .32 < ro[i]:
                kind, s = 8 + RNG.integers(0, 4), unit * RNG.uniform(.55, .75)
            elif a > .82:
                kind, s = 12 + RNG.integers(0, 4), unit * RNG.uniform(.7, .95)
            else:
                continue
            gap = s * (.36 if kind >= 16 else .46 if kind < 12 else .85)
            if grid.free(x[i], y[i], gap):
                grid.take(x[i], y[i], gap)
                rows.append([x[i], y[i], s, kind, level])
        for i in np.flatnonzero(coast < -min(unit * .8, 34)):
            s = unit * RNG.uniform(.7, 1.05)
            if grid.free(x[i], y[i], s * 1.05):
                grid.take(x[i], y[i], s * 1.05)
                rows.append([x[i], y[i], s, 28 + RNG.integers(0, 4), level])
    a = np.array(rows, np.float32)
    a = a[np.lexsort((a[:, 1], a[:, 4]))]
    save_bin("symbols.bin", a)
    print("symbole", len(a), np.bincount(a[:, 4].astype(int)), np.bincount(a[:, 3].astype(int)))


if __name__ == "__main__":
    main()

import argparse, collections, csv, json, math, sqlite3, struct, sys, unicodedata
import numpy as np, rasterio, shapely
from rasterio import features
from shapely.geometry import shape
import geo, world_regions as WR
from geo import ROOT, RAW

SRC = RAW / "regions"
BOOK = json.load(open(ROOT / "tools/region_cuts.json"))
FOLD = str.maketrans("łŁøØıđĐß’`'", "lLoOidDs   ")


def plain(s):
    s = unicodedata.normalize("NFKD", (s or "").translate(FOLD))
    return " ".join("".join(c if c.isalnum() else " " for c in s if not unicodedata.combining(c)).lower().split())


def table(name, sql, args=()):
    base = sqlite3.connect(f"file:{SRC / name}?mode=ro", uri=True)
    base.row_factory = sqlite3.Row
    return base.execute(sql, args).fetchall()


def shape_of(blob):
    head = {0: 8, 1: 40, 2: 56, 3: 56, 4: 72}[blob[3] >> 1 & 7]
    return shapely.make_valid(shapely.from_wkb(blob[head:]))


def degrees(x, y):
    r = 6378137.0
    return np.degrees(x / r), np.degrees(2 * np.arctan(np.exp(y / r)) - np.pi / 2)


def people(box):
    xs, ys, radius, count = [], [], [], []
    for r in table("kontur/r6.gpkg", "select geom, population from population"):
        order = "<" if r["geom"][3] & 1 else ">"
        x0, x1, y0, y1 = struct.unpack(order + "4d", r["geom"][8:40])
        xs.append((x0 + x1) / 2)
        ys.append((y0 + y1) / 2)
        radius.append((y1 - y0) / 2)
        count.append(r["population"])
    lon, lat = degrees(np.array(xs), np.array(ys))
    size = np.degrees(np.array(radius) / 6378137.0) * np.cos(np.radians(lat))
    keep = (lon >= box[0] - .1) & (lon <= box[2] + .1) & (lat >= box[1] - .1) & (lat <= box[3] + .1)
    return lon[keep], lat[keep], size[keep], np.array(count)[keep]


def inside(shapes, lon, lat, reach=None):
    tree = shapely.STRtree(shapes)
    points = shapely.points(lon, lat)
    owner = np.full(len(points), -1)
    p, s = tree.query(points, predicate="intersects")
    owner[p] = s
    if reach is not None:
        for k in np.flatnonzero(owner < 0):
            near = tree.query_nearest(points[k], max_distance=reach[k])
            if len(near): owner[k] = near[0]
    return owner


class Units:
    def __init__(self):
        self.rows = json.load(open(RAW / "ne/ne_10m_admin_1_states_provinces.geojson"))["features"]
        self.by = collections.defaultdict(list)
        for n, f in enumerate(self.rows): self.by[f["properties"]["adm0_a3"]].append(n)

    def shape(self, n):
        return shapely.make_valid(shape(self.rows[n]["geometry"]))

    def names(self, n):
        p = self.rows[n]["properties"]
        own = [p["name"], p["name_en"], p["name_alt"], p["gn_name"], p["woe_name"], p["name_local"], p["name_de"]]
        return {plain(x) for s in own if s for x in s.split("|")} - {""}

    def join(self, regions, say):
        used, out = set(), []
        for r in regions:
            mine = []
            for u in r["units"]:
                u = u.strip()
                hit = self.by.get(u[:3], []) if u.endswith(".*") else geo.pick(self.rows, self.by, r["iso3"], u)
                if not hit: say("unit", r["id"], u)
                mine += [n for n in hit if n not in used]
                used.update(hit)
            out.append(mine)
        for n in self.by[regions[0]["iso3"]]:
            if n not in used: say("unit in no region", self.rows[n]["properties"]["iso_3166_2"], self.rows[n]["properties"]["name"])
        return out


def match(units, n, own):
    p = units.rows[n]["properties"]
    told = plain(BOOK["names"].get(p["adm0_a3"], {}).get(p["name"]))
    if told in own: return told
    hit = units.names(n) & set(own)
    if len(hit) > 1: hit = {plain(units.rows[n]["properties"]["name"])} & hit or {min(hit)}
    return hit.pop() if hit else None


def reported(iso, units, ids, also, say):
    rows = [r for r in csv.DictReader(open(SRC / "dose/dose.csv", encoding="utf-8-sig")) if r["GID_0"] == iso and r["grp_pc_lcu"]]
    if not rows:
        say("reported output", iso, "is not in DOSE")
        return {}, None
    book = collections.defaultdict(dict)
    for r in rows: book[int(r["year"])][plain(r["region"])] = (float(r["grp_pc_lcu"]), float(r["pop"] or 0))
    last = max(y for y in book if len(book[y]) > .8 * max(map(len, book.values())))
    own = {k: v for k, (v, _) in book[last].items()}
    for y in sorted((y for y in book if y < last), reverse=True):
        both = [k for k in book[y] if k in book[last]]
        size = {k: book[last][k][1] if all(book[last][j][1] for j in both) else 1 for k in both}
        tie = sum(book[last][k][0] * size[k] for k in both) / sum(book[y][k][0] * size[k] for k in both) if both else 0
        for k in book[y]:
            if tie and k not in own:
                own[k] = book[y][k][0] * tie
                say("reported output of", last, iso, k, "taken from", y)
    out, left = {}, set(own)
    for n in ids:
        k = match(units, n, own)
        if k is None: say("reported output of a unit", iso, units.rows[n]["properties"]["name"])
        else:
            out[n] = own[k]
            left.discard(k)
    left -= {plain(x) for x in also}
    if left: say("reported output without a unit", iso, ", ".join(sorted(left)))
    return out, last


def counted(iso, units, regions, ids, say):
    rows = [r for r in csv.DictReader(open(SRC / "cod/adm1.csv", encoding="utf-8-sig")) if r["ISO3"] == iso and r["Population_group"] == "T_TL" and r["Population"]]
    if not rows:
        say("counted people", iso, "is not in the population tables")
        return {}, None
    own = {plain(r["ADM1_NAME"]): float(r["Population"]) for r in rows}
    out, left = {}, set(own)
    for r, mine in zip(regions, ids):
        found = [match(units, n, own) for n in mine]
        lost = [units.rows[n]["properties"]["name"] for n, k in zip(mine, found) if k is None and units.rows[n]["properties"]["name"] not in r.get("within", [])]
        keys = {k for k in found if k} | {plain(x) for x in r.get("also", [])} & set(own)
        left -= keys
        if lost: say("counted people of a unit", iso, ", ".join(lost), "so", r["id"], "keeps the grid")
        elif keys: out[r["id"]] = sum(own[k] for k in keys)
    if left: say("counted people without a unit", iso, ", ".join(sorted(left)))
    return out, int(float(rows[0]["Reference_year"]))


def modelled(iso, lon, lat, reach, say, year="2024"):
    rows = table("kummu/polyg_adm2_gdp_perCapita_1990_2024.gpkg", 'select geom, "' + str(year) + '" as v from polyg_adm2_gdp_perCapita_1990_2024 where iso3 = ? and "' + str(year) + '" is not null', (iso,))
    if not rows:
        say("modelled output", iso)
        return None
    at = inside([shape_of(r["geom"]) for r in rows], lon, lat, reach)
    v = np.array([float(r["v"]) for r in rows])
    return np.where(at >= 0, v[at], np.nan)


def tongues(box, lon, lat):
    rows = [f for f in json.load(open(SRC / "glotto/x/contemporary_languages.geojson"))["features"]]
    shapes = [shape(f["geometry"]) for f in rows]
    frame = shapely.box(*box)
    keep = [k for k, s in enumerate(shapes) if s.intersects(frame)]
    shapes = [shapely.make_valid(shapes[k]) for k in keep]
    rows = [rows[k]["properties"] for k in keep]
    share = np.zeros((len(rows), len(lon)))
    if rows:
        p, s = shapely.STRtree(shapes).query(shapely.points(lon, lat), predicate="intersects")
        share[s, p] = 1
        share /= np.maximum(share.sum(0), 1)
    return [(r["title"], r["family"]) for r in rows], share


def fields(shapes):
    out = []
    with rasterio.open(SRC / "cropland/x/hybrid_umd1.tif") as f:
        for whole in shapes:
            total = 0.0
            for part in (p for p in shapely.get_parts(whole) if p.area > .001):
                w = f.window(*part.bounds).round_offsets().round_lengths()
                share = f.read(1, window=w, boundless=True, fill_value=0).astype(float)
                share[share > 100] = 0
                at = f.window_transform(w)
                if not share.size: continue
                mine = features.rasterize([part], out_shape=share.shape, transform=at, dtype="uint8")
                total += ((share * mine).sum(1) * np.cos(np.radians(at.f + at.e * (np.arange(len(share)) + .5)))).sum()
            out.append(total)
    return np.array(out) / max(sum(out), 1e-9)


def towns(shapes):
    rows = [f["properties"] for f in json.load(open(SRC / "ne/places.geojson"))["features"]]
    at = inside(shapes, [p["longitude"] for p in rows], [p["latitude"] for p in rows], np.full(len(rows), .05))
    out = collections.defaultdict(list)
    for p, k in zip(rows, at):
        if k >= 0: out[k].append(p)
    return {k: sorted(v, key=lambda p: -p["pop_max"]) for k, v in out.items()}


def settle(units, ids):
    flat = [n for m in ids for n in m]
    shapes = [units.shape(n) for n in flat]
    whole = shapely.union_all(shapes)
    lon, lat, reach, count = people(whole.bounds)
    around = [n for n in range(len(units.rows)) if n not in set(flat)]
    around = [s for s in (shape(units.rows[n]["geometry"]) for n in around) if s.intersects(shapely.box(*whole.bounds))]
    at = inside(shapes + [shapely.make_valid(s) for s in around], lon, lat, reach)
    mine = (at >= 0) & (at < len(flat))
    return flat, whole, lon[mine], lat[mine], reach[mine], count[mine], at[mine]


def cut(iso, regions, units, census=True):
    missed = []
    say = lambda *a: missed.append(" ".join(map(str, a)))
    ids = units.join(regions, say)
    flat, whole, lon, lat, reach, count, at = settle(units, ids)
    home = np.array([k for k, m in enumerate(ids) for _ in m])[at]
    book, when = counted(iso, units, regions, ids, say) if census else ({}, None)
    if book:
        grid = np.bincount(home, count, len(regions))
        same = [k for k, r in enumerate(regions) if r["id"] in book]
        tie = grid[same].sum() / sum(book.values())
        for k in same: count[home == k] *= book[regions[k]["id"]] * tie / grid[k]
    report, year = reported(iso, units, flat, [x for r in regions for x in r.get("also", [])], say)
    model = modelled(iso, lon, lat, reach, say)
    rate = np.array([report.get(n, np.nan) for n in flat])[at]
    source = "reported"
    if np.isnan(rate).any() and model is not None:
        both = ~np.isnan(rate) & ~np.isnan(model)
        tie = np.nansum(rate[both] * count[both]) / np.sum(model[both] * count[both]) if both.any() else 1
        source = "part modelled" if both.any() else "modelled"
        rate = np.where(np.isnan(rate), model * tie, rate)
    empty = np.isnan(rate)
    if empty.any():
        say("output of people", iso, round(count[empty].sum() / count.sum(), 5), "given the mean of the state")
        rate = np.where(empty, np.nansum(rate * count) / count[~empty].sum(), rate)
    names, share = tongues(whole.bounds, lon, lat)
    joined = [shapely.union_all([units.shape(n) for n in m]) for m in ids]
    place, arable = towns(joined), fields(joined)
    out = []
    for k, r in enumerate(regions):
        here = home == k
        own = count[here].sum()
        speak = sorted(((float((share[j, here] * count[here]).sum() / own), *names[j]) for j in range(len(names))), reverse=True) if own else []
        none = 1 - sum(s[0] for s in speak)
        if none > .05: say("language of", r["id"], f"{none:.0%} of the people live in no area of the atlas")
        if k not in place: say("town", r["id"])
        top = place[k][0] if k in place else None
        out.append(dict(id=r["id"], people=own / count.sum(), count=when if r["id"] in book else None, output=float((rate[here] * count[here]).sum() / (rate * count).sum()), arable=float(arable[k]), source=source, year=year if source != "modelled" else 2024,
                        languages=[[n, f, round(s, 3)] for s, n, f in speak if s >= .02], town=[top["name"], int(top["pop_max"]), round(top["latitude"], 3), round(top["longitude"], 3)] if top else None))
    return out, count.sum(), missed


def save():
    line = lambda k, v: f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}"
    head = lambda v: "".join(f'{json.dumps(k)}: {json.dumps(x)}, ' for k, x in v.items() if k != "regions")
    states = [f'  {json.dumps(k)}: {{{head(v)}"regions": [\n' + ",\n".join("   " + json.dumps(r, ensure_ascii=False) for r in v["regions"]) + "\n  ]}" for k, v in BOOK["states"].items()]
    names = [line(k, v) for k, v in BOOK["names"].items()]
    (ROOT / "tools/region_cuts.json").write_text('{\n "names": {\n' + ",\n".join(names) + '\n },\n "states": {\n' + ",\n".join(states) + "\n }\n}\n")


def present(iso):
    return [r for r in WR.parse() if r["iso3"] == iso]


def proof(iso, units, census):
    regions = present(iso)
    rows, total, missed = cut(iso, regions, units, census)
    data = {r["id"]: r for r in json.load(open(ROOT / "data/world/regions.json")) if r["iso3"] == iso}
    nation = sum(r["population"] for r in data.values())
    print(f"\n{iso}: {total / 1e6:.1f} million on the grid, {nation / 1e6:.1f} in the game; people counted in {rows[0]['count']}; output {rows[0]['source']}, year {rows[0]['year']}")
    print(f"{'region':9}{'people':>8}{'game':>8}{'ratio':>7}{'output':>8}{'game':>8}{'ratio':>7}{'a head':>8}{'game':>7}  town")
    gap = collections.defaultdict(list)
    for o in rows:
        d = data[o["id"]]
        p, g = d["population"] / nation, d["gdp_share"]
        head, own = o["output"] / o["people"], g / p
        for k, x in (("people", o["people"] / p), ("output", o["output"] / g), ("a head", head / own), ("arable", max(o["arable"], 1e-5) / max(d["arable"], 1e-5))): gap[k].append((abs(math.log(x)), p, o["id"]))
        same = o["town"] and geo.km((o["town"][2], o["town"][3]), (d["city_lat"], d["city_lon"])) < 25
        print(f"{o['id']:9}{o['people']:8.4f}{p:8.4f}{o['people'] / p:7.2f}{o['output']:8.4f}{g:8.4f}{o['output'] / g:7.2f}{head:8.2f}{own:7.2f}  {o['town'][0] if o['town'] else '-'}{'' if same else ' (game: ' + d['city_en'] + ')'}; {', '.join(f'{n} {s:.2f}' for n, _, s in o['languages'][:3])}")
    held = {k for k, d in data.items() if d.get("occupied_by")}
    for k, v in gap.items():
        for part, note in ((v, ""), ([x for x in v if x[2] not in held] if held else [], " outside " + ", ".join(sorted(held)))):
            if part: print(f"  {k}{note}: mean error weighted by people {sum(e * w for e, w, _ in part) / sum(w for _, w, _ in part):.3f} in logs, worst {max(part)[2]} {max(part)[0]:.3f}")
    print("\n".join("  not found: " + m for m in missed))


def trial(iso, units):
    ids = units.by[iso]
    say = lambda *a: print("  not found:", *a)
    flat, _, lon, lat, reach, count, at = settle(units, [ids])
    told, year = reported(iso, units, flat, [], say)
    model = modelled(iso, lon, lat, reach, say, min(year, 2024))
    rows = []
    for k, n in enumerate(flat):
        here = (at == k) & ~np.isnan(model)
        if n in told and here.any(): rows.append((count[here].sum(), told[n], (model[here] * count[here]).sum() / count[here].sum(), units.rows[n]["properties"]["name"]))
    w, a, b = (np.array([r[k] for r in rows], float) for k in range(3))
    w /= w.sum()
    a, b = np.log(a / (a * w).sum()), np.log(b / (b * w).sum())
    print(f"{iso} {year}: {len(rows)} units; modelled against reported output a head, mean gap in logs weighted by people {(abs(a - b) * w).sum():.3f}; every unit at the mean of the state {(abs(a) * w).sum():.3f}; correlation {np.corrcoef(a, b)[0, 1]:.2f}; worst {', '.join(f'{rows[k][3]} {math.exp(b[k] - a[k]):.2f}' for k in np.argsort(-abs(a - b))[:4])}")


def main():
    a = argparse.ArgumentParser()
    a.add_argument("states", nargs="*")
    a.add_argument("--proof", action="store_true")
    a.add_argument("--grid", action="store_true")
    a.add_argument("--write", action="store_true")
    a.add_argument("--trial", action="store_true")
    a = a.parse_args()
    units = Units()
    if a.trial:
        for iso in a.states: trial(iso, units)
        return
    if a.proof:
        for iso in a.states: proof(iso, units, not a.grid)
        return
    for iso in a.states or BOOK["states"]:
        c = BOOK["states"][iso]
        regions = [dict(r, iso3=iso, id=f"{iso}-{r['code']}") for r in c["regions"]]
        rows, _, missed = cut(iso, regions, units)
        home, _, _ = cut(iso, regions, units, False)
        for r, now, then in zip(c["regions"], rows, home):
            r["figures"] = {"people": round(now["people"], 5), "output": round(now["output"], 5), "arable": round(now["arable"], 5), "people_at_home": round(then["people"], 5), "output_at_home": round(then["output"], 5)}
        print(json.dumps(rows, ensure_ascii=False, indent=1))
        print("\n".join("not found: " + m for m in missed), file=sys.stderr)
    if a.write: save()


if __name__ == "__main__": main()

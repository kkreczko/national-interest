"""Wspólna geometria: regiony z admin-1, raster 0,02 stopnia, sąsiedztwo. Wynik trafia do data/raw/cache, żeby kolejne skrypty były szybkie."""
import json, math, pathlib, pickle, sys
import numpy as np, shapely
from shapely.geometry import shape
from shapely.ops import unary_union
ROOT = pathlib.Path(__file__).resolve().parent.parent; RAW = ROOT / "data/raw"; CACHE = RAW / "cache"; CACHE.mkdir(exist_ok=True)
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import world_regions as WR, world_countries as WC
STEP = .02; GW, GH = int(360 / STEP), int(180 / STEP)
# terytoria NE doliczane do państw Simple; Sahara Zachodnia, Somaliland, Bajkonur itd. według faktycznej kontroli
SIMPLE = {"MAR": ["SAH"], "SOM": ["SOL"], "PSE": ["PSX"], "SSD": ["SDS"], "KAZ": ["KAB"], "CUB": ["USG"], "NZL": ["COK", "NIU"], "AUS": ["NFK", "CSI", "ATC", "IOA"]}
def build():
    a1 = json.load(open(RAW / "ne/ne_10m_admin_1_states_provinces.geojson"))["features"]; a0 = {f["properties"]["ADM0_A3"]: f for f in json.load(open(RAW / "ne/ne_10m_admin_0_countries.geojson"))["features"]}
    by = {}
    for n, f in enumerate(a1): by.setdefault(f["properties"]["adm0_a3"], []).append(n)
    G0 = {k: shapely.make_valid(shape(f["geometry"])) for k, f in a0.items()}
    G1 = {}
    def g1(n):
        if n not in G1: G1[n] = shapely.make_valid(shape(a1[n]["geometry"]))
        return G1[n]
    used = set(); regs = WR.parse(); geoms = []
    for r in regs:
        ids = []; whole = []
        for u in r["units"]:
            u = u.strip()
            if u.endswith(".*"):
                (whole.append(u[:3]) if u[:3] in G0 else ids.extend(by.get(u[:3], []))); used.update(by.get(u[:3], [])); continue
            iso = r["iso3"]
            if len(u) > 4 and u[3] == "." : iso, u = u[:3], u[4:]
            cand = by.get(iso, [])
            if u.startswith("r:"): hit = [n for n in cand if a1[n]["properties"]["region"] == u[2:]]
            elif u.startswith("n:"): hit = [n for n in cand if a1[n]["properties"]["name"] == u[2:]]
            else: hit = [n for n in cand if (a1[n]["properties"]["iso_3166_2"] or "").split("-", 1)[-1] == u]
            if not hit: print("BRAK jednostki", r["id"], u)
            ids += [n for n in hit if n not in used]; used.update(hit)
        geoms.append(unary_union([g1(n) for n in ids] + [G0[k] for k in whole]))
    centers = [g.representative_point() for g in geoms]
    # jednostki nieprzypisane: do regionu o najdłuższej wspólnej granicy albo najbliższego
    for iso in WC.FULL:
        for n in by.get(iso, []):
            if n in used or a1[n]["properties"]["name"] == "Bouvet Island": continue
            g = g1(n); k = min((j for j, r in enumerate(regs) if r["iso3"] == iso), key=lambda j: geoms[j].distance(g)); p = a1[n]["properties"]
            print("nieprzypisana", iso, p["iso_3166_2"], p["name"], "->", regs[k]["id"], round(geoms[k].distance(g), 2)); geoms[k] = geoms[k].union(g)
    for iso in sorted(WC.parse()):
        if iso in WC.FULL: continue
        ks = [k for k in [iso] + SIMPLE.get(iso, []) if k in G0]; assert ks, iso
        regs.append(dict(iso3=iso, id=f"{iso}-00", units=[])); geoms.append(unary_union([G0[k] for k in ks]))
    # wielkie jeziora to woda, nie ląd
    lakes = [shapely.make_valid(shape(f["geometry"])) for f in json.load(open(RAW / "ne/ne_50m_lakes.geojson"))["features"]]; big = unary_union([l for l in lakes if l.area > .3]); shapely.prepare(big)
    geoms = [g.difference(big) if big.intersects(g) else g for g in geoms]
    order = sorted(range(len(regs)), key=lambda j: (regs[j]["iso3"], regs[j]["id"])); return [regs[j] for j in order], [geoms[j] for j in order]
def load():
    f = CACHE / "geo.pkl"; src = max((pathlib.Path(__file__).parent / n).stat().st_mtime for n in ("geo.py", "world_regions.py"))
    if f.exists() and f.stat().st_mtime > src: return pickle.load(open(f, "rb"))
    regs, geoms = build(); shapely.prepare(geoms)
    from rasterio import features, transform
    T = transform.from_origin(-180, 90, STEP, STEP); R = np.zeros((GH, GW), np.uint16)
    big = sorted(range(len(geoms)), key=lambda j: -geoms[j].area)
    features.rasterize(((geoms[j], j + 1) for j in big), out=R, transform=T)
    # małe państwa, których raster nie złapał: wpisz środek
    have = set(np.unique(R).tolist())
    for j, g in enumerate(geoms):
        if j + 1 not in have:
            features.rasterize([(g, j + 1)], out=R, transform=T, all_touched=True)
    d = (regs, geoms, R); pickle.dump(d, open(f, "wb"), protocol=5); return d
def cell(lat, lon): return min(GH - 1, max(0, int((90 - lat) / STEP))), int((lon + 180) / STEP) % GW
def km(a, b):
    la, lo, lb, lp = map(math.radians, (a[0], a[1], b[0], b[1])); h = math.sin((lb - la) / 2) ** 2 + math.cos(la) * math.cos(lb) * math.sin((lp - lo) / 2) ** 2
    return 12742 * math.asin(min(1, math.sqrt(h)))
if __name__ == "__main__":
    regs, geoms, R = load(); print(len(regs), "regionów; w rastrze", len(np.unique(R)) - 1, "powierzchnia min", min(g.area for g in geoms))

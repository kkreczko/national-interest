import collections, json, math, sys
from concurrent.futures import ThreadPoolExecutor
import numpy as np, shapely
from PIL import Image
from rasterio import features
from rasterio.windows import Window
import rasterio
from shapely.geometry import shape
from shapely.ops import linemerge
import geo
from geo import ROOT, RAW
Image.MAX_IMAGE_PIXELS = None; OUT = ROOT / "client/map"; OUT.mkdir(parents=True, exist_ok=True)
REG = json.load(open(ROOT / "data/world/regions.json")); CO = json.load(open(ROOT / "data/world/countries.json"))
CUT = -168.5
OFF = 12000; POOL = ThreadPoolExecutor(6); JOBS = []
def png(a, f): JOBS.append(POOL.submit(lambda: Image.fromarray(a).save(OUT / f, compress_level=9)))
mil = lambda la: 1.25 * np.log(np.tan(np.pi / 4 + .4 * np.radians(la))); inv = lambda y: np.degrees(2.5 * (np.arctan(np.exp(.8 * y)) - np.pi / 4))
class View:
    def __init__(s, lon0, lon1, lat0, lat1, w):
        s.lon0, s.lon1, s.lat0, s.lat1 = lon0, lon1, lat0, lat1; s.x0, s.x1 = math.radians(lon0), math.radians(lon1); s.y0, s.y1 = float(mil(lat0)), float(mil(lat1)); s.w = w; s.h = round(w * (s.y1 - s.y0) / (s.x1 - s.x0))
    def px(s, a, wrap=None):
        a = np.asarray(a, float); lon = np.where(a[:, 0] < CUT, a[:, 0] + 360, a[:, 0]) if wrap is None else a[:, 0] + (360 if wrap else 0)
        return np.c_[(np.radians(lon) - s.x0) / (s.x1 - s.x0) * s.w, (s.y1 - mil(np.clip(a[:, 1], -85, 85))) / (s.y1 - s.y0) * s.h]
    def lons(s, n): return np.degrees(s.x0 + (s.x1 - s.x0) * np.arange(n + 1) / n)
    def lats(s, n): return inv(s.y1 - (s.y1 - s.y0) * np.arange(n + 1) / n)
W = View(CUT, CUT + 360, -57, 84, 8192); EU = View(-25, 45, 33.5, 72, 8192); HALF = [shapely.box(-181, -90, CUT, 90), shapely.box(CUT, -90, 181, 90)]
def proj(g, v):
    x0, _, x1, _ = g.bounds; ps = [g] if x0 >= CUT or x1 <= CUT else [p for p in (g.intersection(h) for h in HALF) if not p.is_empty]
    return [shapely.transform(p, lambda a, left=p.bounds[2] <= CUT + 1e-9: v.px(a, left)) for p in ps]
def region_raster(geoms, v):
    ps = [(p, i + 1) for i, g in enumerate(geoms) for p in proj(shapely.segmentize(g, .5), v)]; ps.sort(key=lambda t: -t[0].area); bx = shapely.box(0, 0, v.w, v.h); ps = [t for t in ps if t[0].intersects(bx)]
    r = features.rasterize(ps, out_shape=(v.h, v.w), dtype="uint16"); n = np.bincount(r.ravel(), minlength=len(geoms) + 1)
    small = [(p.buffer(1.2), i) for p, i in ps if n[i] < 12]
    if small: features.rasterize(small, out=r)
    return r
def save_index(r, f): a = np.zeros((*r.shape, 3), np.uint8); a[..., 1] = r >> 8; a[..., 2] = r & 255; png(a, f)
def box_mean(a, edges, axis):
    a = np.moveaxis(a, axis, 0); c = np.concatenate([np.zeros((1, *a.shape[1:])), np.cumsum(a, 0, dtype=np.float64)]); i = np.minimum(edges.astype(int), len(c) - 2); f = (edges - i)[:, None]
    e = c[i] * (1 - f) + c[i + 1] * f; return np.moveaxis((np.diff(e, axis=0) / np.diff(edges)[:, None]).astype(np.float32), 0, axis)
def relief(v, w, h):
    with rasterio.open(RAW / "relief/etopo60.tif") as f:
        n = f.width; la = (90 - v.lats(h)) * n / 360; lo = (v.lons(w) + 180) * n / 360; out = []
        for k in range(0, h, 256):
            e = la[k:min(h, k + 256) + 1]; r0 = int(e[0]); r1 = min(f.height, math.ceil(e[-1]) + 1); rows = box_mean(f.read(1, window=Window(0, r0, n, r1 - r0)), e - r0, 0)
            out.append(box_mean(np.concatenate([rows, rows], 1) if lo[-1] > n else rows, lo, 1))
    return np.concatenate(out)
def save_height(h, land, f):
    h = np.where(land, np.maximum(np.round(h / 2) * 2, 2), np.minimum(-np.round(np.maximum(-h, 2) / 50) * 50, -2)); u = np.clip(h + OFF, 0, 65535).astype(np.uint16)
    a = np.zeros((*u.shape, 3), np.uint8); a[..., 0] = u >> 8; a[..., 1] = u & 255; png(a, f); return h
RIV = [f for f in json.load(open(RAW / "ne/ne_50m_rivers_lake_centerlines.geojson"))["features"] if f["geometry"]]; LAK = [shapely.make_valid(shape(f["geometry"])) for f in json.load(open(RAW / "ne/ne_50m_lakes.geojson"))["features"]]
def water(v, w, h):
    s = 2 * w / v.w; sc = lambda g: shapely.transform(g, lambda a: a * s); bx = shapely.box(0, 0, 2 * w, 2 * h); L = [(p, 255) for l in LAK for g in proj(l, v) if (p := sc(g)).intersects(bx)]; lk = features.rasterize(L, out_shape=(2 * h, 2 * w), dtype="uint8"); rv = np.zeros_like(lk)
    k = w / 8192 * (360 / (v.lon1 - v.lon0)) ** .55
    for sr in range(9, -1, -1):
        q = [(p, 255 - 14 * sr) for f in RIV if int(f["properties"]["scalerank"]) == sr for g in proj(shape(f["geometry"]), v) if (p := sc(g).buffer(max(.55, (2.3 - .22 * sr) * k))).intersects(bx)]
        if q: features.rasterize(q, out=rv)
    a = np.zeros((h, w, 3), np.uint8)
    for c, m in ((0, rv), (1, lk)): a[..., c] = np.asarray(Image.fromarray(m).resize((w, h), Image.BOX))
    return a
def lines(r, sx, sy, ox, oy, mask=None):
    P = collections.defaultdict(list); r = r.astype(np.int32)
    for ax in (0, 1):
        A, B = (r[:, :-1], r[:, 1:]) if ax == 0 else (r[:-1], r[1:]); m = A != B; ys, xs = np.nonzero(m); a, b = A[m], B[m]; lo, hi = np.minimum(a, b), np.maximum(a, b)
        seg = np.c_[xs + 1, ys, xs + 1, ys + 1] if ax == 0 else np.c_[xs, ys + 1, xs + 1, ys + 1]; k = lo.astype(np.int64) * 65536 + hi; o = np.argsort(k, kind="stable"); u, st = np.unique(k[o], return_index=True)
        for q, part in zip(u.tolist(), np.split(seg[o], st[1:])): P[(q >> 16, q & 65535)].append(part)
    out = {}
    for key, parts in P.items():
        s = np.concatenate(parts).reshape(-1, 2, 2).astype(float)
        if mask is not None:
            c = s.mean(1); s = s[~((c[:, 0] > mask[0]) & (c[:, 0] < mask[2]) & (c[:, 1] > mask[1]) & (c[:, 1] < mask[3]))]
            if not len(s): continue
        g = linemerge(shapely.multilinestrings(shapely.linestrings(s))) if len(s) > 1 else shapely.linestrings(s[0]); res = []
        for l in shapely.get_parts(g):
            c = shapely.get_coordinates(l)
            if len(c) > 4: closed = (c[0] == c[-1]).all(); m = (c[1:] + c[:-1]) / 2; c = np.concatenate([m, m[:1]]) if closed else np.concatenate([c[:1], m, c[-1:]])
            res.append(shapely.get_coordinates(shapely.simplify(shapely.linestrings(c), .6)) * [sx, sy] + [ox, oy])
        out[key] = res
    return out
fl = lambda c, d: [round(float(x), d) for x in np.asarray(c).ravel()]
def label(gs):
    parts = [p for g in gs for q in proj(g, W) for p in shapely.get_parts(q) if p.geom_type == "Polygon"]; big = max(parts, key=lambda p: p.area)
    near = shapely.union_all([p for p in parts if p.distance(big) < math.sqrt(big.area) * .25]); hull = near.convex_hull if near.area > .55 * near.convex_hull.area else big
    c = shapely.maximum_inscribed_circle(big.simplify(min(.3, math.sqrt(big.area) / 20)), tolerance=max(.02, math.sqrt(big.area) / 60)); x, y = c.coords[0]
    p = shapely.get_coordinates(shapely.segmentize(hull.convex_hull.exterior, max(.02, math.sqrt(hull.area) / 20))); _, s, vt = np.linalg.svd(p - p.mean(0), full_matrices=False); ang = (math.degrees(math.atan2(vt[0, 1], vt[0, 0])) + 90) % 180 - 90; ang = ang if s[0] > 1.25 * s[1] and abs(ang) < 60 else 0
    t = math.radians(ang); d = np.array([math.cos(t), math.sin(t)]) * 9e3; cross = [z for z in shapely.get_parts(shapely.linestrings([[x - d[0], y - d[1]], [x + d[0], y + d[1]]]).intersection(big)) if z.length]
    w = min(cross, key=lambda z: z.distance(shapely.points(x, y))).length if cross else 2 * c.length; return dict(x=round(x, 2), y=round(y, 2), r=round(c.length, 2), w=round(w, 2), angle=round(ang, 1))
def cities(rw):
    cap = {c["iso3"]: c["capital_region"] for c in CO}; out = []; near = collections.defaultdict(list)
    for r in REG: x, y = W.px([[r["city_lon"], r["city_lat"]]])[0]; out.append(dict(region=r["id"], name_pl=r["city_pl"], name_en=r["city_en"], pop=r["city_pop"], x=round(x, 2), y=round(y, 2), capital=cap[r["iso3"]] == r["id"])); near[r["id"]].append((r["city_lat"], r["city_lon"]))
    for f in sorted(json.load(open(RAW / "ne/ne_10m_populated_places.geojson"))["features"], key=lambda f: -f["properties"]["POP_MAX"]):
        p = f["properties"]; la, lo = p["LATITUDE"], p["LONGITUDE"]; e = -25 < lo < 45 and 34 < la < 72
        if p["POP_MAX"] < (90000 if e else 400000): continue
        x, y = W.px([[lo, la]])[0]
        if not 0 <= y < W.h: continue
        i = int(rw[int(y), min(8191, int(x))]) or int(rw[max(0, int(y) - 3):int(y) + 4, max(0, int(x) - 3):int(x) + 4].max())
        if not i: continue
        k = REG[i - 1]["id"]
        if any(geo.km((la, lo), z) < (22 if e else 45) for z in near[k]): continue
        near[k].append((la, lo)); out.append(dict(region=k, name_pl=p.get("NAME_PL") or p["NAME"], name_en=p.get("NAME_EN") or p["NAME"], pop=int(p["POP_MAX"]), x=round(x, 2), y=round(y, 2), capital=False))
    return out
def ways(name, cls, rect):
    G = collections.defaultdict(list); out = []
    for f in json.load(open(RAW / f"ne/ne_10m_{name}.geojson"))["features"]:
        k = f["geometry"] and cls(f["properties"])
        if k: G[k].extend(shapely.get_parts(shape(f["geometry"])).tolist())
    for k, ls in sorted(G.items()):
        q = [p for l in ls for g in proj(l, W) for p in shapely.get_parts(g) if p.geom_type == "LineString" and p.length > 0]
        for l in shapely.get_parts(linemerge(shapely.multilinestrings(q))):
            if l.length < 1.2: continue
            c = shapely.get_coordinates(l.simplify(.35)); out.append(dict(c=k, pts=fl(c, 2 if rect[0] < c[0, 0] < rect[2] and rect[1] < c[0, 1] < rect[3] else 1)))
    return out
def main():
    regs, geoms, _ = geo.load(); assert [r["id"] for r in regs] == [r["id"] for r in REG]
    rw, re_ = region_raster(geoms, W), region_raster(geoms, EU); save_index(rw, "regions.png"); save_index(re_, "regions_europe.png"); hs = {}
    for v, r, f, w, wf, d in ((W, rw, "height.png", 6144, "water.png", 1), (EU, re_, "height_europe.png", 4096, "water_europe.png", 2)):
        h = round(w * v.h / v.w); wat = water(v, v.w // d, round(v.h / d)); png(wat, wf); e = relief(v, w, h); land = np.asarray(Image.fromarray((r > 0).astype(np.uint8) * 255).resize((w, h), Image.BOX)) > 127
        lk = np.asarray(Image.fromarray(wat[..., 1]).resize((w, h))) > 127; hs[f] = save_height(e, land | lk, f), v, w, h, wat, r; print(f, w, h, float(e.min()), float(e.max()))
    e0 = W.px([[EU.lon0, EU.lat1]])[0]; e1 = W.px([[EU.lon1, EU.lat0]])[0]; rect = (*e0, *e1); sx, sy = (e1 - e0) / [EU.w, EU.h]; bc, br, coast = [], [], []
    for d, src in ((2, lines(re_, sx, sy, *e0)), (1, lines(rw, 1, 1, 0, 0, rect))):
        for (a, b), ls in src.items():
            for c in ls:
                if a == 0:
                    if len(c) > 3 or len(ls) == 1: coast.append(fl(c, d))
                    continue
                x, y = REG[a - 1], REG[b - 1]
                if x["iso3"] == y["iso3"]: br.append(dict(a=x["id"], b=y["id"], pts=fl(c, d)))
                else: bc.append(dict(a=x["iso3"], b=y["iso3"], ra=x["id"], rb=y["id"], pts=fl(c, d)))
    by = collections.defaultdict(list)
    for r, g in zip(REG, geoms): by[r["iso3"]].append(g)
    view = lambda v, n: dict(files=dict(regions=n[0], height=n[1], water=n[2]), width=v.w, height=v.h, lon0=v.lon0, lon1=v.lon1, lat0=v.lat0, lat1=v.lat1, x0=v.x0, x1=v.x1, y0=v.y0, y1=v.y1)
    J = dict(projection=dict(name="Miller", formula="x = radians(lon); y = 1.25*ln(tan(pi/4 + 0.4*radians(lat))); lon < world.lon0 -> lon + 360; px = (x - x0)/(x1 - x0)*width; py = (y1 - y)/(y1 - y0)*height", inverse="lat = degrees(2.5*(atan(exp(0.8*y)) - pi/4))", cut_lon=CUT, wraps_x=True),
        relief=dict(encoding="metres = R*256 + G - offset", offset=OFF, step_land_m=2, step_sea_m=50, sizes={f: [t[2], t[3]] for f, t in hs.items()}), water=dict(R="rivers 0..255", G="lakes 0..255"),
        world=view(W, ("regions.png", "height.png", "water.png")), europe=view(EU, ("regions_europe.png", "height_europe.png", "water_europe.png")), coords="points in pixels of regions.png; europe.rect = rectangle of the cut-out in the same pixels",
        region_labels=[dict(id=r["id"], **label([g])) for r, g in zip(REG, geoms)], country_labels=[dict(iso3=c["iso3"], **label([shapely.union_all(by[c["iso3"]], grid_size=1e-6)])) for c in CO], cities=cities(rw), borders_country=bc, borders_region=br, coast=coast,
        roads=ways("roads", lambda p: 0 if "Ferry" in (p["type"] or "") + (p["featurecla"] or "") else {"Major Highway": 1, "Beltway": 1, "Secondary Highway": 2}.get(p["type"], 0), rect), rails=ways("railroads", lambda p: 0 if p["category"] == 0 else 1 if p["mult_track"] == 1 else 2, rect))
    J["europe"]["rect"] = fl(rect, 3)
    (OUT / "map.json").write_text("{" + ",\n".join(f'"{k}":' + (("[\n" + ",\n".join(json.dumps(x, ensure_ascii=False, separators=(",", ":")) for x in v) + "\n]") if isinstance(v, list) else json.dumps(v, ensure_ascii=False)) for k, v in J.items()) + "}\n")
    print({k: len(v) for k, v in J.items() if isinstance(v, list)})
    for j in JOBS: j.result()
    for f in sorted(OUT.iterdir()): print(f.name, round(f.stat().st_size / 1e6, 2), "MB")
    if "--preview" in sys.argv: preview(sys.argv[sys.argv.index("--preview") + 1], hs, J)
def preview(d, hs, J):
    from PIL import ImageDraw
    col = {c["iso3"]: tuple(int(c["color"][i:i + 2], 16) for i in (1, 3, 5)) for c in CO}; rng = np.random.default_rng(1); pal = np.zeros((len(REG) + 1, 3), np.float32); pal[0] = (70, 110, 150)
    for i, r in enumerate(REG): pal[i + 1] = np.array(col[r["iso3"]]) * rng.uniform(.82, 1.12)
    for f, (h, v, w, hh, wat, reg) in hs.items():
        im = np.asarray(Image.fromarray(reg).resize((w, hh), Image.NEAREST)); g = np.gradient(h.astype(np.float32)); sh = np.clip(1 + (g[0] + g[1]) / (260 if v is W else 160), .55, 1.45); a = pal[im] * np.where(im > 0, sh, .9 + h / 25000)[..., None]; wt = np.asarray(Image.fromarray(wat).resize((w, hh), Image.BOX)).astype(np.float32) / 255; t = np.maximum(wt[..., 0], wt[..., 1])[..., None]; a = a * (1 - t) + np.array([60, 110, 170]) * t
        I = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)); D = ImageDraw.Draw(I); R = J["europe"]["rect"]; s = w / W.w if v is W else w / (R[2] - R[0]); ox, oy = (0, 0) if v is W else R[:2]; T = lambda p: [((p[i] - ox) * s, (p[i + 1] - oy) * s) for i in range(0, len(p), 2)]
        for q, c in (("roads", (150, 90, 40)), ("rails", (40, 40, 40))):
            for z in J[q]:
                if z["c"] == 1: D.line(T(z["pts"]), fill=c)
        for z in J["borders_region"]: D.line(T(z["pts"]), fill=(235, 235, 235))
        for z in J["borders_country"]: D.line(T(z["pts"]), fill=(20, 20, 20), width=2)
        for z in J["cities"]: x, y = T([z["x"], z["y"]])[0]; q = 4 if z["capital"] else 2; D.ellipse([x - q, y - q, x + q, y + q], fill=(255, 40, 40) if z["capital"] else (255, 255, 255))
        for z in J["country_labels"]: x, y = T([z["x"], z["y"]])[0]; D.text((x, y), z["iso3"], fill=(255, 255, 0))
        I.save(f"{d}/{f[:-4]}_preview.png")
if __name__ == "__main__": main()

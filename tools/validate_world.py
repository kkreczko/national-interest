import collections, json, math, pathlib, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent; W = ROOT / "data/world"; ERR = []
def bad(*a): ERR.append(" ".join(map(str, a)))
def ok(c, *a):
    if not c: bad(*a)
def load(p): return json.loads(p.read_text(), parse_constant=lambda x: bad(p.name, "zawiera", x))
G = {g["id"] for g in load(ROOT / "data/goods.json")}; I = {g["id"] for g in load(ROOT / "data/industries.json")}
C, R, N = load(W / "countries.json"), load(W / "regions.json"), load(W / "network.json"); CO = {c["iso3"]: c for c in C}; RI = {r["id"]: i for i, r in enumerate(R)}
IND = """gdp_musd gdp_pc_ppp population pop_0_14 pop_65p urban fertility life_exp birth_rate death_rate net_migration inflation unemployment labor_force emp_agr emp_ind emp_srv va_agr va_ind va_manuf va_srv exports_gdp imports_gdp gov_cons priv_cons invest debt_gdp tax_gdp gov_rev_gdp gov_exp_gdp mil_gdp mil_personnel edu_gdp health_gdp tertiary secondary rnd_gdp patents hightech_exp internet gini reserves_musd growth arable forest credit_gdp mktcap_gdp corruption gov_eff stability rule_of_law reg_quality voice""".split()
RANGE = dict(gdp_musd=(20, 6e7), gdp_pc_ppp=(300, 3e5), population=(400, 1.6e9), pop_0_14=(.08, .52), pop_65p=(.005, .4), urban=(.1, 1), fertility=(.5, 7.5), life_exp=(50, 90), birth_rate=(.003, .05), death_rate=(.0005, .025), inflation=(-.05, 3.5), unemployment=(0, .5), labor_force=(100, 9e8), debt_gdp=(0, 3.2), tax_gdp=(.005, .6), gov_exp_gdp=(.03, 1.6), mil_gdp=(0, .4), gini=(.15, .7), growth=(-.2, .5), exports_gdp=(0, 3), imports_gdp=(0, 3), arable=(0, .8), internet=(0, 1))
FUEL = set("coal gas oil nuclear hydro wind solar other".split()); MODES = "road rail sea pipeline_oil pipeline_gas power".split()
def nonull(o, w):
    if o is None: bad("null", w)
    elif isinstance(o, float) and not math.isfinite(o): bad("nieskończone", w)
    elif isinstance(o, dict): [nonull(v, f"{w}.{k}") for k, v in o.items() if k != "sea"]
    elif isinstance(o, list): [nonull(v, f"{w}[{i}]") for i, v in enumerate(o)]
near = lambda x, y, t=1e-3: abs(x - y) <= t
def countries():
    nonull(C, "countries"); ok([c["iso3"] for c in C] == sorted(CO), "kolejność państw"); ok(len(CO) == len(C), "powtórzone państwa"); ok(sum(c["tier"] == "Full" for c in C) >= 57, "za mało Full")
    for c in C:
        k, i = c["iso3"], c["ind"]
        for f in "iso2 name_pl name_en tier continent capital_region currency color blocs nuclear ind production minerals crops specialties shadow estimated".split(): ok(f in c, k, "brak pola", f)
        ok(set(IND) == set(i), k, "ind", set(IND) ^ set(i)); ok(c["tier"] in ("Full", "Simple"), k, "tier"); ok(len(c["iso2"]) == 2, k, "iso2"); ok(len(c["color"]) == 7 and c["color"][0] == "#", k, "color")
        for f, (a, b) in RANGE.items(): ok(a <= i[f] <= b, k, f, i[f])
        for f in "corruption gov_eff stability rule_of_law reg_quality voice emp_agr emp_ind emp_srv va_agr va_ind va_srv forest tertiary secondary hightech_exp".split(): ok(0 <= i[f] <= 1, k, f, i[f])
        ok(near(i["emp_agr"] + i["emp_ind"] + i["emp_srv"], 1, .01), k, "suma emp"); ok(near(i["va_agr"] + i["va_ind"] + i["va_srv"], 1, .01), k, "suma va"); ok(i["va_manuf"] <= i["va_ind"] + 1e-6, k, "va_manuf"); ok(near(i["gov_cons"] + i["priv_cons"] + i["invest"] + i["exports_gdp"] - i["imports_gdp"], 1, .01), k, "tożsamość PKB")
        ok(i["labor_force"] < i["population"], k, "labor_force"); ok(i["pop_0_14"] + i["pop_65p"] < .7, k, "wiek")
        ok(c["currency"]["per_usd"] > 0, k, "kurs"); p = c["production"]; ok(set(p["mix"]) == FUEL and near(sum(p["mix"].values()), 1, .005), k, "mix"); ok(p["electricity_twh"] > 0, k, "electricity")
        for f in ("minerals", "crops"): ok(set(c[f]) <= G, k, f, set(c[f]) - G); ok(all(0 <= v <= 1 for v in c[f].values()), k, f)
        ok(set(c["specialties"]) <= I, k, "specialties", set(c["specialties"]) - I); ok(all(.05 <= v <= 8 for v in c["specialties"].values()), k, "specialties zakres")
        ok(set(c["shadow"]) == set("share_gdp opiates cocaine cannabis synthetic_drugs illicit_arms transit organized_crime cyber_offense".split()) and all(0 <= v <= 1 for v in c["shadow"].values()), k, "shadow")
        ok(c["capital_region"] in RI and R[RI[c["capital_region"]]]["iso3"] == k, k, "capital_region", c["capital_region"])
    for f in ("minerals", "crops", "shadow"):
        s = collections.Counter()
        for c in C: s.update(c[f])
        for g, v in s.items():
            if f != "shadow" or g in ("opiates", "cocaine", "cannabis", "synthetic_drugs", "illicit_arms"): ok(near(v, 1, .01), f, g, "suma", round(v, 4))
    g = sum(c["ind"]["gdp_musd"] for c in C); ok(1.05e8 < g < 1.45e8, "PKB świata", g); g = sum(c["ind"]["population"] for c in C); ok(8.0e9 < g < 8.6e9, "ludność świata", g)
    x, m = (sum(c["ind"]["gdp_musd"] * c["ind"][f] for c in C) for f in ("exports_gdp", "imports_gdp")); ok(abs(x / m - 1) < .06, "eksport/import świata", round(x / m, 3))
def regions():
    nonull(R, "regions"); ok(len(RI) == len(R), "powtórzone regiony"); by = collections.defaultdict(list)
    for r in R: by[r["iso3"]].append(r)
    ok(set(by) == set(CO), "państwa bez regionów", set(CO) ^ set(by)); B = {b["id"]: b for b in N["basins"]}
    for k, rs in by.items():
        c = CO[k]; ok(c["tier"] == "Full" or len(rs) == 1, k, "Simple ma mieć 1 region"); ok(sum(r["population"] for r in rs) == c["ind"]["population"], k, "suma ludności"); ok(near(sum(r["gdp_share"] for r in rs), 1, 1e-4), k, "suma gdp_share"); ok(near(sum(r["arable"] for r in rs), 1, 1e-3), k, "suma arable")
        for g in {g for r in rs for g in r["minerals"]} | set(c["minerals"]): ok(g in c["minerals"], k, "region ma kopalinę bez udziału państwa", g); ok(near(sum(r["minerals"].get(g, 0) for r in rs), 1, 1e-3), k, "suma kopaliny", g)
        cap = {f: sum(r["plants_mw"][f] for r in rs) for f in FUEL}; gen = sum(v * dict(coal=.5, gas=.4, oil=.3, nuclear=.82, hydro=.4, wind=.27, solar=.14, other=.55)[f] for f, v in cap.items()) * 8.76e-3; ok(near(gen / c["production"]["electricity_twh"], 1, .2) or gen < .05, k, "elektrownie a produkcja prądu", round(gen, 2), c["production"]["electricity_twh"])
        for r in rs: pc = r["gdp_share"] * c["ind"]["population"] / r["population"]; ok(.04 < pc < 14, r["id"], "PKB na osobę względem kraju", round(pc, 2))
    for r in R:
        k = r["id"]; ok(k.startswith(r["iso3"] + "-"), k, "id"); ok(all(r[f] for f in ("name_pl", "name_en", "city_pl", "city_en")), k, "nazwy"); ok(r["population"] > 0 and r["area_km2"] > 0, k, "ludność/powierzchnia"); ok(0 < r["urban"] <= 1, k, "urban"); ok(r["city_pop"] <= r["population"], k, "city_pop")
        ok(-60 < r["lat"] < 84 and -180 <= r["lon"] <= 180 and -60 < r["city_lat"] < 84, k, "współrzędne"); ok(r["coastal"] == (r["sea"] is not None), k, "coastal/sea"); ok(r["sea"] is None or r["sea"] in B, k, "akwen", r["sea"]); ok(set(r["plants_mw"]) == FUEL and all(v >= 0 for v in r["plants_mw"].values()), k, "plants_mw"); ok(set(r["minerals"]) <= G, k, "minerals"); ok(set(r["specialties"]) <= I, k, "specialties"); ok("occupied_by" not in r or r["occupied_by"] in CO, k, "occupied_by")
def network():
    nonull(N, "network"); B = [b["id"] for b in N["basins"]]; ok(len(set(B)) == len(B) and not set(B) & set(RI), "id akwenów"); node = set(B) | set(RI); adj = collections.defaultdict(set); seen = collections.Counter(); sea = set(); cnt = collections.Counter()
    for e in N["edges"]:
        a, b, m, w = e["a"], e["b"], e["mode"], f"{e['a']}-{e['b']} {e['mode']}"; ok(a in node and b in node and a != b, w, "węzły"); ok(m in MODES, w, "mode"); ok(0 < e["km"] < 20000, w, "km"); ok(0 <= e["capacity"] <= 60000, w, "capacity", e["capacity"]); cnt[m] += 1
        if e["capacity"] == 0: ok(e.get("status") in ("closed", "offline", "construction"), w, "zerowa przepustowość bez stanu")
        if m in ("road", "rail", "sea"): seen[(min(a, b), max(a, b), m)] += 1
        if m != "sea": ok(a in RI and b in RI, w, "akwen w krawędzi lądowej")
        else: ok(a in B or b in B, w, "krawędź morska bez akwenu"); sea.update((a, b))
        if m in ("road", "rail", "sea") and e["capacity"] > 0: adj[a].add(b); adj[b].add(a)
        ok(("name_pl" in e) == ("name_en" in e), w, "nazwy")
    for k, v in seen.items(): ok(v == 1, "powtórzona krawędź", *k)
    st, q = {R[0]["id"]}, [R[0]["id"]]
    while q:
        for y in adj[q.pop()] - st: st.add(y); q.append(y)
    ok(st == node, "niespójna sieć transportu", sorted(node - st)[:20])
    pw = {x for e in N["edges"] if e["mode"] == "power" for x in (e["a"], e["b"])}
    for r in R: ok(not r["coastal"] or r["id"] in sea, r["id"], "nadmorski bez krawędzi morskiej")
    names = {e.get("name_en") for e in N["edges"]}
    for s in ("Bosphorus", "Suez Canal", "Panama Canal", "Strait of Malacca", "Strait of Hormuz", "Strait of Gibraltar", "Bab al-Mandab"): ok(s in names, "brak", s)
    ok(any("Øresund" in (x or "") for x in names), "brak Sundu"); return cnt, len(R) - len(pw & set(RI))
def maps():
    import numpy as np; from PIL import Image; Image.MAX_IMAGE_PIXELS = None
    M = ROOT / "client/map"; J = load(M / "map.json"); T = 0; raster = {}
    for k in ("world", "europe"):
        v = J[k]
        im = {f: Image.open(M / n) for f, n in v["files"].items()}
        for f, i in im.items(): ok(max(i.size) <= 8192, k, f, "za duży", i.size); ok(i.mode == "RGB", k, f, "tryb", i.mode); ok(abs(i.size[0] / i.size[1] / (v["width"] / v["height"]) - 1) < .002, k, f, "proporcje", i.size)
        ok(im["regions"].size == (v["width"], v["height"]), k, "rozmiar rastra"); a = np.asarray(im["regions"]).astype(np.int64); raster[k] = a[..., 0] << 16 | a[..., 1] << 8 | a[..., 2]
        a = np.asarray(im["height"]).astype(np.int32); h = a[..., 0] * 256 + a[..., 1] - J["relief"]["offset"]; ok(h.min() > -11500 and 3500 < h.max() < 8900, k, "zakres wysokości", h.min(), h.max()); land = np.asarray(Image.fromarray((raster[k] > 0).astype(np.uint8) * 255).resize(im["height"].size, Image.BOX)); ok((h[land == 255] > 0).all(), k, "ląd poniżej poziomu morza"); ok(((h < 0) & (land > 200)).sum() == 0, k, "maska lądu")
    ids = np.bincount(raster["world"].ravel()); ok(len(ids) == len(R) + 1, "indeksy w rastrze", len(ids) - 1, len(R)); miss = [R[i]["id"] for i in range(min(len(R), len(ids) - 1)) if not ids[i + 1]]; ok(not miss, "regiony bez pikseli", miss)
    ok(raster["europe"].max() <= len(R), "indeks spoza listy w Europie")
    def px(lat, lon, v):
        y = 1.25 * math.log(math.tan(math.pi / 4 + .4 * math.radians(lat))); lon += 360 if lon < J["world"]["lon0"] else 0; return int((math.radians(lon) - v["x0"]) / (v["x1"] - v["x0"]) * v["width"]), int((v["y1"] - y) / (v["y1"] - v["y0"]) * v["height"])
    for k in ("world", "europe"):
        v = J[k]; off = []
        for i, r in enumerate(R):
            x, y = px(r["city_lat"], r["city_lon"], v)
            if 0 <= x < v["width"] and 0 <= y < v["height"]:
                d = 6; w = raster[k][max(0, y - d):y + d + 1, max(0, x - d):x + d + 1]
                if not (w == i + 1).any(): off.append(r["id"])
        ok(not off, k, "miasto poza własnym regionem w rastrze", off)
    r = raster["world"]; P = set()
    for a, b in ((r[:, :-1], r[:, 1:]), (r[:-1], r[1:])): m = (a != b) & (a > 0) & (b > 0); P |= set(zip(a[m].tolist(), b[m].tolist())); 
    r = raster["europe"]
    for a, b in ((r[:, :-1], r[:, 1:]), (r[:-1], r[1:])): m = (a != b) & (a > 0) & (b > 0); P |= set(zip(a[m].tolist(), b[m].tolist()))
    P |= {(b, a) for a, b in P}; far = []; have = {frozenset((e["a"], e["b"])) for e in N["edges"] if e["mode"] == "road"}
    for e in N["edges"]:
        if e["mode"] in ("road", "rail") and "name_pl" not in e and (RI[e["a"]] + 1, RI[e["b"]] + 1) not in P: far.append(e["a"] + "/" + e["b"])
    ok(len(far) <= 12, "krawędzie lądowe bez wspólnej granicy w rastrze", len(far), far[:30]); lone = {(a, b) for a, b in P if a < b and frozenset((R[a - 1]["id"], R[b - 1]["id"])) not in have}; ok(len(lone) <= 12, "sąsiedzi w rastrze bez drogi", len(lone), [(R[a - 1]["id"], R[b - 1]["id"]) for a, b in list(lone)[:30]])
    ok(len(J["region_labels"]) == len(R) and len(J["country_labels"]) == len(C), "etykiety"); size = sum(f.stat().st_size for f in M.rglob("*") if f.suffix != ".import") / 1e6; ok(size < 60, "client/map ma", size, "MB"); return f"mapa {size:.1f} MB, bez granicy w rastrze: {far}, bez drogi: {len(lone)}"
if __name__ == "__main__":
    countries(); regions(); n = network(); m = "" if "--no-map" in sys.argv else maps()
    if ERR: print(f"BŁĘDY: {len(ERR)}"); print("\n".join(ERR[:80])); sys.exit(1)
    print("OK:", len(C), "państw,", len(R), "regionów,", dict(n[0]), "bez linii przesyłowej:", n[1], m)

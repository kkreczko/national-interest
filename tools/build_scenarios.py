import collections, csv, io, json, math, pathlib, re, statistics as st, sys, zipfile
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import era_nations as N
import era_politics as P
import era_tables as T
import world_countries as W
from country_common import FOLD, GR, INTENS, MIXK, RAWN, WBI, conv, guessed, imf_code, m49_map, owid_code, wb_code

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW, BASE, OUT = ROOT / "data/raw", ROOT / "data/world", ROOT / "data/scenarios"
C = {c["iso3"]: c for c in json.load(open(BASE / "countries.json"))}
REG = {r["id"]: r for r in json.load(open(BASE / "regions.json"))}
EDGES = json.load(open(BASE / "network.json"))["edges"]
GOODS = {g["id"] for g in json.load(open(ROOT / "data/goods.json"))}
LEVERS = {p["id"]: p for p in json.load(open(ROOT / "data/policies.json"))}
ISOS = sorted(C)
IMF = {k: json.load(open(RAW / f"imf/{k}.json"))["values"][k] for k in "NGDPD NGDP_RPCH PPPPC PCPIPCH PCPIEPCH LUR GGXWDG_NGDP rev exp".split()}
SER = {}
INDEX = {f: [k for k, v in WBI.items() if v == f] for f in WBI.values()}
FIELDS = [k for k in C["POL"]["ind"] if k not in T.money(2027)]
NE = {f["properties"]["ADM0_A3"]: f["properties"] for f in json.load(open(RAW / "ne/ne_10m_admin_0_countries.geojson"))["features"]}
NE["PSE"] = NE.get("PSE") or NE.get("PSX")
NE["SSD"] = NE.get("SSD") or NE.get("SDS")
MANUAL = T.parse_ind()
DEFENCE = json.load(open(ROOT / "data/world/defence.json"))
FOSSIL = T.parse_fossil()
GAP = 10


def series(name):
    if name not in SER:
        p = RAW / f"wb_series/{name}.json"
        SER[name] = {i: {int(y): float(v) for y, v in d.items() if v is not None} for i, d in json.load(open(p)).items()} if p.exists() else {}
    return SER[name]


def at(d, y, gap=GAP):
    if not d: return None, True
    if y in d: return d[y], False
    lo, hi = max((k for k in d if k < y), default=None), min((k for k in d if k > y), default=None)
    if lo is not None and hi is not None and hi - lo <= 2 * gap: return d[lo] + (d[hi] - d[lo]) * (y - lo) / (hi - lo), True
    k = min((k for k in (lo, hi) if k is not None and abs(k - y) <= gap), key=lambda k: abs(k - y), default=None)
    return (None, True) if k is None else (d[k], True)


def pair(d, y, f=lambda a, b: (a + b) / 2, gap=GAP):
    (a, p), (b, q) = at(d, y - 1, gap), at(d, y, gap)
    return (None, True) if a is None or b is None else (f(a, b), p or q)


def geo(a, b): return math.sqrt(a * b) if a > 0 and b > 0 else (a + b) / 2
def wbs(k, i): return series(WBI[k]).get(wb_code.get(i, i), {})
def imf(k, i): return {int(y): v for y, v in IMF[k].get(imf_code.get(i, i), {}).items() if v is not None}


def money_total(i, y):
    v, e = pair(imf("NGDPD", i), y, geo, 2)
    if v is not None: v *= 1000
    else:
        v, e = pair(wbs("gdp", i), y, geo, 5)
        if v is not None: v, e = v / 1e6, True
    return v, e


def raw(y):
    val, est = {i: {} for i in ISOS}, {i: set() for i in ISOS}
    for i in ISOS:
        def put(k, r):
            v, e = r
            if v is None: return
            val[i][k] = v
            if e: est[i].add(k)
        put("population", pair(wbs("population", i), y, geo))
        put("gdp_musd", money_total(i, y))
        for x in FOLD.get(i, []):
            p = pair(wbs("population", x), y, geo)[0]
            g = money_total(x, y)[0]
            val[i]["population"] += p or 0
            if "gdp_musd" in val[i]: val[i]["gdp_musd"] += g or 0
        ppp = pair(imf("PPPPC", i), y, gap=2)
        put("gdp_pc_ppp", ppp if ppp[0] is not None else pair(wbs("ppp", i), y))
        a, b = imf("PCPIEPCH", i).get(y - 1), imf("PCPIPCH", i).get(y)
        put("inflation", ((a + b) / 200, False) if a is not None and b is not None else (lambda r: (r[0] / 100 if r[0] is not None else None, True))(pair(wbs("inflation", i), y, gap=3)))
        g = [v for k, v in imf("NGDP_RPCH", i).items() if y - 4 <= k < y] or [v for k, v in wbs("growth", i).items() if y - 4 <= k < y]
        if g: put("growth", (sum(g) / len(g) / 100, len(g) < 4))
        for k, f in (("unemployment", "LUR"),):
            r = pair(imf(f, i), y, gap=2)
            r = r if r[0] is not None else pair(wbs(k, i), y)
            put(k, (r[0] / 100 if r[0] is not None else None, r[1]))
        r = at(imf("GGXWDG_NGDP", i), y - 1, 2)
        r = r if r[0] is not None else at(wbs("debt_gdp", i), y - 1, 4)
        put("debt_gdp", (r[0] / 100 if r[0] is not None else None, r[1]))
        for k, f in (("gov_rev_gdp", "rev"), ("gov_exp_gdp", "exp")):
            r = pair(imf(f, i), y, gap=4)
            r = r if r[0] is not None else pair(wbs(k, i), y, gap=4)
            put(k, (r[0] / 100 if r[0] is not None else None, r[1]))
        for k in WBI:
            if k in ("gdp", "ppp", "population", "inflation", "growth", "unemployment", "debt_gdp", "gov_rev_gdp", "gov_exp_gdp"): continue
            r = at(wbs(k, i), y - 1) if k in ("mktcap_gdp", "reserves_musd") else pair(wbs(k, i), y)
            put(k, (conv(k, r[0]) if r[0] is not None else None, r[1]))
        for x in FOLD.get(i, []):
            if x in ("HKG", "MAC"): val[i]["reserves_musd"] = val[i].get("reserves_musd", 0) + (at(series("FI.RES.TOTL.CD").get(x, {}), y - 1)[0] or 0) / 1e6
        for ks in (("emp_agr", "emp_ind", "emp_srv"), ("va_agr", "va_ind", "va_srv")):
            if sum(val[i].get(k, 0) for k in ks) < .3:
                for k in ks: val[i].pop(k, None)
        for k, lo, hi in (("invest", .06, .65), ("exports_gdp", .008, 9), ("imports_gdp", .008, 9), ("credit_gdp", 0, 4), ("tax_gdp", 0, .7)):
            if k in val[i] and not lo <= val[i][k] <= hi: val[i].pop(k)
        if "mil_personnel" in val[i]:
            d = wbs("mil_personnel", i)
            val[i]["mil_personnel"] *= min(1, C[i]["ind"]["mil_personnel"] / max(1, d[max(d)])) if d[max(d)] else 1
            est[i].add("mil_personnel")
        rev = val[i].get("gov_rev_gdp")
        rev = MANUAL.get((y, i, "gov_rev_gdp"), rev)
        if rev:
            val[i]["tax_gdp"] = max(val[i].get("tax_gdp") or 0, .85 * rev) if rev < .75 else .1
            est[i].add("tax_gdp")
        for k in ("tertiary", "secondary", "internet"):
            if k in val[i]: val[i][k] = min(1, val[i][k])
        for k in FIELDS:
            if (y, i, k) in MANUAL:
                val[i][k] = MANUAL[y, i, k]
                est[i].add(k)
        val[i]["mil_gdp"] = DEFENCE["starts"][str(y)][i]
        if f"starts.{y}.{i}" in DEFENCE["sources"]["estimate"]: est[i].add("mil_gdp")
    return val, est


def fill(y, val, est):
    miss = {(i, k) for i in ISOS for k in FIELDS if val[i].get(k) is None}
    for k in ("population", "gdp_musd", "gdp_pc_ppp"):
        lack = [i for i, q in miss if q == k]
        assert not lack, (y, k, lack)

    def dist(i, j):
        n, m = NE[i], NE[j]
        near = 0 if n["SUBREGION"] == m["SUBREGION"] else .4 if n["REGION_UN"] == m["REGION_UN"] else .9
        return abs(math.log(val[i]["gdp_pc_ppp"] / val[j]["gdp_pc_ppp"])) + near
    new = {}
    for i, k in miss:
        mates = sorted((j for j in ISOS if j not in (i, "VAT") and (j, k) not in miss), key=lambda j: dist(i, j))[:7]
        size = INTENS.get(k)
        base = C[i]["ind"][k]
        if k in ("growth", "inflation", "net_migration"):
            new[i, k] = st.median(val[j][k] / (val[j][size] if size else 1) for j in mates) * (val[i][size] if size else 1)
            continue
        q = [(val[j][k] / (val[j][size] if size else 1)) / (C[j]["ind"][k] / (C[j]["ind"][size] if size else 1)) for j in mates if C[j]["ind"][k]]
        new[i, k] = base / (C[i]["ind"][size] if size else 1) * (st.median(q) if q else 1) * (val[i][size] if size else 1)
    for (i, k), v in new.items():
        val[i][k] = v
        est[i].add(k)
    return len(new)


def settle(e, est):
    for ks in (("emp_agr", "emp_ind", "emp_srv"), ("va_agr", "va_ind", "va_srv")):
        s = sum(e[k] for k in ks)
        for k in ks: e[k] /= s
        if ks[0] == "va_agr": e["va_manuf"] /= s
    e["va_manuf"] = min(e["va_manuf"], e["va_ind"] * .95)
    d = 1 - (e["priv_cons"] + e["gov_cons"] + e["invest"] + e["exports_gdp"] - e["imports_gdp"])
    if abs(d) > .02: est |= {"priv_cons", "invest"}
    di = max(-.4 * e["invest"], min(d * .4, .5 * e["invest"]))
    e["invest"] += di
    e["priv_cons"] += d - di
    if e["priv_cons"] < .15:
        x = .15 - e["priv_cons"]
        e["priv_cons"] = .15
        e["imports_gdp"] += x
        est.add("imports_gdp")
    if e["population"] > 2000:
        for k in ("gov_rev_gdp", "gov_exp_gdp"): e[k] = min(.75, max(.03, e[k]))
    e["labor_force"] = min(e["labor_force"], e["population"] * .72)
    for k, lo, hi in (("unemployment", 0, .5), ("birth_rate", .004, 1), ("fertility", .6, 9), ("gini", .2, .7), ("pop_0_14", .08, .55), ("tertiary", 0, 1), ("secondary", 0, 1), ("growth", -.06, .13), ("inflation", -.02, 3.2), ("mktcap_gdp", 0, 3), ("tax_gdp", .005, .55), ("rnd_gdp", 0, .07)): e[k] = min(hi, max(lo, e[k]))


def digits(k, v):
    if k in ("population", "labor_force", "mil_personnel", "patents", "net_migration"): return round(v)
    return round(v, 1) if k in ("gdp_musd", "gdp_pc_ppp", "reserves_musd") else round(v, 5)


ENERGY = collections.defaultdict(dict)
for r in csv.DictReader(open(RAW / "energy/owid_energy.csv")):
    if r["iso_code"] and int(r["year"]) >= 1995: ENERGY[r["iso_code"]][int(r["year"])] = r


def owid(i, k, y):
    d = ENERGY.get(owid_code.get(i, i), {})
    for q in (y - 1, y, y - 2, y + 1, y - 3, y + 2, y + 3):
        if q in d and d[q][k] not in ("", None): return float(d[q][k])
    return None


def production(y, val, est):
    out = {}
    for i in ISOS:
        base = C[i]["production"]
        v = {k: max(0, owid(i, c, y) or 0) for k, c in MIXK.items()}
        el = owid(i, "electricity_generation", y) or sum(v.values())
        s = sum(v.values())
        if el and s: mix = {k: x / s for k, x in v.items()}
        else:
            e, b = val[i], C[i]["ind"]
            mix = dict(base["mix"])
            el = base["electricity_twh"] * min(1, (e["gdp_pc_ppp"] * e["population"] / (b["gdp_pc_ppp"] * b["population"])) ** .7)
            if i == "KOS": mix = dict.fromkeys(MIXK, 0) | {"coal": .97, "hydro": .03}
            est[i].add("production")
        mix = {k: round(mix[k], 4) for k in MIXK}
        top = max(mix, key=mix.get)
        mix[top] = round(mix[top] + 1 - sum(mix.values()), 4)
        fuel = {}
        for k, c in (("crude_oil_twh", "oil_production"), ("natural_gas_twh", "gas_production"), ("coal_twh", "coal_production")):
            x = owid(i, c, y)
            if (y, i, k) in FOSSIL and (not x or i in ("SDN", "SSD")):
                x = FOSSIL[y, i, k]
                est[i].add("production")
            elif not x:
                x = base[k] if x is None and base[k] < 15 else 0
            fuel[k] = round(max(0, x), 3)
        out[i] = fuel | {"electricity_twh": round(el, 3), "mix": mix}
    return out


def minerals(y, prod, val):
    out = {i: {} for i in ISOS}
    for g, table in W.MINERALS.items():
        now = {i: v / 100 for i, v in W.shares(T.MINERALS[g][y]).items()} if g in T.MINERALS else {}
        rest = {i: c["minerals"][g] for i, c in C.items() if c["minerals"].get(g) and i not in now}
        left = max(.005, 1 - sum(now.values())) if now else 1
        k = left / max(1e-9, sum(rest.values()))
        for i, v in (now | {i: v * k for i, v in rest.items()}).items():
            if v > 0: out[i][g] = v
        total = sum(out[i].get(g, 0) for i in ISOS)
        for i in ISOS:
            if g in out[i]: out[i][g] /= total
    for g, k in (("crude_oil", "crude_oil_twh"), ("natural_gas", "natural_gas_twh"), ("coal", "coal_twh")):
        total = sum(p[k] for p in prod.values())
        for i in ISOS:
            if prod[i][k] / total > 1e-6: out[i][g] = prod[i][k] / total
    w = {i: val[i]["population"] ** .5 * (val[i]["gdp_pc_ppp"] * val[i]["population"]) ** .5 * val[i]["invest"] for i in ISOS}
    for i in ISOS: out[i]["aggregates"] = w[i] / sum(w.values())
    return {i: {g: float(f"{v:.5g}") for g, v in sorted(d.items())} for i, d in out.items()}


def harvest():
    m49 = m49_map(NE, C)
    span = {y: range(y - 3, y) for y in T.YEARS}
    crops = {y: collections.defaultdict(lambda: collections.defaultdict(float)) for y in T.YEARS}

    def read(name, sel, elem):
        z = zipfile.ZipFile(RAW / f"fao/{name}.zip")
        acc = collections.defaultdict(list)
        for r in csv.DictReader(io.TextIOWrapper(z.open(f"{name}_E_All_Data_(Normalized).csv"), "utf-8", errors="replace")):
            it, when = int(r["Item Code"]), int(r["Year"])
            if it not in sel or r["Element"] != elem or r["Unit"] not in ("t", "m3", "m³"): continue
            iso = {"891": "SRB", "736": "SDN"}.get(r["Area Code (M49)"].strip("'").zfill(3)) or m49.get(r["Area Code (M49)"].strip("'").zfill(3))
            if iso not in C or int(r["Area Code"]) >= 5000 or r["Area Code"] == "351": continue
            for y, s in span.items():
                if when in s: acc[y, iso, r["Area Code"], it].append(float(r["Value"] or 0))
        for (y, iso, _, it), v in acc.items():
            g, w = sel[it]
            crops[y][g][iso] += w * sum(v) / len(v)
    read("Production_Crops_Livestock", GR, "Production")
    read("Forestry", {1865: ("timber", 1), 1864: ("timber", .12)}, "Removals quantity")
    out = {}
    for y in T.YEARS:
        fish = {i: at(series("ER.FSH.PROD.MT").get(wb_code.get(i, i), {}), y - 1)[0] or 0 for i in ISOS}
        fish["TWN"] = {2000: 1.36e6, 2008: 1.5e6, 2014: 1.28e6, 2022: 9.8e5}[y]
        crops[y]["fish"] = {i: v for i, v in fish.items() if v}
        shares = {i: {} for i in ISOS}
        for g, d in crops[y].items():
            d = dict(d)
            for i in ("SRB", "MNE", "KOS", "SSD", "SDN"):
                if not d.get(i) and C[i]["crops"].get(g): d[i] = C[i]["crops"][g] * sum(d.values())
            total = sum(d.values())
            for i, v in d.items():
                if v / total > 2e-6: shares[i][g] = float(f"{v / total:.5g}")
        out[y] = {i: dict(sorted(d.items())) for i, d in shares.items()}
    return out


def rates(y):
    fixed = {k: float(v) for k, v in (x.split() for x in T.RATES[y].split(","))}
    out = {}
    for i in ISOS:
        code, pl, en = C[i]["currency"]["code"], C[i]["currency"]["name_pl"], C[i]["currency"]["name_en"]
        old = T.OLD_MONEY.get(i)
        if old and y in old[0]:
            code, pl, en = old[1:]
        official = pair(series("PA.NUS.FCRF").get(wb_code.get(i, i), {}), y, gap=1)[0]
        v = 1.0 if code == "USD" else T.EUR_USD[y] if code == "EUR" else fixed.get(i) or official
        if code == "XOF" or code == "XAF": v = T.EUR_USD[y] * 655.957
        hand = code != "EUR" and code != "USD" and i in fixed
        if not v: v, hand = C[i]["currency"]["per_usd"], True
        if i == "PSE": v = out["ISR"][0]["per_usd"]
        out[i] = dict(code=code, name_pl=pl, name_en=en, per_usd=float(f"{v:.6g}")), hand
    return out


def illicit(y, i):
    s = dict(C[i]["shadow"])
    for g, t in T.DRUGS.items():
        d = W.shares(t[y])
        s[g] = round(d.get(i, 0) / sum(d.values()), 6)
    s["cyber_offense"] = round(s.get("cyber_offense", 0) * T.CYBER[y], 4)
    return s


def countries(y, crops):
    val, est = raw(y)
    n = fill(y, val, est)
    for i in ISOS: settle(val[i], est[i])
    prod = production(y, val, est)
    mins, money = minerals(y, prod, val), rates(y)
    blocs, nuclear = T.members(y), T.NUCLEAR[y].split()
    out = {}
    for i in ISOS:
        c = C[i]
        cur, hand = money[i]
        if hand: est[i].add("currency.per_usd")
        o = dict(ind={k: digits(k, val[i][k]) for k in FIELDS}, production=prod[i], minerals=mins[i], crops=crops[y][i], shadow=illicit(y, i), currency=cur,
                 blocs=[b for b in W.BLOC.values() if i in blocs.get(b, ())], nuclear=i in nuclear, estimated=sorted(est[i] | {"minerals", "shadow", "specialties"}), guessed=guessed(y, i, DEFENCE))
        if i in T.SPECIAL[y]: o["specialties"] = c["specialties"] | T.SPECIAL[y][i]
        if i in T.NAMES and y in T.NAMES[i][0]: o |= dict(name_pl=T.NAMES[i][1], name_en=T.NAMES[i][2])
        out[i] = {k: v for k, v in o.items() if v != c.get(k, [] if k == "guessed" else None)}
    return out, val, n


def regions(y):
    t, out = T.YEARS.index(y), {}
    for i, r in REG.items():
        if r.get("occupied_by") and not (y == 2022 and i == "UKR-CRI"): out[i] = {"occupied_by": None}
    for i, mw in T.PLANTS.items():
        if mw[t]: out.setdefault(i, {})["plants_mw"] = REG[i]["plants_mw"] | {"nuclear": mw[t]}
    return out


def network(y):
    t, out = T.YEARS.index(y), {}
    sealed, half = set(T.SEALED[y].split()), set(T.HALF.split())
    for e in EDGES:
        name, mode, cap = e.get("name_en") or "", e["mode"], None
        a, b = sorted((e["a"][:3], e["b"][:3]))
        part = T.SEGMENTS.get((e["a"], e["b"], name), (None,) * 4)[t] if mode == "pipeline_gas" else None
        if part is not None: cap = part
        elif mode == "pipeline_gas" and name in T.PIPES: cap = T.PIPES[name][t]
        elif mode == "pipeline_oil" and name in T.OIL_PIPES: cap = T.OIL_PIPES[name][t]
        elif mode == "sea" and T.SEA.get(name): cap = T.SEA[name][t]
        elif mode in ("road", "rail"):
            if T.OPENED.get(name, 0) > y: cap = 0
            elif a != b and f"{a}-{b}" in sealed: cap = 0
            elif e.get("status") in ("closed", "restricted") and f"{a}-{b}" not in half | {"ARM-AZE", "ARM-TUR"}:
                cap = max(e["capacity"], 4 if mode == "road" else 3)
                if y == 2022:
                    if {a, b} == {"RUS", "UKR"}: cap = e["capacity"] or 1
                    elif a == b == "UKR": cap = .4
            elif e.get("status") == "closed": cap = 1 if mode == "road" else .5
        if cap is not None and cap != e["capacity"]: out["|".join((e["a"], e["b"], mode, name))] = cap
    return out


def dump(p, o, lines=False):
    p.parent.mkdir(parents=True, exist_ok=True)
    if lines: p.write_text("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in o.items()) + "\n}\n")
    else: p.write_text(json.dumps(o, ensure_ascii=False, indent=1) + "\n")


def main():
    crops = harvest()
    for y in T.YEARS:
        out, val, n = countries(y, crops)
        for k, v in T.money(y).items():
            for i, x in v.items():
                out[i]["ind"][k] = x
                if "estimated" in out[i] and k not in out[i]["estimated"]: out[i]["estimated"].append(k)
        d = OUT / str(y)
        dump(d / "countries.json", out, True)
        dump(d / "regions.json", regions(y), True)
        dump(d / "network.json", network(y))
        dump(d / "nations/setup.json", N.setup(y, REG, GOODS, C))
        for rel, o in P.build(y, LEVERS).items(): dump(d / rel, o)
        print(y, "filled in", n, "world GDP", round(sum(v["gdp_musd"] for v in val.values()) / 1e6, 1), "tn, population", round(sum(v["population"] for v in val.values()) / 1e9, 3), "bn")
        for i in "USA CHN DEU POL RUS JPN IND BRA".split():
            e = val[i]
            print("  ", i, round(e["gdp_musd"] / 1000), "bn", round(e["population"] / 1e6, 1), "m, debt", round(e["debt_gdp"], 3), "unempl.", round(e["unemployment"], 3), "infl.", round(e["inflation"], 3), "rev./exp.", round(e["gov_rev_gdp"], 3), round(e["gov_exp_gdp"], 3), "rate", out[i].get("currency", C[i]["currency"])["per_usd"])


if __name__ == "__main__": main()

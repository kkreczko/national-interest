import json, math, pathlib, statistics, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/hospitals"
STARTS = [2000, 2008, 2014, 2022, 2027]
WB = {"beds": "SH.MED.BEDS.ZS", "doctors": "SH.MED.PHYS.ZS", "nurses": "SH.MED.NUMW.P3", "money": "SH.XPD.CHEX.GD.ZS", "public": "SH.XPD.GHED.CH.ZS", "pocket": "SH.XPD.OOPC.CH.ZS"}
UNIT = {"money": 0.01, "public": 0.01, "pocket": 0.01}
ES = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data"
TABLES = {
    "es_disch": "hlth_co_disch2?format=JSON&lang=en&age=TOTAL&sex=T",
    "es_stay": "hlth_co_inpst?format=JSON&lang=en&age=TOTAL&sex=T",
    "es_dead": "hlth_cd_acdr2?format=JSON&lang=en&sex=T&age=TOTAL&unit=RT&sinceTimePeriod=2015&untilTimePeriod=2019",
    "es_grad": "hlth_rs_grd2?format=JSON&lang=en&unit=P_HTHAB",
    "es_gradold": "hlth_rs_grd?format=JSON&lang=en&unit=P_HTHAB",
    "es_phys": "hlth_rs_phys?format=JSON&lang=en&sex=T",
}
CAUSES = {
    "heart": (["I"], ["I"]), "cancer": (["C00-D48"], ["C00-D48"]), "metabolic": (["E"], ["E"]), "lungs": (["J"], ["J"]),
    "infections": (["A_B", "P"], ["A_B", "P", "O"]), "mind": (["F20-F29", "F30-F39", "F_OTH"], None), "addiction": (["F10", "F11-F19"], ["F10", "TOXICO"]),
    "injury": (["S_T"], ["V01-Y89"]), "other": (["D50-D89", "G", "H00-H59", "H60-H95", "K", "L", "M", "N", "Q", "R", "Z", "F00-F03"], ["D50-D89", "G_H", "K", "L", "M", "N", "Q", "R", "F01_F03"]),
}
SPAN = range(2015, 2020)
ISO2 = {"EL": "GRC", "UK": "GBR", "XK": "XKX"}

def fetch():
    RAW.mkdir(parents=True, exist_ok=True)
    jobs = [(f"wb_{code}.json", f"https://api.worldbank.org/v2/country/all/indicator/{code}?format=json&per_page=20000&date=1990:2026") for code in WB.values()]
    jobs += [(f"{name}.json", f"{ES}/{query}") for name, query in TABLES.items()]
    jobs.append(("wb_countries.json", "https://api.worldbank.org/v2/country?format=json&per_page=400"))
    for name, address in jobs:
        if (RAW / name).exists(): continue
        with urllib.request.urlopen(urllib.request.Request(address, headers={"User-Agent": "curl"}), timeout=120) as r: (RAW / name).write_bytes(r.read())

def series(code):
    out = {}
    for r in json.loads((RAW / f"wb_{code}.json").read_text())[1] or []:
        if r["countryiso3code"] and r["value"] is not None: out.setdefault(r["countryiso3code"], {})[int(r["date"])] = float(r["value"])
    return out

def near(s, year, reach):
    best = min(s, key=lambda y: (abs(y - year), -y), default=None)
    if best is None or abs(best - year) > reach: return None
    return statistics.median(v for y, v in s.items() if abs(y - best) <= 1)

def cube(name, field, **only):
    j = json.loads((RAW / f"{name}.json").read_text())
    names = [{v: k for k, v in j["dimension"][k]["category"]["index"].items()} for k in j["id"]]
    out = {}
    for place, value in j["value"].items():
        place, key = int(place), {}
        for k, size, label in reversed(list(zip(j["id"], j["size"], names))): key[k] = label[place % size]; place //= size
        if all(key[k] == v for k, v in only.items()): out[(key[field], key["geo"], int(key["time"]))] = value
    return out

def mean(table, codes, geo, years):
    got = [[table[(c, geo, y)] for y in years if (c, geo, y) in table] for c in codes]
    return None if any(not g for g in got) else [statistics.mean(g) for g in got]

def incomes(year):
    if year == 2027: return {c["iso3"]: c["ind"]["gdp_pc_ppp"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    return {k: v["ind"]["gdp_pc_ppp"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v}

def slope(s, year):
    known = [(y, math.log(v)) for y, v in s.items() if year - 12 <= y <= year + 1 and v > 0]
    if len(known) < 3 or known[-1][0] == known[0][0]: return None
    a, b = statistics.mean(y for y, _ in known), statistics.mean(v for _, v in known)
    return sum((y - a) * (v - b) for y, v in known) / sum((y - a) ** 2 for y, _ in known)

def need():
    out, stay, disch, dead = {}, cube("es_stay", "icd10"), cube("es_disch", "icd10"), cube("es_dead", "icd10")
    geos = sorted({k[1] for k in disch})
    for cause, (codes, graves) in CAUSES.items():
        cases, days, ratio = [], [], []
        for g in geos:
            n, d = mean(disch, codes, g, SPAN), mean(stay, codes, g, SPAN)
            if not n or not d: continue
            cases.append(sum(n))
            days.append(sum(a * b for a, b in zip(n, d)) / sum(n))
            z = mean(dead, graves, g, SPAN) if graves else None
            if z and sum(z) > 0: ratio.append(sum(n) / sum(z))
        out[cause] = {"states": len(cases), "cases": round(statistics.median(cases), 1), "stay": round(statistics.median(days), 2), "per_death": round(statistics.median(ratio), 2) if ratio else None}
    births = [v[0] for g in geos if (v := mean(disch, ["O60-O75", "O80", "O81-O84"], g, SPAN) and mean(disch, ["O"], g, SPAN))]
    out["births"] = {"states": len(births), "cases": round(statistics.median(births), 1), "stay": round(statistics.median(v[0] for g in geos if (v := mean(stay, ["O"], g, SPAN))), 2), "per_death": None}
    trend = []
    for g in geos:
        s = {y: v for (c, k, y), v in stay.items() if c == "A-T_Z" and k == g and y <= 2019}
        x = slope({y: v for y, v in s.items()}, 2019)
        if x is not None: trend.append(x)
    return out, statistics.median(trend)

def main():
    fetch()
    raw = {k: series(code) for k, code in WB.items()}
    codes = {r["iso2Code"]: r["id"] for r in json.loads((RAW / "wb_countries.json").read_text())[1]} | ISO2
    old, new = cube("es_gradold", "isco08"), cube("es_grad", "med_spec")
    grads = {"doctors": {}, "nurses": {}}
    for (what, geo, year), v in list(old.items()) + list(new.items()):
        kind = {"OC221": "doctors", "PHYS": "doctors", "OC2221_3221": "nurses", "NRS": "nurses"}.get(what)
        if kind and geo in codes: grads[kind].setdefault(codes[geo], {})[year] = v / 100
    ages = cube("es_phys", "age")
    late = [ages[("Y55-64", g, y)] / ages[("TOTAL", g, y)] for (a, g, y) in ages if a == "Y55-64" and y in SPAN and ages.get(("TOTAL", g, y))]
    leave = statistics.median(late) / 10
    out = {"fields": list(WB) + ["new_doctors", "new_nurses"], "leave": round(leave, 5), "starts": {}}
    out["need"], shorter = need()
    out["shorter"] = round(shorter, 5)
    gaps = {}
    for start in STARTS:
        money = incomes(start)
        year = min(start, 2024)
        table = {iso: {} for iso in money}
        for k in WB:
            for iso in money:
                v = near(raw[k].get(iso, {}), year, 12)
                if v is not None: table[iso][k] = v * UNIT.get(k, 1.0)
        for k in WB:
            known = [(math.log(money[i]), t[k]) for i, t in table.items() if k in t]
            for iso, t in table.items():
                if k in t: continue
                gaps.setdefault(str(start), {}).setdefault(k, []).append(iso)
                x = math.log(money[iso])
                t[k] = statistics.median(v for _, v in sorted(known, key=lambda q: abs(q[0] - x))[:15])
        for k in ("doctors", "nurses"):
            growth = {iso: slope(raw[k].get(iso, {}), year) for iso in money}
            usual = statistics.median(v for v in growth.values() if v is not None)
            for iso, t in table.items():
                v = near(grads[k].get(iso, {}), year, 4)
                path = t[k] * (leave + min(max(growth[iso] if growth[iso] is not None else usual, 0.0), 0.06))
                if v is None or v < 0.5 * path:
                    gaps.setdefault(str(start), {}).setdefault(f"new_{k}", []).append(iso)
                    v = path
                t[f"new_{k}"] = v
        out["starts"][str(start)] = {iso: [float(f"{t[k]:.4g}") for k in out["fields"]] for iso, t in table.items()}
    out["filled"] = {y: {k: sorted(v) for k, v in g.items()} for y, g in gaps.items()}
    text = json.dumps(out, separators=(",", ":")).replace('},"', '},\n"').replace('],"', '],\n"')
    (ROOT / "data/society/hospitals.json").write_text(text + "\n")
    print(len(text), json.dumps(out["need"], indent=0), out["leave"], out["shorter"], {y: {k: len(v) for k, v in g.items()} for y, g in gaps.items()})

if __name__ == "__main__": main()

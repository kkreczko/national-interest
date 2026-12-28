import json, pathlib, statistics, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/roads"
STARTS = [2000, 2008, 2014, 2022, 2027]
FILES = {"wb_road_deaths": "SH.STA.TRAF.P5?date=2000:2024", "wb_income": "NY.GDP.PCAP.PP.KD?date=2000:2024"}


def series(name):
    path = RAW / f"{name}.json"
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        ask = urllib.request.Request(f"https://api.worldbank.org/v2/country/all/indicator/{FILES[name]}&format=json&per_page=20000", headers={"User-Agent": "curl"})
        path.write_bytes(urllib.request.urlopen(ask, timeout=120).read())
    out = {}
    for x in json.loads(path.read_text())[1]:
        if x["value"] is not None and x["countryiso3code"]:
            out.setdefault(x["countryiso3code"], {})[int(x["date"])] = x["value"]
    return out


def near(row, year):
    return row[min(row, key=lambda y: (abs(y - year), y))] if row else None


deaths, income = series("wb_road_deaths"), series("wb_income")
states = [x["iso3"] for x in json.loads((ROOT / "data/world/countries.json").read_text())]
starts, filled = {}, {}
for year in STARTS:
    known = {k: near(deaths[k], year) for k in states if deaths.get(k) and near(deaths[k], year) > 0}
    ranked = sorted((near(income[k], year), v) for k, v in known.items() if income.get(k))
    table = {}
    for k in states:
        if k in known:
            table[k] = round(known[k], 2)
            continue
        mine = near(income.get(k), year)
        pool = sorted(ranked, key=lambda x: abs(x[0] - mine))[:15] if mine else ranked
        table[k] = round(statistics.median(v for _, v in pool), 2)
        filled.setdefault(k, []).append(year)
    starts[str(year)] = table
out = {
    "sources": {"read": {"starts": "World Bank SH.STA.TRAF.P5, nearest year from 2000 to 2019; the states in filled, without a record or with no death in that year, take the median of the fifteen of nearest income"}},
    "filled": filled,
    "starts": starts,
}
(ROOT / "data/society/roads.json").write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
print({y: (len(t), round(statistics.median(t.values()), 1)) for y, t in starts.items()}, "filled", len(filled))

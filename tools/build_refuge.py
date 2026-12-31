import csv, itertools, json, pathlib, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/refugees"
TOTALS = "https://data.humdata.org/dataset/74cdbe77-0a0b-441b-9535-bacc263be2a8/resource/b51b8c0e-494d-488b-98d5-a70fd9451b90/download/end_year_population_totals_residing_world.csv"
UNION = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/{}?format=JSON&citizen=UA&sex=T&age=TOTAL&sinceTimePeriod=2025-01"
AGES = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/migr_asytpsm?format=JSON&citizen=UA&sex=T&geo=PL&geo=SK&sinceTimePeriod=2026-01"
PEOPLE = "https://api.unhcr.org/population/v1/demographics/?limit=5&year={}&coo=SYR&coa=TUR"
STARTS = {"2000": "1999", "2008": "2007", "2014": "2013", "2022": "2021", "2027": "2026"}
WHOLE = {"2026": "2025"}
KEPT = 100
ISO = {"EL": "GRC", "UK": "GBR"}
BEYOND = {
    ("POL", "UKR"): {"starts": ["2027"], "active": 0.86, "jobless": 0.1163},
    ("SVK", "UKR"): {"starts": ["2027"], "active": 0.64, "jobless": 0.0781},
    ("TUR", "SYR"): {"starts": ["2014", "2022", "2027"], "active": 0.475, "jobless": 0.131},
}
AGED = {"2013": "2021", "2021": "2021", "2026": "2025"}
SOURCES = {
    "read": {
        "starts": "UNHCR, pairs of a hundred people and more; Eurostat, Ukrainians of 2027 in the states it covers",
        "beyond.2027.POL, beyond.2027.SVK": "the recorded population leaves them out: Eurostat, EUROPOP2025, annex 1, table 3; grown: Eurostat, migr_asytpsm by age",
        "beyond.2027.POL.UKR.active, beyond.2027.POL.UKR.jobless": "76% at work, 10% looking for work, 14% neither, August and September 2025: UNHCR survey in Deloitte, Analysis of the impact of refugees from Ukraine on the economy of Poland, 2026, chart 7",
        "beyond.2027.SVK.UKR.active, beyond.2027.SVK.UKR.jobless": "59% at work and 5% looking for work: UNHCR, Slovakia, Socio-Economic Insights Survey 2025",
        "beyond.2014.TUR.SYR.active, beyond.2014.TUR.SYR.jobless, beyond.2022.TUR.SYR.active, beyond.2022.TUR.SYR.jobless, beyond.2027.TUR.SYR.active, beyond.2027.TUR.SYR.jobless": "labour force survey of 2017 in Pinedo Caro, Syrian Refugees in the Turkish Labour Market, ILO 2020, table 1, taken for every start",
    },
    "second_hand": {"beyond.2014.TUR, beyond.2022.TUR, beyond.2027.TUR": "the population of TurkStat leaves out Syrians under temporary protection: the note on scope of its yearly release, seen in an extract; grown: UNHCR by age, for 2014 the ages of 2021"},
}


def fetch(name, url):
    path = RAW / name
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        path.write_bytes(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "curl"})).read())
    return path


def record():
    out = {}
    with fetch("totals.csv", TOTALS).open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            n = int(float(r["Refugees"] or 0))
            if n: out.setdefault(r["Year"], {})[r["Country of Asylum Code"], r["Country of Origin Code"]] = n
    return out


def cube(path):
    j = json.loads(path.read_text())
    names = [sorted(j["dimension"][i]["category"]["index"], key=j["dimension"][i]["category"]["index"].get) for i in j["id"]]
    for n, key in enumerate(itertools.product(*names)):
        v = j["value"].get(str(n))
        if v is not None: yield dict(zip(j["id"], key)), v


def sheltered(two):
    stock, came = {}, {}
    for k, v in cube(fetch("shelter_stock.json", UNION.format("migr_asytpsm"))): stock.setdefault(k["geo"], {})[k["time"]] = v
    for k, v in cube(fetch("shelter_first.json", UNION.format("migr_asytpfm"))): came.setdefault(k["geo"], {})[k["time"]] = v
    out = {}
    for geo, months in stock.items():
        host = ISO.get(geo) or two.get(geo)
        if not host or not came.get(geo): continue
        last = max(months)
        year = [came[geo][m] for m in sorted(came[geo])[-12:]]
        if last >= "2026-06" and months[last] >= KEPT: out[host] = (months[last], round(sum(year) * 12 / len(year)), last)
    return out


def grown(year, host, home):
    if home == "UKR":
        geo, rows = {"POL": "PL", "SVK": "SK"}[host], {}
        for k, v in cube(fetch("shelter_ages.json", AGES)):
            if k["geo"] == geo: rows.setdefault(k["time"], {})[k["age"]] = v
        b = rows[max(rows)]
        return (b["Y14-17"] * 3 / 4 + b["Y18-34"] + b["Y35-64"]) / b["TOTAL"]
    b = json.loads(fetch(f"ages_{AGED[year]}.json", PEOPLE.format(AGED[year])).read_text())["items"][0]
    both = {k: int(b[f"f_{k}"]) + int(b[f"m_{k}"]) for k in ("0_4", "5_11", "12_17", "18_59", "60")}
    return (both["12_17"] / 2 + both["18_59"]) / sum(both.values())


def countries(start):
    path = ROOT / ("data/world/countries.json" if start == "2027" else f"data/scenarios/{start}/countries.json")
    rows = json.loads(path.read_text())
    return rows if isinstance(rows, list) else [{"iso3": k, **(v or {})} for k, v in rows.items()]


def main():
    book, out, beyond, at = record(), {}, {}, {}
    every = countries("2027")
    names = {x["iso3"] for x in every}
    union = sheltered({x["iso2"]: x["iso3"] for x in every})
    for start, year in STARTS.items():
        states, table, lost = names | {x["iso3"] for x in countries(start)}, {}, {}
        past, last = book[str(int(year) - 10)], WHOLE.get(year, year)
        end, before = book[last], book[str(int(last) - 1)]
        for (into, home), n in sorted(book[year].items()):
            if into == home: continue
            if into in states and home in states and n >= KEPT:
                table.setdefault(into, {})[home] = [n, past.get((into, home), 0), max(0, end.get((into, home), 0) - before.get((into, home), 0))]
            else:
                key = home if home not in states else into if into not in states else "small"
                lost[key] = lost.get(key, 0) + n
        if start == "2027":
            for host, (n, came, month) in union.items(): table.setdefault(host, {})["UKR"] = [n, past.get((host, "UKR"), 0), came]
        out[start] = table
        held = sum(x[0] for v in table.values() for x in v.values())
        print(start, year, "pairs", sum(map(len, table.values())), "held", held, "of", sum(book[year].values()), "left out", sorted(lost.items(), key=lambda x: -x[1])[:6])
        for (host, home), w in BEYOND.items():
            if start in w["starts"]: beyond.setdefault(start, {}).setdefault(host, {})[home] = {"grown": round(grown(year, host, home), 4), "active": w["active"], "jobless": w["jobless"]}
    head = {
        "source": "UNHCR Refugee Population Statistics Database, refugees under its mandate by state of asylum and of origin; Ukrainians of 2027 in the states Eurostat covers: migr_asytpsm and migr_asytpfm",
        "at": {**{k: f"end of {v}" if v != "2026" else "middle of 2026" for k, v in STARTS.items()}, "shelter": max(x[2] for x in union.values())},
        "sources": SOURCES,
    }
    text = json.dumps({**head, "beyond": beyond, "starts": out}, separators=(",", ":")).replace("},\"", "},\n\"")
    (ROOT / "data/society/refugees.json").write_text(text + "\n")
    print("Eurostat", {k: v for k, v in sorted(union.items(), key=lambda x: -x[1][0])})
    print("beyond", beyond)


main()

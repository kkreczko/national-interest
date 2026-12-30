import csv, json, pathlib, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/refugees"
FILE = "totals.csv"
URL = "https://data.humdata.org/dataset/74cdbe77-0a0b-441b-9535-bacc263be2a8/resource/b51b8c0e-494d-488b-98d5-a70fd9451b90/download/end_year_population_totals_residing_world.csv"
STARTS = {"2000": "1999", "2008": "2007", "2014": "2013", "2022": "2021", "2027": "2026"}
KEPT = 100


def record():
    path = RAW / FILE
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        path.write_bytes(urllib.request.urlopen(urllib.request.Request(URL, headers={"User-Agent": "curl"})).read())
    out = {}
    with path.open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            n = int(float(r["Refugees"] or 0))
            if n: out.setdefault(r["Year"], {})[r["Country of Asylum Code"], r["Country of Origin Code"]] = n
    return out


def names(start):
    path = ROOT / ("data/world/countries.json" if start == "2027" else f"data/scenarios/{start}/countries.json")
    rows = json.loads(path.read_text())
    return {x["iso3"] for x in rows} if isinstance(rows, list) else set(rows)


def main():
    book, out = record(), {}
    every = names("2027")
    for start, year in STARTS.items():
        states, table, lost = every | names(start), {}, {}
        for (into, home), n in sorted(book[year].items()):
            if into == home: continue
            if into in states and home in states and n >= KEPT: table.setdefault(into, {})[home] = n
            else: lost[home if home not in states else into if into not in states else "small"] = lost.get(home if home not in states else into if into not in states else "small", 0) + n
        out[start] = table
        held = sum(map(sum, (v.values() for v in table.values())))
        print(start, year, "pairs", sum(map(len, table.values())), "held", held, "of", sum(book[year].values()), "left out", sorted(lost.items(), key=lambda x: -x[1])[:6])
    head = {"source": "UNHCR Refugee Population Statistics Database, refugees under its mandate by state of asylum and of origin", "at": {k: f"end of {v}" if v != "2026" else "middle of 2026" for k, v in STARTS.items()}, "sources": {"read": {"starts": "UNHCR, pairs of a hundred people and more"}}}
    text = json.dumps({**head, "starts": out}, separators=(",", ":")).replace('},"', '},\n"')
    (ROOT / "data/society/refugees.json").write_text(text + "\n")


main()

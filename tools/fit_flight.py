import collections, csv, json, math, pathlib, random, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw"
EVENTS = RAW / "homewar/ucdp/GEDEvent_v26_1.csv"
PEOPLE = RAW / "audit/wb_SP.POP.TOTL.json"
STOCK = "https://api.unhcr.org/population/v1/population/?limit=10000&page=1&yearFrom=1989&yearTo=2025&coo_all=true"
NAMES = {"DR Congo (Zaire)": "COD", "Russia (Soviet Union)": "RUS", "Serbia (Yugoslavia)": "SRB", "Bosnia-Herzegovina": "BIH", "Yemen (North Yemen)": "YEM", "Syria": "SYR", "Iran": "IRN", "Turkey": "TUR", "Myanmar (Burma)": "MMR", "Ivory Coast": "CIV", "Congo": "COG", "Cambodia (Kampuchea)": "KHM", "Tanzania": "TZA", "Venezuela": "VEN", "Bolivia": "BOL", "Central African Republic": "CAF", "Moldova": "MDA"}
FIGHTER = [0, 1, 2, 3, 5, 7, 10, 14, 20, 30, 40, 52, 70, 100]
CIVILIAN = [20, 30, 40, 55, 70, 85, 100, 125, 150, 200, 300]
LEAST = 1000
KINDS = ("1", "3")
FLOOR = 1e4


def number(x):
    return float(x) if str(x).replace(".", "").isdigit() else 0.0


def stocks():
    path = RAW / "refugees/origin_1.json"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(urllib.request.urlopen(urllib.request.Request(STOCK, headers={"User-Agent": "curl"})).read())
    out, names = collections.defaultdict(dict), dict(NAMES)
    for x in json.loads(path.read_text())["items"]:
        out[x["coo_iso"]][x["year"]] = [number(x[k]) for k in ("refugees", "idps", "returned_refugees", "returned_idps")]
        names.setdefault(x["coo_name"], x["coo_iso"])
    return out, names


def killed(names):
    csv.field_size_limit(10**9)
    out = collections.defaultdict(lambda: [0.0] * 4)
    with EVENTS.open(encoding="utf-8") as f:
        for r in csv.DictReader(f):
            home = names.get(r["country"])
            if not home: continue
            z = out[home, int(r["year"])]
            kind = r["type_of_violence"]
            if kind not in KINDS: continue
            z[0] += number(r["deaths_a"]) + number(r["deaths_b"])
            z[1] += number(r["deaths_civilians"])
            z[2] += number(r["deaths_unknown"])
            if kind == "1": z[3] += number(r["best"])
    return out


def rows():
    stock, names = stocks()
    people = collections.defaultdict(dict)
    for x in json.loads(PEOPLE.read_text())[1]:
        if x["value"]: people[x["countryiso3code"]][int(x["date"])] = float(x["value"])
    out = []
    for (home, year), (men, folk, unknown, battle) in sorted(killed(names).items()):
        a, b = stock.get(home, {}).get(year - 1), stock.get(home, {}).get(year)
        if home == "PSE" or year < 1993 or battle < LEAST or not a or not b or not people[home]: continue
        fled = max(0, b[0] - a[0] + b[2]) + max(0, b[1] - a[1] + b[3])
        if not fled: continue
        here = people[home].get(year) or people[home][max(people[home])]
        spent = min(1, max(0.03, 1 - a[0] / (here + a[0]) / 0.35)) * min(1, max(0, 1 - a[1] / here / 0.6))
        part = men / max(1, men + folk)
        out.append((home, year, (men + part * unknown) * spent, (folk + (1 - part) * unknown) * spent, fled))
    return out


def miss(list_, a, b):
    return sum(math.log((x[4] + FLOOR) / (a * x[2] + b * x[3] + FLOOR)) ** 2 for x in list_)


def best(list_):
    return min((miss(list_, a, b), a, b) for a in FIGHTER for b in CIVILIAN)[1:]


def main():
    r = rows()
    a, b = best(r)
    ratio = b / max(a, 1e-9)
    level = sum(x[4] for x in r) / sum(x[2] + ratio * x[3] for x in r)
    print(f"{len(r)} state-years; best fit of logarithms {a} and {b}; without Ukraine {best([x for x in r if x[0] != 'UKR'])}")
    print(f"at the total of the record: fighter {level:.1f}, civilian {level * ratio:.1f}")
    for x in r:
        if x[0] == "UKR" and x[1] > 2021: print(x[1], "fled", round(x[4]), "fitted", round(level * (x[2] + ratio * x[3])))
    random.seed(1)
    homes, draws = sorted({x[0] for x in r}), []
    for _ in range(200):
        pick = [random.choice(homes) for _ in homes]
        draws.append(best([x for c in pick for x in r if x[0] == c]))
    for k, name in enumerate(("fighter", "civilian")): print(name, "5, 50, 95%:", [sorted(d[k] for d in draws)[i] for i in (10, 100, 190)])


main()

import csv, gzip, json, math, pathlib, statistics, sys
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from country_common import FOLD

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/people"
STARTS = [2000, 2008, 2014, 2022, 2027]
WINDOW = 3
FIELDS = ["men", "women", "dying_men", "dying_women", "births", "sons", "girls", "enrolled", "planned"]
KEPT = 2000


def rows(name):
    opener = gzip.open if name.endswith(".gz") else open
    with opener(RAW / name, "rt", encoding="utf-8-sig") as f: yield from csv.DictReader(f)


def iso(r): return "KOS" if r["Location"].startswith("Kosovo") else r["ISO3_code"]


def incomes(year):
    if year == 2027: return {c["iso3"]: c["ind"]["gdp_pc_ppp"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    return {k: v["ind"]["gdp_pc_ppp"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v}


def short(x): return round(float(f"{x:.3g}"))


def bank(name):
    out = {}
    for r in json.loads((RAW / "wb" / f"{name}.json").read_text())[1]:
        if r["value"] is not None: out.setdefault({"XKX": "KOS"}.get(r["countryiso3code"], r["countryiso3code"]), {})[int(r["date"])] = float(r["value"]) / 100
    return out


def at(d, year):
    if not d: return None
    if year in d: return d[year]
    lo, hi = max((y for y in d if y < year), default=None), min((y for y in d if y > year), default=None)
    if lo is None or hi is None: return d[hi if lo is None else lo]
    return d[lo] + (d[hi] - d[lo]) * (year - lo) / (hi - lo)


def taught(d, year):
    if not d: return None
    first = min(d)
    return min(at(d, max(year, first)), 1.0) * max(0.0, 1.0 - max(0, first - year) * 0.04)


def life_tables(states):
    dying = {}
    for name in ("lt1950.csv.gz", "lt2024.csv.gz"):
        for r in rows(name):
            k, y = iso(r), int(r["Time"])
            if k not in states or r["Sex"] == "Total" or not min(STARTS) - WINDOW <= y <= max(STARTS) + WINDOW: continue
            a = int(r["AgeGrpStart"])
            dying.setdefault((k, r["Sex"]), {}).setdefault(0 if a == 0 else 1 if a == 1 else a // 5 + 1, {})[y] = float(r["mx"])
    return dying


def pyramids(states):
    out = {}
    for r in rows("age5.csv.gz"):
        k, y = iso(r), int(r["Time"])
        if k not in states or r["Variant"] != "Medium" or not min(STARTS) - 1 <= y <= max(STARTS): continue
        x = out.setdefault((k, y), [[0.0] * 21, [0.0] * 21])
        a = min(int(r["AgeGrpStart"]) // 5, 20)
        x[0][a] += float(r["PopMale"])
        x[1][a] += float(r["PopFemale"])
    return out


def mothers(states):
    out = {}
    for r in rows("fert5.csv.gz"):
        k, y = iso(r), int(r["Time"])
        if k in states and r["Variant"] == "Medium" and y in STARTS: out.setdefault((k, y), [0.0] * 7)[min(max(int(r["AgeGrpStart"]) // 5 - 3, 0), 6)] += float(r["ASFR"])
    return out


def codes(states):
    code, sons, size = {}, {}, {}
    fold = {x: k for k, v in FOLD.items() for x in v}
    for r in rows("wpp.csv.gz"):
        k = iso(r)
        if not k or r["Variant"] != "Medium": continue
        k = fold.get(k, k)
        if k not in states: continue
        code[r["LocID"]] = k
        if iso(r) == k and int(r["Time"]) in STARTS:
            sons[k, int(r["Time"])] = float(r["SRB"])
            size[k, int(r["Time"])] = float(r["TPopulation1July"])
    return code, sons, size


def stocks(code):
    out = {}
    for r in rows("ims.csv"):
        a, b = code.get(r["origin_code"]), code.get(r["destination_code"])
        if a is None or b is None or a == b or r["origin_is_aggregate"] == "true" or r["destination_is_aggregate"] == "true": continue
        key = (b, a)
        out.setdefault(key, {}).setdefault(int(r["year"]), 0.0)
        out[key][int(r["year"])] += float(r["migrants"] or 0)
    return out


def main():
    states = set(incomes(2027))
    dying, people, births, (code, sons, size) = life_tables(states), pyramids(states), mothers(states), codes(states)
    girls, planned = bank("SE.SEC.ENRR.FE"), bank("SP.DYN.CONM.ZS")
    out, filled = {"fields": FIELDS, "best": {}, "starts": {}}, {}
    for start in STARTS:
        money = incomes(start)
        table = {}
        for k in sorted(money):
            t = table[k] = {}
            both = [[(a + b) / 2 for a, b in zip(people[k, start - 1][s], people[k, start][s])] for s in (0, 1)]
            total = sum(map(sum, both))
            t["men"], t["women"] = ([round(x / total * 1e5, 1) for x in v] for v in both)
            for s, name in (("Male", "dying_men"), ("Female", "dying_women")):
                t[name] = [statistics.median(v for y, v in dying[k, s][a].items() if abs(y - start) <= WINDOW) * 1e6 for a in range(22)]
            t["births"] = [round(x, 1) for x in births[k, start]]
            t["sons"] = round(sons[k, start], 1)
            if k in girls:
                t["girls"] = [round(sum(taught(girls[k], start - a - i + 15) for i in range(5)) / 5, 3) for a in range(15, 50, 5)]
                t["enrolled"] = round(min(at(girls[k], min(start, 2025)), 1.0), 3)
            if k in planned: t["planned"] = round(at(planned[k], min(start, 2025)), 3)
        for f in ("girls", "enrolled", "planned"):
            known = [(math.log(money[k]), t[f]) for k, t in table.items() if f in t]
            for k, t in table.items():
                if f in t: continue
                filled.setdefault(str(start), {}).setdefault(f, []).append(k)
                near = [v for _, v in sorted(known, key=lambda q: abs(q[0] - math.log(money[k])))[:15]]
                t[f] = [round(statistics.median(v), 3) for v in zip(*near)] if f == "girls" else round(statistics.median(near), 3)
        large = [k for k in table if size[k, start] > 1000]
        out["best"][str(start)] = [[short(sum(sorted(table[k][name][a] for k in large)[:5]) / 5) for a in range(22)] for name in ("dying_men", "dying_women")]
        for t in table.values():
            for name in ("dying_men", "dying_women"): t[name] = [short(x) for x in t[name]]
        out["starts"][str(start)] = {k: [t[f] for f in FIELDS] for k, t in table.items()}
    out["filled"] = filled
    text = json.dumps(out, separators=(",", ":")).replace(']],"', ']],\n"').replace('],"', '],\n"')
    (ROOT / "data/society/people.json").write_text(text + "\n")
    print("people.json", len(text), {y: {f: len(v) for f, v in x.items()} for y, x in filled.items()})

    pair, kin = stocks(code), {"starts": {}}
    years = [1990, 1995, 2000, 2005, 2010, 2015, 2020, 2024]
    for start in STARTS:
        here = kin["starts"][str(start)] = {}
        money, end = incomes(start), min(start, 2024)
        lo, hi = max(y for y in years if y < end), min(y for y in years if y >= end)
        for (into, home), v in pair.items():
            if into not in money or home not in money: continue
            now, was = at(v, end), at(v, max(end - 10, 1990))
            if now < KEPT: continue
            here.setdefault(into, {})[home] = [short(now), short(max(was, 1.0))]
    text = json.dumps(kin, separators=(",", ":")).replace(']},"', ']},\n"')
    (ROOT / "data/society/kin.json").write_text(text + "\n")
    print("kin.json", len(text), {y: (sum(map(len, v.values())), sum(x[0] for d in v.values() for x in d.values())) for y, v in kin["starts"].items()})


if __name__ == "__main__": main()

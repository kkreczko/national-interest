import collections, csv, io, json, pathlib, sys, urllib.request, zipfile

from build_accounts import STARTS
from build_energy import states
from country_common import RAW, ROOT, absent, m49_map

FILE = ROOT / "data/world/harvests.json"
KEPT = json.loads(FILE.read_text())
RULES = KEPT["rules"]
GROUPS = {str(i): g for g, items in RULES["groups"].items() for i in items}
MADE, WORTH, WORLD = "Production_Crops_Livestock", "Value_of_Production", "001"
URL = "https://bulks-faostat.fao.org/production/{}_E_All_Data_(Normalized).zip"
FIELDS = {("Production", "t"): "tonnes", ("Area harvested", "ha"): "area"}
INTERNATIONAL, DOLLARS = "152", "58"


def fetch(names=(MADE, WORTH)):
    for name in names:
        path = RAW / f"fao/{name}.zip"
        if path.exists(): continue
        path.parent.mkdir(parents=True, exist_ok=True)
        part = path.with_suffix(".part")
        part.write_bytes(urllib.request.urlopen(urllib.request.Request(URL.format(name).replace(" ", "%20"), headers={"User-Agent": "curl"}), timeout=600).read())
        part.rename(path)


def rows(name):
    z = zipfile.ZipFile(RAW / f"fao/{name}.zip")
    first = min(STARTS) - RULES["years"]
    for r in csv.DictReader(io.TextIOWrapper(z.open(f"{name}_E_All_Data_(Normalized).csv"), "utf-8", errors="replace")):
        if r["Value"] and int(r["Year"]) >= first: yield r, r["Item Code"], r["Area Code (M49)"].strip("'").zfill(3), int(r["Year"]), float(r["Value"])


def read():
    made, whole, worth = {"tonnes": {}, "area": {}}, collections.Counter(), collections.Counter()
    fresh = {i: [0, 0] for i in RULES["fresh"]}
    for r, item, area, year, v in rows(MADE):
        field = FIELDS.get((r["Element"], r["Unit"]))
        if item not in GROUPS or not field: continue
        made[field].setdefault((area, item), {})[year] = (v, r["Flag"])
        if area == WORLD and field == "tonnes": whole[item] += v
    twin = {str(v): k for k, v in RULES["alive"].items()}
    for r, item, area, year, v in rows(WORTH):
        if area == WORLD and r["Element Code"] == INTERNATIONAL: worth[twin.get(item, item)] += v
        if area in RULES["fresh"].get(item, []) and r["Element Code"] == DOLLARS and (tonnes := made["tonnes"].get((area, item), {}).get(year)):
            fresh[item][0] += v
            fresh[item][1] += tonnes[0]
    return made, {i: worth[i] / whole[i] * 1000 for i in GROUPS if worth[i] and whole[i]} | {i: a / b * 1000 for i, (a, b) in fresh.items()}


def mean(d, years):
    v = [d[y][0] for y in years if y in d]
    return sum(v) / len(v) if v else 0


def places(start, here):
    names = json.loads((RAW / "ne/ne_10m_admin_0_countries.geojson").read_text())["features"]
    own = {a.zfill(3): i for a, i in m49_map({f["properties"]["ADM0_A3"]: f["properties"] for f in names}, here).items() if i in here}
    return own | {a: i for a, i in RULES["areas"].items() if i in here}


def shares(table, item, heirs, own):
    codes = {i: next(a for a, x in own.items() if x == i) for i in heirs}
    after = {i: mean(table.get((a, item), {}), RULES["parts"]) for i, a in codes.items()}
    total = sum(after.values())
    return {i: v / total for i, v in after.items()} if total else {}


def build():
    fetch()
    made, price = read()
    starts, marks = {}, {}
    for start in STARTS:
        window = range(start - RULES["years"], start)
        if start == STARTS[-1]: window = range(RULES["last"] - RULES["years"] + 1, RULES["last"] + 1)
        gone = set(absent(start))
        here = {i for i in states(start) if i not in gone}
        own = places(start, here)
        out = {i: collections.defaultdict(lambda: collections.Counter()) for i in here}
        guessed = collections.defaultdict(set)

        def add(iso, item, field, v, official):
            if v <= 0: return
            g = out[iso][GROUPS[item]]
            g[field] += v / 1000
            if field == "tonnes":
                g["value"] += v * price.get(item, 0) / 1e6
                g["read"] += v * price.get(item, 0) / 1e6 * official
        for field, table in made.items():
            for (area, item), d in table.items():
                if area in own:
                    seen = [y for y in window if y in d]
                    if seen: add(own[area], item, field, mean(d, seen), sum(d[y][1] == "A" for y in seen) / len(seen))
            for area, all_heirs in RULES["merged"].items():
                heirs = [i for i in all_heirs if i in here]
                for item in GROUPS:
                    d = table.get((area, item), {})
                    seen = [y for y in window if y in d]
                    codes = [a for a, i in own.items() if i in heirs]
                    if not seen or not heirs or any((a, x) in table and any(y in table[a, x] for y in window) for a in codes for x in GROUPS): continue
                    cut = shares(table, item, heirs, own) if len(heirs) > 1 else {heirs[0]: 1}
                    for i, k in cut.items():
                        add(i, item, field, mean(d, seen) * k, 0 if len(heirs) > 1 else sum(d[y][1] == "A" for y in seen) / len(seen))
                        if len(heirs) > 1: guessed[i].add(area)
        starts[str(start)] = {}
        for iso in sorted(here):
            row = {}
            for g in RULES["groups"]:
                v = out[iso].get(g)
                if not v or v["tonnes"] < RULES["least"]: continue
                row[g] = {"tonnes": round(v["tonnes"], 3)} | ({"area": round(v["area"], 3)} if v["area"] else {}) | {"value": round(v["value"], 3), "official": round(v["read"] / v["value"], 2) if v["value"] else 0}
            if not row: continue
            starts[str(start)][iso] = row
            words = f"FAOSTAT, crops and livestock products, mean of {window[0]} to {window[-1]}"
            kind = "read"
            if guessed[iso]: words, kind = words + ", the joint figure of the states then counted together, divided as in " + f"{RULES['parts'][0]} to {RULES['parts'][-1]}", "estimate"
            marks.setdefault(kind, {}).setdefault(words, []).append(f"starts.{start}.{iso}")
    return starts, {k: {", ".join(p): w for w, p in v.items()} for k, v in marks.items()}, price


def main():
    starts, marks, price = build()
    head = {k: KEPT[k] for k in ("unit", "rules")} | {"price": {i: round(price[i], 1) for i in GROUPS if i in price}}
    marks["read"] = {"price": "FAOSTAT, value of agricultural production in constant international dollars of 2014-2016, world, over the world's tonnes; dollars a tonne by item", "rules.alive, rules.groups": "item codes of FAOSTAT"} | marks.get("read", {})
    marks["estimate"] = {k: KEPT["sources"]["estimate"][k] for k in ("price.667", "rules.years", "rules.least", "rules.parts")} | marks.get("estimate", {})
    body = ",\n".join(f'"{y}": {{\n' + ",\n".join(f"{json.dumps(i)}: {json.dumps(r)}" for i, r in rows_.items()) + "\n}" for y, rows_ in starts.items())
    FILE.write_text("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v)}" for k, v in head.items()) + ',\n"starts": {\n' + body + '\n},\n"sources": ' + json.dumps(marks) + "\n}\n")
    print("without a price:", [i for i in GROUPS if i not in price])
    for y, d in starts.items(): print(y, len(d), "states", {g: round(sum(r[g]["value"] for r in d.values() if g in r) / 1000) for g in RULES["groups"]}, "bn international dollars; none:", sorted(set(states(int(y))) - set(d)))


if __name__ == "__main__": main()

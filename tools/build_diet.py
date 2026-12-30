import collections, json

import build_harvests as H
from build_accounts import STARTS
from build_energy import states
from country_common import ROOT, absent, series

FILE = ROOT / "data/world/diet.json"
KEPT = json.loads(FILE.read_text())
RULES = KEPT["rules"]
NEW, OLD = "FoodBalanceSheets", "FoodBalanceSheetsHistoric"
FLOWS = {"Domestic supply quantity": "use", "Food": "food", "Feed": "feed", "Production": "output", "Import quantity": "imports", "Export quantity": "exports", "Food supply (kcal/capita/day)": "kcal"}
ITEMS = {i: g for g, d in RULES["items"].items() for i in d}
CURRENT = "57"
ALL = "2901"


def balance(name, first, last):
    out = {}
    H.fetch((name,))
    for r, item, area, year, v in H.rows(name):
        flow = FLOWS.get(r["Element"])
        if flow and first <= year <= last and (item in ITEMS or item == ALL and flow == "kcal"): out.setdefault((area, item, flow), {})[year] = (v, r["Flag"])
    return out


def window(start): return range(RULES["last"] - RULES["years"] + 1, RULES["last"] + 1) if start == STARTS[-1] else range(start - RULES["years"], start)


def prices():
    whole = json.loads(H.FILE.read_text())["price"]
    return {i: whole[str(of)] for d in RULES["items"].values() for i, of in d.items() if of}


def ate(start, book, price):
    here = {i for i in states(start) if i not in set(absent(start))}
    own, years = H.places(start, here), window(start)
    out = {i: collections.defaultdict(collections.Counter) for i in here}
    whole = RULES["primary"]["both"] | (RULES["primary"]["old"] if years[-1] < RULES["turn"] else {})
    for (area, item, flow), d in book.items():
        if area not in own or not any(y in d for y in years): continue
        v = H.mean(d, [y for y in years if y in d])
        if item == ALL:
            if own[area] not in out or area != main(own, own[area]): continue
            out[own[area]]["all"]["kcal"] = v
            continue
        g = out[own[area]][ITEMS[item]]
        if flow == "kcal":
            if area == main(own, own[area]): g["kcal"] += v
            continue
        v *= whole.get(item, 1)
        g[flow] += v
        if flow in ("use", "output", "imports", "exports"): g["value." + flow] += v * price.get(item, 0) / 1000
    rows = {}
    for iso in sorted(here):
        row = {}
        for g in RULES["items"]:
            v = out[iso].get(g)
            if not v or v["use"] <= 0: continue
            row[g] = {k: round(v[k], 2) for k in ("use", "food", "feed", "output", "imports", "exports") if v[k]} | ({"kcal": round(v["kcal"])} if v["kcal"] else {}) | ({"value": [round(v["value." + k], 2) for k in ("use", "output", "imports", "exports")]} if v["value.use"] else {})
        if row: rows[iso] = row | ({"kcal": round(out[iso]["all"]["kcal"])} if out[iso]["all"]["kcal"] else {})
    return rows


def main(own, iso): return min((a for a, i in own.items() if i == iso), key=lambda a: (a not in RULES["mainland"], a))


def worth():
    book, last = {}, STARTS[-1]
    twin = {str(v): k for k, v in H.RULES["alive"].items()}
    for r, item, area, year, v in H.rows(H.WORTH):
        item = twin.get(item, item)
        if item in H.GROUPS and r["Element Code"] in (CURRENT, H.INTERNATIONAL) and (area == H.WORLD or int(r["Area Code"]) < 5000 and r["Area Code"] != "351"): book.setdefault((H.GROUPS[item], year), {}).setdefault((area, item), {})[r["Element Code"]] = v
    money = {y: v / 1e3 for y, v in series("NY.GDP.MKTP.CD")["WLD"].items()}
    out = {}
    for start in STARTS:
        years = window(last) if start == last else (start - 1, start)
        out[str(start)] = row = {}
        for g in RULES["worth"]:
            part, seen = [], []
            for y in years:
                d = book[g, y]
                known = {k: v for k, v in d.items() if k[0] != H.WORLD and CURRENT in v and v.get(H.INTERNATIONAL)}
                world = sum(v.get(H.INTERNATIONAL, 0) for k, v in d.items() if k[0] == H.WORLD)
                cover = sum(v[H.INTERNATIONAL] for v in known.values())
                part.append(100 * sum(v[CURRENT] for v in known.values()) * world / cover / money[y])
                seen.append(cover / world)
            row[g] = {"percent": round(sum(part) / len(part), 3), "priced": round(sum(seen) / len(seen), 2)}
        f = RULES["fish"][str(start)]
        row["fish"] = {"percent": round(100 * f["billion"] * 1e6 / money[f["year"]], 3)}
    return out


def build():
    price = prices()
    first = min(STARTS) - RULES["years"]
    old, new = balance(OLD, first, RULES["turn"] - 1), balance(NEW, RULES["turn"], RULES["last"])
    return {str(s): ate(s, old if window(s)[-1] < RULES["turn"] else new, price) for s in STARTS}, worth()


def run():
    starts, world = build()
    head = {k: KEPT[k] for k in ("unit", "rules")} | {"worth": world}
    read = {f"starts.{s}": f"FAOSTAT, food balances{', old method' if window(s)[-1] < RULES['turn'] else ''}, mean of {window(s)[0]} to {window(s)[-1]}" for s in STARTS} | {f"worth.{s}": "FAOSTAT, value of agricultural production in current dollars over the output of the world (World Bank), widened to the whole world by the part of the harvest that has a price; fish at first sale, from rules.fish" for s in STARTS}
    marks = {"read": {k: v for k, v in KEPT["sources"]["read"].items() if k.startswith("rules")} | read, "estimate": KEPT["sources"]["estimate"]}
    body = ",\n".join(f'"{y}": {{\n' + ",\n".join(f"{json.dumps(i)}: {json.dumps(r)}" for i, r in rows.items()) + "\n}" for y, rows in starts.items())
    FILE.write_text("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v)}" for k, v in head.items()) + ',\n"starts": {\n' + body + '\n},\n"sources": ' + json.dumps(marks) + "\n}\n")
    for y, d in starts.items(): print(y, len(d), "states;", {g: (v["percent"], v.get("priced")) for g, v in world[y].items()})


if __name__ == "__main__": run()

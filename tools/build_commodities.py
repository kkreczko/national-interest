import csv, json, math, re, sys, zipfile
import xml.etree.ElementTree as xml
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw"
NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
YEARS = {2000: 2000, 2008: 2008, 2014: 2014, 2022: 2022, 2027: 2025}
LATEST = {"coal": 0.8, "iron_ore": 0.21, "copper_ore": 0.18, "nickel_zinc_ore": 0.12, "bauxite": 0.025, "titanium": 0.02, "lithium": 0.025, "cobalt": 0.006, "rare_earths": 0.01, "uranium": 0.01, "precious_metals": 0.34, "mineral_salts": 0.07,
          "natural_gas": 0.85, "timber": 0.3, "cereals": 0.78, "rice": 0.33, "oilseeds": 0.42, "sugar_crops": 0.16, "cotton_fibers": 0.08, "coffee_cocoa": 0.13, "rubber": 0.03}
OUNCES = 32150.7
COAL_MWH = 7.0
BARREL_MWH = 1.7
ALONE = ("uranium", "cobalt", "cotton_fibers", "rubber")
TRADED = 0.17
POTASH = 0.6
MILLED = 0.65
SUGAR_IN_CANE = 0.11
ARABICA = 0.6
BY_HAND = {"uranium": {2000: 8.3, 2008: 62.0, 2014: 33.0, 2022: 50.0, 2025: 74.0}, "cobalt": {2000: 33.0, 2008: 86.0, 2014: 31.0, 2022: 68.0, 2025: 35.0}}
TONNES_BY_HAND = {"cotton": {2000: 19.4e6, 2008: 23.4e6, 2014: 26.2e6, 2022: 25.3e6, 2025: 25.8e6}, "rubber": {2000: 6.8e6, 2008: 10.1e6, 2014: 12.1e6, 2022: 14.5e6, 2025: 14.9e6}}


def prices(path):
    book = zipfile.ZipFile(path)
    words = ["".join(t.text or "" for t in s.iter(NS + "t")) for s in xml.fromstring(book.read("xl/sharedStrings.xml")).iter(NS + "si")]
    rows = []
    for row in xml.fromstring(book.read("xl/worksheets/sheet2.xml")).iter(NS + "row"):
        cells = {}
        for cell in row.iter(NS + "c"):
            value = cell.find(NS + "v")
            if value is not None:
                cells[re.match("[A-Z]+", cell.get("r")).group()] = words[int(value.text)] if cell.get("t") == "s" else value.text
        rows.append(cells)
    head = next(r for r in rows if len(r) > 20)
    names = {v.strip(" *"): k for k, v in head.items()}
    years = {int(r["A"]): r for r in rows if re.fullmatch(r"\d{4}", r.get("A", ""))}
    return lambda name, year: float(years[year][names[name]])


def series(name, folder="usgs"):
    with open(RAW / folder / f"{name}.csv") as f:
        table = {int(r[2]): float(r[3]) for r in csv.reader(f) if r[0] == "World"}
    return lambda year: table[max((y for y in table if y <= year), default=min(table))]


def states(start):
    found = json.load(open(ROOT / (f"data/scenarios/{start}/countries.json" if start != 2027 else "data/world/countries.json")))
    return [c for c in (found.values() if isinstance(found, dict) else found) if c]


def output(start):
    return sum(c["ind"]["gdp_musd"] for c in states(start)) * 1e6


def energy(start, kind):
    return sum(c["production"][kind] for c in states(start)) * 1e6


def main():
    price = prices(RAW / "prices/cmo.xlsx")
    q = {k: series(f"{k}.production") for k in ["copper", "iron_ore", "nickel", "zinc", "lead", "tin", "gold", "silver", "phosphate_rock", "potash", "bauxite", "lithium", "cobalt", "rare_earths", "uranium"]}
    coal, unit = series("coal-production-by-country"), {k: series(f"{k}.value") for k in ["bauxite", "lithium", "rare_earths"]}

    crop = {k: series(f"{k}-production", "crops") for k in ["cereal", "rice", "wheat", "maize", "soybean", "palm-oil", "sugar-cane", "coffee-bean", "cocoa-bean"]}
    hand = TONNES_BY_HAND

    def homely(name, y):
        return TRADED * price(name, y) + (1 - TRADED) * sum(price(name, k) for k in range(y - 4, y + 1)) / 5

    def worth(good, y):
        if good == "cereals":
            wheat, maize = crop["wheat"](y), crop["maize"](y)
            rest = crop["cereal"](y) - crop["rice"](y) - wheat - maize
            return wheat * homely("Wheat, US HRW", y) + maize * homely("Maize", y) + rest * homely("Barley", y)
        if good == "rice":
            return crop["rice"](y) * MILLED * homely("Rice, Thai 5%", y)
        if good == "oilseeds":
            return crop["soybean"](y) * homely("Soybeans", y) + crop["palm-oil"](y) * homely("Palm oil", y)
        if good == "sugar_crops":
            return crop["sugar-cane"](y) * SUGAR_IN_CANE * 1e3 * homely("Sugar, world", y)
        if good == "coffee_cocoa":
            return 1e3 * (crop["coffee-bean"](y) * (ARABICA * price("Coffee, Arabica", y) + (1 - ARABICA) * price("Coffee, Robusta", y)) + crop["cocoa-bean"](y) * price("Cocoa", y))
        if good == "cotton_fibers":
            return hand["cotton"][y] * 1e3 * price("Cotton, A Index", y)
        if good == "rubber":
            return hand["rubber"][y] * 1e3 * price("Rubber, TSR20", y)
        if good == "copper_ore":
            return q["copper"](y) * price("Copper", y)
        if good == "iron_ore":
            return q["iron_ore"](y) * price("Iron ore, cfr spot", y)
        if good == "nickel_zinc_ore":
            return sum(q[k](y) * price(k.title(), y) for k in ["nickel", "zinc", "lead", "tin"])
        if good == "precious_metals":
            return OUNCES * sum(q[k](y) * price(k.title(), y) for k in ["gold", "silver"])
        if good == "mineral_salts":
            return q["phosphate_rock"](y) * price("Phosphate rock", y) + q["potash"](y) / POTASH * price("Potassium chloride", y)
        if good == "coal":
            return coal(y) * 1e6 / COAL_MWH * homely("Coal, Australian", y)
        if good in unit:
            return q[good](y) * unit[good](y)
        return q[good](y) * BY_HAND[good][y] if good in BY_HAND else None

    def mean(name, start, cost=price):
        y = YEARS[start]
        return cost(name, y) if start == max(YEARS) else math.sqrt(cost(name, y - 1) * cost(name, y))

    gdp = {s: output(s) for s in YEARS}
    last = max(YEARS)
    out = {}
    for start, year in YEARS.items():
        out[str(start)] = {}
        for good, share in LATEST.items():
            now, then = worth(good, YEARS[last]), worth(good, year)
            if good == "natural_gas":
                now, then = (energy(s, "natural_gas_twh") * mean("Natural gas index", s, homely) for s in (last, start))
            elif then is not None and start != last and good not in ALONE:
                then = math.sqrt(worth(good, year - 1) * then)
            ratio = 1.0 if now is None else then / gdp[start] / (now / gdp[last])
            out[str(start)][good] = float(f"{share * ratio:.3g}")
        out[str(start)]["crude_oil"] = float(f"{100 * energy(start, 'crude_oil_twh') / BARREL_MWH * mean('Crude oil, average', start) / gdp[start]:.3g}")
    past = [str(s) for s in YEARS if s != max(YEARS)]
    every = lambda *goods: ", ".join(f"{s}.{g}" for s in past for g in goods)
    out["sources"] = {
        "read": {", ".join(past): "world output of the raw material times its price over world output of the start, against the same in 2025, times the value of today; output and price are the geometric mean of the year before the start and the year itself, as the output of the start is",
                 ", ".join(f"{s}.crude_oil" for s in YEARS): "recorded output of all states, 1.7 MWh a barrel, times the average price of crude, over world output"},
        "estimate": {
            str(max(YEARS)): "value of the world's output of each raw material, percent of world output, by hand",
            every("coal", "natural_gas", "cereals", "rice", "oilseeds", "sugar_crops"): "17% at the price of the year, the rest at the mean of five years",
            every("cobalt", "uranium"): "price by hand, of the year of the start alone",
            every("titanium", "timber"): "the share of today at every start",
            every("cotton_fibers", "rubber"): "tonnes of the world by hand, of the year of the start alone",
            "2000.lithium": "tonnes of 2000 stand for those of 1999",
        },
    }
    (ROOT / "data/economy/commodities.json").write_text(json.dumps(out, indent=1) + "\n")
    for k, v in out.items():
        print(k, v)


main()

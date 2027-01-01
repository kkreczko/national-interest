import array, csv, json, subprocess, sys
from pathlib import Path

import numpy

from country_common import FOLD

ROOT = Path(__file__).resolve().parent.parent
RAW = (Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw") / "bilateral" / "x"
OFFICE = RAW.parent.parent / "energy_pairs"
URL = "https://ec.europa.eu/eurostat/api/dissemination/sdmx/2.1/data/nrg_ti_{}?format=SDMX-CSV&startPeriod={}&endPeriod={}"
FUELS = {"crude_oil": ("oil", "O4100_TOT", "THS_T"), "coal": ("sff", "C0000X0350-0370", "THS_T"), "electricity": ("eh", "E7000", "GWH"), "natural_gas": ("gas", "G3000+G3200", "TJ_GCV")}
GAS = {"271111": "ship", "271121": "pipe"}
HEAT = 13.9
NET = 0.9 / 3600
BEYOND = {"EUR_OTH": "Europe", "ASI_NME_OTH": "Near", "ASI_OTH": "Asia", "AFR_OTH": "Africa", "AME_OTH": "America", "EX_SU_OTH": "Soviet"}
NEAR = "ARE BHR IRN IRQ ISR JOR KWT LBN OMN PSE QAT SAU SYR TUR YEM".split()
KEPT_OUT = ("KOS",)
SOVIET = "ARM AZE BLR GEO KAZ KGZ MDA TJK TKM UKR UZB".split()
STARTS = {2000: ("HS96", 2000), 2008: ("HS07", 2008), 2014: ("HS07", 2014), 2022: ("HS22", 2022), 2027: ("HS22", 2024)}
WHOLE = 0.98
LEAST = 0.004
ALIAS = {"S19": "TWN", "ZAR": "COD", "ROM": "ROU", "SER": "SRB", "SCG": "SRB", "YUG": "SRB", "TMP": "TLS"} | {part: state for state, parts in FOLD.items() for part in parts}
GOODS = {
    "crude_oil": "2709", "natural_gas": "271111 271121", "coal": "2701 2702 2703 2704", "uranium": "2612 284410", "nuclear_fuel": "2844 840130",
    "iron_ore": "2601", "copper_ore": "2603", "bauxite": "2606 281820", "nickel_zinc_ore": "26", "lithium": "282520 283691", "cobalt": "2605 2822 810520",
    "rare_earths": "2846 280530", "precious_metals": "2616 7106 7108 7110 7112", "titanium": "2614 8108", "mineral_salts": "25",
    "aggregates": "2505 2515 2516 2517 2518 2520 2521", "timber": "4401 4403 4404", "cereals": "10", "rice": "1006", "oilseeds": "1201 1202 1204 1205 1206 1207 1208",
    "fruit_veg": "06 07 08 12 14", "sugar_crops": "121291 121292 121293", "cotton_fibers": "5101 5102 5201 5202 5203 5301 5302 5303 5304 5305", "livestock": "01", "fish": "03",
    "coffee_cocoa": "0901 0902 0904 1801", "rubber": "4001", "motor_fuels": "2710 271112 271113 271114 271119 2713 2715", "steel": "72 73 82 83", "aluminium": "76", "copper": "74",
    "other_metals": "75 78 79 80 81", "battery_materials": "2504 3801 2841", "cement": "2523 68", "glass_ceramics": "69 70", "lumber": "44 45 46", "paper": "47 48 49",
    "plastics": "39 40", "basic_chemicals": "2707 2708 28 29 35 36 37 38", "fertilizers": "31 2814", "textiles": "41 50 51 52 53 54 55 56 57 58 59 60 63",
    "composites": "6815 7019", "processed_food": "09 11 13 15 16 17 18 19 20 21 23", "meat_dairy": "02 04 05", "beverages": "2009 2201 2202", "alcohol": "2203 2204 2205 2206 2207 2208",
    "cigarettes": "24", "clothing": "42 43 61 62 64 65 66 67", "furniture": "92 94 95 96", "appliances": "7321 8414 8415 8418 8422 8450 8508 8509 8516",
    "consumer_electronics": "8518 8519 8520 8521 8527 8528 9504 852520 851712 851713 851714 852580 852581 852582 852583 852589", "household_chemicals": "32 33 34",
    "pharmaceuticals": "30 2937 2941", "medical_equipment": "9018 9019 9020 9021 9022", "machinery": "84", "electrical_equipment": "85", "semiconductors": "8541 8542",
    "chip_equipment": "8486", "computers": "8471 847330", "telecom_equipment": "8517 8525 8526 8529", "batteries": "8506 8507", "instruments": "90 91", "robots": "847950", "cars": "8703",
    "trucks_buses": "8701 8702 8704 8705 8709", "vehicle_parts": "4011 8706 8707 8708 8711 8712 8714 8716", "trains": "86", "ships": "89", "aircraft": "88",
    "electricity": "2716", "renewables_equipment": "854140 854142 854143 850231", "small_arms": "9301 9302 9303 9304 9305 9307", "military_vehicles": "8710", "advanced_weapons": "9306", "drones": "8806", "warships": "890610",
}
SAME = {"aviation_fuel": "motor_fuels", "advanced_chips": "semiconductors"}
OLD = {"chip_equipment": "machinery", "drones": "aircraft"}


def prefixes():
    out = {}
    for good, codes in GOODS.items():
        for code in codes.split():
            assert code not in out, code
            out[code] = good
    return out


def good_of(code, table):
    return next((table[code[:n]] for n in (6, 5, 4, 3, 2) if code[:n] in table), "")


def flows(vintage, year, ids, goods):
    table, kinds = prefixes(), {}
    states = {}
    for row in csv.DictReader(open(RAW / "country_codes_V202601.csv", encoding="utf-8")):
        iso = ALIAS.get(row["country_iso3"], row["country_iso3"])
        if iso in ids:
            states[row["country_code"]] = ids[iso]
    out = numpy.zeros((len(goods) + 1, len(ids), len(ids)))
    gas = {way: {} for way in GAS.values()}
    lost = 0.0
    with open(RAW / f"BACI_{vintage}_Y{year}_V202601.csv", encoding="utf-8") as file:
        next(file)
        cell, worth = array.array("q"), array.array("d")
        for line in file:
            _, seller, buyer, code, value, weight = line.split(",")
            value = float(value) / 1e3
            if seller not in states or buyer not in states or states[seller] == states[buyer]:
                lost += value
                continue
            if code not in kinds:
                kinds[code] = goods.get(good_of(code, table), len(goods))
            if code in GAS:
                row = gas[GAS[code]].setdefault((states[buyer], states[seller]), [0.0, 0.0, 0.0])
                known = weight.strip() not in ("", "NA")
                row[0] += value
                row[1] += float(weight) * HEAT / 1e6 if known else 0.0
                row[2] += 0.0 if known else value
            cell.append((kinds[code] * len(ids) + states[buyer]) * len(ids) + states[seller])
            worth.append(value)
    numpy.add.at(out.reshape(-1), numpy.frombuffer(cell, dtype=numpy.int64), numpy.frombuffer(worth))
    return out, lost, gas


def heated(gas, names):
    out = {}
    for way, rows in gas.items():
        rate = sum(r[1] for r in rows.values()) / max(sum(r[0] - r[2] for r in rows.values()), 1e-9)
        for (buyer, seller), (_, heat, unweighed) in rows.items():
            out.setdefault(names[buyer], {}).setdefault(way, {})[names[seller]] = heat + unweighed * rate
    return out


def fetch():
    OFFICE.mkdir(exist_ok=True)
    for book, fuel, unit in FUELS.values():
        for _, year in STARTS.values():
            path = OFFICE / f"nrg_ti_{book}.{year}.csv"
            if not path.exists():
                subprocess.run(["curl", "-gsSfL", "-A", "curl", "-m", "300", "-o", str(path), URL.format(f"{book}/A.{fuel}..{unit}.", year, year)], check=True)


def office(good, year, codes):
    book, _, _ = FUELS[good]
    out = {}
    for row in csv.DictReader(open(OFFICE / f"nrg_ti_{book}.{year}.csv", encoding="utf-8")):
        buyer = codes.get(row["geo"])
        if buyer is None or not row["OBS_VALUE"] or float(row["OBS_VALUE"]) <= 0.0:
            continue
        seller = codes.get(row["partner"], row["partner"])
        if seller != buyer:
            part = out.setdefault(buyer, {}).setdefault(row["siec"], {})
            part[seller] = part.get(seller, 0.0) + float(row["OBS_VALUE"])
    return {buyer: parts for buyer, parts in out.items() if any(v.get("TOTAL", 0.0) > 0.0 for v in parts.values())}


def named(parts, guess, groups, sells):
    whole = parts.get("TOTAL", 0.0)
    own = {k: v for k, v in parts.items() if len(k) == 3 and k != "NSP"}
    out = dict(own)

    def share(amount, rest):
        for k, v in rest.items():
            out[k] = out.get(k, 0.0) + amount * v / sum(rest.values())

    for group, kind in BEYOND.items():
        if parts.get(group, 0.0) > 0.0:
            share(parts[group], {k: sells[k] for k in groups[kind] if k not in own and sells.get(k, 0.0) > 0.0})
    rest = whole - sum(out.values())
    if rest > LEAST * whole:
        share(rest, {k: v for k, v in guess.items() if k not in own})
    return out


def told_by(parts):
    return {k for k in parts if len(k) == 3 and k != "NSP"}


def energy(year, codes, groups, gas, table, names, goods, sellers, plants):
    books, told = {}, {}
    for good in FUELS:
        rows = {buyer: parts for buyer, parts in office(good, year, codes).items() if buyer in names and buyer not in KEPT_OUT}
        if good == "natural_gas":
            for buyer, parts in rows.items():
                whole, ship, seen = parts.get("G3000", {}), parts.get("G3200", {}), gas.get(buyer, {})
                pipe = {k: v - ship.get(k, 0.0) for k, v in whole.items() if v - ship.get(k, 0.0) > 1e-6 * v}
                ways = {"pipe": named(pipe, seen.get("pipe", {}), groups, sellers), "ship": named(ship, seen.get("ship", {}), groups, {k: v for k, v in sellers.items() if k in plants})}
                told |= {("gas", way, buyer): told_by(row) for way, row in (("pipe", pipe), ("ship", ship))}
                gas[buyer] = {way: {k: v * NET for k, v in row.items()} for way, row in ways.items()}
            continue
        books[good] = {}
        for buyer, parts in rows.items():
            guess = {names[i]: v for i, v in enumerate(table[goods[good], names.index(buyer)]) if v > 0.0}
            told["goods", good, buyer] = told_by(next(iter(parts.values())))
            books[good][buyer] = named(next(iter(parts.values())), guess, groups, guess)
    return books, told


def filled(book, told):
    for (part, kind, buyer), names in sorted(told.items()):
        row = book[part][kind].get(buyer, {})
        for seller in row if part == "gas" else row[1] if row else {}:
            if seller not in names:
                yield ".".join((part, kind, buyer, seller) if part == "gas" else (part, kind, buyer, "1", seller))


def outputs():
    out = {}
    for row in json.loads((RAW.parent.parent / "rates" / "NY.GDP.MKTP.CD.json").read_text())[1]:
        if row["value"]:
            iso = {"XKX": "KOS"}.get(row["countryiso3code"], row["countryiso3code"])
            out[iso, int(row["date"])] = row["value"] / 1e6
    return out


def short(value):
    return float(f"{value:.3g}")


def parted(row):
    whole = sum(row.values())
    kept, sum_ = {}, 0.0
    for seller, value in sorted(row.items(), key=lambda v: (-v[1], v[0])):
        part = value / whole
        if part <= 0.0 or kept and (sum_ >= WHOLE or part < LEAST):
            break
        kept[seller] = short(part)
        sum_ += part
    return kept


def shares(table, names, own):
    out = {}
    for buyer, row in enumerate(table):
        whole, name = row.sum(), names[buyer]
        if whole >= 0.05 or own.get(name):
            out[name] = [short(whole), parted(own.get(name) or {names[seller]: value for seller, value in enumerate(row) if value > 0.0})]
    return out


def main():
    folder = ROOT / "data/economy/pairs"
    folder.mkdir(exist_ok=True)
    fetch()
    known = outputs()
    states = json.loads((ROOT / "data/world/countries.json").read_text())
    codes = {c["iso2"]: c["iso3"] for c in states} | {"EL": "GRC", "UK": "GBR", "XK": "KOS", "HK": "CHN", "MO": "CHN"}
    lie = {c["iso3"]: c["continent"] for c in states}
    groups = {"Near": NEAR, "Soviet": SOVIET, "Europe": [k for k, v in lie.items() if v == "Europe" and k not in SOVIET + ["RUS"]], "Africa": [k for k, v in lie.items() if v == "Africa"], "Asia": [k for k, v in lie.items() if v == "Asia" and k not in NEAR + SOVIET], "America": [k for k, v in lie.items() if "America" in v]}
    used, plants = (json.loads((ROOT / f"data/world/{name}.json").read_text())["starts"] for name in ("energy_use", "lng"))
    for start, (vintage, year) in STARTS.items():
        path = ROOT / ("data/world/countries.json" if start == 2027 else f"data/scenarios/{start}/countries.json")
        book = json.loads(path.read_text())
        given = {c["iso3"]: c["ind"]["gdp_musd"] for c in book} if isinstance(book, list) else {iso: c["ind"]["gdp_musd"] for iso, c in book.items() if c}
        names = sorted(given)
        ids = {iso: n for n, iso in enumerate(names)}
        goods = {good: n for n, good in enumerate(GOODS)}
        table, lost, weighed = flows(vintage, year, ids, goods)
        whole = table.sum()
        gas = heated(weighed, names)
        sellers = {k: v["natural_gas"]["exports"] - v["natural_gas"]["imports"] for k, v in used[str(start)].items() if "natural_gas" in v}
        books, named_there = energy(year, codes, groups, gas, table, names, goods, sellers, [k for k, v in plants[str(start)].items() if v.get("sells")])
        book = {"year": year, "left_out": short(1.0 - WHOLE), "goods": {}}
        for good, n in goods.items():
            if table[n].sum() > 0.0:
                book["goods"][good] = shares(table[n], names, books.get(good, {}))
        book["goods"]["natural_gas"] = {buyer: [v[0], {}] for buyer, v in book["goods"]["natural_gas"].items()}
        told = set(office("natural_gas", year, codes)) - set(KEPT_OUT)
        book["gas"] = {way: {buyer: {k: short(v) for k, v in sorted(ways[way].items(), key=lambda v: -v[1]) if v >= 0.05} for buyer, ways in sorted(gas.items()) if sum(ways.get(way, {}).values()) >= 0.05} for way in ("pipe", "ship")}
        bought = {buyer: sum(sum(row.values()) for row in ways.values()) for buyer, ways in gas.items()}
        book["gas"]["open"] = {buyer: short(1.0 - bought.get(buyer, 0.0) / v["natural_gas"]["imports"]) for buyer, v in sorted(used[str(start)].items()) if buyer not in told and bought.get(buyer, 0.0) < (1.0 - LEAST) * v.get("natural_gas", {}).get("imports", 0.0)}
        for good, like in (SAME | {k: v for k, v in OLD.items() if k not in book["goods"]}).items():
            book["goods"][good] = like
        output = {}
        for iso in names:
            parts = [known.get((part, year)) for part in [iso] + FOLD.get(iso, [])]
            output[iso] = sum(v or 0.0 for v in parts) if parts[0] else given[iso]
        book["customs"] = {iso: [short(table[:, n].sum() / output[iso]), short(table[:, :, n].sum() / output[iso])] for n, iso in enumerate(names) if table[:, n].sum() > 0.0}
        book["sold"] = {good: {names[i]: short(v) for i, v in enumerate(table[n].sum(0)) if v >= 0.05} for good, n in goods.items() if table[n].sum() > 0.0}
        book["sources"] = {"read": {"year": "", "left_out": "part of the purchases of a good whose sellers are left out of the table, at most", "goods": f"CEPII BACI {vintage}, version 202601, year {year}, million dollars", "sold": "the same", "gas": f"TWh of net heat; Eurostat nrg_ti_gas of {year} for the Union, EFTA, its candidates and the United Kingdom, elsewhere CEPII BACI at {HEAT} TWh a million tonnes", "gas.open": "part of the recorded imports of `data/world/energy_use.json` whose sellers the customs record does not name", "goods.crude_oil": f"shares by weight of Eurostat nrg_ti_oil for the same buyers, of coal nrg_ti_sff, of electricity nrg_ti_eh", "customs": f"the same over output of {year}, World Bank, NY.GDP.MKTP.CD"},
                           "estimate": {",".join(filled(book, named_there)): "what Eurostat hides in a group of states is shared among the net sellers of the group by their exports, what it does not name among the sellers the customs record has for that buyer"} | {f"customs.{iso}": "no output of the year at the World Bank, over the output the game gives the state" for iso in names if iso in book["customs"] and (iso, year) not in known}}
        text = json.dumps(book, separators=(",", ":"))
        (folder / f"{start}.json").write_text(text + "\n")
        print(start, vintage, year, f"goods {whole / 1e6:.2f} tn, without a good {table[len(goods)].sum() / whole:.3f}, states not in the game {lost / (lost + whole):.3f}, {len(text) / 1e6:.2f} MB")


if __name__ == "__main__":
    main()

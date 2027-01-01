import csv, json, pathlib, subprocess, sys
from country_common import RAW, ROOT
RAWF = RAW / "fdi"; OUT = ROOT / "data/economy/holdings.json"
OECD = "https://sdmx.oecd.org/public/rest/data/OECD.DAF.INV,DSD_FDI@"
JOBS = {"pos.csv": OECD + "DF_FDI_POS_CTRY,1.0/.LE_FA_F.USD_EXC...........?startPeriod=1999", "ind.csv": OECD + "DF_FDI_POS_IND,1.0/.LE_FA_F.USD_EXC...........?startPeriod=1999", "inc.csv": OECD + "DF_FDI_INC_CTRY,1.0/.T_D4P_F.USD_EXC...........?startPeriod=1999",
    "hist.csv": OECD + "DF_FDI_CTRY_IND_HIST,1.0/.LE_FA_F.USD_EXC........_T..?startPeriod=1997&endPeriod=2008", "un/stock.7z": "https://unctadstat-api.unctad.org/bulkdownload/US.FdiFlowsStock/US_FdiFlowsStock",
    "hk/315-38011.json": "https://www.censtatd.gov.hk/api/get.php?id=315-38011&lang=en&full_series=1", "hk/315-38021.json": "https://www.censtatd.gov.hk/api/get.php?id=315-38021&lang=en&full_series=1"}
STARTS = {2000: (1999, 2005), 2008: (2007, 2007), 2014: (2013, 2013), 2022: (2021, 2021), 2027: (2024, 2024)}
AWAY = {"344": "HKG", "446": "MAC", "136": "CYM", "060": "BMU", "092": "VGB", "833": "IMN", "832": "JEY", "831": "GGY", "292": "GIB", "531": "CUW", "530": "CUW", "534": "SXM", "533": "ABW", "660": "AIA", "796": "TCA"}
KONG = {"BM": "BMU", "CA": "CAN", "CN": "CHN", "GB": "GBR", "JP": "JPN", "KY": "CYM", "SG": "SGP", "TW": "TWN", "US": "USA", "VG": "VGB", "AU": "AUS", "TH": "THA"}
HOME = {"HKG": "CHN", "MAC": "CHN"}
GROUPS = {"farming": (["A"], ["grain_farming", "rice_farming", "horticulture", "cash_crops", "livestock_farming", "forestry", "fishing"]),
    "mining": (["B"], ["oil_extraction", "gas_extraction", "coal_mining", "uranium_mining", "iron_mining", "nonferrous_mining", "bauxite_mining", "critical_minerals", "gold_mining", "salts_quarrying"]),
    "food": (["C10T12"], ["food_processing", "meat_dairy_ind", "beverage_ind", "tobacco_ind"]), "textile": (["C13_14"], ["textile_mills", "clothing_ind"]), "wood": (["C16T18"], ["sawmills", "paper_mills"]),
    "other_goods": (["C15_23_27_31T33"], ["cement_works", "glassworks", "furniture_ind", "appliance_ind", "electrical_ind", "battery_ind", "renewables_ind"]), "fuel": (["C19"], ["oil_refining", "nuclear_fuel_ind"]),
    "chemistry": (["C20"], ["petrochemicals", "fertilizer_plants", "advanced_materials", "household_chem_ind", "battery_materials_ind"]), "pharma": (["C21"], ["pharma_ind"]), "metal": (["C24_25"], ["steelmaking", "aluminium_smelting", "metal_refining", "arms_ind"]),
    "electronics": (["C26"], ["electronics_ind", "chip_ind", "advanced_chip_ind", "chip_tools_ind", "medical_ind"]), "machinery": (["C28"], ["machinery_ind"]), "cars": (["C29"], ["car_ind", "parts_ind"]), "vehicles": (["C30"], ["transport_equipment", "aerospace", "advanced_arms"]),
    "power": (["D"], ["power_coal", "power_gas", "power_nuclear", "power_renewable"]), "water": (["E"], ["water_ind"]), "building": (["F"], ["construction_ind"]), "trade": (["G"], ["retail_ind"]), "transport": (["H"], ["freight_ind", "passenger_ind"]),
    "hotels": (["I"], ["hospitality_ind"]), "software": (["J58_62_63"], ["software_ind"]), "media": (["J59_60"], ["media_ind"]), "telecom": (["J61"], ["telecom_ind"]), "finance": (["K", "-K642"], ["finance_ind"]), "estate": (["L"], ["real_estate"]),
    "business": (["M", "N", "-M701", "-M72"], ["business_ind"]), "research": (["M72"], ["research_ind"])}

RULES = {"stake_least": 0.1, "listed_most": 0.75, "control": 0.5, "sweeps": 100, "rounds": 3}
MARKS = {"read": {"starts": "stocks of direct investment by pair of states over the output of the host, as the host reports them or, where it does not, the investor; OECD, positions by counterpart area, units other than special purpose entities, immediate counterpart; Hong Kong, the Census and Statistics Department's tables 315-38011 and 315-38021; output and totals UNCTAD. Built by tools/build_holdings.py",
        "starts.2000.activity": "as of 2013, the first year with the table by industry", "starts.2008.activity": "as of 2013, the first year with the table by industry"},
    "second_hand": {"rules.stake_least": "a tenth of the votes makes an investment direct: OECD Benchmark Definition of Foreign Direct Investment", "rules.control": "more than half of the votes is control: the same definition", "rules.listed_most": "a quarter of the shares of a listed company is in public hands: Directive 2001/34/EC, article 48"},
    "fitted": {**{f"starts.{y}.spread": "pairs that neither state reports: what is left of the two totals, spread in proportion to both" for y in STARTS}, "starts.2000.held": "pattern of 2005, the first year by pair, scaled to the totals of 1999", "rules.rounds": "passes after which owners and prices agree; no rule of behaviour", "rules.sweeps": "most passes of a calculation that stops by itself; no rule of behaviour"}}


def fetch():
    for name, url in JOBS.items():
        (RAWF / name).parent.mkdir(parents=True, exist_ok=True)
        if not (RAWF / name).exists(): subprocess.run(["curl", "-sfLA", "curl", *(["-H", "Accept: application/vnd.sdmx.data+csv"] if name.endswith(".csv") else []), "-o", RAWF / name, url], check=True)
    if not (RAWF / "un/US_FdiFlowsStock.csv").exists(): subprocess.run(["7z", "x", "-y", f"-o{RAWF / 'un'}", RAWF / "un/stock.7z"], check=True, stdout=subprocess.DEVNULL)


def read(name, years):
    out = {}
    with open(RAWF / name) as f:
        for r in csv.DictReader(f):
            if r["OBS_VALUE"] and int(r["TIME_PERIOD"]) in years and r["ACCOUNTING_ENTRY"] == "NET_FDI" and r["LEVEL_COUNTERPART"] in ("IMC", "_Z") and r["TYPE_ENTITY"] in ("ROU", "ALL", "_Z"):
                key = (int(r["TIME_PERIOD"]), r["MEASURE_PRINCIPLE"], r["REF_AREA"], r["COUNTERPART_AREA"], r["ACTIVITY"])
                out.setdefault(key, {})[r["TYPE_ENTITY"]] = float(r["OBS_VALUE"]) / 1e3
    return out


def plain(table):
    units = {}
    for (year, side, who, other, act), v in table.items():
        if other == "W" and act == "_T": units[(year, side, who)] = "ROU" if "ROU" in v else "ALL" if "ALL" in v else "_Z"
    return {k: v[units[k[:3]]] for k, v in table.items() if k[:3] in units and units[k[:3]] in v}


def totals(codes):
    out = {}
    with open(RAWF / "un/US_FdiFlowsStock.csv", encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            iso = codes.get(r["Economy"].zfill(3)[-3:]) if len(r["Economy"]) <= 3 else None
            v, part = r["Millions of US$ at current prices"], r["Percentage of Gross Domestic Product"]
            if iso and r["Flow Label"] == "Stock" and v: out[(int(r["Year"]), r["Direction Label"][0], iso)] = (max(float(v), 0) / 1e3, float(part) / 100 if part else 0)
    return out


def kong(book, all):
    for side, name, code in (("DI", "hk/315-38011.json", "DI_POS_IDI"), ("DO", "hk/315-38021.json", "DI_POS_ODI")):
        rows = {(x["period"], x["COUNTRY"]): float(x["figure"]) for x in json.loads((RAWF / name).read_text())["dataSet"] if x["sv"] == code and x["figure"] != ""}
        for year, like in STARTS.values():
            k = all[(year, side[1], "HKG")][0] / rows[(str(year), "")]
            book[(like, side, "HKG", "W", "_T")] = rows[(str(year), "")] * k
            for a, b in KONG.items():
                if (str(year), a) in rows: book[(like, side, "HKG", b, "_T")] = rows[(str(year), a)] * k


def even(table, rows, cols):
    for _ in range(200):
        for h, line in table.items():
            k = sum(line.values())
            if k > 0:
                for o in line: line[o] *= rows[h] / k
        sums = {}
        for line in table.values():
            for o, v in line.items(): sums[o] = sums.get(o, 0) + v
        for line in table.values():
            for o in line:
                if sums[o] > cols[o]: line[o] *= cols[o] / sums[o]


def pairs(year, like, book, all, nodes):
    of = lambda side, a, b: book.get((like, side, a, b, "_T"))
    own, size = {(s, n): of(s, n, "W") for s in ("DI", "DO") for n in nodes}, {}
    for n in nodes:
        for s, side in (("DI", "I"), ("DO", "O")):
            size[(s, n)] = all.get((year, side, n), (0, 0))[0]
            if year == like and year > 2008 and own[(s, n)] is not None: size[(s, n)] = max(own[(s, n)], 0)
    known, rest = {n: {} for n in nodes}, {n: {} for n in nodes}
    for h in nodes:
        for o in nodes:
            if h == o: continue
            a, b = of("DI", h, o), of("DO", o, h)
            v = a if a is not None else b
            if v is not None: known[h][o] = max(v, 0)
            elif size[("DI", h)] > 0 and size[("DO", o)] > 0: rest[h][o] = 1.0
    if year != like or year < 2009:
        for h in nodes:
            k = own[("DI", h)]
            if k and h != "USA" and size[("DI", h)] > 0: known[h] = {o: v * size[("DI", h)] / k for o, v in known[h].items()}
    if year != like:
        for o in nodes:
            k = own[("DO", o)]
            if k and size[("DO", o)] > 0:
                for h in nodes:
                    if own[("DI", h)] is None and o in known[h]: known[h][o] *= size[("DO", o)] / k
    rows = {h: max(size[("DI", h)] - sum(known[h].values()), 0) for h in nodes}
    cols = {o: max(size[("DO", o)] - sum(max(v, 0) if (v := of("DO", o, h)) is not None and own[("DO", o)] else known[h].get(o, 0) for h in nodes if h != o), 0) for o in nodes}
    for h in nodes: rest[h] = {o: rows[h] * cols[o] for o in rest[h] if rows[h] * cols[o] > 0}
    even(rest, rows, cols)
    return {h: {o: known[h].get(o, 0) + rest[h].get(o, 0) for o in sorted(known[h].keys() | rest[h].keys())} for h in nodes}, {h: {o for o, v in rest[h].items() if v > known[h].get(o, 0)} for h in nodes}, size


def through(table, gone):
    for k in gone:
        line = {o: v for o, v in table.pop(k).items() if o != k}
        k_sum = max(sum(line.values()), sum(l.get(k, 0) for l in table.values()))
        for h in table:
            v = table[h].pop(k, 0)
            if k_sum > 0:
                for o, x in line.items():
                    if o != h: table[h][o] = table[h].get(o, 0) + v * x / k_sum
    return table


def work(table, year, hosts):
    pooled, shares = {}, {}
    def part(h, codes):
        v = [table.get((year, "DI", h, "W", c.strip("-"))) for c in codes]
        return None if any(x is None for x in v) else max(sum(-x if c[0] == "-" else x for x, c in zip(v, codes)), 0)
    lines = {h: {g: part(h, c) for g, (c, _) in GROUPS.items()} for h in hosts}
    full = [l for l in lines.values() if all(l[g] is not None for g in ("mining", "power", "building", "trade", "estate"))]
    for g in GROUPS: v = [(l[g], sum(x for x in l.values() if x)) for l in full if l[g] is not None]; pooled[g] = sum(a for a, _ in v) / max(sum(b for _, b in v), 1e-9)
    k = sum(pooled.values()); pooled = {g: v / k for g, v in pooled.items()}
    for h, l in lines.items():
        have = {g: v for g, v in l.items() if v is not None}
        cover = sum(pooled[g] for g in have)
        if cover < 0.5 or sum(have.values()) <= 0: continue
        shares[h] = {g: have[g] / sum(have.values()) * cover if g in have else pooled[g] for g in GROUPS}
    return {"all": pooled, **shares}


def main():
    fetch()
    world = {c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    ne = {f["properties"]["ADM0_A3"]: f["properties"] for f in json.loads((RAW / "ne/ne_10m_admin_0_countries.geojson").read_text())["features"]}
    codes = {p["ISO_N3_EH"]: a for a, p in ne.items() if a in world and p.get("ISO_N3_EH", "-99") != "-99"}
    codes |= {"250": "FRA", "251": "FRA", "578": "NOR", "579": "NOR", "158": "TWN", "840": "USA", "842": "USA", "756": "CHE", "757": "CHE", "275": "PSE", "728": "SSD", "412": "KOS", "383": "KOS", "356": "IND", "699": "IND", **AWAY}
    all = totals(codes)
    past, now = plain(read("hist.csv", {2005, 2007})), plain(read("pos.csv", {2013, 2021, 2024}))
    for y in (2005, 2007):
        for k, v in plain(read("pos.csv", {y})).items():
            if (y, k[1], k[2], "W", "_T") not in past: past[k] = v
    acts = plain(read("ind.csv", {2013, 2021, 2024}))
    for book in (past, now): kong(book, all)
    nodes = sorted(world | set(AWAY.values()))
    out = {"starts": {}, "groups": {g: v[1] for g, v in GROUPS.items()}, "rules": RULES, "sources": MARKS}
    for start, (year, like) in STARTS.items():
        table, guess, size = pairs(year, like, past if like < 2009 else now, all, nodes)
        for a, b in HOME.items():
            line = table.pop(a)
            for o, v in line.items(): table[b][o] = table[b].get(o, 0) + v
            for h in table: v = table[h].pop(a, 0); table[h][b] = table[h].get(b, 0) + v
        for h in table: table[h].pop(h, None)
        table = through(table, [n for n in table if n not in world])
        gdp = {}
        for h in world:
            v = [t[0] / t[1] for s in "IO" if (t := all.get((year, s, h))) and t[1] > 0 and t[0] > 0]
            if v: gdp[h] = max(v)
        held = {h: {o: v for o, v in sorted(line.items(), key=lambda x: (-x[1], x[0])) if v > 0.01 and o in world} for h, line in table.items()}
        part = lambda told: {h: line for h in sorted(held) if h in gdp and (line := {o: float(f"{v / gdp[h]:.4g}") for o, v in held[h].items() if (o in guess[h]) != told})}
        out["starts"][str(start)] = {"year": year, "pairs_of": like, "held": part(True), "spread": part(False), "activity": {h: {g: round(v, 4) for g, v in x.items()} for h, x in work(acts, max(year, 2013), sorted({k[2] for k in acts})).items()}}
        if "-v" in sys.argv:
            top = sorted(((v, h, o) for h, l in held.items() for o, v in l.items()), reverse=True)[:25]
            print(start, "world", round(sum(sum(l.values()) for l in held.values())), " ".join(f"{h}<{o} {v:.0f}" for v, h, o in top))
            for n in ("POL", "HUN", "IRL", "NLD", "USA", "DEU", "CHN", "LUX", "SGP", "CHE", "GBR", "VNM"): print("  ", n, f"in {sum(held[n].values()):.0f} of {size[('DI', n)]:.0f}, out {sum(l.get(n, 0) for l in held.values()):.0f} of {size[('DO', n)]:.0f}, gdp {gdp.get(n, 0):.0f}", " ".join(f"{o} {v:.0f}" for o, v in list(held[n].items())[:7]))
    OUT.write_text(json.dumps(out, separators=(",", ":"), sort_keys=False) + "\n")


if __name__ == "__main__": main()

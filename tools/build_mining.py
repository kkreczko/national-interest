import csv, json, re, statistics, subprocess, sys, zipfile
from pathlib import Path
from xml.etree import ElementTree

from country_common import ROOT

RAW = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw"
EUROPE = "https://ec.europa.eu/eurostat/api/dissemination/sdmx/2.1/data/nama_10_a64/A.CP_MNAC.B+D+E+F.B1G+P1.?format=SDMX-CSV&startPeriod=1998&endPeriod=2025"
OECD = "https://sdmx.oecd.org/public/rest/data/OECD.SDD.NAD,DSD_NAMAIN10@DF_TABLE6,/A..S1..B1G+P1._Z.B+B05+B06+B07+B08+B09._Z.XDC.V.N.?startPeriod=2000&endPeriod=2024&dimensionAtObservation=AllDimensions&format=csvfile"
BOOK = "https://apps.bea.gov/industry/iTables%20Static%20Files/AllTablesIO.zip"
DETAIL, YEARLY = "IOUse_Before_Redefinitions_PRO_2017_Detail.xlsx", "IOUse_Before_Redefinitions_PRO_1997-2023_Summary.xlsx"
STARTS = {2000: 2000, 2008: 2008, 2014: 2014, 2022: 2022, 2027: 2023}
NEAR = 2
LEAST = 0.02
FUEL, ORE = ["211000", "212100"], ["212230", "2122A0", "212310", "2123A0"]
KINDS = {
    "oil_extraction": ["211000"], "gas_extraction": ["211000"], "coal_mining": ["212100"], "uranium_mining": ["2122A0"], "iron_mining": ["2122A0"], "nonferrous_mining": ["212230"],
    "bauxite_mining": ["2122A0"], "critical_minerals": ["212230", "2122A0"], "gold_mining": ["2122A0"], "salts_quarrying": ["212310", "2123A0"],
}
GOODS = {
    "213": "construction", "23": "construction", "2211": "electricity", "2212": "natural_gas", "2213": "water_waste", "562": "water_waste", "321": "lumber", "327": "cement", "331": "steel", "332": "steel",
    "3329": "machinery", "333": "machinery", "334": "instruments", "335": "electrical_equipment", "336": "vehicle_parts", "3262": "vehicle_parts", "3261": "plastics", "324": "motor_fuels", "325": "basic_chemicals",
    "3253": "fertilizers", "48": "freight", "49": "freight", "517": "telecom", "511": "software", "5415": "software", "518": "software", "52": "finance", "53": "business_services", "54": "business_services",
    "55": "business_services", "56": "business_services", "72": "hospitality",
}
PARTS = {"fuel": ("B05", "B06"), "ore": ("B07", "B08")}
CODES = {"EL": "GRC", "UK": "GBR", "XK": "KOS"}
SPACE = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"


def fetch(name, url):
    path = RAW / name
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "170", "-o", str(path), url], check=True)
    return path


def workbook(name):
    path = RAW / "bea_io" / name
    if not path.exists():
        with zipfile.ZipFile(fetch("bea_io/AllTablesIO.zip", BOOK)) as pack:
            path.write_bytes(pack.read(name))
    book = zipfile.ZipFile(path)
    names = [s.get("name") for s in ElementTree.fromstring(book.read("xl/workbook.xml")).iter(SPACE + "sheet")]
    words = ["".join(t.text or "" for t in s.iter(SPACE + "t")) for s in ElementTree.fromstring(book.read("xl/sharedStrings.xml")).iter(SPACE + "si")]
    return book, names, words


def table(source, sheet, columns):
    book, names, words = source
    head = None
    for row in ElementTree.fromstring(book.read(f"xl/worksheets/sheet{names.index(sheet) + 1}.xml")).iter(SPACE + "row"):
        cells = {}
        for cell in row.iter(SPACE + "c"):
            value = cell.find(SPACE + "v")
            if value is not None:
                cells[re.sub(r"\d", "", cell.get("r"))] = words[int(value.text)] if cell.get("t") == "s" else value.text
        if head is None:
            if columns[0] in cells.values():
                head = {code: place for place, code in cells.items()}
        else:
            yield cells.get("A") or cells.get("B"), {c: float(v) if re.fullmatch(r"-?[\d.]*\d[\d.]*", v := cells.get(head[c], "0")) else 0.0 for c in columns}


def bought(rows, mines):
    own, out = 0.0, {}
    for code, row in rows:
        value = sum(row[m] for m in mines)
        if code in FUEL + ORE:
            own += value
        elif re.fullmatch(r"[0-9][0-9A-Z]{5}", code or ""):
            good = next((GOODS[code[:n]] for n in (4, 3, 2) if code[:n] in GOODS), None)
            if good:
                out[good] = out.get(good, 0.0) + value
    whole = sum(out.values())
    out = {g: v / whole for g, v in out.items() if v / whole >= LEAST}
    return own / (own + whole), {g: v / sum(out.values()) for g, v in sorted(out.items(), key=lambda v: -v[1])}


def ratio(row, parts, own):
    added, output = (sum(row.get((p, k), 0.0) for p in parts) for k in ("B1G", "P1"))
    if not 0 < added < output:
        return None
    spent = 1 - added / output
    return round(1 - spent * (1 - own) / (1 - spent * own), 3)


def america(source, year):
    rows, out = dict(table(source, str(year), ["211", "212"])), {}
    for kind, code in (("fuel", "211"), ("ore", "212")):
        sold = rows["Total Industry Output"][code] - rows["211"][code] - rows["212"][code]
        out[kind] = round(rows["Total Value Added"][code] / sold, 3)
    return out


def main():
    rows, yearly = list(table(workbook(DETAIL), "2017", FUEL + ORE)), workbook(YEARLY)
    world = json.loads((ROOT / "data/world/countries.json").read_text())
    states = {c["iso2"]: c["iso3"] for c in world} | CODES
    europe, record = {}, {}
    for r in csv.DictReader(fetch("eurostat/mining.csv", EUROPE).open(encoding="utf-8-sig")):
        if r["OBS_VALUE"] and r["nace_r2"] == "B" and r["geo"] in states:
            europe.setdefault((states[r["geo"]], int(r["TIME_PERIOD"])), {})["B", r["na_item"]] = float(r["OBS_VALUE"])
    for r in csv.DictReader(fetch("oecd/mining_parts.csv", OECD).open(encoding="utf-8-sig")):
        if r["OBS_VALUE"] and r["REF_AREA"] in {c["iso3"] for c in world}:
            record.setdefault((r["REF_AREA"], int(r["TIME_PERIOD"])), {})[r["ACTIVITY"], r["TRANSACTION"]] = float(r["OBS_VALUE"])
    own = {kind: bought(rows, mines)[0] for kind, mines in (("fuel", FUEL), ("ore", ORE))}
    out, seen, stands = {"keeps": {}, "inputs": {}}, {"fuel": [], "ore": []}, {}
    for start, year in STARTS.items():
        found = {"USA": america(yearly, year)}
        stands[start] = {"bea": ["USA"], "oecd parts": [], "eurostat whole": [], "oecd whole": []}
        for iso in sorted({k[0] for k in europe} | {k[0] for k in record} - {"USA"}):
            for kind in PARTS:
                for name, book, parts in (("oecd parts", record, PARTS[kind]), ("eurostat whole", europe, ("B",)), ("oecd whole", record, ("B",))):
                    near = sorted((y for i, y in book if i == iso and abs(y - year) <= NEAR), key=lambda y: (abs(y - year), y))
                    value = next((v for y in near for v in [ratio(book[iso, y], parts, own[kind])] if v), None)
                    if value:
                        found.setdefault(iso, {})[kind] = value
                        stands[start][name].append(f"{iso}.{kind}")
                        if name == "oecd parts":
                            seen[kind].append(value)
                        break
        out[str(start)] = found
    out["keeps"] = {kind: round(statistics.median(v), 3) for kind, v in seen.items()}
    for industry, mines in KINDS.items():
        kind = "fuel" if set(mines) <= set(FUEL) else "ore"
        out["inputs"][industry] = {g: round(v * (1 - out["keeps"][kind]), 4) for g, v in bought(rows, mines)[1].items()}
    whole = "mining as a whole with its support services, taken for both kinds of mine: "
    out["sources"] = {
        "read": {str(start): "value added over output of mining less what mines buy of each other, the year of the start or the nearest at most two away, 2023 for 2027: annual national accounts of the OECD (table 6), oil, gas and coal apart from ores; the United States from the yearly use tables of the U.S. Bureau of Economic Analysis" for start in STARTS},
        "second_hand": {"inputs": "what each kind of mine buys: use table of the United States of 2017, U.S. Bureau of Economic Analysis, taken for every state"} | {f"{start}.{place}": whole + source for start, v in stands.items() for name, source in (("eurostat whole", "Eurostat nama_10_a64"), ("oecd whole", "OECD table 6")) for place in v[name]},
        "estimate": {"keeps": "median of the states and starts whose accounts tell oil, gas and coal from ores (OECD table 6), taken for every state not listed under a start"},
    }
    (ROOT / "data/economy/mining.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    for k, v in out["inputs"].items():
        print(k, round(1 - sum(v.values()), 3), v)
    print(out["keeps"], {k: len(v) for k, v in seen.items()})
    for start, v in stands.items():
        print(start, len(out[str(start)]), {k: sorted({p[:3] for p in places}) for k, places in v.items()})


if __name__ == "__main__":
    main()

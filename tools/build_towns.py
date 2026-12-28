import json, math, pathlib, re, sys, zipfile
from xml.etree import ElementTree

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/towns"
STARTS = [2000, 2008, 2014, 2022, 2027]
BACK = 5
SHARES = "F15-National-Definitions_percPop_by_category.xlsx"
SLUMS = "EN.POP.SLUM.UR.ZS.json"
INCOME = "NY.GDP.PCAP.PP.KD.json"
MARK = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"


def sheet(path, name):
    book = zipfile.ZipFile(path)
    read = lambda part: ElementTree.fromstring(book.read(part))
    words = ["".join(t.text or "" for t in x.iter(MARK + "t")) for x in read("xl/sharedStrings.xml")]
    number = 1 + [s.get("name") for s in read("xl/workbook.xml").iter(MARK + "sheet")].index(name)
    for row in read(f"xl/worksheets/sheet{number}.xml").iter(MARK + "row"):
        cells = {}
        for c in row:
            v = c.find(MARK + "v")
            if v is not None: cells[re.match("[A-Z]+", c.get("r")).group()] = words[int(v.text)] if c.get("t") == "s" else v.text
        yield cells


def shares():
    head, out = None, {}
    for row in sheet(RAW / SHARES, "Urban"):
        if head is None:
            if "ISO3_Code" in row.values(): head = {v: k for k, v in row.items()}
            continue
        k = row.get(head["ISO3_Code"], "")
        if len(k) == 3: out[k] = {int(float(y)): float(row[c]) / 100 for y, c in head.items() if re.fullmatch(r"(19|20)\d\d(\.0)?", y) and c in row}
    return out


def bank(name):
    out = {}
    for r in json.loads((RAW / name).read_text())[1]:
        if r["value"] is not None: out.setdefault({"XKX": "KOS"}.get(r["countryiso3code"], r["countryiso3code"]), {})[int(r["date"])] = r["value"]
    return out


def incomes(year):
    if year == 2027: return {c["iso3"]: c["ind"]["gdp_pc_ppp"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    return {k: v["ind"]["gdp_pc_ppp"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v}


def by_income(slum, money, states):
    pairs = [(math.log(at(money[k], 2020)), math.log(max(v[2020], 0.002) / (1 - max(v[2020], 0.002)))) for k, v in slum.items() if k in states and k in money and 2020 in v]
    mx, my = (sum(p[i] for p in pairs) / len(pairs) for i in (0, 1))
    slope = sum((x - mx) * (y - my) for x, y in pairs) / sum((x - mx) ** 2 for x, _ in pairs)
    print(f"slums by income, {len(pairs)} states in 2020: logit = {my - slope * mx:.2f} {slope:+.2f} ln(income)")
    return lambda income: 1 / (1 + math.exp(-(my + slope * (math.log(income) - mx))))


def at(d, year):
    if year in d: return d[year]
    lo, hi = max((y for y in d if y < year), default=None), min((y for y in d if y > year), default=None)
    if lo is None or hi is None: return d[hi if lo is None else lo]
    return d[lo] + (d[hi] - d[lo]) * (year - lo) / (hi - lo)


def logit(p):
    p = min(max(p, 0.02), 0.99)
    return math.log(p / (1 - p))


def main():
    town, slum = shares(), {k: {y: v / 100 for y, v in d.items()} for k, d in bank(SLUMS).items()}
    states = [c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())]
    guess = by_income(slum, bank(INCOME), set(states))
    out = {"starts": {}, "missing": [k for k in states if k not in town], "slums_by_income": [k for k in states if k not in slum]}
    for y in STARTS:
        rich = incomes(y)
        out["starts"][str(y)] = {k: [round(town[k][y], 4), round((logit(town[k][y]) - logit(town[k][y - BACK])) / BACK, 4), round(at(slum[k], y) if k in slum else guess(rich.get(k, 15000.0)), 3)] for k in states if k in town}
    text = json.dumps(out, separators=(",", ":"))
    text = re.sub(r'(\],)(?="[A-Z]{3}":)', r"\1\n", text)
    (ROOT / "data/society/towns.json").write_text(text + "\n")
    print(len(out["starts"]["2000"]), "states; without town data", out["missing"], "; slums by income", out["slums_by_income"])


if __name__ == "__main__": main()

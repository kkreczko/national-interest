import datetime, json, re, sys, zipfile
from pathlib import Path

import numpy

ROOT = Path(__file__).resolve().parent.parent

RAW = (Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw") / "fuels"
STARTS = {2000: 2000, 2008: 2008, 2014: 2014, 2022: 2022, 2027: 2025}
FUELS = {"petrol": ("SGAS", "62", "EMM_EPM0_PTE_NUS_DPGa", 34.2), "diesel": ("DESL", "65", "EMD_EPD2D_PTE_NUS_DPGa", 38.6)}
ROAD_TAX = 0.10
GALLON = 3.785411784
SURVEYS = range(2000, 2017, 2)


def survey(code):
    out = {}
    for row in json.loads((RAW / f"wdi_{code}.json").read_text())["source"]["data"]:
        key = {v["concept"]: v["id"] for v in row["variable"]}
        if row["value"] is not None:
            out[key["Country"], int(key["Time"][2:])] = row["value"]
    return out


def burnt():
    out = {}
    for line in (RAW / "intl_used.jsonl").read_text().splitlines():
        row = json.loads(line)
        product, _, state, unit = row["series_id"].split(".")[1].split("-")
        if unit == "TJ":
            for year, value in row["data"]:
                if isinstance(value, (int, float)):
                    out.setdefault((product, state), {})[int(year)] = value
    return out


def yearly(name):
    sheet = zipfile.ZipFile(RAW / "x" / f"{name}.xlsx").read("xl/worksheets/sheet2.xml").decode()
    out = {}
    for row in re.findall(r"<row.*?</row>", sheet, re.S):
        cells = re.findall(r"<v>([^<]+)</v>", row)
        if len(cells) == 2 and "." in cells[1]:
            out[(datetime.date(1899, 12, 30) + datetime.timedelta(float(cells[0]))).year] = float(cells[1]) / GALLON
    return out


def table(name):
    return {(r["countryiso3code"], int(r["date"])): r["value"] for r in json.loads((RAW / f"wdi_{name}.json").read_text())[1] if r["value"]}


def world(start):
    path = ROOT / ("data/world/countries.json" if start == 2027 else f"data/scenarios/{start}/countries.json")
    rows = json.loads(path.read_text())
    rows = {c["iso3"]: c for c in rows} if isinstance(rows, list) else rows
    return {k: v["ind"]["gdp_musd"] for k, v in rows.items() if v}


def fit(price, use):
    income, people = table("NY.GDP.PCAP.PP.KD"), table("SP.POP.TOTL")
    rows = []
    for name, (code, product, _, _) in FUELS.items():
        for (state, year), paid in price[code].items():
            litres = use.get((product, state), {}).get(year)
            if year in SURVEYS and paid >= 0.005 and litres and (state, year) in income and (state, year) in people:
                rows.append((state, (name, year), numpy.log(litres / people[state, year]), numpy.log(paid / price[code]["USA", year]), numpy.log(income[state, year])))
    groups = sorted({r[1] for r in rows})
    x = numpy.array([[r[3], r[4]] + [float(r[1] == g) for g in groups] for r in rows])
    y = numpy.array([r[2] for r in rows])
    slope = numpy.linalg.lstsq(x, y, rcond=None)[0]
    rest = y - x @ slope
    states = {}
    for i, r in enumerate(rows):
        states.setdefault(r[0], []).append(i)
    middle = sum(numpy.outer(x[i].T @ rest[i], x[i].T @ rest[i]) for i in states.values())
    inverse = numpy.linalg.inv(x.T @ x)
    error = numpy.sqrt(numpy.diag(inverse @ middle @ inverse))
    print(f"price {slope[0]:.3f} ({error[0]:.3f}), income {slope[1]:.3f} ({error[1]:.3f}), {len(rows)} readings of {len(states)} states")
    return round(-float(slope[0]), 2)


def main():
    price, use = {code: survey(code) for code, *_ in FUELS.values()}, burnt()
    abroad = {name: yearly(series) for name, (_, _, series, _) in FUELS.items()}
    out = {"thrift": fit(price, use)}
    for start, year in STARTS.items():
        out[str(start)] = {}
        asked = max(y for y in SURVEYS if y <= year)
        for state, output in sorted(world(start).items()):
            paid = worth = 0.0
            for name, (code, product, _, heat) in FUELS.items():
                past = {y: v for y, v in use.get((product, state), {}).items() if y <= year and v > 0}
                if (state, asked) not in price[code] or not past:
                    continue
                fair = price[code]["USA", asked] - ROAD_TAX
                full = past[max(past)] / heat * (abroad[name][year] - ROAD_TAX)
                paid += full * min(1.0, price[code][state, asked] / fair)
                worth += full
            if worth > 0.0 and round(paid / worth, 3) < 1.0:
                out[str(start)][state] = {"home": round(paid / worth, 3), "cost": round((worth - paid) / output, 4)}
    out["sources"] = {
        "read": {str(y): "World Bank, World Development Indicators, archived edition of April 2021, EP.PMP.SGAS.CD and EP.PMP.DESL.CD (survey of GIZ); EIA, International Energy Statistics, use of petrol and distillate; EIA, retail prices of petrol and diesel in the United States" for y in (2000, 2008, 2014)},
        "second_hand": {str(y): "price at home over the price abroad as in the last survey of the source, November 2016; litres and the price abroad of the start's own year, 2025 for 2027" for y in (2022, 2027)},
        "fitted": {"thrift": "use a head on the price at the pump and on income, petrol and diesel, surveys of 2000 to 2016, standard error by state 0.05"}}
    (ROOT / "data/economy/fuel_prices.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    for start in STARTS:
        rows = sorted(out[str(start)].items(), key=lambda r: -r[1]["cost"])
        print(start, len(rows), " ".join(f"{k} {v['home']}/{v['cost']}" for k, v in rows[:14]))


main()

import csv, json, pathlib, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/holders"
STARTS = {2000: 1999, 2008: 2007, 2014: 2013, 2022: 2021, 2027: 2025}
NEAR = 3
OECD = "https://sdmx.oecd.org/public/rest/data/OECD.SDD.NAD,DSD_NASEC20@DF_T720R_A,/A....S2...L..F3........?startPeriod=1999&format=csvfile"
BANK = "https://api.worldbank.org/v2/country/all/indicator/BM.TRF.PWKR.CD.DT?format=json&per_page=30000"


def raw(name, url):
    file = RAW / name
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "600", url], check=True, capture_output=True).stdout)
        time.sleep(1)
    return file


def near(table, year): return max((y for y in table if year - NEAR < y <= year), default=None)


def claims():
    out = {}
    for x in csv.DictReader(raw("oecd_claims.csv", OECD).open()):
        if x["OBS_VALUE"] and x["UNIT_MEASURE"] == "USD" and x["MATURITY"] == "T": out.setdefault(x["REF_AREA"], {})[int(x["TIME_PERIOD"])] = float(x["OBS_VALUE"]) * 10 ** (int(x["UNIT_MULT"]) - 6)
    return {c: {y: v for y, v in t.items() if v > 0} for c, t in out.items()}


def sent():
    out = {}
    for x in json.loads(raw("wb_BM.TRF.PWKR.CD.DT.json", BANK).read_text())[1]:
        if x["value"]: out.setdefault(x["countryiso3code"], {})[int(x["date"])] = x["value"] / 1e6
    return out


states = json.loads((ROOT / "data/world/accounts.json").read_text())["starts"]
blocks = []
for key, table in (("bonds", claims()), ("remittances", sent())):
    rows = []
    for start, year in STARTS.items():
        at = {c: [round(t[y], 1), y] for c, t in sorted(table.items()) if c in states[str(start)]["gdp_musd"] and (y := near(t, year))}
        print(key, start, len(at), round(sum(v[0] for v in at.values()) / 1e3))
        rows.append(f'  "{start}": {{\n' + ",\n".join(f'   "{c}": {json.dumps(v)}' for c, v in at.items()) + "\n  }")
    blocks.append(f' "{key}": {{\n' + ",\n".join(rows) + "\n }")
SOURCES = {"read": {
    "bonds": "debt securities of foreign issuers held by residents, millions of dollars: OECD financial balance sheets, liabilities of the rest of the world (S2), instrument F3",
    "remittances": "personal remittances paid, millions of dollars: World Bank, World Development Indicators, BM.TRF.PWKR.CD.DT"}}
(ROOT / "data/economy/abroad.json").write_text("{\n" + ",\n".join(blocks) + ',\n "sources": ' + json.dumps(SOURCES, indent=1).replace("\n", "\n ") + "\n}\n")

import csv, io, json, pathlib, statistics, subprocess, sys, time, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/holders"
STARTS = {2000: 1999, 2008: 2007, 2014: 2013, 2022: 2021, 2027: 2025}
NEAR = 3
EURO = {**dict.fromkeys(["AUT", "BEL", "DEU", "ESP", "FIN", "FRA", "IRL", "ITA", "LUX", "NLD", "PRT"], 1999), "GRC": 2001, "SVN": 2007, "CYP": 2008, "MLT": 2008, "SVK": 2009, "EST": 2011, "LVA": 2014, "LTU": 2015, "HRV": 2023, "BGR": 2026}
PARTS = ["bank", "central", "funds", "homes", "abroad"]
UNION = {"AT": "AUT", "BE": "BEL", "BG": "BGR", "CY": "CYP", "CZ": "CZE", "DE": "DEU", "DK": "DNK", "EE": "EST", "ES": "ESP", "FI": "FIN", "FR": "FRA", "GR": "GRC", "EL": "GRC", "HR": "HRV", "HU": "HUN", "IE": "IRL", "IT": "ITA", "LT": "LTU", "LU": "LUX", "LV": "LVA", "MT": "MLT", "NL": "NLD", "NO": "NOR", "PL": "POL", "PT": "PRT", "RO": "ROU", "SE": "SWE", "SI": "SVN", "SK": "SVK"}
ECB = "https://data-api.ecb.europa.eu/service/data/GFS/A.N..W1+W2.S13..C.L.LE.GD.T._Z.XDC_R_B1GQ._T.F.V.N._T?format=csvdata"
EUROSTAT = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/gov_10dd_ggd?format=JSON&lang=en&na_item=GD&sector=S13&maturity=TOTAL&unit=PC_GDP"
OECD = "https://sdmx.oecd.org/public/rest/data/OECD.SDD.NAD,DSD_NASEC20@"
BANK = "https://api.worldbank.org/v2"
FED = "https://www.federalreserve.gov/releases/z1/current/z1_csv_files.zip"
TREASURIES = {"central": ["LM713061103"], "bank": ["LM763061100", "LM753061103", "LM743061103", "LM473061105", "LM733061103", "LM663061105"], "funds": ["LM513061105", "LM543061105", "LM573061105", "LM223061143", "FL633061105", "LM653061105", "LM553061103", "LM563061103", "LM623061103", "LM403061105", "FL673061103", "FL503061123"], "homes": ["LM153061105", "LM103061103", "LM113061003", "LM213061103"], "abroad": ["LM263061105"]}
TOWNS = {"bank": ["LM763062005", "LM753062003", "LM743062003", "LM473062005", "LM663062005"], "funds": ["LM513062005", "LM543062005", "LM223062043", "FL633062000", "LM653062003", "LM553062003", "LM563062003", "LM463062005", "LM623062003", "LM403062005", "FL503062003"], "homes": ["LM153062005", "LM103062003", "LM113062003", "LM213062003"], "abroad": ["LM263062003"]}
RESERVES_ELSEWHERE = ["JPN", "CAN"]


def raw(name, url):
    file = RAW / name
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "600", url], check=True, capture_output=True).stdout)
        time.sleep(1)
    return file


def near(table, year): return max((y for y in table if year - NEAR < y <= year), default=None)
def even(v): s = sum(v); return [x / s for x in v]


def ecb():
    at = {}
    for x in csv.DictReader(raw("ecb_gd.csv", ECB).open()):
        if x["OBS_VALUE"]: at.setdefault(UNION.get(x["REF_AREA"]), {}).setdefault(int(x["TIME_PERIOD"]), {})[x["COUNTERPART_AREA"] + x["COUNTERPART_SECTOR"]] = float(x["OBS_VALUE"])
    return {c: {y: [v["W2S12T"], v["W2S121"], v["W2S12P"], v["W2S1U"], v["W1S1"]] for y, v in t.items() if len(v) == 7} for c, t in at.items() if c}


def eurostat():
    d = json.loads(raw("es_gd.json", EUROSTAT).read_text())
    index = {k: d["dimension"][k]["category"]["index"] for k in d["id"]}
    def cell(**at):
        place = 0
        for k, n in zip(d["id"], d["size"]): place = place * n + index[k][at.get(k, next(iter(index[k])))]
        return d["value"].get(str(place))
    out = {}
    for g in index["geo"]:
        for t in index["time"]:
            v = [cell(geo=g, time=t, sector2=s) for s in ("S122_S123", "S121", "S124-S129", "S11_S14_S15", "S2")]
            if g in UNION and None not in v: out.setdefault(UNION[g], {})[int(t)] = v
    return out


def federal():
    sums = {}
    with zipfile.ZipFile(raw("z1.zip", FED)) as z:
        for table, owners in (("F3_2_s", TREASURIES), ("F3_4_s", TOWNS)):
            rows = csv.DictReader(io.TextIOWrapper(z.open(next(n for n in z.namelist() if n.endswith(f"csv/{table}.csv")))))
            for r in rows:
                if not r["date"].endswith("Q4") or int(r["date"][:4]) < 1990: continue
                at = sums.setdefault(int(r["date"][:4]), dict.fromkeys(PARTS, 0.0))
                for part, codes in owners.items(): at[part] += sum(float(r[f"{k}.Q"] or 0) for k in codes)
    return {"USA": {y: [v[p] for p in PARTS] for y, v in sums.items()}}


def oecd(name, table, key):
    file = raw(name, f"{OECD}{table},/{key}?startPeriod=1999&format=csvfile")
    return [x for x in csv.DictReader(file.open()) if x["OBS_VALUE"] and x["UNIT_MEASURE"] == "XDC" and x["MATURITY"] == "T"]


def sheets():
    key = ".".join(["A", "", "+".join(RESERVES_ELSEWHERE), "", "", "", "", "", "", "F3+F4"] + [""] * 8)
    have, owe = {}, {}
    for x in oecd("oecd_sheets.csv", "DF_T720R_A", key):
        at = (x["REF_AREA"], int(x["TIME_PERIOD"]))
        if x["ACCOUNTING_ENTRY"] == "A" and x["INSTR_ASSET"] == "F3": have.setdefault(at, {})[x["SECTOR"]] = float(x["OBS_VALUE"])
        if x["ACCOUNTING_ENTRY"] == "L" and x["SECTOR"] == "S13": owe[at] = owe.get(at, 0.0) + float(x["OBS_VALUE"])
    out = {}
    for (c, y), v in have.items():
        if "S121" not in v or not owe.get((c, y)): continue
        funds = v.get("S124", 0.0) + v.get("S128", 0.0) + v.get("S129", 0.0) + v.get("S1314", 0.0)
        out.setdefault(c, {})[y] = (min(v["S121"] / owe[c, y], 0.9), [v["S12T"], funds, v["S11"] + v["S1M"]])
    return out


def whom():
    key = ".".join(["A", "", "", "", "S1+S2", "S13", "", "A", "", "F3+F4"] + [""] * 8)
    sums = {}
    for x in oecd("oecd_whom.csv", "DF_T725R_A", key):
        at = sums.setdefault(x["REF_AREA"], {}).setdefault(int(x["TIME_PERIOD"]), {})
        at[x["SECTOR"]] = at.get(x["SECTOR"], 0.0) + float(x["OBS_VALUE"])
    return {c: {y: v["S2"] / (v["S1"] + v["S2"]) for y, v in t.items() if len(v) == 2 and v["S1"] + v["S2"] > 0} for c, t in sums.items()}


def loans(series):
    data = json.loads(raw(f"ids_{series}.json", f"{BANK}/sources/6/country/all/counterpart-area/WLD/series/{series}/time/all/data?format=json&per_page=30000").read_text())["source"]
    out = {}
    for x in (data[0] if isinstance(data, list) else data)["data"]:
        at = {v["concept"]: v["id"] for v in x["variable"]}
        if x["value"] is not None: out.setdefault(at["Country"], {})[int(at["Time"][2:])] = x["value"]
    return out


def ask(series, source):
    path = f"{BANK}/country/all/indicator/{series}?source={source}&format=json&per_page=30000"
    out = {}
    for x in json.loads(raw(f"wb_{series}.json", path).read_text())[1]:
        if x["value"] is not None and x["countryiso3code"] and x["date"][4:] in ("", "Q4"): out.setdefault(x["countryiso3code"], {})[int(x["date"][:4])] = x["value"]
    return out


def residence(level):
    home, away = (ask(f"DP.DOD.{k}.CR.{level}.Z1", 20) for k in ("DECD", "DECX"))
    return {c: {y: away[c][y] / (away[c][y] + v) for y, v in t.items() if y in away.get(c, {}) and away[c][y] + v > 0} for c, t in home.items()}


book = json.loads((ROOT / "data/world/accounts.json").read_text())["starts"]
full = [("ecb", ecb()), ("eurostat", eurostat()), ("fed", federal())]
inside = sheets()
half = [("whom", whom()), ("general", residence("GG")), ("central", residence("CG"))]
owed = loans("DT.DOD.DPPG.CD")
starts, usual, count = {}, {}, {}
for start, year in STARTS.items():
    rows = {}
    for kind, table in full:
        for c, t in table.items():
            y = near(t, year)
            if c not in rows and y and sum(t[y]) > 0: rows[c] = [*even(t[y]), kind, y]
    parts = list(zip(*[even(r[:4]) for c, r in rows.items() if EURO.get(c, 9999) > year]))
    usual[start] = even([statistics.median(p) for p in parts])
    for kind, table in half:
        for c, t in table.items():
            y = near(t, year)
            if c in rows or not y: continue
            away, home = t[y], usual[start]
            z = near(inside.get(c, {}), year)
            if z:
                bank, rest = inside[c][z]
                bank = min(bank, 1 - away)
                split = even(rest)
                rows[c] = [(1 - away - bank) * split[0], bank, (1 - away - bank) * split[1], (1 - away - bank) * split[2], away, "sheets", y]
            else: rows[c] = [*[(1 - away) * k for k in home], away, kind, y]
    for c, t in owed.items():
        y = near(t, year)
        gdp, debt = (book[str(start)][k].get(c) for k in ("gdp_musd", "debt_gdp"))
        if c in rows or not y or not gdp or not debt: continue
        away = min(t[y] / 1e6 / (gdp * debt), 0.95)
        rows[c] = [*[(1 - away) * k for k in usual[start]], away, "loans", y]
    starts[start] = {c: [*[round(x, 4) for x in r[:5]], *r[5:]] for c, r in sorted(rows.items())}
    for r in starts[start].values(): count[r[5]] = count.get(r[5], 0) + 1
out = {"usual": {y: [round(x, 4) for x in v] for y, v in usual.items()}, "starts": starts}
lines = ["{", ' "parts": ' + json.dumps(PARTS) + ",", ' "usual": ' + json.dumps(out["usual"]) + ",", ' "starts": {']
blocks = []
for y, rows in starts.items(): blocks.append(f'  "{y}": {{\n' + ",\n".join(f'   "{c}": {json.dumps(r)}' for c, r in rows.items()) + "\n  }")
KINDS = {
    "ecb": "holders of the debt of general government by sector and residence, European Central Bank, government finance statistics",
    "eurostat": "the same from Eurostat, gov_10dd_ggd, for states and years the former leaves empty",
    "fed": "holders of Treasury and municipal securities, Financial Accounts of the United States (Z.1), tables F3.2 and F3.4; loans and funds of the government itself are left out",
    "sheets": "abroad: World Bank, Quarterly Public Sector Debt; central bank: its debt securities against debt securities and loans owed by general government, OECD financial balance sheets; the rest in proportion to the debt securities each sector holds",
    "whom": "abroad: OECD financial balance sheets with the counterpart named",
    "general": "abroad: World Bank, Quarterly Public Sector Debt, general government",
    "central": "abroad: the same, central government",
    "loans": "abroad: public and publicly guaranteed long-term external debt, World Bank International Debt Statistics, against the debt of the start, never above 0.95"}
SOURCES = {"read": {"starts": "shares of the public debt by holder, then the kind of source, as in kinds, and the year"},
    "estimate": {"usual": "how the part held at home is split where only the part abroad is on record, or nothing: the median of the states with a currency of their own whose holders are on record at that start, in the order bank, central, funds, homes"}}
text = "\n".join(lines) + "\n" + ",\n".join(blocks) + "\n },\n" + ' "kinds": ' + json.dumps(KINDS, indent=1, ensure_ascii=False).replace("\n", "\n ") + ",\n" + ' "sources": ' + json.dumps(SOURCES, indent=1, ensure_ascii=False).replace("\n", "\n ") + "\n}\n"
(ROOT / "data/economy/holders.json").write_text(text)
print(count, out["usual"])

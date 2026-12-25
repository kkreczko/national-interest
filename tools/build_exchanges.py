import json, os, pathlib, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(os.environ.get("NI_RAW", ROOT / "data/raw")) / "market"
STARTS = {2000: 1999, 2008: 2007, 2014: 2013, 2022: 2021, 2027: 2025}
PACE = {2000: .6, 2008: .85, 2014: .95, 2022: 1, 2027: 1}
CITY = dict(USA=("Nowy Jork", "New York"), CHN=("Szanghaj", "Shanghai"), IND=("Mumbaj", "Mumbai"), BRA=("São Paulo", "São Paulo"), DEU=("Frankfurt", "Frankfurt"), CHE=("Zurych", "Zurich"),
    CAN=("Toronto", "Toronto"), AUS=("Sydney", "Sydney"), ITA=("Mediolan", "Milan"), TUR=("Stambuł", "Istanbul"), ZAF=("Johannesburg", "Johannesburg"), NGA=("Lagos", "Lagos"), KAZ=("Ałmaty", "Almaty"),
    PAK=("Karaczi", "Karachi"), VNM=("Ho Chi Minh", "Ho Chi Minh City"), ISR=("Tel Awiw", "Tel Aviv"), MAR=("Casablanca", "Casablanca"), TZA=("Dar es Salaam", "Dar es Salaam"), CIV=("Abidżan", "Abidjan"), NLD=("Amsterdam", "Amsterdam"))
FOREIGN = dict(USA=.17, JPN=.3, GBR=.55, DEU=.5, FRA=.4, ITA=.45, ESP=.48, NLD=.7, CHE=.5, SWE=.4, DNK=.5, NOR=.4, FIN=.45, BEL=.4, AUT=.45, IRL=.6, PRT=.45, GRC=.5, POL=.35, HUN=.5, CZE=.35, ROU=.3, KOR=.3, TWN=.4,
    IND=.18, CHN=.05, BRA=.45, MEX=.35, CHL=.15, COL=.2, PER=.3, ARG=.2, TUR=.35, RUS=.2, ZAF=.35, SAU=.12, ARE=.18, QAT=.15, KWT=.12, IDN=.4, THA=.3, MYS=.2, PHL=.3, VNM=.15, AUS=.35, NZL=.35, CAN=.3, SGP=.5, ISR=.3, EGY=.25, NGA=.25, KEN=.35, PAK=.1, IRN=.01, BLR=.02)
MANUAL = {"TWN": {2000: (462, 2.886, .1, 1.2, False), 2008: (698, 1.533, .33, 1.606, True), 2014: (838, .826, .346, 1.61, True), 2022: (959, 1.766, .43, 2.593, True), 2027: (1063, 1.185, .454, 3.288, True)}}
DOUBLED = [("IND", "2025")]
SIZE = {"FRA": {2022: 1.1, 2027: 1.05}, "NLD": {2022: 1.3, 2027: 1.15}, "SWE": {2008: 1.2, 2014: 1.25, 2022: 1.8, 2027: 1.5},
    "DNK": {2008: .85, 2014: .9, 2022: 1.8, 2027: .9}, "FIN": {2008: 1.4, 2014: .75, 2022: 1.2, 2027: .9}, "NOR": {2022: .75, 2027: .75}, "BEL": {2022: .7, 2027: .65}, "ITA": {2022: .4, 2027: .42},
    "PRT": {2022: .35, 2027: .33}, "IRL": {2022: .3, 2027: .2}, "GBR": {2027: .95}}
STALE = .45
KNOWN = {"FRA", "NLD", "PRT", "IRL", "GBR", "BEL", "DNK", "FIN", "ISL", "ITA", "NOR", "SWE", "EST", "LVA", "LTU", "SVK", "MKD", "MNE", "SRB", "BIH", "UKR", "MDA"}

def series(k): return json.loads((RAW / f"{k}.json").read_text())
def at(d, iso, year, back):
    for y in range(year, year - back, -1):
        v = d.get(iso, {}).get(str(y))
        if v is not None: return v

if __name__ == "__main__":
    count, turn, cap = series("CM.MKT.LDOM.NO"), series("CM.MKT.TRNR"), series("CM.MKT.LCAP.GD.ZS")
    for iso, year in DOUBLED: cap[iso].pop(year, None)
    isos = [c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())]
    out = {}
    for start, year in STARTS.items():
        rows = {}
        for iso in isos:
            back = 25 if iso in KNOWN else 6
            n, t = at(count, iso, year, back), at(turn, iso, year, back)
            old = iso in KNOWN and at(turn, iso, year, 6) is None and at(turn, iso, year, 25) is not None
            if old: t = STALE * 100
            guess = n is None or t is None or old or start in SIZE.get(iso, {})
            if iso in MANUAL: n, t = MANUAL[iso][start][0], MANUAL[iso][start][1] * 100
            if n is None and iso in KNOWN: n = 20
            if not n: continue
            row = {"listed": round(n), "turnover": round(min(max((t if t is not None else 5) / 100, .01), 3), 2), "foreign": round(FOREIGN.get(iso, .15) * PACE[start], 3)}
            size = SIZE[iso][start] if start in SIZE.get(iso, {}) else (at(cap, iso, year, back) or 0) / 100
            if size: row["size"] = round(min(size, 3.5), 3)
            if iso in MANUAL: row["foreign"], row["size"], guess = MANUAL[iso][start][2], MANUAL[iso][start][3], not MANUAL[iso][start][4]
            if guess: row["estimated"] = True
            if iso in CITY: row["pl"], row["en"] = CITY[iso]
            rows[iso] = row
        out[str(start)] = rows
    text = "{\n" + ",\n".join(f'"{y}": {{\n' + ",\n".join(f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in r.items()) + "\n}" for y, r in out.items()) + "\n}\n"
    (ROOT / "data/economy/exchanges.json").write_text(text)
    print({y: len(r) for y, r in out.items()}, file=sys.stderr)

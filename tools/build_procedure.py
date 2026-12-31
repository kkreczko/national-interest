import json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1]) / "edp"
OUT = ROOT / "data/economy/procedure.json"
NAMES = {"Belgium": "BEL", "Bulgaria": "BGR", "Czechia": "CZE", "Denmark": "DNK", "Germany": "DEU", "Estonia": "EST", "Ireland": "IRL", "Greece": "GRC", "Spain": "ESP", "France": "FRA", "Croatia": "HRV", "Italy": "ITA", "Cyprus": "CYP", "Latvia": "LVA", "Lithuania": "LTU", "Luxembourg": "LUX", "Hungary": "HUN", "Malta": "MLT", "Netherlands": "NLD", "Austria": "AUT", "Poland": "POL", "Portugal": "PRT", "Romania": "ROU", "Slovenia": "SVN", "Slovakia": "SVK", "Finland": "FIN", "Sweden": "SWE"}
TWO = {"BE": "BEL", "BG": "BGR", "CZ": "CZE", "DK": "DNK", "DE": "DEU", "EE": "EST", "EL": "GRC", "ES": "ESP", "HR": "HRV", "LV": "LVA", "LT": "LTU", "HU": "HUN", "AT": "AUT", "PL": "POL", "PT": "PRT", "SI": "SVN", "SK": "SVK", "FI": "FIN"}
world = {c["iso3"]: c for c in json.loads((ROOT / "data/world/countries.json").read_text())}
euro = 1 / next(c["currency"]["per_usd"] for c in world.values() if c["currency"]["code"] == "EUR")
rules = json.loads(OUT.read_text())
social = {NAMES[r["county"]]: float(r["sum_eu_allocation_in_eur_current"]) / 1e6 for r in json.loads((RAW / "esf.json").read_text()) if r["fund_allocation"] == "ESF+" and r["county"] in NAMES}
funds = {}
for r in json.loads((RAW / "cohesion.json").read_text()):
    if r["year"] == "2027" and r["county_initiative"] in NAMES and r["fund_allocation"] in ("ERDF/ESF+", "CF", "JTF"):
        k = NAMES[r["county_initiative"]]
        funds[k] = funds.get(k, 0.0) + float(r["eu_allocation_in_m_eur_current_prices"])
rules["funds"] = {k: round((v - social.get(k, 0.0)) * euro / world[k]["ind"]["gdp_musd"], 5) for k, v in sorted(funds.items())}
usual = {}
for file, year in (("cofog.json", "2021"), ("cofog_es.json", "2024")):
    d = json.loads((RAW / file).read_text())
    for k, i in d["dimension"]["geo"]["category"]["index"].items():
        if k in TWO and (k == "ES") == (year == "2024"): usual[TWO[k]] = round(d["value"][str(i)] / 100, 4)
rules["guns"]["usual"] = dict(sorted(usual.items()))
OUT.write_text("{\n" + ",\n".join(f"{json.dumps(k)}: {json.dumps(v, ensure_ascii=False, indent=0 if k == 'sources' else None)}" for k, v in rules.items()) + "\n}\n")

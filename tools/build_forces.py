import csv, html, json, pathlib, re, statistics, sys, tarfile, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/forces"
STARTS = [2000, 2008, 2014, 2022, 2027]
FILES = {
    "lis.csv": "https://rplumber.ilo.org/data/indicator/?id=LAP_2GDP_NOC_RT_A&format=.csv",
    "gdpdef.csv": "https://fred.stlouisfed.org/graph/fredgraph.csv?id=GDPDEF",
    "fb.tar.gz": "https://codeload.github.com/factbook/factbook.json/tar.gz/refs/heads/master",
}
NAMES = {"Burma": "MMR", "Turkey": "TUR", "DRC": "COD", "Congo (Brazzaville)": "COG", "none": "CAF", "Cabo Verde": "CPV", "The Gambia": "GMB", "The Bahamas": "BHS", "The Dominican": "DOM", "West Bank": "PSE", "United States": "USA", "Eswatini": "SWZ", "North Macedonia": "MKD", "Cote d'Ivoire": "CIV", "Czechia": "CZE", "Timor-Leste": "TLS", "Papua New Guinea": "PNG", "Micronesia": "FSM", "Sao Tome and Principe": "STP"}
GIVEN = {"UKR": 925000, "SDN": 200000}
BACK = {"GEO"}
FREE = re.compile(r"no conscription|no compulsory|conscription (?:was )?(?:abolished|ended|suspended)|no mandatory|not enforced|never been applied|not currently utilized|not utilized|there is no conscription|service is voluntary", re.I)
DUTY = re.compile(r"compulsory|conscript|mandatory (?:military|national)|mandates military service|service is mandatory", re.I)
RARE = re.compile(r"selective|lottery|unclear|emergency|will be reinstated|under Bashar|callups|laws allow|militia training", re.I)


def fetch(name):
    path = RAW / name
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        path.write_bytes(urllib.request.urlopen(urllib.request.Request(FILES[name], headers={"User-Agent": "curl"}), timeout=300).read())
    return path


def plain(text): return html.unescape(re.sub("<[^>]+>", "", text or ""))


def strength(text):
    m = re.search(r"(\d[\d,.]*)(?:\s*(?:-|to)\s*(\d[\d,.]*))?(\s*million)?", re.sub(r"\(20\d\d\)", "", text))
    if not m: return None
    a = float(m[1].replace(",", "").rstrip("."))
    b = float(m[2].replace(",", "").rstrip(".")) if m[2] else a
    if m[3]: return (a + b) / 2 * 1e6
    if b >= 1000 > a: a *= 1000
    return (a + b) / 2


states = {x["iso3"]: x for x in json.loads((ROOT / "data/world/countries.json").read_text())}
english = {x["name_en"]: k for k, x in states.items()}
heads, service = {}, {}
with tarfile.open(fetch("fb.tar.gz")) as pack:
    for item in pack:
        if not re.fullmatch(r"[^/]+/[^/]+/\w+\.json", item.name): continue
        page = json.load(pack.extractfile(item))
        name = plain(page.get("Government", {}).get("Country name", {}).get("conventional short form", {}).get("text")).replace("ô", "o")
        iso = NAMES.get(name) or english.get(name)
        army = page.get("Military and Security", {})
        if iso not in states: continue
        n = GIVEN.get(iso) or strength(plain(army.get("Military and security service personnel strengths", {}).get("text")))
        if n: heads[iso] = n
        words = plain(army.get("Military service age and obligation", {}).get("text"))
        if words: service[iso] = words

active = {}
for iso, n in sorted(heads.items()):
    counted = states[iso]["ind"]["mil_personnel"]
    if counted > 0 and n < 0.97 * counted: active[iso] = round(n / counted, 3)
own = {k for k in states if (p := ROOT / f"data/politics/{k}.json").exists() and '"conscription"' in p.read_text()}
drafted = {}
for iso, words in sorted(service.items()):
    if iso in own: continue
    if iso in BACK or DUTY.search(words) and not FREE.search(words) and not RARE.search(words): drafted[iso] = "duty"
    else: drafted[iso] = "free"

labour = {}
for row in csv.DictReader(fetch("lis.csv").open()):
    if row["obs_value"] and row["ref_area"] in states: labour.setdefault(row["ref_area"], {})[int(row["time"])] = float(row["obs_value"]) / 100
shares = {}
for year in STARTS:
    table = {k: round(v[min(v, key=lambda y: (abs(y - year), y))], 3) for k, v in sorted(labour.items())}
    shares[str(year)] = {"_": round(statistics.median(table.values()), 3), **table}
price = {}
for row in csv.reader(fetch("gdpdef.csv").open()):
    if row[0][:4].isdigit(): price.setdefault(int(row[0][:4]), []).append(float(row[1]))
latest = max(price)
index = {str(y): round(statistics.mean(price[y]), 2) for y in (2000, 2008, 2014, 2022, 2024)}
index["2027"] = price[latest][-1]

out = {
    "active": active,
    "service": {k: int(v == "duty") for k, v in drafted.items()},
    "labour": shares,
    "sources": {
        "read": {
            "active": "CIA, The World Factbook, edition of January 2026: active armed forces in 2025, the middle where it gives a range, over the headcount of the World Bank in data/world/countries.json, which also counts paramilitary forces; states where the Factbook's figure is not lower are left out; Ukraine and Sudan taken by hand from the same text",
            "service": "CIA, The World Factbook, edition of January 2026, military service age and obligation, for states without a conscription policy of their own in data/politics: 1 where service is compulsory and in use (Georgia by hand: abolished in 2016 and brought back in 2017), 0 for the rest, selective service counted as 0",
            "labour": "International Labour Organization, ILOSTAT, labour income share of output (SDG 10.4.1, modelled), the year nearest to the start, from 2004 on",
        },
        "estimate": {f"labour.{y}._": "the median of the states with a figure" for y in STARTS},
    },
}
(ROOT / "data/military/people.json").write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
(ROOT / "data/economy/dollars.json").write_text(json.dumps({"index": index, "sources": {"read": {"index": f"US Bureau of Economic Analysis through FRED, GDPDEF, mean of the year; for 2027 the latest quarter read, the {len(price[latest])}rd of {latest}"}}}, indent=1) + "\n")
print(len(active), "states with paramilitary forces in the headcount;", "duty", [k for k, v in out["service"].items() if v], index, {y: t["_"] for y, t in shares.items()})

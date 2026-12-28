import collections, json, math, pathlib, statistics, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/state"
SOURCES = {"GOV_WGI_CC.EST": 3, "GOV_WGI_GE.EST": 3, "IC.FRM.CORR.CORR1": 13, "IC.FRM.CORR.CORR2": 13, "IC.FRM.CORR.CORR8": 13, "IC.FRM.CORR.CORR9": 13, "IC.FRM.CORR.CRIME9": 13, "BI.EMP.TOTL.PB.ZS": 64, "BI.EMP.TOTL.PB.PA.ZS": 64}
GIFTS = {"tax": "IC.FRM.CORR.CORR1", "tenders": "IC.FRM.CORR.CORR2", "regions": "IC.FRM.CORR.CORR8", "customs": "IC.FRM.CORR.CORR9", "courts": "IC.FRM.CORR.CRIME9"}
FIELDS = ["tax", "customs", "regions", "tenders", "courts", "staff"]
PART = (0.08, 0.7)

def fetch(series):
    path = RAW / f"{series}.json"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-s", "-A", "curl", "-o", str(path), f"https://api.worldbank.org/v2/sources/{SOURCES[series]}/country/all/series/{series}/time/all/data?format=json&per_page=30000"], check=True)
        time.sleep(1)
    out = collections.defaultdict(dict)
    for x in json.loads(path.read_text())["source"]["data"]:
        if x["value"] is None: continue
        v = {y["concept"]: y for y in x["variable"]}
        out[v["Country"]["id"]][int(v["Time"]["value"][-4:])] = x["value"]
    return out

def near(s, year): return s[min(s, key=lambda y: (abs(y - year), -y))]
def index(x): return min(max((x + 2.5) / 5, 0.02), 0.98)
def fit(xs, ys):
    mx, my = statistics.mean(xs), statistics.mean(ys)
    b = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sum((x - mx) ** 2 for x in xs)
    return my - b * mx, b
def correlation(xs, ys): return statistics.correlation(xs, ys) if len(xs) > 10 else 0.0

countries = {c["iso3"]: c["ind"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
clean, able = fetch("GOV_WGI_CC.EST"), fetch("GOV_WGI_GE.EST")
shift, report = collections.defaultdict(dict), {}
for desk, series in GIFTS.items():
    seen = [(c, y, index(near(clean[c], y)), v) for c, t in fetch(series).items() if c in countries and c in clean for y, v in t.items()]
    a, b = fit([x[2] for x in seen], [x[3] for x in seen])
    rest = collections.defaultdict(dict)
    for c, y, x, v in seen: rest[c][y] = (v - a - b * x) / b
    pairs = [(t[p], t[q]) for t in rest.values() for p, q in zip(sorted(t), sorted(t)[1:])]
    trust = max(0.0, correlation([p[0] for p in pairs], [p[1] for p in pairs]))
    report[desk] = {"at_zero": round(a, 2), "slope": round(b, 2), "repeat": round(trust, 3), "surveys": len(seen), "states": len(rest)}
    for c, t in rest.items():
        n = len(t)
        shift[c][desk] = max(-0.15, min(0.15, statistics.mean(t.values()) * n * trust / (1 + (n - 1) * trust)))
def late(s): return {c: statistics.median([t[y] for y in sorted(t)[-5:]]) for c, t in s.items() if c in countries}
public = fetch("BI.EMP.TOTL.PB.ZS")
part = {c: v for c, v in late(fetch("BI.EMP.TOTL.PB.PA.ZS")).items() if PART[0] < v < PART[1]}
usual = statistics.median(part.values())
known = [(index(near(able[c], max(t))), t[max(t)]) for c, t in public.items() if c in countries and c in able]
a, b = fit([x[0] for x in known], [x[1] for x in known])
report["staff"] = {"public_at_zero": round(a, 4), "public_slope": round(b, 4), "administration_part": round(usual, 4)}
states, filled = {}, {k: [] for k in FIELDS}
for c, ind in sorted(countries.items()):
    mine = shift.get(c, {})
    centre = statistics.mean(mine.values()) if mine else 0.0
    row = [mine[k] - centre if k in mine else 0.0 for k in FIELDS[:5]]
    for k in FIELDS[:5]:
        if k not in mine: filled[k].append(c)
    share = late(public)[c] if c in public else a + b * ind["gov_eff"]
    office = part[c] if c in part else usual
    if c not in public or c not in part: filled["staff"].append(c)
    work = ind["labor_force"] * (1 - ind["unemployment"])
    row.append(1000 * share * office * work / ind["population"])
    states[c] = [round(x, 4) for x in row]
text = json.dumps({"fields": FIELDS, "fits": report, "states": states, "filled": filled}, separators=(",", ":")).replace('],"', '],\n"')
(ROOT / "data/state").mkdir(exist_ok=True)
(ROOT / "data/state/desks.json").write_text(text + "\n")
print(json.dumps(report, indent=1), {k: len(v) for k, v in filled.items()})
print({c: states[c] for c in ("POL", "DEU", "NGA", "GEO", "IND", "USA", "CHN", "ZAF")})
staff = sorted(x[5] for x in states.values())
print("staff per 1000 people", staff[0], staff[len(staff) // 2], staff[-1])

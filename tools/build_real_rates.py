import collections
import csv
import io
import json
import statistics
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STARTS = (2000, 2008, 2014, 2022, 2027)
NAMES = {"AR": "ARG", "AT": "AUT", "AU": "AUS", "BE": "BEL", "BR": "BRA", "CA": "CAN", "CH": "CHE", "CL": "CHL", "CN": "CHN", "CO": "COL", "CZ": "CZE", "DE": "DEU", "DK": "DNK", "ES": "ESP", "FR": "FRA", "GB": "GBR", "GR": "GRC", "HK": "HKG",
         "HR": "HRV", "HU": "HUN", "ID": "IDN", "IL": "ISR", "IN": "IND", "IS": "ISL", "IT": "ITA", "JP": "JPN", "KR": "KOR", "KW": "KWT", "MA": "MAR", "MK": "MKD", "MX": "MEX", "MY": "MYS", "NL": "NLD", "NO": "NOR", "NZ": "NZL", "PE": "PER",
         "PH": "PHL", "PL": "POL", "PT": "PRT", "RO": "ROU", "RS": "SRB", "RU": "RUS", "SA": "SAU", "SE": "SWE", "TH": "THA", "TR": "TUR", "US": "USA", "XM": "EMU", "ZA": "ZAF"}
JOINED = {"AUT": 1999, "BEL": 1999, "DEU": 1999, "ESP": 1999, "FIN": 1999, "FRA": 1999, "IRL": 1999, "ITA": 1999, "LUX": 1999, "NLD": 1999, "PRT": 1999, "GRC": 2001, "SVN": 2007, "CYP": 2008, "MLT": 2008, "SVK": 2009, "EST": 2011,
          "LVA": 2014, "LTU": 2015, "HRV": 2023, "BGR": 2026}
ESTIMATES = Path.home() / ".local/opt/rstar/estimates.json"
SPAN, LEAST, TOP = 10, 4, 60.0


def policy(raw):
    pack = zipfile.ZipFile(raw / "rstar/WS_CBPOL_csv_col.zip")
    rows = csv.reader(io.TextIOWrapper(pack.open(pack.namelist()[0]), "utf8"))
    head = next(rows)
    out = {}
    for row in rows:
        name = NAMES.get(row[head.index("REF_AREA")][:2])
        if not name or not row[head.index("FREQ")].startswith("M"):
            continue
        years = collections.defaultdict(list)
        for key, value in zip(head, row):
            if len(key) == 7 and key[4] == "-" and value not in ("", "NaN"):
                years[int(key[:4])].append(float(value))
        out[name] = {y: statistics.mean(v) for y, v in years.items() if len(v) >= 6}
    return out


def prices(raw):
    out = collections.defaultdict(dict)
    for row in json.loads((raw / "audit/wb_FP.CPI.TOTL.ZG.json").read_text())[1]:
        if row["value"] is not None:
            out[row["countryiso3code"]][int(row["date"])] = row["value"]
    return out


def line(pairs):
    x, y = (statistics.mean(v) for v in zip(*pairs))
    slope = sum((a - x) * (b - y) for a, b in pairs) / sum((a - x) ** 2 for a, _ in pairs)
    return y - slope * x, slope


def fit(points, level):
    ground, gap, seen = ([f(p) for p in points] for f in (lambda p: p[2], lambda p: p[3] - p[2], lambda p: p[4]))
    rest = [b - a for a, b in zip(ground, seen)]
    mx, my = (statistics.mean(gap), statistics.mean(rest)) if level else (0.0, 0.0)
    weight = sum((x - mx) * (y - my) for x, y in zip(gap, rest)) / sum((x - mx) ** 2 for x in gap)
    return weight, my - weight * mx


def left_out(points, at, level):
    errors = []
    for name in {p[at] for p in points}:
        weight, base = fit([p for p in points if p[at] != name], level)
        errors += [p[2] + weight * (p[3] - p[2]) + base - p[4] for p in points if p[at] == name]
    return statistics.mean(e * e for e in errors) ** 0.5


def main():
    raw = Path(sys.argv[1])
    rate, infl = policy(raw), prices(raw)
    pairs = [(infl[k][y], v) for k in rate for y, v in rate[k].items() if y in infl[k] and -2 <= infl[k][y] < TOP]
    print("policy rate on inflation: constant %.2f, slope %.3f, %d years of states" % (*line(pairs), len(pairs)))
    real = {k: {y: ((1 + v / 100) / (1 + infl[k][y] / 100) - 1) * 100 for y, v in rate[k].items() if y in infl[k]} for k in rate}
    whole = dict(real)
    for k, since in JOINED.items():
        whole[k] = {**{y: v for y, v in real.get(k, {}).items() if y < since}, **{y: v for y, v in real["EMU"].items() if y >= since}}
    whole.pop("EMU")
    states = {c["iso3"]: c["ind"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    whole = {k: v for k, v in whole.items() if k in states}
    out = {}
    for start in STARTS:
        years = {k: [v[y] for y in range(start - SPAN, start) if y in v] for k, v in whole.items()}
        out[str(start)] = {k: round(statistics.median(v) / 100, 4) for k, v in sorted(years.items()) if len(v) >= LEAST}
        print(start, len(out[str(start)]))
    out["sources"] = {"read": {", ".join(str(s) for s in STARTS): "median over the ten years before the start of the policy rate less inflation; members of the euro take the rate and the prices of the euro area from the year they joined"}}
    (ROOT / "data/economy/real_rates.json").write_text(json.dumps(out, indent=1) + "\n")
    rules = json.loads((ROOT / "data/economy/debt.json").read_text())
    if not ESTIMATES.exists():
        print("no %s: the weight and the level of the neutral rate are not fitted again" % ESTIMATES)
        return
    points = []
    for start, k, seen in json.loads(ESTIMATES.read_text()):
        era = json.loads((ROOT / ("data/scenarios/%d/countries.json" % start)).read_text()) if start != 2027 else {}
        i = {**states[k], **((era.get(k) or {}).get("ind") or {})}
        people = min(max(i["birth_rate"] - i["death_rate"] + i["net_migration"] / i["population"], -0.01), 0.03)
        growth = min(max(i["growth"] - people, -0.01), 0.07)
        past = min(max(out[str(start)][k], rules["neutral_least"]), rules["neutral_most"])
        points.append((start, k, (rules["neutral_base"] + rules["neutral_growth"] * growth) * 100, past * 100, seen))
    for level in (False, True):
        print("level" if level else "no level", "weight %.2f level %.2f" % fit(points, level), *("left out by %s: %.2f" % (n, left_out(points, at, level)) for n, at in (("state", 1), ("start", 0))))
    weight, level = fit(points, True)
    print(*("%d %s %.1f against %.1f" % (p[0], p[1], p[2] + weight * (p[3] - p[2]) + level, p[4]) for p in points), sep="; ")


main()

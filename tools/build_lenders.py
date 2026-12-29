import json, pathlib, subprocess, sys, time
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/lenders"
YEARS = [2000, 2008, 2014, 2022, 2027]
STEP = 5.0
TOP = 0.15
WORLD = {"law": "GOV_WGI_RL.EST", "calm": "GOV_WGI_PV.EST", "infl": "FP.CPI.TOTL.ZG", "growth": "NY.GDP.MKTP.KD.ZG", "direct": "BX.KLT.DINV.WD.GD.ZS"}
UNION = {"yield": "irt_lt_mcby_a?format=JSON&int_rt=MCBY", "debt": "gov_10dd_edpt1?format=JSON&unit=PC_GDP&sector=S13&na_item=GD", "balance": "gov_10dd_edpt1?format=JSON&unit=PC_GDP&sector=S13&na_item=B9"}
TWO = dict(BE="BEL", BG="BGR", CZ="CZE", DK="DNK", DE="DEU", EE="EST", IE="IRL", EL="GRC", ES="ESP", FR="FRA", HR="HRV", IT="ITA", CY="CYP", LV="LVA", LT="LTU", LU="LUX", HU="HUN", MT="MLT", NL="NLD", AT="AUT", PL="POL", PT="PRT", RO="ROU", SI="SVN", SK="SVK", FI="FIN", SE="SWE", UK="GBR")

def load(name, url):
    path = RAW / f"{name}.json"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-sS", "-A", "curl", "-o", str(path), url], check=True)
        time.sleep(1)
    return json.loads(path.read_text())
def world(code):
    source = "&source=3" if code.startswith("GOV_WGI") else ""
    rows = load(code, f"https://api.worldbank.org/v2/country/all/indicator/{code}?format=json&per_page=20000&date=1995:2025{source}")[1]
    return {(x["countryiso3code"], int(x["date"])): x["value"] for x in rows if x["value"] is not None and x["countryiso3code"]}
def union(name):
    d = load(name, "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/" + UNION[name])
    step, k = {}, 1
    for i, s in reversed(list(zip(d["id"], d["size"]))):
        step[i] = k
        k *= s
    geo, when = (d["dimension"][x]["category"]["index"] for x in ("geo", "time"))
    cell = {(TWO[g], int(t)): d["value"].get(str(i * step["geo"] + j * step["time"])) for g, i in geo.items() if g in TWO for t, j in when.items()}
    return {k: v for k, v in cell.items() if v is not None}
def mean(t, state, year, wide, least=1):
    v = [t[state, y] for y in range(year - wide, year + wide + 1) if (state, y) in t]
    return sum(v) / len(v) if len(v) >= least else None
def middle(state, year):
    v = [w["direct"][state, y] for y in range(year - 9, year + 1) if (state, y) in w["direct"]]
    return float(np.median(v)) if len(v) >= 3 else None
def fit(rows, columns):
    names, years = [r[0] for r in rows], [r[1] for r in rows]
    z = np.array([r[2] for r in rows])
    x = np.c_[z[:, columns], np.array([[float(a == b) for b in sorted(set(years))[1:]] for a in years]), np.ones(len(rows))]
    y = z[:, 0]
    b = np.linalg.lstsq(x, y, rcond=None)[0]
    e = y - x @ b
    p = np.linalg.inv(x.T @ x)
    m = sum(np.outer(s, s) for q in sorted(set(names)) for s in [x[[n == q for n in names]].T @ e[[n == q for n in names]]])
    return b, np.sqrt(np.diag(p @ m @ p)), 1 - e.var() / y.var(), len(rows), len(set(names))
def show(title, f, columns, names):
    b, se, r2, n, states = f
    print(f"{title}: {n} changes, {states} states, " + ", ".join(f"{k} {b[i]:+.2f} ({se[i]:.2f})" for i, k in enumerate(names)) + f", r2 {r2:.2f}")

w = {k: world(c) for k, c in WORLD.items()}
u = {k: union(k) for k in UNION}
least = min(v for (s, y), v in w["calm"].items() if s in TWO.values() and 1997 <= y <= 2024)
print(f"least political stability in the sample of yields: {least:+.2f}, on the scale of the game {(least + 2.5) / 5:.2f}")

def lent(crisis, without=()):
    rows = []
    for s in TWO.values():
        if s == "DEU" or s in without: continue
        for y0 in range(1998, 2014):
            y1 = y0 + 10
            if not crisis and any(2010 <= y <= 2013 for t in (y0, y1) for y in (t - 1, t, t + 1)): continue
            ends = []
            for y in (y0, y1):
                v = [mean(u["yield"], s, y, 1), mean(u["yield"], "DEU", y, 1), mean(u["debt"], s, y, 1), mean(u["balance"], s, y, 1), mean(w["infl"], s, y, 1), mean(w["infl"], "DEU", y, 1), mean({k: min(g, 0.0) for k, g in w["growth"].items() if k[0] == s}, s, y, 1), mean(w["law"], s, y, 1), mean(w["calm"], s, y, 1)]
                ends.append(None if None in v else np.array([v[0] - v[1], v[7], v[2] / 100, v[3] / 100, v[4] - v[5], v[6] / 100, float(s == "GRC" and y >= 2012), v[8]]))
            if ends[0] is not None and ends[1] is not None: rows.append((s, y0, ends[1] - ends[0]))
    return rows
NAMES = ["", "law", "debt", "balance", "inflation", "recession", "default", "stability"]
for title, rows, columns in (("all years, only debt, balance, inflation", lent(True), [1, 2, 3, 4]), ("all years, as the game reads", lent(True), [1, 2, 3, 4, 5, 6]), ("all years, with stability", lent(True), [1, 2, 3, 4, 5, 6, 7]), ("without 2010 to 2013, as the game reads", lent(False), [1, 2, 3, 4, 5, 6]), ("all years without Greece", lent(True, ("GRC",)), [1, 2, 3, 4, 5])):
    show("spread, " + title, fit(rows, columns), columns, [NAMES[k] for k in columns])
rows = lent(True)
spread = fit(rows, [1, 2, 3, 4, 5, 6])
calm = fit(lent(False), [1, 2, 3, 4, 5, 6])
steady = fit(rows, [1, 2, 3, 4, 5, 6, 7])
moves = sorted(r[2][1] / STEP for r in rows)

flow = []
for s in sorted({a for a, _ in w["law"]} & {a for a, _ in w["direct"]}):
    for y in (2000, 2005, 2010):
        ends = []
        for t in (y, y + 10):
            v = [mean(w[k], s, t, 2, 3) for k in ("direct", "law", "growth", "calm")]
            ends.append(None if None in v or not 0 < v[0] <= 100 * TOP else np.array([np.log(v[0]), v[1], v[2] / 100, v[3]]))
        if ends[0] is not None and ends[1] is not None: flow.append((s, y, ends[1] - ends[0]))
direct = fit(flow, [1, 2])
show("direct investment", direct, [1, 2], ["law", "growth"])
show("direct investment, with stability", fit(flow, [1, 2, 3]), [1, 2, 3], ["law", "growth", "stability"])
apart = sorted(float(fit([r for r in flow if r[0] != s], [1, 2])[0][0]) for s in {r[0] for r in flow})
print(f"direct investment, one state left out at a time: law {apart[0]:+.2f} to {apart[-1]:+.2f}")
turns = sorted(r[2][1] / STEP for r in flow)

states = [c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())]
last = max(y for _, y in w["direct"])
start, filled = {}, set()
for y in YEARS:
    seen = {s: middle(s, min(y, last)) for s in states}
    usual = float(np.median([v for v in seen.values() if v is not None]))
    filled |= {s for s, v in seen.items() if v is None or v <= 0}
    start[y] = {s: round(min(max((usual if v is None or v <= 0 else v) / 100, 0.0), TOP), 6) for s, v in sorted(seen.items())}
print(f"direct investment at the start: {len(filled)} states without a figure in some year take the median")
rules = {
    "law": round(float(-spread[0][0] / 100 * STEP), 4),
    "law_error": round(float(spread[1][0] / 100 * STEP), 4),
    "law_span": [round(float(moves[0]), 3), round(float(moves[-1]), 3)],
    "direct": round(float(direct[0][0] * STEP), 3),
    "direct_error": round(float(direct[1][0] * STEP), 3),
    "direct_span": [round(float(turns[0]), 3), round(float(turns[-1]), 3)],
    "built": 0.5,
    "sources": {"estimate": {"built": "part of direct investment that raises new capacity here; the rest buys firms that already stand, or is money in transit"}, "fitted": {
        "law": f"rise of the yield of ten-year bonds over Germany when the rule of law falls by the whole scale: least squares on {spread[3]} overlapping ten-year changes of three-year means, {spread[4]} states of the European Union, 1997 to 2024, with effects of years and the debt, the balance, inflation, recession and default held, because the game prices these by themselves; {-spread[0][0]:.2f} points per point of the index, standard error {spread[1][0]:.2f} (by state), r2 {spread[2]:.2f}. Without 2010 to 2013 it is {-calm[0][0]:.2f} ({calm[1][0]:.2f}), {calm[3]} changes, so the evidence comes from the years of the debt crisis and is weak outside them; with the index of political stability held too it is {-steady[0][0]:.2f} ({steady[1][0]:.2f}): the two fall together and the sample does not tell them apart",
        "law_error": "standard error of the same slope",
        "law_span": "the largest fall and rise of the rule of law in that sample; beyond them the slope is not known and the premium stops",
        "direct": f"rise of the logarithm of foreign direct investment to output when the rule of law rises by the whole scale: least squares on {direct[3]} ten-year changes of five-year means, {direct[4]} states, from 2000, 2005 and 2010, with effects of years and growth held; {direct[0][0]:.2f} per point of the index, standard error {direct[1][0]:.2f} (by state), r2 {direct[2]:.2f}: most of what moves such investment is not in the rule of law, and the slope lies {direct[0][0] / direct[1][0]:.1f} standard errors from zero, which is weak evidence; leaving out one state at a time gives {apart[0]:.2f} to {apart[-1]:.2f}",
        "direct_error": "standard error of the same slope",
        "direct_span": "the largest fall and rise of the rule of law in that sample"}},
}
lines = [f'"{y}": {{' + ", ".join(f'"{s}": {v}' for s, v in t.items()) + "}" for y, t in start.items()]
(ROOT / "data/economy/lenders.json").write_text(json.dumps(rules, indent=1)[:-2] + ',\n"filled": ' + json.dumps(sorted(filled)) + ',\n"starts": {\n' + ",\n".join(lines) + "\n}\n}\n")
print(json.dumps({k: v for k, v in rules.items() if k != "sources"}))

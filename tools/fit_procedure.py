import csv, json, sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1]) / "yields"
RULES = json.loads((ROOT / "data/economy/procedure.json").read_text())
FIRST, LAST = 1999, 2025
series = {}
with open(RAW / "oecd.csv") as f:
    for r in csv.DictReader(f):
        if r["OBS_VALUE"]: series.setdefault(r["MEASURE"], {})[r["REF_AREA"], int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
MEMBERS = {k: 1999 for k in "AUT BEL DEU DNK ESP FIN FRA GRC IRL ITA LUX NLD PRT SWE".split()} | {k: 2004 for k in "CZE EST HUN LTU LVA POL SVK SVN".split()} | {"GBR": 1999, "BGR": 2007, "ROU": 2007, "HRV": 2013}
LEFT = {"GBR": 2019}


def month(x): return int(x[:4]) * 12 + int(x[5:7]) - 1


def under(k, y):
    at = y * 12
    return any(month(v[0]) <= at and (len(v) < 2 or v[1] is None or month(v[1]) > at) for v in RULES["history"].get(k, []))


def row(k, y):
    get = lambda m, t: series[m].get((k, t))
    v = [get("NLGQ", y), get("NLGQ", y - 1), get("GAP", y), get("GAP", y - 1), get("GGFLQ", y - 1)]
    if any(x is None for x in v): return None
    old = -v[1]
    over = max(old - 100 * RULES["deficit"], 0.0)
    return dict(state=k, year=y, change=-v[0] - old, deficit=old, debt=v[4], gap=v[2] - v[3], over=over, asked=over * under(k, y), held=float(under(k, y)))


def fit(part, names):
    states, years = sorted({r["state"] for r in part}), sorted({r["year"] for r in part})
    x = np.array([[r[n] for n in names] + [r["state"] == k for k in states] + [r["year"] == y for y in years[1:]] for r in part], float)
    y = np.array([r["change"] for r in part])
    inv = np.linalg.pinv(x.T @ x)
    b = inv @ x.T @ y
    e = y - x @ b
    meat = np.zeros_like(inv)
    for k in states:
        m = np.array([r["state"] == k for r in part])
        s = x[m].T @ e[m]
        meat += np.outer(s, s)
    g, n = len(states), len(part)
    return b[:len(names)], np.sqrt(np.diag(inv @ meat @ inv) * g / (g - 1) * (n - 1) / (n - np.linalg.matrix_rank(x)))[:len(names)], e.std()


rows = [r for k, a in MEMBERS.items() for y in range(max(FIRST, a), min(LAST, LEFT.get(k, LAST)) + 1) if y != 2020 and (r := row(k, y))]
names = ["deficit", "debt", "gap", "asked"]
free = [r for r in rows if not (lambda v: v[0] <= r["year"] <= v[1])(RULES["rescued"].get(r["state"], [0, 0]))]
states = sorted({r["state"] for r in rows})
print(f"{len(rows)} years of {len(states)} states, {sum(r['held'] > 0 for r in rows)} under the procedure")
for title, part, use in (("change of the deficit", rows, names), ("with the excess itself, asked or not", rows, names + ["over"]), ("without the years of a rescue", free, names), ("the same with the excess itself", free, names + ["over"])):
    b, s, e = fit(part, use)
    print(f"{title}: " + ", ".join(f"{n} {v:.3f} ({w:.3f})" for n, v, w in zip(use, b, s)) + f", residual {e:.2f}")
for title, part in (("all", rows), ("without the years of a rescue", free)):
    for n in ("deficit", "asked"):
        low = sorted((fit([r for r in part if r["state"] != k], names)[0][names.index(n)], k) for k in states)
        print(f"{title}, {n} without one state: from {low[0][0]:.3f} (without {low[0][1]}) to {low[-1][0]:.3f} (without {low[-1][1]})")
pace = {k: (v["deficit"] - 100 * RULES["deficit"]) / v["years"] for k, v in RULES["paces"].items()}
print("excess a year in the Council's deadlines: " + ", ".join(f"{k} {v:.2f}" for k, v in sorted(pace.items())) + f"; median {np.median(list(pace.values())):.2f}")

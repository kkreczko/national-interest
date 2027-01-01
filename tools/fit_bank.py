import csv, json, sys
from pathlib import Path
import numpy as np

RAW = Path(sys.argv[1]) / "bank"
STATES = {"US": "USA", "CA": "CAN", "GB": "GBR", "AU": "AUS", "SE": "SWE", "NO": "NOR", "NZ": "NZL", "KR": "KOR", "PL": "POL", "CZ": "CZE", "HU": "HUN", "MX": "MEX", "CL": "CHL", "IL": "ISR", "JP": "JPN", "CH": "CHE", "CO": "COL", "XM": "EA17"}
FIRST, LAST, FLOOR, TOP, ENOUGH, YEARS = 1993, 2025, 0.5, 10.0, 20, 20
WHAT = ("rate", "prices", "work", "growth")
oecd = {}
with open(RAW / "oecd.csv") as f:
    for r in csv.DictReader(f):
        if r["OBS_VALUE"]: oecd.setdefault((r["REF_AREA"], r["MEASURE"]), {})[int(r["TIME_PERIOD"][:4]) * 4 + int(r["TIME_PERIOD"][-1]) - 1] = float(r["OBS_VALUE"])


def rates(code):
    doc = json.loads((RAW / f"bis_{code}.json").read_text())["series"]["docs"][0]
    found = {}
    for p, v in zip(doc["period"], doc["value"]):
        if isinstance(v, (int, float)): found.setdefault(int(p[:4]) * 4 + (int(p[5:7]) - 1) // 3, []).append(v)
    return {t: float(np.mean(v)) for t, v in found.items()}


def rows(code, state):
    rate, idle, output = rates(code), oecd.get((state, "UNR"), {}), oecd.get((state, "GDPV"), {})
    prices = oecd.get((state, "CPI_YTYPCT")) or oecd.get((state, "CPIH_YTYPCT"), {})
    year = lambda t: (output[t] / output[t - 4] - 1) * 100
    for t in range(FIRST * 4, LAST * 4 + 4):
        try: r = dict(state=state, t=t, now=rate[t], rate=rate[t - 1], prices=prices[t], work=np.mean([idle[t - k] for k in range(YEARS)]) - idle[t], growth=year(t) - np.mean([year(t - k) for k in range(0, YEARS, 4)]))
        except KeyError: continue
        if min(r["now"], r["rate"]) >= FLOOR and abs(r["prices"]) <= TOP: yield r


def fit(part, names, goal=lambda r: r["now"] - r["rate"]):
    states = sorted({r["state"] for r in part})
    x = np.array([[r[n] for n in names] + [r["state"] == k for k in states] for r in part], float)
    y = np.array([goal(r) for r in part])
    inv = np.linalg.pinv(x.T @ x)
    b = inv @ x.T @ y
    e = y - x @ b
    meat = sum((lambda s: np.outer(s, s))(x[m].T @ e[m]) for k in states for m in [np.array([r["state"] == k for r in part])])
    return b, np.sqrt(np.diag(inv @ meat @ inv)), dict(zip(states, b[len(names):]))


def tell(name, part):
    b, s, _ = fit(part, WHAT)
    print(f"{name:28s} {len(part):5d} quarters {len({r['state'] for r in part}):3d} states  " + "  ".join(f"{n} {v:+.3f} ({w:.3f})" for n, v, w in zip(WHAT, b, s)) + "  | in the long run " + " ".join(f"{-v / b[0]:.2f}" for v in b[1:4]) + f"  | a month {1 - (1 + b[0]) ** (1 / 3):.4f}")


every = [r for code, state in STATES.items() for r in rows(code, state)]
used = [r for r in every if sum(q["state"] == r["state"] for q in every) >= ENOUGH]
tell("all", used)
tell("1993 to 2008", [r for r in used if r["t"] < 2009 * 4])
tell("2009 to 2025", [r for r in used if r["t"] >= 2009 * 4])
tell("without 2020 and 2021", [r for r in used if not 2020 * 4 <= r["t"] < 2022 * 4])
for k in sorted({r["state"] for r in used}): tell("without " + k, [r for r in used if r["state"] != k])
b, _, level = fit(used, WHAT)
for r in used:
    r["gap"] = (level[r["state"]] + sum(b[i] * r[WHAT[i]] for i in (1, 2, 3))) / -b[0] - r["rate"]
    r["far"], r["cut"] = np.sign(r["gap"]) * max(abs(r["gap"]) - 4.0, 0.0), min(r["gap"], 0.0)
    r["slump"] = r["cut"] if r["work"] < -2.0 else 0.0
for extra in ("far", "cut", "slump"):
    c, s, _ = fit(used, ("gap", extra))
    print(f"part of the gap closed in a quarter {c[0]:+.3f} ({s[0]:.3f}), more when {extra} {c[1]:+.3f} ({s[1]:.3f})")
for n in ("work", "growth"): print("from the 1st to the 99th of a hundred quarters,", n, np.percentile([r[n] for r in used], [1, 99]).round(1))
print("gap, 99th of a hundred quarters", np.percentile([abs(r["gap"]) for r in used], 99).round(1))

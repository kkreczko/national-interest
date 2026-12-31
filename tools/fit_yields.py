import csv, json, sys
from pathlib import Path
import numpy as np

RAW = Path(sys.argv[1]) / "yields"
EURO = {k: 1999 for k in "AUT BEL DEU ESP FIN FRA IRL ITA LUX NLD PRT".split()} | {"GRC": 2001, "SVN": 2007, "SVK": 2009, "EST": 2011, "LVA": 2014, "LTU": 2015, "HRV": 2023}
TWO = {"AT": "AUT", "BE": "BEL", "BG": "BGR", "HR": "HRV", "CZ": "CZE", "DK": "DNK", "EE": "EST", "FI": "FIN", "FR": "FRA", "DE": "DEU", "HU": "HUN", "IE": "IRL", "IT": "ITA", "LV": "LVA", "LT": "LTU", "LU": "LUX", "NL": "NLD", "NO": "NOR", "PL": "POL", "PT": "PRT", "RO": "ROU", "SK": "SVK", "SI": "SVN", "ES": "ESP", "SE": "SWE"}
FIRST, LAST = 1999, 2025
oecd, outside, whole = {}, {}, {}
for name in ("oecd.csv", "oecd_cpi.csv"):
    with open(RAW / name) as f:
        for r in csv.DictReader(f):
            if r["OBS_VALUE"]: oecd.setdefault(r["MEASURE"], {})[r["REF_AREA"], int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
for name, store in (("DECX", outside), ("DECT", whole)):
    for r in json.loads((RAW / f"wb_DP.DOD.{name}.CR.GG.Z1.json").read_text())[1]:
        if r["value"] is not None and r["date"].endswith("Q4"): store[r["countryiso3code"] or r["country"]["id"], int(r["date"][:4])] = float(r["value"])


def holders(name):
    with open(RAW / name) as f:
        return {(TWO[r["REF_AREA"]], int(r["TIME_PERIOD"])): float(r["OBS_VALUE"]) for r in csv.DictReader(f) if r["OBS_VALUE"] and r["REF_AREA"] in TWO}


abroad, inside, held = holders("ecb_W1.csv"), holders("ecb_W2.csv"), holders("ecb_bank.csv")


def debts(k, y):
    if (k, y) in abroad and (k, y) in inside: return abroad[k, y], inside[k, y] - held.get((k, y), 0.0)
    if (k, y) in outside and (k, y) in whole: return outside[k, y], whole[k, y] - outside[k, y]
    return None


def row(k, y):
    get = lambda m: oecd[m].get((k, y))
    own = debts(k, y - 1)
    cost = get("CPIH_YTYPCT") if get("CPI_YTYPCT") is None else get("CPI_YTYPCT")
    v = [get("IRL"), get("IRS"), cost, get("NLGQ"), get("GDPV_ANNPCT")]
    if own is None or any(x is None for x in v) or v[2] > 15.0: return None
    return dict(state=k, year=y, long=v[0], short=v[1], prices=v[2], deficit=-v[3], growth=v[4], slump=min(v[4], 0.0), boom=max(v[4], 0.0), abroad=own[0], home=own[1], debt=own[0] + own[1])


rows = [r for k in sorted({k for k, _ in oecd["IRL"]}) for y in range(FIRST, LAST + 1) if (r := row(k, y))]
shared = [r for r in rows if EURO.get(r["state"], 9999) <= r["year"]]
single = [r for r in rows if EURO.get(r["state"], 9999) > r["year"]]


def usable(part):
    count = {}
    for r in part: count[r["state"]] = count.get(r["state"], 0) + 1
    return [r for r in part if count[r["state"]] >= 8]


def fit(part, names):
    states, years = sorted({r["state"] for r in part}), sorted({r["year"] for r in part})
    x = np.array([[r[n] for n in names] + [r["state"] == k for k in states] + [r["year"] == y for y in years[1:]] for r in part], float)
    y = np.array([r["long"] for r in part])
    inv = np.linalg.pinv(x.T @ x)
    b = inv @ x.T @ y
    e = y - x @ b
    meat = sum((lambda s: np.outer(s, s))(x[m].T @ e[m]) for k in states for m in [np.array([r["state"] == k for r in part])])
    g, n = len(states), len(part)
    error = np.sqrt(np.diag(inv @ meat @ inv) * g / (g - 1) * (n - 1) / (n - np.linalg.matrix_rank(x)))
    return b[:len(names)], error[:len(names)], e.std()


for name, part, sets in (("own currency", usable(single), [["short", "prices", "growth", "deficit", "abroad", "home"], ["short", "prices", "growth", "deficit", "debt"], ["short", "prices", "slump", "boom", "deficit", "abroad", "home"]]), ("shared currency", usable(shared), [["growth", "deficit", "abroad", "home"], ["growth", "deficit", "debt"], ["slump", "boom", "deficit", "debt"]])):
    states = sorted({r["state"] for r in part})
    print(f"{name}: {len(part)} years of {len(states)} states ({' '.join(states)}), points of yield for one point")
    for names in sets:
        b, s, e = fit(part, names)
        print("  " + ", ".join(f"{n} {v:.3f} ({w:.3f})" for n, v, w in zip(names, b, s)) + f", residual {e:.2f}")
        for n in names:
            if n in ("growth", "slump", "boom", "prices"): continue
            out = sorted((fit([r for r in part if r["state"] != k], names)[0][names.index(n)], k) for k in states)
            print(f"    {n} without one state: from {out[0][0]:.3f} (without {out[0][1]}) to {out[-1][0]:.3f} (without {out[-1][1]})")

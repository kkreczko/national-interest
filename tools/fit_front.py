import collections
import csv
import datetime
import math
import pathlib
import sys

import numpy as np

ROOT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "data/raw/battles")
SINCE = 1914
WIDE = 8.0


def number(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


def read(name):
    return list(csv.DictReader(open(ROOT / name, encoding="utf-8")))


def battles():
    sides = collections.defaultdict(dict)
    for r in read("belligerents.csv"):
        sides[r["isqno"]][r["attacker"]] = r
    rugged = {r["isqno"] for r in read("terrain.csv") if r["terra1"] == "G"}
    wet = {r["isqno"] for r in read("weather.csv") if r["wx1"] == "W"}
    out = []
    for r in read("flat_battles.csv"):
        k = r["isqno"]
        a, d = sides[k]["1"], sides[k]["0"]
        first, last = (datetime.date.fromisoformat(r[c][:10]) for c in ("datetime_min", "datetime_max"))
        men = [number(a["str"]), number(d["str"])]
        if first.year < SINCE or number(r["kmda"]) is None or not all(men):
            continue
        out.append({
            "ratio": men[0] / men[1], "km": number(r["kmda"]), "days": (last - first).days + 1, "width": number(r["front_width_attacker"]) or 0.0,
            "works": r["post1"], "through": a["reso1"] == "BB", "won": r["wina"] == "1", "known": r["wina"] != "",
            "reserves": number(r["resa"]), "rugged": k in rugged, "wet": k in wet,
        })
    return out


def logit(x, y):
    x, y = np.array(x, float), np.array(y, float)
    b = np.zeros(x.shape[1])
    for _ in range(60):
        p = 1 / (1 + np.exp(-x @ b))
        h = x.T * (p * (1 - p)) @ x
        b = b + np.linalg.solve(h, x.T @ (y - p))
    return b, np.sqrt(np.diag(np.linalg.inv(h)))


def least(x, y):
    x, y = np.array(x, float), np.array(y, float)
    b = np.linalg.lstsq(x, y, rcond=None)[0]
    e = y - x @ b
    return b, np.sqrt(np.diag(np.linalg.inv(x.T @ x)) * e.var(ddof=x.shape[1]))


def half(rows, key):
    b, s = logit([[1, math.log(r["ratio"])] for r in rows], [r[key] for r in rows])
    return math.exp(-b[0] / b[1]), b[1], s[1]


def main():
    wide = [r for r in battles() if r["width"] >= WIDE]
    works = [r for r in wide if r["works"] == "FD" and r["known"]]
    rng = np.random.default_rng(1)
    print(f"battles since {SINCE} on at least {WIDE:.0f} km: {len(wide)}, against fortified positions {len(works)}")
    for key, name in (("won", "hold"), ("through", "break")):
        at, slope, error = half(works, key)
        again = []
        for _ in range(400):
            z = [works[i] for i in rng.integers(0, len(works), len(works))]
            try:
                v, k, _ = half(z, key)
            except np.linalg.LinAlgError:
                continue
            if k > 0:
                again.append(v)
        print(f"{name}: half of the attacks at a ratio of men {at:.2f} (80% of redraws {np.percentile(again, 10):.2f} to {np.percentile(again, 90):.2f}), slope {slope:.2f} +- {error:.2f}")
    on = [r for r in wide if r["km"] > 0]
    b, s = least([[1, r["through"], r["works"] == "FD", r["rugged"], r["wet"]] for r in on], [math.log(r["km"] / r["days"]) for r in on])
    print(f"pace of a breakthrough on dry level ground without works {math.exp(b[0] + b[1]):.1f} km a day")
    for name, v, e in zip(("works", "rugged", "wet"), b[2:], s[2:]):
        print(f"{name}: times {math.exp(v):.2f} (log {v:.2f} +- {e:.2f})")
    through = [r["km"] / r["days"] for r in wide if r["through"]]
    print("breakthroughs", len(through), "km a day, tenths 1 2.5 5 7.5 9:", np.percentile(through, [10, 25, 50, 75, 90]).round(1))
    for lo, hi, name in ((-9, -1, "the defender has more reserves"), (0, 0, "equal"), (1, 9, "the attacker has more")):
        z = [r for r in wide if r["reserves"] is not None and lo <= r["reserves"] <= hi]
        print(f"{name}: {sum(r['through'] for r in z)} breakthroughs of {len(z)}")


main()

import math, pathlib, sys
import numpy as np
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from build_towns import INCOME, SLUMS, at, bank, logit, shares

BACK = 5


def course(d, first, last, years, usual, level):
    x = logit(d[first])
    own = (x - logit(d[first - BACK])) / BACK
    excess = own - usual - level * x
    for q in range(last - first): x += usual + level * x + excess * math.exp(-(q + 0.5) / years)
    return 1 / (1 + math.exp(-x))


def misses(town, first, last, *law): return np.array([course(d, first, last, *law) - d[last] for d in town.values() if 0.04 < d[first] < 0.98])


def pace(town):
    grid = [(y, u, l) for y in (5, 8, 11, 15, 20, 30, 50) for u in np.arange(0, 0.031, 0.003) for l in (0, -0.002, -0.004, -0.006, -0.009)]
    best = min(grid, key=lambda law: sum((misses(town, first, first + 15, *law) ** 2).sum() for first in (1975, 1980, 1985)))
    print(f"own_years {best[0]}, usual [{best[1]:.3f}, {best[2]}], fitted on 1975 to 2000")
    for first, last in ((2000, 2010), (2000, 2023), (2025, 2050)):
        e = 100 * misses(town, first, last, *best)
        print(f"  {first} to {last}: misses by {math.sqrt((e ** 2).mean()):.1f} points, on average {e.mean():+.1f}, median {np.median(np.abs(e)):.1f}")


def pushes(town):
    jobless, hands, worth = bank("SL.UEM.TOTL.ZS.json"), bank("SL.AGR.EMPL.ZS.json"), bank("NV.AGR.TOTL.ZS.json")
    gap = lambda k, y: math.log((100 - worth[k][y]) / (100 - hands[k][y]) * hands[k][y] / worth[k][y])
    rows = []
    for k, d in town.items():
        for y in range(1995, 2020, 5):
            if not 0.04 < d[y] < 0.98 or any(not 0.5 < x.get(k, {}).get(q, 0) < 99 for x in (jobless, hands, worth) for q in (y, y + BACK)): continue
            rows.append((1.0, (logit(d[y]) - logit(d[y - BACK])) / BACK, logit(d[y]), gap(k, y + BACK) - gap(k, y), (jobless[k][y + BACK] - jobless[k][y]) / 100, (logit(d[y + BACK]) - logit(d[y])) / BACK))
    a = np.array(rows)
    a = a[np.abs(a[:, 5]) < 0.15]
    m, y = a[:, :5], a[:, 5]
    b, *_ = np.linalg.lstsq(m, y, rcond=None)
    left = y - m @ b
    error = np.sqrt(np.diag(np.linalg.inv(m.T @ m)) * (left ** 2).sum() / (len(y) - 5))
    for name, i in (("wage", 3), ("jobs", 4)): print(f"{name}: {b[i]:+.4f} for a change of one in five years, 95% between {b[i] - 1.96 * error[i]:+.4f} and {b[i] + 1.96 * error[i]:+.4f}, {len(y)} rows")
    print(f"push_bound: what the law leaves unexplained has a deviation of {left.std():.4f} a year")


def slums(town, slum, money):
    rows = [(1.0, math.log(at(money[k], 2020) / at(money[k], 2000)) / 20, math.log(d[2020] / d[2000]) / 20) for k, d in slum.items() if k in town and k in money and 2000 in money[k] and d.get(2000, 0) > 10 and d.get(2020, 0) > 2]
    a = np.array(rows)
    b, *_ = np.linalg.lstsq(a[:, :2], a[:, 2], rcond=None)
    left = a[:, 2] - a[:, :2] @ b
    print(f"slum_fall [{-b[0]:.4f}, {-b[1]:.2f}], {len(a)} states, explains {1 - left.var() / a[:, 2].var():.2f} of the differences")


if __name__ == "__main__":
    town = shares()
    pace(town)
    pushes(town)
    slums(town, bank(SLUMS), bank(INCOME))

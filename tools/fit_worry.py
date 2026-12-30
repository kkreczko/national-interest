import csv, gzip, sys
from pathlib import Path
import numpy as np

RAW = Path(sys.argv[1])
with open(RAW / "door/worry.csv") as f:
    SEEN = {r["iso"]: (float(r["worry_2004"]), float(r["worry_2014"])) for r in csv.DictReader(f)}
CODES = {40: "AUT", 56: "BEL", 203: "CZE", 276: "DEU", 208: "DNK", 724: "ESP", 246: "FIN", 250: "FRA", 826: "GBR", 300: "GRC", 348: "HUN", 372: "IRL", 528: "NLD", 616: "POL", 620: "PRT", 752: "SWE"}
stock = {}
with open(RAW / "people/ims.csv", encoding="utf-8-sig") as f:
    for r in csv.DictReader(f):
        if int(r["destination_code"]) in CODES and r["origin_code"] == "900" and r["year"] in ("2005", "2015"):
            stock[CODES[int(r["destination_code"])], int(r["year"])] = float(r["migrants"])
people = {}
came = {}
with gzip.open(RAW / "people/wpp.csv.gz", "rt", encoding="utf-8-sig") as f:
    for r in csv.DictReader(f):
        if r["ISO3_code"] in SEEN and r["Variant"] == "Medium" and 1980 <= int(r["Time"]) <= 2015:
            came[r["ISO3_code"], int(r["Time"])] = float(r["NetMigrations"]) / float(r["TPopulation1July"])
            people[r["ISO3_code"], int(r["Time"])] = 1000 * float(r["TPopulation1July"])


def usual(k, year, memory):
    x = np.mean([came[k, y] for y in range(1980, 1985)])
    for y in range(1985, year): x += (came[k, y] - x) / memory
    return x


def fit(xs, ys):
    b, *_ = np.linalg.lstsq(xs, ys, rcond=None)
    e = ys - xs @ b
    n, k = xs.shape
    return b, np.sqrt(np.diag(np.linalg.inv(xs.T @ xs)) * (e @ e) / (n - k)), 1 - e @ e / ((ys - ys.mean()) @ (ys - ys.mean()))


names = sorted(SEEN)
worry = np.array([(SEEN[k][1] - SEEN[k][0]) / 200 for k in names])
born = np.array([stock[k, 2015] / people[k, 2015] - stock[k, 2005] / people[k, 2005] for k in names])
one = np.ones(len(names))
print("change of worry 2004 to 2014 as a share of all worries (two answers a person), 16 states; coefficient (error)")
flat = np.array([came[k, 2014] - came[k, 2004] for k in names])
for label, x in [("arrivals", flat)] + [(f"arrivals above the usual, memory {m} years", np.array([came[k, 2014] - usual(k, 2014, m) - came[k, 2004] + usual(k, 2004, m) for k in names])) for m in (3, 5, 10)]:
    b, e, r = fit(np.column_stack([one, x]), worry)
    c, g, s = fit(np.column_stack([one, x, born]), worry)
    print(f"{label:42} {b[1]:6.2f} ({e[1]:.2f}) r2 {r:.2f} | with the share born abroad {c[1]:6.2f} ({g[1]:.2f}), share {c[2]:5.2f} ({g[2]:.2f}) r2 {s:.2f}")
print("mean worry", round(np.mean([(v[0] + v[1]) / 400 for v in SEEN.values()]), 3))
slope = fit(np.column_stack([one, np.array([came[k, 2014] - usual(k, 2014, 5) - came[k, 2004] + usual(k, 2004, 5) for k in names])]), worry)[0][1]
mean = np.array([(SEEN[k][0] + SEEN[k][1]) / 400 for k in names])
share = np.array([(stock[k, 2005] / people[k, 2005] + stock[k, 2015] / people[k, 2015]) / 2 for k in names])
used = np.array([(usual(k, 2004, 5) + usual(k, 2014, 5)) / 2 for k in names])
over = np.array([(came[k, 2004] - usual(k, 2004, 5) + came[k, 2014] - usual(k, 2014, 5)) / 2 for k in names])
print("mean worry of the two years between states, less the slope times arrivals above the usual; coefficient (error)")
for label, x in [("share born abroad", share), ("usual arrivals", used)]:
    b, e, r = fit(np.column_stack([one, x]), mean - slope * over)
    print(f"{label:42} constant {b[0]:.3f} ({e[0]:.3f}) slope {b[1]:6.2f} ({e[1]:.2f}) r2 {r:.2f}")

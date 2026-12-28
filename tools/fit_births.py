import csv, gzip, json, pathlib, sys
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw"
LAGS, FIRST, LAST = 3, 1999, 2020
BANDS = [(0, 1.5), (1.5, 2.0), (2.0, 2.5), (2.5, 3.0), (3.0, 4.0), (4.0, 9.0)]
TAPERS = [(2.0, 3.0), (2.0, 4.0), (1.5, 3.0), (1.5, 4.0), (2.2, 2.8)]
FAMINES = [("CHN", 1958, 1962), ("KHM", 1975, 1979)]


def bank(name):
    out = {}
    for r in json.loads((RAW / "people/wb" / f"{name}.json").read_bytes())[1]:
        if r["value"] is not None: out.setdefault(r["countryiso3code"], {})[int(r["date"])] = r["value"] / 100
    return out


def un():
    out = {}
    with gzip.open(RAW / "people/wpp.csv.gz", "rt", encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r["Variant"] == "Medium" and r["ISO3_code"] and r["TFR"]: out.setdefault(r["ISO3_code"], {})[int(r["Time"])] = (float(r["TFR"]), float(r["TPopulation1July"]))
    return out


def fit(rows):
    x, y, who = np.array([r[0] for r in rows]), np.array([r[1] for r in rows]), [r[2] for r in rows]
    b = np.linalg.lstsq(x, y, rcond=None)[0]
    e, v, groups = y - x @ b, np.linalg.pinv(x.T @ x), {}
    for i, k in enumerate(who): groups.setdefault(k, []).append(i)
    meat = sum(np.outer(x[g].T @ e[g], x[g].T @ e[g]) for g in groups.values())
    pick = np.array([0] + [1] * LAGS + [0] * (x.shape[1] - 1 - LAGS))
    return b @ pick, (pick @ v @ meat @ v @ pick) ** 0.5, len(y), e @ e


def rows(people, series, change, keep, weight):
    out = []
    for k, d in people.items():
        if k not in series or d.get(2010, (0, 0))[1] < 1000: continue
        for t in range(FIRST, LAST):
            try:
                before = d[t - 1][0]
                if not keep(before): continue
                steps = [weight(before) * (change(series[k], t - i) - change(series[k], t - i - 1)) for i in range(LAGS)]
                trend = np.log(d[t - 4][0] / d[t - 7][0]) / 3
                out.append(([1.0] + steps + [trend], np.log(d[t][0] / before), k))
            except KeyError: continue
    return out


def main():
    people, jobless, hungry = un(), bank("SL.UEM.TOTL.ZS"), bank("SN.ITK.DEFC.ZS")
    gap = lambda s, t: min(0.3, max(-0.08, s[t] - np.mean([s[t - i] for i in range(1, 6)])))
    level = lambda s, t: s[t]
    for name, series, change in (("unemployment above its mean of five years", jobless, gap), ("share of people undernourished", hungry, level)):
        print(name)
        for a, b in BANDS: print("  %.1f to %.1f children: %.2f (error %.2f, %d years)" % ((a, b) + fit(rows(people, series, change, lambda f: a <= f < b, lambda f: 1.0))[:3]))
    print("unemployment, one weight for all states")
    print("  the same at every level: %.2f (error %.2f, %d years, squares %.4f)" % fit(rows(people, jobless, gap, lambda f: True, lambda f: 1.0)))
    for a, b in TAPERS: print("  full at %.1f children, none at %.1f: %.2f (error %.2f, %d years, squares %.4f)" % ((a, b) + fit(rows(people, jobless, gap, lambda f: True, lambda f: min(1.0, max(0.0, (b - f) / (b - a)))))))
    dead = {}
    with open(RAW / "famine/famines.csv") as f:
        for r in csv.DictReader(f): dead[r["Entity"]] = float(r["Deaths from famines"])
    names = {"CHN": "China 1958-1962", "KHM": "Cambodia 1975-1979"}
    pairs = []
    for k, a, z in FAMINES:
        d = people[k]
        line = lambda y: np.log(d[a - 1][0]) + (np.log(d[z + 3][0]) - np.log(d[a - 1][0])) * (y - a + 1) / (z + 4 - a)
        rate = dead[names[k]] / 10 / d[a - 1][1] / (z - a + 1)
        lost = np.mean([np.log(d[y][0]) - line(y) for y in range(a, z + 1)])
        pairs.append((rate, lost))
        print("%s %d to %d: starved %.2f%% a year, births %+.0f%% against the line between the years before and after" % (k, a, z, rate, 100 * (np.exp(lost) - 1)))
    print("births lost for one per cent of the people starved in a year: %.3f in logarithms" % (-sum(r * l for r, l in pairs) / sum(r * r for r, _ in pairs)))


if __name__ == "__main__": main()

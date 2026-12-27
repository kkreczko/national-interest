import csv, gzip, json, math, pathlib, sys
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/people"
FIRST, YEARS = 1950, 151
AIDS = set("ZAF BWA LSO SWZ NAM ZWE ZMB MWI MOZ KEN UGA TZA RWA CAF CIV GNQ GAB CMR COG".split())
STATES = sorted(c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text()))
INDEX = {k: i for i, k in enumerate(STATES)}


def rows(name):
    with gzip.open(RAW / name, "rt", encoding="utf-8-sig") as f: yield from csv.DictReader(f)


def place(r): return INDEX.get("KOS" if r["Location"].startswith("Kosovo") else r["ISO3_code"])


def bank(name):
    out = np.full((len(STATES), YEARS), np.nan)
    for r in json.loads((RAW / "wb" / f"{name}.json").read_bytes().replace(b"\0", b""))[1]:
        i = INDEX.get({"XKX": "KOS"}.get(r["countryiso3code"], r["countryiso3code"]))
        if i is not None and r["value"] is not None: out[i, int(r["date"]) - FIRST] = r["value"]
    return out


def bridged(v):
    out, x = v.copy(), np.arange(YEARS)
    for i in range(len(v)):
        k = np.isfinite(v[i])
        if k.sum() > 0: out[i] = np.interp(x, x[k], v[i][k])
    return out


def robust(x, y, small):
    x, y = np.array(x), np.array(y)
    w = np.ones(len(y))
    for _ in range(40):
        c = np.linalg.lstsq(x * w[:, None] ** 0.5, y * w ** 0.5, rcond=None)[0]
        w = 1 / np.maximum(abs(y - x @ c), small)
    return c, (y - x @ c).std(), len(y)


def main():
    dying = np.full((len(STATES), YEARS, 22), np.nan)
    for r in rows("lt1950.csv.gz"):
        i = place(r)
        if i is None or r["Sex"] != "Total": continue
        a = int(r["AgeGrpStart"])
        dying[i, int(r["Time"]) - FIRST, 0 if a == 0 else 1 if a == 1 else a // 5 + 1] = float(r["mx"])
    keys = {"size": "TPopulation1July", "tfr": "TFR", "under5": "Q5", "mother": "MAC"}
    un = {k: np.full((len(STATES), YEARS), np.nan) for k in keys}
    for r in rows("wpp.csv.gz"):
        i, y = place(r), int(r["Time"]) - FIRST
        if i is None or r["Variant"] != "Medium" or y >= YEARS: continue
        for k, c in keys.items(): un[k][i, y] = float(r[c] or "nan")
    money = np.log(bridged(bank("NY.GDP.PCAP.PP.KD")))
    girls, planned = bank("SE.SEC.ENRR.FE") / 100, bank("SP.DYN.CONM.ZS") / 100
    at = lambda y: y - FIRST

    ranked = np.sort(np.where((un["size"] > 1000)[:, :, None], np.nan_to_num(dying, nan=9.0), 9.0), 0)[:5].mean(0)
    pace = -np.log(ranked[at(2019)] / ranked[at(1990)]) / 29
    spread, income = np.zeros(22), np.zeros(22)
    for g in range(22):
        x, y = [], []
        for t in range(1990, 2019, 5):
            u = min(t + 5, 2019)
            for i, k in enumerate(STATES):
                if not un["size"][i, at(t)] >= 1000 or k in AIDS: continue
                a, b = dying[i, at(t), g] - 0.9 * ranked[at(t), g], dying[i, at(u), g] - 0.9 * ranked[at(u), g]
                gain = (money[i, at(u)] - money[i, at(t)]) / (u - t)
                if a > 0.15 * ranked[at(t), g] and b > 0 and math.isfinite(gain) and abs(math.log(b / a)) < 1.2:
                    x.append([1, gain])
                    y.append(math.log(b / a) / (u - t))
        (spread[g], income[g]), _, _ = robust(x, y, 0.005)
    smooth = lambda v: np.concatenate([v[:2], (v[1:-2] + 2 * v[2:-1] + v[3:]) / 4, v[-1:]])
    show = lambda v, n=4: json.dumps([round(float(x), n) for x in v])
    print("pace", show(pace))
    print("spread", show(np.maximum(-smooth(spread), 0)))
    print("income (check, not a rule)", show(smooth(income), 3))

    weights = np.interp(range(20, 40), [20, 24, 29, 34, 39], [0.8, 1.1, 1.2, 0.8, 0.4])
    weights /= weights.sum()
    filled = bridged(girls)
    def schooled(i, y): return sum(w * min(filled[i, max(y - a + 15, 1970) - FIRST], 1) * max(0, 1 - max(0, 1970 - (y - a + 15)) * 0.04) for w, a in zip(weights, range(20, 40)))
    method = bridged(planned)
    large = [i for i in range(len(STATES)) if un["size"][i, at(2000)] > 1000]
    floor, least = 0.8, 0.12
    level = lambda t: math.log(max(t - floor, least))
    def state(i, y): return [1, level(un["tfr"][i, at(y)]), schooled(i, y), math.log(un["under5"][i, at(y)] / 1000 + 0.01), method[i, at(y)]]
    x, y = [], []
    for t in range(1985, 2010, 5):
        for i in large:
            v = state(i, t)
            if np.isfinite(v).all():
                x.append(v)
                y.append(level(un["tfr"][i, at(t + 5)]) - v[1])
    law, sd, n = robust(x, y, 0.03)
    print("wish (per five years: constant, level, schooled, child deaths, planned)", show(law), "deviation", round(sd, 3), "observations", n)
    miss, still = [], []
    for i in large:
        v = state(i, 2000)
        if not np.isfinite(v).all(): continue
        l = v[1]
        for t in range(2000, 2023): l += law @ np.array([1, l, *state(i, t)[2:]]) / 5
        miss.append(floor + math.exp(l) - un["tfr"][i, at(2023)])
        still.append(un["tfr"][i, at(2000)] - un["tfr"][i, at(2023)])
    print("2000 to 2023 from the recorded drivers: root mean square error %.2f, mean %.2f; without change %.2f; states %d" % (np.mean(np.square(miss)) ** 0.5, np.mean(miss), np.mean(np.square(still)) ** 0.5, len(miss)))

    x, y = [], []
    for t in range(1980, 2020, 5):
        for i in large:
            if np.isfinite(planned[i, max(0, at(t) - 4):at(t) + 9]).sum() >= 2:
                x.append([0.75 - method[i, at(t)]])
                y.append(method[i, at(t + 5)] - method[i, at(t)])
    c, sd, n = robust(x, y, 0.01)
    print("planning (share of the way to 0.75 a year)", round(float(c[0]) / 5, 4), "observations", n)
    logit = lambda p: math.log(min(max(p, 0.01), 0.97) / (1 - min(max(p, 0.01), 0.97)))
    x, y = [], []
    for t in range(1990, 2019, 5):
        for i in large:
            a, b = (girls[i, at(q) - 2:at(q) + 3] for q in (t, t + 5))
            gain = (money[i, at(t + 5)] - money[i, at(t)]) / 5
            if np.isfinite(a).any() and np.isfinite(b).any() and np.nanmean(a) < 0.9 and math.isfinite(gain):
                x.append([1, gain])
                y.append((logit(np.nanmean(b)) - logit(np.nanmean(a))) / 5)
    c, sd, n = robust(x, y, 0.01)
    print("girls at school (logit a year: constant, growth of income)", show(c), "observations", n)
    drift = (un["mother"][:, at(2023)] - un["mother"][:, at(2000)]) / 23
    for lo, hi in ((0, 1.6), (1.6, 2.1), (2.1, 3), (3, 9)):
        k = [i for i in large if lo <= un["tfr"][i, at(2010)] < hi]
        print(f"age of mothers a year, {lo} to {hi} children in 2010: {np.median(drift[k]):.3f} ({len(k)} states), age in 2010 {np.median(un['mother'][k, at(2010)]):.1f}")


if __name__ == "__main__": main()

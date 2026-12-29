import json, pathlib, sys, urllib.request
import numpy as np
import era_tables as T

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/deficits"
OUT = ROOT / "data/economy/deficits.json"
BANK = "https://api.worldbank.org/v2/country/all/indicator/GC.NLD.TOTL.GD.ZS?format=json&per_page=20000"
STARTS = (2000, 2008, 2014, 2022)
BACK, AHEAD = (5, 13, 19, 27), (1, 2, 3, 5, 7, 10, 15, 20)
FIRST, WIDEST, FEWEST = 1970, 20.0, 2


def raw(name, url=None):
    path = RAW / name
    if not path.exists():
        if url is None: return None
        RAW.mkdir(parents=True, exist_ok=True)
        path.write_bytes(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "curl"}), timeout=120).read())
    return json.loads(path.read_text(encoding="utf-8"))


def general():
    files = [raw(f"imf_{k}.json") for k in ("rev", "exp")]
    if None in files: return {}
    income, bills = (f["values"][k] for f, k in zip(files, ("rev", "exp")))
    return {i: {int(y): bills[i][y] - v for y, v in years.items() if v is not None and bills[i].get(y) is not None and int(y) >= FIRST} for i, years in income.items() if i in bills}


def central():
    out = {}
    for x in raw("GC.NLD.TOTL.GD.ZS.json", BANK)[1]:
        if x["value"] is not None: out.setdefault(x["countryiso3code"], {})[int(x["date"])] = -x["value"]
    states = {c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text(encoding="utf-8"))}
    return {i: v for i, v in out.items() if i in states}


def pairs(series, states, ahead, own):
    x, y = [], []
    for i in states:
        v = {t: d for t, d in series[i].items() if abs(d) < WIDEST}
        for t, d in v.items():
            if t + ahead not in v: continue
            past = [v[t - b] for b in BACK if t - b in v]
            if own and len(past) < FEWEST: continue
            x.append((d, np.mean(past), 1.0) if own else (d, 1.0))
            y.append(v[t + ahead])
    return np.array(x), np.array(y)


def fit(series, states, own):
    sets = [(h, *pairs(series, states, h, own)) for h in AHEAD]
    best = None
    for years in np.arange(0.5, 12, 0.1):
        a, b = [], []
        for h, x, y in sets:
            left, weight = np.exp(-h / years), len(y) ** -0.5
            a.append(weight * (1 - left) * x)
            b.append(weight * (y - left * x[:, 0]))
        a, b = np.vstack(a), np.concatenate(b)
        k = np.linalg.lstsq(a, b, rcond=None)[0]
        miss = ((b - a @ k) ** 2).sum()
        if best is None or miss < best[0]: best = (miss, (years, *k))
    return np.array(best[1])


def spread(series, states, own):
    draw = np.random.default_rng(1)
    return np.percentile([fit(series, draw.choice(states, len(states)), own) for _ in range(60)], [5, 95], axis=0)


def records():
    typed = {(y, i) for y, i, k in T.parse_ind() if k in ("gov_rev_gdp", "gov_exp_gdp")}
    out, none = {}, {}
    for y in STARTS:
        for i, c in json.loads((ROOT / f"data/scenarios/{y}/countries.json").read_text(encoding="utf-8")).items():
            ind = (c or {}).get("ind") or {}
            if "gov_rev_gdp" not in ind or "gov_exp_gdp" not in ind: continue
            drawn = {"gov_rev_gdp", "gov_exp_gdp"} & set(c.get("estimated", [])) and (y, i) not in typed
            if drawn: none.setdefault(i, []).append(y)
            else: out.setdefault(i, {})[str(y)] = round(ind["gov_exp_gdp"] - ind["gov_rev_gdp"], 4)
    return out, none, typed


if __name__ == "__main__":
    found = {}
    for name, series in (("central government, World Bank", central()), ("general government, IMF, for comparison only", general())):
        if not series: continue
        series = {i: v for i, v in series.items() if len(v) >= 10}
        states = sorted(series)
        print(f"{name}: {len(states)} states, {sum(map(len, series.values()))} years, mean deficit {np.mean([d for v in series.values() for d in v.values()]):.2f}")
        for own in (False, True):
            k, (low, high) = fit(series, states, own), spread(series, states, own)
            print("  own record" if own else "  pooled", " ".join(f"{n} {a:.2f} ({b:.2f} to {c:.2f})" for n, a, b, c in zip(("years", "stays", "record", "level") if own else ("years", "stays", "level"), k, low, high)))
            found.setdefault(name, []).append(k)
    pooled, own = found["central government, World Bank"]
    book, none, typed = records()
    world = [c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text(encoding="utf-8"))]
    for y in (*STARTS, 2027):
        lack = [i for i in world if sum(int(s) < y for s in book.get(i, {})) < FEWEST]
        print(y, len(lack), "states on the pooled level", " ".join(sorted(lack)) if len(lack) < 100 else "")
    imf = general()
    gaps = imf and [(abs(100 * book[i][str(y)] - m), i, y, 100 * book[i][str(y)], m) for y, i in typed if str(y) in book.get(i, {}) for q in [[imf[i][t] for t in (y - 1, y) if t in imf.get(i, {})]] if q for m in [np.mean(q)]]
    if gaps:
        print("typed by hand and the record of the IMF, mean of the two years around the start")
        print(len(gaps), "compared of", len(typed), "median gap %.1f" % np.median([g[0] for g in gaps]))
        for g in sorted(gaps, reverse=True)[:15] + [g for g in gaps if g[1] == "CHN"]: print("  %s %d here %.1f IMF %.1f" % g[1:])
    old = json.loads(OUT.read_text(encoding="utf-8"))
    value = {
        "pooled": dict(zip(("years", "stays", "level"), (round(float(pooled[0]), 2), round(float(pooled[1]), 3), round(float(pooled[2]) / 100, 4)))),
        "own": dict(zip(("years", "stays", "record", "level"), (round(float(own[0]), 2), round(float(own[1]), 3), round(float(own[2]), 3), round(float(own[3]) / 100, 4)))),
        "fewest": FEWEST,
        "pull": old["pull"],
        "pull_most": old["pull_most"],
        "record": {i: book[i] for i in sorted(book)},
    }
    OUT.write_text(json.dumps(value | {"sources": old["sources"]}, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")

import csv, json, sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1])
SHOW = "write" not in sys.argv[2:]
RULES = json.loads((ROOT / "data/economy/procedure.json").read_text())
FIRST, LAST, LONG, FEW, WILD = 1980, 2025, 20, 8, 15.0
SKIP = {2020, 2021}
GROUPS = ["union_shared", "union_own", "shared", "free", "unfree"]
EURO = {k: 1999 for k in "AUT BEL DEU ESP FIN FRA IRL ITA LUX NLD PRT".split()} | {"GRC": 2001, "SVN": 2007, "CYP": 2008, "MLT": 2008, "SVK": 2009, "EST": 2011, "LVA": 2014, "LTU": 2015, "HRV": 2023, "BGR": 2026}
UNION = {k: 1980 for k in "BEL DEU DNK FRA GBR IRL ITA LUX NLD".split()} | {"GRC": 1981, "ESP": 1986, "PRT": 1986, "AUT": 1995, "FIN": 1995, "SWE": 1995, "BGR": 2007, "ROU": 2007, "HRV": 2013} | {k: 2004 for k in "CYP CZE EST HUN LTU LVA MLT POL SVK SVN".split()}
LEFT = {"GBR": 2020}
SHARED = {k: 1980 for k in "BEN BFA CIV MLI NER SEN TGO CMR CAF TCD COG GAB GNQ ATG DMA GRD KNA LCA VCT AND MCO SMR LIE PAN FSM MHL PLW KIR NRU TUV".split()} | {"GNB": 1997, "ECU": 2000, "SLV": 2001, "TLS": 2000, "MNE": 2002, "XKX": 2002, "ZWE": 2009}


def oecd(name, unit=None):
    out = {}
    with open(RAW / f"steering/{name}.csv") as f:
        for r in csv.DictReader(f):
            if r["OBS_VALUE"] and (unit is None or r["UNIT_MEASURE"] == unit): out.setdefault(r["MEASURE"], {})[r["REF_AREA"], int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    return out


def eurostat(name, item=None):
    t = json.loads((RAW / f"steering/eurostat/{name}.json").read_text())
    axes = [sorted(t["dimension"][n]["category"]["index"], key=t["dimension"][n]["category"]["index"].get) for n in t["id"]]
    out = {}
    for n, v in t["value"].items():
        at = dict(zip(t["id"], (a[i] for a, i in zip(axes, np.unravel_index(int(n), t["size"])))))
        if item in (None, at["na_item"]): out[{"CY": "CYP", "MT": "MLT"}.get(at["geo"]), int(at["time"])] = float(v)
    return out


def quarterly():
    rows = json.loads((RAW / "steering/quarterly_debt.json").read_text())[1]
    return {(r["countryiso3code"], int(r["date"][:4])): float(r["value"]) for r in rows if r["value"] is not None and r["date"].endswith("Q4")}


def bank(name):
    rows = json.loads((RAW / f"steering/wb_{name}.json").read_text())[1]
    return {(r["countryiso3code"], int(r["date"])): float(r["value"]) for r in rows if r["value"] is not None and len(r["countryiso3code"]) == 3}


with open(RAW / "regimes/row.csv") as f: REGIME = {(r["code"], int(r["year"])): "democracy" in r["regime_row_owid"] for r in csv.DictReader(f)}
STATES = {c["iso3"]: c for c in json.loads((ROOT / "data/world/countries.json").read_text())}


def group(k, y):
    if UNION.get(k, 9999) <= y < LEFT.get(k, 9999): return "union_shared" if EURO.get(k, 9999) <= y else "union_own"
    if SHARED.get(k, 9999) <= y: return "shared"
    known = REGIME.get((k, y), REGIME.get((k, y - 1)))
    return None if known is None else "free" if known else "unfree"


def rows(balance, debt, jobless, states):
    out = []
    for k in states:
        rescued = RULES["rescued"].get(k, [0, 0])
        for y in range(FIRST, LAST + 1):
            past = [jobless[k, t] for t in range(y - 5, y) if (k, t) in jobless]
            if y in SKIP or rescued[0] <= y <= rescued[1] or len(past) < 5: continue
            v = [balance.get((k, y)), balance.get((k, y - 1)), debt.get((k, y - 1)), jobless.get((k, y)), group(k, y)]
            if any(x is None for x in v) or max(abs(v[0]), abs(v[1])) > WILD: continue
            out.append(dict(state=k, year=y, group=v[4], change=v[0] - v[1], balance=v[1], debt=v[2], jobless=v[3] - sum(past) / 5, now=v[0]))
    return out


NAMES = ["balance", "debt", "jobless"]


def pooled(part, yearly=False):
    states, years = sorted({r["state"] for r in part}), sorted({r["year"] for r in part})
    x = np.array([[r[n] for n in NAMES] + [r["state"] == k for k in states] + ([r["year"] == y for y in years[1:]] if yearly else []) for r in part], float)
    y = np.array([r["change"] for r in part])
    inv = np.linalg.pinv(x.T @ x)
    b = inv @ x.T @ y
    e = y - x @ b
    g, n = len(states), len(part)
    meat = sum((lambda s: np.outer(s, s))(x[m].T @ e[m]) for k in states for m in [np.array([r["state"] == k for r in part])])
    error = np.sqrt(np.diag(inv @ meat @ inv) * g / max(g - 1, 1) * (n - 1) / max(n - np.linalg.matrix_rank(x), 1))
    return b[:3], error[:3], e.std()


def alone(part):
    x = np.array([[r[n] for n in NAMES] + [1.0] for r in part])
    y = np.array([r["change"] for r in part])
    inv = np.linalg.pinv(x.T @ x)
    b = inv @ x.T @ y
    e = y - x @ b
    return b[:3], inv[:3, :3] * (e @ e) / max(len(part) - 4, 1)


def drawn(own, centre):
    b = np.array([v[0] for v in own.values()])
    noise = np.mean([v[1] for v in own.values()], axis=0)
    spread = (b - b.mean(axis=0)).T @ (b - b.mean(axis=0)) / max(len(b) - 1, 1) - noise
    w, q = np.linalg.eigh(spread)
    spread = q @ np.diag(np.maximum(w, 0.0)) @ q.T
    return {k: centre + spread @ np.linalg.pinv(spread + v) @ (c - centre) for k, (c, v) in own.items()}


def rest(b): return {"speed": b[3], "debt": b[1] / -b[0], "jobless": b[2] / -b[0]}


def eased(b, years, alone=False): return -b[0] - (1.0 + (3.0 if alone else 1.0) * (1.0 + b[0])) / years


E, more, glance = oecd("oecd"), oecd("oecd_more"), oecd("oecd_glance", "PT_B1GQ")
net, paid, income, owed, idle = (bank(n) for n in ("GC.NLD.TOTL.GD.ZS", "GC.XPN.INTP.RV.ZS", "GC.REV.XGRT.GD.ZS", "GC.DOD.TOTL.GD.ZS", "SL.UEM.TOTL.ZS"))
union = {k: v + eurostat("main", "D41PAY")[k] for k, v in eurostat("main", "B9").items() if k in eurostat("main", "D41PAY")}
BALANCE, DEBT, IDLE = dict(E["NLGXQ"]), dict(E["GGFLQ"]), dict(E["UNR"])


def enough(k, balance, debt): return sum((k, y) in balance and (k, y - 1) in balance and (k, y - 1) in debt and y not in SKIP for y in range(FIRST, LAST + 1)) >= FEW


for balance, debt in ((more["NLGXQ"], quarterly()), (union, eurostat("debt")), (glance["GNLBP"], quarterly()), (glance["GNLBP"], glance["GGD"])):
    fresh = {k for k in STATES if enough(k, balance, debt) and not enough(k, BALANCE, DEBT)}
    for kept, found in ((BALANCE, balance), (DEBT, debt), (IDLE, idle)):
        for q in [q for q in kept if q[0] in fresh]: del kept[q]
        kept |= {q: v for q, v in found.items() if q[0] in fresh}
first = sorted({k for k, _ in BALANCE} & set(STATES))
central = {k: v + paid[k] * income[k] / 100 for k, v in net.items() if k in paid and k in income}
known = rows(BALANCE, DEBT, IDLE, first)
others = rows(central, owed, idle, sorted(set(STATES) - set(first)))
whole = known + others
slopes, final = {}, {}
for g in GROUPS:
    part = [r for r in whole if r["group"] == g]
    b, s, e = pooled(part)
    states = sorted({r["state"] for r in part})
    slopes[g] = np.append(b, eased(b, len(part) / len(states)))
    if SHOW:
        print(f"{g}: {len(part)} years of {len(states)} states, {sum(r['state'] in first for r in part)} years of general government, residual {e:.2f}")
        print("   " + ", ".join(f"{n} {v:.3f} ({w:.3f})" for n, v, w in zip(NAMES, b, s)) + "  returns to " + ", ".join(f"{n} {v:.3f}" for n, v in rest(slopes[g]).items()))
        c, w, _ = pooled(part, True)
        print("   with constants of years: " + ", ".join(f"{n} {v:.3f} ({q:.3f})" for n, v, q in zip(NAMES, c, w)))
        for title, some in (("general government only", [r for r in part if r["state"] in first]), ("central government only", [r for r in part if r["state"] not in first])):
            if 0 < len({r["state"] for r in some}) < len(states) and len(some) > 40:
                c, w, _ = pooled(some)
                print(f"   {title}: " + ", ".join(f"{n} {v:.3f} ({q:.3f})" for n, v, q in zip(NAMES, c, w)))
    years = {}
    own = {k: (years.setdefault(k, len(mine)) and q[0], q[1]) for k in states if group(k, LAST + 1) == g and k in first and len(mine := [r for r in part if r["state"] == k]) >= LONG and (q := alone(mine))}
    if len(own) > 3: final |= {k: np.append(v, eased(v, years[k], True)) for k, v in drawn(own, b).items()}


ACCOUNTS = json.loads((ROOT / "data/world/accounts.json").read_text())
STARTS = {int(k): v for k, v in ACCOUNTS["starts"].items()}
MARKS = {tuple(p.strip().split(".")[1:]): kind for kind, v in ACCOUNTS["sources"].items() for k in v for p in k.split(",") if p.strip().startswith("starts.")}


def interest(start):
    path = ROOT / ("data/world/countries.json" if start == max(STARTS) else f"data/scenarios/{start}/countries.json")
    kept = json.loads(path.read_text())
    return {k: v["ind"].get("debt_rate") for k, v in ({c["iso3"]: c for c in kept} if isinstance(kept, list) else kept).items() if v}


COST = {s: interest(s) for s in STARTS}


def guessed(start, k): return any(MARKS.get((str(start), f, k), MARKS.get((str(start), f))) == "estimate" for f in ("gov_rev_gdp", "gov_exp_gdp", "debt_gdp"))


def level(k, start, r):
    mine = [q for q in known if q["state"] == k and q["year"] < start]
    if len(mine) >= FEW: return "own", float(np.mean([q["balance"] + q["change"] / r["speed"] - r["debt"] * q["debt"] - r["jobless"] * q["jobless"] for q in mine])), False
    found, doubt = [], False
    for s in sorted(STARTS):
        t = STARTS[s]
        if s > start or any(t[f].get(k) is None for f in ("gov_rev_gdp", "gov_exp_gdp", "debt_gdp")): continue
        cost = COST[s].get(k)
        debt = t["debt_gdp"][k]
        balance = 100 * (t["gov_rev_gdp"][k] - t["gov_exp_gdp"][k] + (cost or 0.0) * debt)
        past = [idle[k, y] for y in range(s - 6, s - 1) if (k, y) in idle]
        slump = idle[k, s - 1] - sum(past) / 5 if len(past) == 5 and (k, s - 1) in idle else 0.0
        if abs(balance) > WILD and s < start: continue
        found.append(max(-WILD, min(WILD, balance)) - r["debt"] * 100 * debt - r["jobless"] * slump)
        doubt |= guessed(s, k) or cost is None
    return ("starts", float(np.mean(found)), doubt) if found else (None, 0.0, True)


out = {"groups": {g: [round(v, 4) for v in rest(slopes[g]).values()] for g in GROUPS}, "states": {}, "levels": {}, "starts": {}, "guesses": {}}
for k in sorted(final): out["states"][k] = {"group": group(k, LAST + 1), "slopes": [round(v, 4) for v in rest(final[k]).values()]}
count = {}
for start in sorted(STARTS):
    for k in sorted(set(STATES) & set(STARTS[start]["debt_gdp"])):
        g = group(k, start) or group(k, 2024) or "unfree"
        r = rest(final[k]) if k in final and group(k, LAST + 1) == g else rest(slopes[g])
        how, a, doubt = level(k, start, r)
        if how is None: continue
        name = "levels" if how == "own" else "guesses" if doubt else "starts"
        out[name].setdefault(str(start), {})[k] = round(a / 100, 4)
        count[start, name] = count.get((start, name), 0) + 1
swings = np.array([r["change"] for r in whole])
out["pace"] = [round(float(np.percentile(-swings, 99)) / 100, 4), round(float(np.percentile(swings, 99)) / 100, 4)]
out["reach"] = [round(float(np.percentile([q["jobless"] for q in whole], p)) / 100, 4) for p in (0.5, 99.5)]
out["wild"] = WILD / 100
out["strained"] = {"funding": 0.95, "inflation": 0.02, "speed": 0.05}
out["sources"] = {
    "fitted": {
        "groups": "speed of the return in a year, slope of the primary balance on the debt, slope on unemployment above its mean of five years; tools/fit_steering.py on general governments of the OECD and Eurostat and, for states they do not hold, the World Bank's central governments, 1980 to 2025; the speed is eased for the shortness of the records (Nickell 1981, first order)",
        "states": "the same for a state with 20 years or more in its group, drawn to the group by precision; its speed eased after Kendall 1954",
        "levels": "mean of the state's own years before the start at its slopes",
        "starts": "the same from the accounts of the starts (data/world/accounts.json, data/scenarios), where every number is read",
        "pace": "the hundredth part of the years with the largest fall and the largest rise of the balance",
        "reach": "the range of unemployment above its usual level in the record, without half a hundredth at each end"
    },
    "estimate": {
        "guesses": "level of a state for which a number of its starts is an estimate or the interest on its debt is not known",
        "wild": "balance beyond which a year is left out as a rescue of banks or a windfall, share of output",
        "strained": "funding under which and prices above the path over which a government closes its deficit at least at this speed a month and does not loosen; kept from the rule before"
    }
}
if not SHOW: (ROOT / "data/economy/steering.json").write_text("{\n" + ",\n".join(f"{json.dumps(k)}: " + ("{\n" + ",\n".join(f"{json.dumps(a)}: {json.dumps(b)}" for a, b in v.items()) + "\n}" if isinstance(v, dict) else json.dumps(v)) for k, v in out.items()) + "\n}\n")
if SHOW:
    for k, v in out["states"].items(): print(k, v["group"], "speed %.3f debt %.3f jobless %.3f" % tuple(v["slopes"]))
    for k in "POL ITA FRA DEU JPN USA GBR HUN CHN IND BRA TUR RUS SAU EGY NGA ARG ZAF".split():
        a, g = next(((n, out[n]["2027"][k]) for n in ("levels", "starts", "guesses") if k in out[n].get("2027", {})), ("none", 0.0))
        s = out["states"].get(k, {}).get("slopes") or out["groups"][group(k, 2027) or "unfree"]
        debt = STARTS[2027]["debt_gdp"].get(k, 0.0)
        print(f"{k} {a} level {100 * g:.1f} debt {100 * debt:.0f} balance it returns to {100 * (g + s[1] * debt):.1f}, that of the start {100 * (STARTS[2027]['gov_rev_gdp'][k] - STARTS[2027]['gov_exp_gdp'][k] + (COST[2027].get(k) or 0) * debt):.1f}")
if SHOW:
    far = []
    for k in STATES:
        a = next((out[n]["2027"][k] for n in ("levels", "starts", "guesses") if k in out[n]["2027"]), 0.0)
        s = out["states"].get(k, {}).get("slopes") or out["groups"][group(k, 2027) or group(k, 2024) or "unfree"]
        debt = STARTS[2027]["debt_gdp"][k]
        far.append((100 * (a + s[1] * debt - STARTS[2027]["gov_rev_gdp"][k] + STARTS[2027]["gov_exp_gdp"][k] - (COST[2027].get(k) or 0) * debt), k))
    far.sort()
    print("return less start:", " ".join(f"{k} {v:+.1f}" for v, k in far[:14]), "..", " ".join(f"{k} {v:+.1f}" for v, k in far[-22:]), "median", round(far[len(far) // 2][0], 1))
print(count, "pace", out["pace"], "reach", out["reach"])

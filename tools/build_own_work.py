import collections, csv, gzip, json, math, pathlib, statistics, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/labour"
OUT = ROOT / "data/economy/own_work.json"
STARTS = [2000, 2008, 2014, 2022, 2027]
LAST = 2025
CLOSE = 3


def logit(p):
    p = min(max(p, 0.004), 0.996)
    return math.log(p / (1 - p))


def share(x): return 1 / (1 + math.exp(-x))


def bank(name): return {(r["countryiso3code"], int(r["date"])): r["value"] / 100 for r in json.loads((RAW / f"wb_{name}.json").read_text())[1] if r["value"] is not None}


def rows(name):
    with gzip.open(RAW / f"ilo_{name}.csv.gz", "rt", newline="") as f:
        for r in csv.DictReader(f):
            if r["sex"] == "SEX_T" and r["obs_value"]: yield r


def line(points):
    mx, my = (statistics.mean(p[k] for p in points) for k in (0, 1))
    b = sum((x - mx) * (y - my) for x, y in points) / sum((x - mx) ** 2 for x, _ in points)
    a = my - b * mx
    left = sum((y - a - b * x) ** 2 for x, y in points) / sum((y - my) ** 2 for _, y in points)
    return a, b, 1 - left


def surveys():
    table = collections.defaultdict(dict)
    for r in rows("EMP_TEMP_SEX_STE_ECO_NB_A"):
        if r["classif2"] in ("ECO_SECTOR_AGR", "ECO_SECTOR_NAG") and r["classif1"] in ("STE_ICSE93_TOTAL", "STE_ICSE93_3", "STE_ICSE93_5"):
            table[r["ref_area"], int(r["time"]), r["source"]][r["classif1"].rsplit("_", 1)[1], r["classif2"][-3:]] = float(r["obs_value"])
    out = collections.defaultdict(dict)
    for (iso, year, _), t in table.items():
        if year < 1999 or any(not t.get(("TOTAL", k)) or ("3", k) not in t for k in ("AGR", "NAG")): continue
        out[iso][year] = [(t["3", k] + t.get(("5", k), 0.0)) / t["TOTAL", k] for k in ("AGR", "NAG")]
    return out


SECTIONS = {"G": "retail_ind", "H": "passenger_ind", "I": "hospitality_ind", "F": "construction_ind", "C": "clothing_ind"}


def crafts():
    table = collections.defaultdict(dict)
    for r in rows("EMP_TEMP_SEX_STE_ECO_NB_A"):
        if r["classif2"].startswith("ECO_ISIC4_") and r["classif1"] in ("STE_ICSE93_3", "STE_ICSE93_5"):
            t = table[r["ref_area"], int(r["time"]), r["source"]]
            t[r["classif2"][10:]] = t.get(r["classif2"][10:], 0.0) + float(r["obs_value"])
    last = {}
    for (iso, year, _), t in sorted(table.items()):
        if all(k in t for k in SECTIONS): last[iso] = t
    parts = {k: statistics.median(t[k] / max(sum(t[j] for j in SECTIONS), 1e-9) for t in last.values()) for k in SECTIONS}
    whole = sum(parts.values())
    return {SECTIONS[k]: round(v / whole, 3) for k, v in parts.items()}, len(last)


def yields(table, goal, most):
    ind = states(2014)
    def world(rho):
        own = every = 0.0
        for iso, i in ind.items():
            a = min(table[iso][0] / max(i["emp_agr"], 1e-6), 1.0)
            v = i["va_agr"] * i["gdp_musd"]
            own += v * min(rho * a / max(rho * a + 1 - a, 1e-9), most)
            every += v
        return own / every
    lo, hi = 0.01, 3.0
    for _ in range(50):
        mid = (lo + hi) / 2
        if world(mid) < goal: lo = mid
        else: hi = mid
    return round(lo, 3)


def informal():
    out = collections.defaultdict(lambda: collections.defaultdict(dict))
    for r in rows("EMP_NIFL_SEX_STE_RT_A"):
        if r["classif1"] in ("STE_ICSE93_1", "STE_ICSE93_3"): out[r["classif1"][-1]][r["ref_area"]][int(r["time"])] = float(r["obs_value"]) / 100
    return out


def states(year):
    if year == 2027: return {c["iso3"]: c["ind"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    return {k: v["ind"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v and "ind" in v}


def near(series, year): return min(series, key=lambda y: (abs(y - year), -y))


def split(total, farm, odds):
    lo, hi = -12.0, 12.0
    for _ in range(60):
        mid = (lo + hi) / 2
        if farm * share(mid + odds) + (1 - farm) * share(mid) < total: lo = mid
        else: hi = mid
    return share(lo + odds), share(lo)


class Filled:
    def __init__(self, seen, vuln):
        self.seen, self.vuln = seen, vuln
        points = [(logit(vuln[iso, min(y, LAST)]), logit(v)) for iso, s in seen.items() for y, v in [max(s.items())] if (iso, min(y, LAST)) in vuln]
        self.a, self.b, self.r2 = line(points)

    def at(self, iso, year, v):
        x = self.a + self.b * logit(v)
        s = self.seen.get(iso)
        if not s: return share(x), False
        y = near(s, year)
        then = self.vuln.get((iso, min(max(y, 1999), LAST)), v)
        return share(x + logit(s[y]) - self.a - self.b * logit(then)), abs(y - year) <= CLOSE


def main():
    vuln, family, seen, known = bank("SL.EMP.VULN.ZS"), bank("SL.FAM.WORK.ZS"), surveys(), informal()
    odds = {iso: statistics.mean(logit(a) - logit(n) for a, n in s.values()) for iso, s in seen.items()}
    usual = statistics.median(odds.values())
    alone, hired = Filled(known["3"], vuln), Filled(known["1"], vuln)
    rich = line([(math.log(i["gdp_pc_ppp"]), logit(vuln[iso, LAST])) for iso, i in states(2027).items() if (iso, LAST) in vuln and i.get("gdp_pc_ppp", 0) > 0])
    result, read, fitted, blind = {}, [], [], []
    for start in STARTS:
        year, table = min(start, LAST), {}
        for iso, i in sorted(states(start).items()):
            v = vuln.get((iso, year))
            if v is None:
                v = share(rich[0] + rich[1] * math.log(max(i.get("gdp_pc_ppp") or 1000.0, 300.0)))
                blind.append(f"{start} {iso}")
            farm = i["emp_agr"]
            s = seen.get(iso)
            fresh = bool(s) and abs(near(s, year) - year) <= CLOSE
            a, n = s[near(s, year)] if fresh else split(v, farm, odds.get(iso, usual))
            unpaid = min(family.get((iso, year), 0.2 * v), v)
            own, sure = alone.at(iso, year, v)
            loose, _ = hired.at(iso, year, v)
            free = ((v - unpaid) * own + unpaid) / max(v, 1e-9)
            table[iso] = [round(x, 4) for x in (farm * a * free, (1 - farm) * n * free, loose)]
            (read if fresh and sure else fitted).append(f"starts.{start}.{iso}")
        result[str(start)] = table
    note = "ILOSTAT EMP_TEMP_SEX_STE_ECO_NB and EMP_NIFL_SEX_STE_RT, a survey within three years of the start"
    old = json.loads(OUT.read_text()) if OUT.exists() else {"sources": {}}
    rest = {k: v for k, v in old.items() if k not in ("starts", "sources")}
    marks = {k: {p: w for p, w in v.items() if not p.startswith("starts.")} for k, v in old["sources"].items()}
    marks.setdefault("read", {})[",".join(read)] = note
    marks.setdefault("fitted", {})[",".join(fitted)] = f"World Bank SL.EMP.VULN.ZS split between farming and the rest by the odds of the state's own surveys (median of {len(odds)} states {usual:.2f} in logarithms), informality of the self-employed by the line on that share (r2 {alone.r2:.2f}, {len(known['3'])} states), of employees the same (r2 {hired.r2:.2f})"
    mix, many = crafts()
    rest["trade"]["mix"] = mix
    rest["farm"]["output"] = yields(result["2014"], rest["farm"]["world"], rest["farm"]["most"])
    marks["read"]["trade.mix"] = f"ILOSTAT EMP_TEMP_SEX_STE_ECO_NB, own-account and family workers by section of ISIC 4 (trade, transport, hotels and food, building, manufacturing), median of the last survey of {many} states"
    marks["fitted"]["farm.output"] = "output of a family farmer against that of the other farm workers of the same state, so that family farms grow farm.world of the world's food in 2014"
    head = "{\n" + "".join(f" {json.dumps(k)}: {json.dumps(v)},\n" for k, v in rest.items())
    body = ",\n".join(f' "{y}": {{\n' + ",\n".join(f'  "{k}": {json.dumps(v)}' for k, v in t.items()) + "\n }" for y, t in result.items())
    OUT.write_text(head + ' "starts": {\n' + body + "\n },\n" + ' "sources": ' + json.dumps({k: marks[k] for k in ("read", "second_hand", "fitted", "physical", "estimate") if marks.get(k)}, indent=1) + "\n}\n")
    json.loads(OUT.read_text())
    print(f"{len(read)} read, {len(fitted)} fitted, no share of the World Bank for {len(blind)}: {' '.join(blind)}")
    print(f"odds {usual:.3f}; self-employed {alone.a:.2f} {alone.b:.2f} {alone.r2:.2f}; employees {hired.a:.2f} {hired.b:.2f} {hired.r2:.2f}; by income {rich}")


main()

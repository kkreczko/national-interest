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


def cleared():
    force, land, area = bank("SL.TLF.TOTL.IN"), bank("SL.AGR.EMPL.ZS"), bank("AG.LND.ARBL.HA")
    points = []
    for iso in states(2027):
        a, b = (iso, 2000), (iso, 2019)
        if all(k in t and t[k] > 0 for k in (a, b) for t in (force, land, area)) and force[a] * land[a] * 100 > 5e5:
            hands = math.log(force[b] * land[b] / (force[a] * land[a]))
            if hands > 0.05: points.append((hands, math.log(area[b] / area[a])))
    square = sum(x * x for x, _ in points)
    slope = sum(x * y for x, y in points) / square
    left = math.sqrt(sum((y - slope * x) ** 2 for x, y in points) / (len(points) - 1) / square)
    return round(slope, 2), left, len(points)


def fields(labour, clear):
    made, force, land, income = bank("NV.AGR.TOTL.KD"), bank("SL.TLF.TOTL.IN"), bank("SL.AGR.EMPL.ZS"), bank("NY.GDP.PCAP.KD")
    points = []
    for iso in states(2027):
        a, b = (iso, 2000), (iso, 2019)
        if all(k in t for k in (a, b) for t in (made, force, land, income)) and force[a] * 100 > 5e5:
            hands = math.log(force[b] * land[b] / (force[a] * land[a]))
            points.append((math.log(income[b] / income[a]), math.log(made[b] / made[a]) - labour * hands - (1 - labour) * clear * max(hands, 0.0)))
    square = sum(x * x for x, _ in points)
    slope = sum(x * y for x, y in points) / square
    left = math.sqrt(sum((y - slope * x) ** 2 for x, y in points) / (len(points) - 1) / square)
    return round(slope, 2), left, len(points)


def school():
    held = {}
    for table in ("EMP_TEMP_SEX_ECO_EDU_NB_A", "EES_TEES_SEX_ECO_EDU_NB_A"):
        held[table[:3]] = {(r["ref_area"], int(r["time"]), r["source"], r["classif1"][-3:], r["classif2"][14:]): float(r["obs_value"]) for r in rows(table) if r["classif1"] in ("ECO_SECTOR_AGR", "ECO_SECTOR_NAG") and r["classif2"].startswith("EDU_AGGREGATE")}
    own = collections.defaultdict(lambda: collections.defaultdict(float))
    step = {"LTB": 0, "BAS": 0, "INT": 1, "ADV": 2}
    for (iso, year, source, field, level), v in held["EMP"].items():
        hired = held["EES"].get((iso, year, source, field, level))
        if hired is not None and level in step: own[iso, year, source][field, step[level]] += max(v - hired, 0.0)
    last = {}
    for (iso, year, _), t in sorted(own.items()):
        if all(t.get((f, k), 0) > 0 for f in ("AGR", "NAG") for k in range(3)): last[iso] = [math.log(t["AGR", k] / t["NAG", k]) for k in range(3)]
    return [0.0] + [round(statistics.median(v[k] - v[0] for v in last.values()), 2) for k in (1, 2)], len(last)


def leave(response, lean):
    land, part, income, force, goods = bank("SL.AGR.EMPL.ZS"), bank("NV.AGR.TOTL.ZS"), bank("NY.GDP.PCAP.KD"), bank("SL.TLF.TOTL.IN"), states(2027)
    step = {"LTB": 0, "BAS": 0, "INT": 1, "ADV": 2}
    mix = collections.defaultdict(lambda: [0.0, 0.0, 0.0])
    for r in rows("EMP_TEMP_SEX_ECO_EDU_NB_A"):
        if r["classif1"] in ("ECO_SECTOR_AGR", "ECO_SECTOR_NAG") and r["classif2"].startswith("EDU_AGGREGATE") and r["classif2"][14:] in step: mix[r["ref_area"], int(r["time"]), r["source"]][step[r["classif2"][14:]]] += float(r["obs_value"])
    known = collections.defaultdict(dict)
    for (iso, year, _), v in sorted(mix.items()):
        if min(v) > 0: known[iso][year] = math.log(sum(a * math.exp(b) for a, b in zip(v, lean)) / sum(v))
    points = []
    for iso in goods:
        a, b, seen = (iso, 2000), (iso, 2019), known.get(iso, {})
        if not seen or any(k not in t for k in (a, b) for t in (land, part, income, force)) or force[a] * 100 < 5e5 or land[a] < 0.05: continue
        first, last = near(seen, 2000), near(seen, 2019)
        if last - first < 8: continue
        moved = logit(land[b]) - logit(land[a])
        paid = logit(part[b]) - logit(part[a]) - moved
        points.append((math.log(income[b] / income[a]), moved - response * paid - (seen[last] - seen[first]) * 19 / (last - first)))
    square = sum(x * x for x, _ in points)
    slope = sum(x * y for x, y in points) / square
    left = math.sqrt(sum((y - slope * x) ** 2 for x, y in points) / (len(points) - 1) / square)
    return round(-slope, 2), left, len(points)


def drawn():
    alone, income, goods = bank("SL.EMP.SELF.ZS"), bank("NY.GDP.PCAP.KD"), states(2027)
    points = []
    for iso in goods:
        keys = [(iso, 2000), (iso, 2019)]
        if all(k in t for k in keys for t in (alone, income)):
            a, b = keys
            points.append((alone[a] * math.log(income[b] / income[a]), math.log((1 - alone[b]) / (1 - alone[a]))))
    square = sum(x * x for x, _ in points)
    slope = sum(x * y for x, y in points) / square
    left = math.sqrt(sum((y - slope * x) ** 2 for x, y in points) / (len(points) - 1) / square)
    return round(slope, 2), left, len(points)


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
    rest["farm"]["clear"], left, many = cleared()
    marks["fitted"]["farm.clear"] = f"growth of arable land from 2000 to 2019 on the growth of the number of people working on it, both in logarithms, through zero, over {many} states with half a million farm workers where their number grew by more than a twentieth (standard error {left:.2f}); where it fell the land did not shrink (median -0.02 against -0.20): World Bank AG.LND.ARBL.HA, SL.TLF.TOTL.IN, SL.AGR.EMPL.ZS"
    rest["farm"]["progress"], left, many = fields(rest["farm"]["labour"], rest["farm"]["clear"])
    marks["fitted"]["farm.progress"] = f"growth of value added in farming from 2000 to 2019, less farm.labour times the growth of the number of hands and the rest times the land cleared for them, on the growth of income a head, in logarithms, through zero, over {many} states with half a million workers (standard error {left:.3f}); 0.73 for 2000-2010 and 0.86 for 2010-2019: World Bank NV.AGR.TOTL.KD, SL.TLF.TOTL.IN, SL.AGR.EMPL.ZS and NY.GDP.PCAP.KD"
    rest["choice"]["school"], many = school()
    marks["fitted"]["choice.school"] = f"odds of working on the land and not outside farming among people who are not hired, in logarithms, of those with secondary and with higher schooling against those with basic schooling or less: median of the last survey of {many} states, ILOSTAT EMP_TEMP_SEX_ECO_EDU_NB less EES_TEES_SEX_ECO_EDU_NB"
    rest["choice"]["leave"], left, many = leave(rest["choice"]["response"], rest["choice"]["school"])
    marks["fitted"]["choice.leave"] = f"how far the odds of working on the land fall with the logarithm of income a head at the same relative pay and schooling: change of 2000-2019 in {many} states with half a million workers and a twentieth of jobs on the land, standard error {left:.2f}; World Bank SL.AGR.EMPL.ZS, NV.AGR.TOTL.ZS, NY.GDP.PCAP.KD and ILOSTAT EMP_TEMP_SEX_ECO_EDU_NB"
    rest["drawn"], left, many = drawn()
    marks["fitted"]["drawn"] = f"growth of the share of hired people in work from 2000 to 2019 on the share of the self-employed in 2000 times the growth of income a head, both in logarithms, through zero, over {many} states (standard error {left:.3f}); 0.47 for 2000-2010 and 0.48 for 2010-2019: World Bank SL.EMP.SELF.ZS and NY.GDP.PCAP.KD"
    head = "{\n" + "".join(f" {json.dumps(k)}: {json.dumps(v)},\n" for k, v in rest.items())
    body = ",\n".join(f' "{y}": {{\n' + ",\n".join(f'  "{k}": {json.dumps(v)}' for k, v in t.items()) + "\n }" for y, t in result.items())
    OUT.write_text(head + ' "starts": {\n' + body + "\n },\n" + ' "sources": ' + json.dumps({k: marks[k] for k in ("read", "second_hand", "fitted", "physical", "estimate") if marks.get(k)}, indent=1) + "\n}\n")
    json.loads(OUT.read_text())
    print(f"{len(read)} read, {len(fitted)} fitted, no share of the World Bank for {len(blind)}: {' '.join(blind)}")
    print(f"odds {usual:.3f}; self-employed {alone.a:.2f} {alone.b:.2f} {alone.r2:.2f}; employees {hired.a:.2f} {hired.b:.2f} {hired.r2:.2f}; by income {rich}")


if __name__ == "__main__": main()

import collections, csv, json, math, pathlib, re, statistics, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/justice"
STARTS = [2000, 2008, 2014, 2022, 2027]
FIELDS = ["rate", "remand", "crowd", "violent", "property", "drugs", "other", "months", "cost"]
NAMES = "Albania=ALB,Andorra=AND,Armenia=ARM,Austria=AUT,Azerbaijan=AZE,Belgium=BEL,Bulgaria=BGR,Croatia=HRV,Cyprus=CYP,Czech Rep.=CZE,Denmark=DNK,Estonia=EST,Finland=FIN,France=FRA,Georgia=GEO,Germany=DEU,Greece=GRC,Hungary=HUN,Iceland=ISL,Ireland=IRL,Italy=ITA,Latvia=LVA,Liechtenstein=LIE,Lithuania=LTU,Luxembourg=LUX,Malta=MLT,Moldova=MDA,Monaco=MCO,Montenegro=MNE,Netherlands=NLD,Norway=NOR,Poland=POL,Portugal=PRT,Romania=ROU,Russian Fed.=RUS,San Marino=SMR,Serbia=SRB,Slovak Rep.=SVK,Slovenia=SVN,Spain (total)=ESP,Sweden=SWE,Switzerland=CHE,the FYRO Macedonia=MKD,Turkey=TUR,Ukraine=UKR,UK: Engl. & Wales=GBR"
NAMES = dict(x.rsplit("=", 1) for x in NAMES.split(","))
AMERICA = {"violent": 642526 + 10435, "property": 132804 + 5466, "drugs": 127348 + 65976, "other": 111881 + 61394}
WORLD_DRUGS = 0.22
DRUGS = {"THA": {2000: 0.55, 2008: 0.549, 2014: 0.70, 2022: 0.794, 2027: 0.794}, "BRA": {y: 0.24 for y in STARTS}, "COL": {y: 0.15 for y in STARTS}}
EURO = 1.33

def series(name, column):
    out = collections.defaultdict(dict)
    with open(RAW / f"owid_{name}.csv", newline="") as f:
        for r in csv.DictReader(f):
            if r["code"] and r[column] != "": out[r["code"]][int(r["year"])] = float(r[column])
    return out

def near(s, year):
    best = min(s, key=lambda y: (abs(y - year), -y), default=None)
    return (s[best], abs(best - year)) if best is not None else (None, 99)

def space():
    text = RAW / "space2015.txt"
    if not text.exists(): subprocess.run(["pdftotext", "-layout", str(RAW / "space2015.pdf"), str(text)], check=True)
    lines = text.read_text().split("\n")
    def table(title, until):
        a = next(i for i, l in enumerate(lines) if l.strip().startswith(title) and "...." not in l)
        b = next(i for i, l in enumerate(lines[a + 1:], a + 1) if l.strip().startswith(until))
        out = {}
        for l in lines[a:b]:
            s = l.strip()
            for n in sorted(NAMES, key=len, reverse=True):
                if s.startswith(n + " "): out.setdefault(NAMES[n], s[len(n):]); break
        return out
    def numbers(s): return [float(x) if re.fullmatch(r"[\d.]+", x) else None for x in re.sub(r"(?<=\d) (?=\d{3}\b)", "", re.sub(r"[()%]", "", s)).split()]
    mix, months, cost = {}, {}, {}
    for k, s in table("TABLE 6.1", "TABLE 7:").items():
        v = numbers(s)[:12]
        total = sum(x or 0.0 for x in v)
        if len(v) == 12 and None not in v[:8] and 85 < total < 115: mix[k] = [x / total for x in (sum(v[:5]), v[5] + v[6], v[7], sum(x or 0.0 for x in v[8:]))]
    for k, s in table("TABLE 11.B", "TABLE 12").items():
        v = numbers(s)
        if len(v) >= 3 and v[-1] is not None: months[k] = v[-1]
    for k, s in table("TABLE 14:", "TABLE 14.A").items():
        m = re.match(r"\s*([\d ]+\.\d+) €", s)
        if m: cost[k] = float(m.group(1).replace(" ", ""))
    return mix, months, cost

def line(points):
    n = len(points)
    mx, my = sum(p[0] for p in points) / n, sum(p[1] for p in points) / n
    b = sum((x - mx) * (y - my) for x, y in points) / sum((x - mx) ** 2 for x, _ in points)
    return my - b * mx, b

def states(year):
    if year == 2027: return {c["iso3"]: c["ind"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    return {k: v["ind"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v}

def main():
    rate, crowd = series("prison-population-rate", "prison_population_rate"), series("prison-capacity", "occupancy_level_pct")
    remand, unsentenced = series("share-of-prisoners-that-are-pre-trial-detainees", "pretrial_detainees_pct"), series("unsentenced-detainees-as-proportion-of-prison-population", "_16_3_2__vc_prs_unsnt__both_sexes")
    mix, months, daily = space()
    total = sum(AMERICA.values())
    mix["USA"], months["USA"] = [AMERICA[k] / total for k in ("violent", "property", "drugs", "other")], 32.4
    rich = lambda i: i["gdp_musd"] * 1e6 / i["population"]
    then = states(2014)
    cost = {k: v * 365 * EURO / rich(then[k]) for k, v in daily.items() if k in then}
    price = line([(math.log(rich(then[k])), math.log(v)) for k, v in cost.items()])
    cost["USA"] = 33274 / 56763
    stay = line([(math.log(near(rate[k], 2014)[0]), math.log(v)) for k, v in months.items() if rate.get(k)])
    usual = [statistics.median(v[j] for v in mix.values()) for j in range(4)]
    out, gaps = {"fields": FIELDS, "starts": {}}, {}
    for start in STARTS:
        land, year = states(start), min(start, 2026)
        table, notes = {}, collections.Counter()
        for iso, ind in land.items():
            t = {}
            v, far = near(rate.get(iso, {}), year)
            notes["rate_far"] += v is not None and far > 3
            if v is not None: t["rate"] = v
            a, b = near(remand.get(iso, {}), year), near(unsentenced.get(iso, {}), year)
            best = min((a, b), key=lambda x: x[1])[0]
            if best is not None: t["remand"] = best / 100
            v, far = near(crowd.get(iso, {}), year)
            notes["crowd_far"] += v is not None and far > 3
            if v is not None: t["crowd"] = v / 100
            table[iso] = t
        for k in ("rate", "remand", "crowd"):
            known = [(math.log(land[i]["gdp_pc_ppp"]), t[k]) for i, t in table.items() if k in t]
            for iso, t in table.items():
                if k in t: continue
                notes[k] += 1
                x = math.log(land[iso]["gdp_pc_ppp"])
                t[k] = statistics.median(v for _, v in sorted(known, key=lambda q: abs(q[0] - x))[:15])
        for iso, t in table.items():
            if iso in mix: v = mix[iso]
            else:
                notes["mix"] += 1
                d = DRUGS.get(iso, {}).get(start, WORLD_DRUGS)
                rest = usual[0] + usual[1] + usual[3]
                v = [usual[0] / rest * (1 - d), usual[1] / rest * (1 - d), d, usual[3] / rest * (1 - d)]
            t["violent"], t["property"], t["drugs"], t["other"] = v
            notes["months"] += iso not in months
            t["months"] = min(max(months.get(iso, math.exp(stay[0] + stay[1] * math.log(max(t["rate"], 5.0)))), 1.5), 60.0)
            notes["cost"] += iso not in cost
            t["cost"] = min(max(cost.get(iso, math.exp(price[0] + price[1] * math.log(rich(land[iso])))), 0.25), 2.5)
            t["remand"] = min(max(t["remand"], 0.02), 0.95)
            t["crowd"] = min(max(t["crowd"], 0.1), 5.0)
        out["starts"][str(start)] = {iso: [float(f"{t[k]:.4g}") for k in FIELDS] for iso, t in table.items()}
        gaps[str(start)] = dict(notes)
    out["filled"] = gaps
    text = json.dumps(out, separators=(",", ":")).replace('},"', '},\n"').replace('],"', '],\n"')
    (ROOT / "data/society/prisons.json").write_text(text + "\n")
    print("cost ratio = exp(%.3f) * gdp^%.3f" % price, "months = exp(%.3f) * rate^%.3f" % stay, "usual mix", [round(x, 3) for x in usual])
    print(json.dumps(gaps))

main()

import collections, csv, io, json, math, pathlib, re, statistics, sys, zipfile
import xml.etree.ElementTree as tree

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/justice"
STARTS = [2000, 2008, 2014, 2022, 2027]
MIX = ["violent", "property", "drugs", "other"]
FIELDS = ["rate", "remand", "crowd", *MIX, "months", "staff", "backlog", "judges", "women", "young", "foreign", "short", "work"]
KNOWN = json.loads((ROOT / "data/society/prison_records.json").read_text())
CODES = {"EL": "GRC", "AT": "AUT", "BE": "BEL", "BG": "BGR", "CY": "CYP", "CZ": "CZE", "DE": "DEU", "DK": "DNK", "EE": "EST", "ES": "ESP", "FI": "FIN", "FR": "FRA", "HR": "HRV", "HU": "HUN", "IE": "IRL", "IT": "ITA", "LT": "LTU", "LU": "LUX", "LV": "LVA", "MT": "MLT", "NL": "NLD", "PL": "POL", "PT": "PRT", "RO": "ROU", "SE": "SWE", "SI": "SVN", "SK": "SVK", "NO": "NOR", "CH": "CHE", "IS": "ISL", "LI": "LIE", "ME": "MNE", "MK": "MKD", "AL": "ALB", "RS": "SRB", "TR": "TUR", "BA": "BIH", "UKC-L": "GBR", "UKM": "GBR", "UKN": "GBR"}
PARTS = {"UKC-L", "UKM", "UKN"}
CONTINENTS = {"Europe": "Europe", "North America": "America", "South America": "America"}
SKEW = {"rate", "crowd", "months", "staff", "backlog", "judges", "women", "foreign"}
LEAST = {"remand": 0.02, "crowd": 0.1, "months": 1.5, "staff": 0.02, "backlog": 0.1, "judges": 0.3}
MOST = {"remand": 0.95, "crowd": 5.0, "months": 60.0, "staff": 2.5, "backlog": 60.0, "judges": 80.0}


def eurostat(name, **want):
    out, parts = collections.defaultdict(dict), collections.defaultdict(dict)
    lines = (RAW / f"{name}.tsv").read_text().split("\n")
    head = lines[0].split("\t")
    dims = head[0].split("\\")[0].split(",")
    years = [int(x) for x in head[1:]]
    for line in lines[1:]:
        cells = line.split("\t")
        key = dict(zip(dims, cells[0].split(",")))
        if len(cells) < 2 or any(key[k] != v for k, v in want.items()) or key["geo"] not in CODES: continue
        for y, x in zip(years, cells[1:]):
            m = re.match(r"\s*(-?[\d.]+)", x)
            if m and key["geo"] in PARTS: parts[y][key["geo"]] = float(m[1])
            elif m: out[CODES[key["geo"]]][y] = float(m[1])
    for y, s in parts.items():
        if want.get("unit") == "NR" and len(s) == len(PARTS): out["GBR"][y] = sum(s.values())
    return out


def ratio(a, b, k=1.0, most=None):
    out = {iso: {y: k * a[iso][y] / b[iso][y] for y in a[iso] if b.get(iso, {}).get(y)} for iso in a}
    return {iso: {y: x for y, x in s.items() if most is None or x <= most} for iso, s in out.items()}


def cube(path):
    d = json.loads((RAW / path).read_text())
    size, value = d["size"], d["value"]
    codes = [sorted(d["dimension"][k]["category"]["index"], key=lambda c: d["dimension"][k]["category"]["index"][c]) for k in d["id"]]
    def at(**want):
        i = 0
        for k, n, c in zip(d["id"], size, codes): i = i * n + (c.index(want[k]) if k in want else 0)
        return value[i] if isinstance(value, list) else value.get(str(i))
    return at, dict(zip(d["id"], codes))


def norway():
    at, codes = cube("no/off.json")
    group = {"4": 0, "5": 0, "1": 1, "2": 1, "3": 1, "6": 2, "7": 3, "8": 3, "9": 3}
    mix = {}
    for y in codes["Tid"]:
        v = [0.0] * 4
        for c in codes["HovedlovbruddKrim"]:
            if c[0] in group and c != "1AAAAA-ZZZZZz": v[group[c[0]]] += at(HovedlovbruddKrim=c, Tid=y)
        mix[int(y)] = v
    old, _ = cube("no/age.json")
    total = {y: old(FengslingType="0-8", Alder="0-991", Kjonn="1-2", Tid=str(y)) for y in mix}
    young = {y: sum(old(FengslingType="0-8", Alder=a, Kjonn="1-2", Tid=str(y)) for a in ("15-17", "18-20", "21-24")) / total[y] for y in mix}
    out, _ = cube("no/out.json")
    months = {y: 12 * total[y] / out(HovedlovbruddKrim="1AAAAA-ZZZZZz", Tid=str(y)) for y in mix}
    return mix, months, young


def netherlands():
    group = {"A042047": 0, "A042011": 1, "A042030": 1, "A042074": 2, "A042064": 3, "A042065": 3, "A042077": 3}
    mix, short, long = collections.defaultdict(lambda: [0.0] * 4), collections.Counter(), collections.Counter()
    for r in json.loads((RAW / "nl/off.json").read_text())["value"]:
        n = r["GedetineerdenOp30September_1"]
        if r["Misdrijven"].strip() in group and n: mix[int(r["Perioden"][:4])][group[r["Misdrijven"].strip()]] += n
    for r in json.loads((RAW / "nl/dur.json").read_text())["value"]:
        if r["Verblijfstitel"].strip() != "A048447" or not r["GedetineerdenOp30September_1"]: continue
        k, y = r["Strafduur"].strip(), int(r["Perioden"][:4])
        if k in ("A048439", "A048440", "A048441"): short[y] += r["GedetineerdenOp30September_1"]
        if k in ("A048442", "A048443"): long[y] += r["GedetineerdenOp30September_1"]
    return {y: v for y, v in mix.items() if sum(v)}, {y: short[y] / (short[y] + long[y]) for y in long}


def france():
    group = {"vol simple": 1, "vol aggrave criminel qualifie": 0, "escroquerie": 1, "homicide volontaire": 0, "violence volontaire": 0, "infraction legislation stupefiants": 2, "viol agression sexuelle": 0, "autres atteintes biens": 1, "homicide atteinte volontaire ayant entraine mort": 0, "violence contre personnes": 0, "autres atteintes personne": 0, "atteinte legislation substances illicites": 2}
    mix = collections.defaultdict(lambda: [0.0] * 4)
    names = ["fr/31a-condamnes-ecroues-par-infraction-jusqua-2015.csv", "fr/31b-condamnes-ecroues-par-infraction-depuis-2017.csv"]
    for name in names:
        for r in csv.DictReader(open(RAW / name, newline=""), delimiter=";"):
            y, n, k = int(r["date"][:4]), float(r["effectif"] or 0), r["infraction_principale"]
            if k == "vols":
                part = KNOWN["france_theft_with_force"]["value"]
                mix[y][0] += n * part
                mix[y][1] += n * (1 - part)
            else: mix[y][group.get(k, 3)] += n
    months = {int(r["annee"]): float(r["moyenne_sous_ecrou_mois"]) for r in csv.DictReader(open(RAW / "fr/48-indicateurs-duree-moyenne.csv", newline=""), delimiter=";") if r["moyenne_sous_ecrou_mois"]}
    return {y: v for y, v in mix.items() if sum(v)}, months


def argentina():
    rules = [("estupefacientes", 2), ("robo", 0), ("hurto", 1), ("propiedad", 1), ("fe p", 1), ("culpos", 3), ("homicidio", 0), ("lesiones", 0), ("viol", 0), ("sexual", 0), ("personas", 0), ("libertad", 0), ("amenaza", 0), ("secuestro", 0)]
    mix, seen, young, women, foreign, work, short, held, untried = collections.defaultdict(lambda: [0.0] * 4), *(collections.Counter() for _ in range(8))
    with zipfile.ZipFile(RAW / "ar/uni.zip") as z:
        for r in csv.DictReader(io.TextIOWrapper(z.open(z.namelist()[0]), "utf-8-sig")):
            y, what = int(r["censo_anio"]), r["delito1_descripcion"].lower()
            seen[y] += 1
            untried[y] += r["situacion_legal_id"] in ("2", "2.0")
            if what: mix[y][next((g for k, g in rules if k in what), 3)] += 1
            try: young[y] += 0 < float(r["edad"]) < 25
            except ValueError: pass
            women[y] += r["genero_descripcion"].lower().startswith(("fem", "muj"))
            foreign[y] += bool(r["nacionalidad_descripcion"]) and not r["nacionalidad_descripcion"].lower().startswith("argentin")
            work[y] += "hora" in r["horas_trabajo_remunerado_descripcion"].lower() and not r["horas_trabajo_remunerado_descripcion"].lower().startswith("no ")
            try: term = 12 * float(r["duracion_condena_anios"] or 0) + float(r["duracion_condena_meses"] or 0)
            except ValueError: term = 0
            if r["situacion_legal_id"] in ("1", "1.0") and term > 0:
                held[y] += 1
                short[y] += term <= 12
    part = lambda a, b: {y: a[y] / b[y] for y in seen if b[y]}
    return dict(mix), part(young, seen), part(women, seen), part(foreign, seen), part(work, seen), part(short, held), dict(seen), part(untried, seen)


def england():
    text = zipfile.ZipFile(RAW / "gb/pop2025.ods").read("content.xml")
    t, group = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}", {"Violence against the person": 0, "Sexual offences": 0, "Robbery": 0, "Theft offences": 1, "Criminal damage and arson": 1, "Fraud offences": 1, "Drug offences": 2, "Possession of weapons": 3, "Public order offences": 3, "Miscellaneous crimes against society": 3, "Summary non-motoring": 3, "Summary motoring": 3}
    mix = [0.0] * 4
    for sheet in tree.fromstring(text).iter(t + "table"):
        if sheet.get(t + "name") not in ("Table_1_Q_3", "Table_1_Q_4", "Table_1_Q_5"): continue
        for row in sheet.iter(t + "table-row"):
            cells = ["".join(c.itertext()) for c in row.iter(t + "table-cell")]
            if cells[:2] == ["Male and female", "All ages"] and cells[2] in group: mix[group[cells[2]]] += float(cells[7].replace(",", ""))
    return {2025: mix}


def near(s, year):
    best = min(s, key=lambda y: (abs(y - year), -y), default=None)
    return (s[best], abs(best - year)) if best is not None else (None, 99)


def states(year):
    base = {c["iso3"]: c for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    place = {k: CONTINENTS.get(c["continent"], c["continent"]) for k, c in base.items()}
    if year == 2027: return {k: c["ind"] for k, c in base.items()}, place
    return {k: v["ind"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v}, place


def people():
    known = [states(y)[0] for y in STARTS]
    def at(iso, year):
        s = [(y, land[iso]["population"]) for y, land in zip(STARTS, known) if iso in land]
        if not s: return None
        if year <= s[0][0] or len(s) == 1: return s[0][1]
        (a, p), (b, q) = next(((l, r) for l, r in zip(s, s[1:]) if year <= r[0]), s[-2:])
        return p + (q - p) * (min(year, b) - a) / (b - a)
    return at


def guess(iso, known, land, place, skew):
    x = math.log(land[iso]["gdp_pc_ppp"])
    total = heavy = 0.0
    for k, v in known.items():
        if k == iso or k not in land: continue
        d = (math.log(land[k]["gdp_pc_ppp"]) - x) / KNOWN["fill_width"]["value"]
        w = math.exp(-0.5 * d * d) * (1.0 if place.get(k) == place.get(iso) else KNOWN["fill_abroad"]["value"]) + 1e-6
        total += w * (math.log(max(v, 1e-4)) if skew else v)
        heavy += w
    return math.exp(total / heavy) if skew else total / heavy


def line(points):
    n = len(points)
    mx, my = sum(p[0] for p in points) / n, sum(p[1] for p in points) / n
    b = sum((x - mx) * (y - my) for x, y in points) / sum((x - mx) ** 2 for x, _ in points)
    return my - b * mx, b


def main():
    held, places = eurostat("crim_pris_cap", indic_cr="PRIS_ACT_CAP", unit="NR"), eurostat("crim_pris_cap", indic_cr="PRIS_OFF_CAP", unit="NR")
    series = {k: collections.defaultdict(dict) for k in FIELDS}
    def add(field, source):
        for iso, s in source.items(): series[field][iso] = {**series[field].get(iso, {}), **s}
    heads = people()
    def rates(source): add("rate", {iso: {y: 1e5 * n / heads(iso, y) for y, n in s.items()} for iso, s in source.items() if heads(iso, 2027)})
    rates(eurostat("crim_pris_pop", unit="NR"))
    rates({iso: s for iso, s in held.items() if iso == "GBR"})
    tiny, small = {iso for iso, s in places.items() if max(s.values()) < 50}, {iso for iso, s in held.items() if max(s.values()) < 300}
    for iso in tiny: held.pop(iso), places.pop(iso, None)
    keep = lambda s: {iso: v for iso, v in s.items() if iso not in small}
    add("rate", {iso: s for iso, s in eurostat("crim_pris_cap", indic_cr="PRIS_ACT_CAP", unit="P_HTHAB").items() if iso not in tiny})
    for iso in tiny: series["rate"].pop(iso, None)
    rates({iso: s for iso, s in held.items() if iso == "BIH"})
    years = lambda name: {iso: {int(y): v for y, v in s["years"].items()} for iso, s in KNOWN[name].items() if iso != "source"}
    rates(years("held"))
    add("crowd", ratio(held, places))
    add("remand", ratio(eurostat("crim_pris_tri", leg_stat="TRI_PRE", unit="NR"), held))
    add("women", keep(ratio(eurostat("crim_pris_age", age="TOTAL", sex="F", unit="NR"), eurostat("crim_pris_age", age="TOTAL", sex="T", unit="NR"))))
    add("foreign", keep(ratio(eurostat("crim_pris_ctz", citizen="FOR", unit="NR"), held)))
    add("staff", keep(ratio(eurostat("crim_just_job", isco08="PRISA", sex="T", unit="NR"), held)))
    add("judges", eurostat("crim_just_job", isco08="OC2612A", sex="T", unit="P_HTHAB"))
    for name in ("crim_crt_case", "crim_crt_case22"): add("backlog", ratio(eurostat(name, leg_case="CRIM", leg_stat="CRT_PEN", unit="NR"), eurostat(name, leg_case="CRIM", leg_stat="CRT_RESL", unit="NR"), 12.0))
    for field in ("remand", "crowd"): add(field, years(field))
    mixes, months = {}, {}
    mixes["NOR"], months["NOR"], young = norway()
    series["young"]["NOR"] = young
    mixes["NLD"], series["short"]["NLD"] = netherlands()
    mixes["FRA"], months["FRA"] = france()
    mixes["ARG"], series["young"]["ARG"], series["women"]["ARG"], series["foreign"]["ARG"], series["work"]["ARG"], series["short"]["ARG"], inside, series["remand"]["ARG"] = argentina()
    rates({"ARG": inside})
    mixes["GBR"] = england()
    for iso, s in KNOWN["offences"].items():
        if iso != "source": mixes[iso] = {int(y): v for y, v in s["years"].items()}
    for iso in KNOWN["force_inside_property"]["states"]:
        part = KNOWN["force_inside_property"]["value"]
        mixes[iso] = {y: [v[0] + part * v[1], (1 - part) * v[1], v[2], v[3]] for y, v in mixes[iso].items()}
    for field in ("months", "staff", "women", "young", "foreign", "short", "work"):
        for iso, s in KNOWN[field].items():
            if iso == "source": continue
            got = {int(y): v for y, v in s["years"].items()}
            if field == "months": months[iso] = got
            else: series[field][iso] = got if s.get("instead") else {**series[field].get(iso, {}), **got}
    mixes = {iso: {y: [x / sum(v) for x in v] for y, v in s.items()} for iso, s in mixes.items()}
    points = [(math.log(near(series["rate"][iso], y)[0]), math.log(near(s, y)[0])) for iso, s in months.items() for y in sorted({min(s, key=lambda z: abs(z - start)) for start in STARTS})]
    count = collections.Counter(iso for iso, s in months.items() for _ in {min(s, key=lambda z: abs(z - start)) for start in STARTS})
    stay = line(points)
    out, gaps, tests = {"fields": FIELDS, "starts": {}}, {}, {}
    for start in STARTS:
        (land, place), year = states(start), min(start, 2026)
        table = {iso: {} for iso in land}
        far, filled, test = collections.defaultdict(list), collections.defaultdict(list), {}
        for field in FIELDS:
            if field in MIX: continue
            for iso in land:
                v, gap = near(months.get(iso, {}) if field == "months" else series[field].get(iso, {}), year)
                if v is None: continue
                table[iso][field] = v
                if gap > 3: far[field].append(iso)
        for iso in land:
            v, gap = near(mixes.get(iso, {}), year)
            if v is None: continue
            table[iso]["mix"] = v
            if gap > 3: far["mix"].append(iso)
        for field in [f for f in FIELDS if f not in MIX and f != "months"]:
            known = {iso: t[field] for iso, t in table.items() if field in t and not (field == "rate" and KNOWN["held"].get(iso, {}).get("alone"))}
            off = lambda a, b: abs(math.log(max(a, 1e-4) / max(b, 1e-4)))
            near_by = statistics.median(off(guess(iso, known, land, place, field in SKEW), v) for iso, v in known.items())
            flat = statistics.median(off(statistics.median(x for k, x in known.items() if k != iso), v) for iso, v in known.items())
            test[field] = [len(known), round(near_by, 3), round(flat, 3)]
            for iso, t in table.items():
                if field not in t: t[field] = guess(iso, known, land, place, field in SKEW) if near_by < flat else statistics.median(known.values()); filled[field].append(iso)
        known = {iso: t["mix"] for iso, t in table.items() if "mix" in t}
        by_place = lambda iso: [guess(iso, {k: m[j] for k, m in known.items()}, land, place, False) for j in range(4)]
        plain = lambda iso: [statistics.mean(m[j] for k, m in known.items() if k != iso) for j in range(4)]
        miss = lambda way: statistics.mean(sum(abs(a - b) for a, b in zip(way(iso), v)) / 4 for iso, v in known.items())
        test["mix"] = [len(known), round(miss(by_place), 3), round(miss(plain), 3)]
        way = by_place if miss(by_place) < miss(plain) else plain
        for iso, t in table.items():
            if "mix" in t: continue
            v = way(iso)
            drugs = near({int(y): x for y, x in KNOWN["drugs_held"].get(iso, {"years": {}})["years"].items()}, year)[0]
            if drugs is None: drugs = v[2] / sum(v)
            rest = (1 - drugs) / (v[0] + v[1] + v[3])
            t["mix"] = [v[0] * rest, v[1] * rest, drugs, v[3] * rest]
            filled["mix"].append(iso)
        for iso, t in table.items():
            if "months" not in t: t["months"] = math.exp(stay[0] + stay[1] * math.log(max(t["rate"], 5.0))); filled["months"].append(iso)
            for k, v in zip(MIX, t.pop("mix")): t[k] = v
            for k in LEAST: t[k] = min(max(t[k], LEAST[k]), MOST[k])
        out["starts"][str(start)] = {iso: [float(f"{t[k]:.4g}") for k in FIELDS] for iso, t in table.items()}
        gaps[str(start)] = {"far": dict(sorted(far.items())), "read": {f: sorted(set(land) - set(v)) for f, v in sorted(filled.items()) if len(v) > len(land) / 2}, "filled": {f: sorted(v) for f, v in sorted(filled.items()) if len(v) <= len(land) / 2}}
        tests[str(start)] = test
    out["notes"], out["left_out"] = gaps, tests
    text = json.dumps(out, separators=(",", ":")).replace('},"', '},\n"').replace('],"', '],\n"')
    (ROOT / "data/society/prisons.json").write_text(text + "\n")
    print("months = exp(%.3f) * rate^%.3f over %d points of %d states" % (*stay, len(points), len(count)))
    for y, t in tests.items(): print(y, t)
    for iso in ("POL", "DEU", "FRA", "USA", "BRA", "JPN", "THA", "ITA"): print(iso, [out["starts"][str(y)][iso] for y in (2000, 2014, 2027)])


main()

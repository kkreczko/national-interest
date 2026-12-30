import collections, csv, json, math, re, statistics, subprocess, sys, tarfile, zipfile

from build_defence import BOOKS, COMMITS, GIT, NAMES, SCALE, year
from country_common import FOLD, HARD, LOOSE, RAW, ROOT, absent, at, geo, mended, output, paid, pair, parts, per_dollar, series, wb_code
from world_countries import FX

HERE, WORLD, FILE = RAW / "accounts", ROOT / "data/world/countries.json", ROOT / "data/world/accounts.json"
STARTS = (2000, 2008, 2014, 2022, 2027)
KEPT = json.loads(FILE.read_text())
RULES = KEPT["rules"]
EDITIONS = BOOKS | {2004: 27559, 2005: 27560}
EUROSTAT = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/"
TAIWAN = "https://ws.dgbas.gov.tw/001/Upload/461/relfile/11525/"
JOBS = {f"factbook-{y}.txt": f"https://www.gutenberg.org/cache/epub/{n}/pg{n}.txt" for y, n in EDITIONS.items()}
JOBS |= {f"factbook-{y}.tgz": GIT + c for y, c in COMMITS.items()}
JOBS |= {"oecd-outlook.csv": "https://sdmx.oecd.org/public/rest/data/OECD.ECO.MAD,DSD_EO@DF_EO,/.GDPV_ANNPCT+CPI_YTYPCT+CPIH_YTYPCT+PGDP_ANNPCT+UNR+GGFLQ+YRGTQ+YPGTQ.A?startPeriod=1995"}
JOBS |= {"oecd-tax.csv": "https://sdmx.oecd.org/public/rest/data/OECD.CTP.TPS,DSD_REV_COMP_GLOBAL@DF_RSGLOBAL,/.TAX_REV.S13._T._T.PT_B1GQ.A?startPeriod=1995"}
JOBS |= {"quarterly-debt.json": "https://api.worldbank.org/v2/country/all/indicator/DP.DOD.DECT.CR.GG.Z1?format=json&source=20&per_page=30000"}
JOBS |= {f"ameco{n}.zip": f"https://ec.europa.eu/economy_finance/db_indicators/ameco/documents/ameco{n}.zip" for n in (1, 2, 6, 16, 18)}
JOBS |= {"eurostat-december.json": EUROSTAT + "prc_hicp_manr?format=JSON&lang=EN&coicop=CP00&" + "&".join(f"time={y - 1}-12" for y in STARTS[:-1])}
JOBS |= {"eurostat-prices.json": EUROSTAT + "prc_hicp_aind?format=JSON&lang=EN&coicop=CP00&unit=RCH_A_AVG", "eurostat-unemployment.json": EUROSTAT + "une_rt_a?format=JSON&lang=EN&age=Y15-74&sex=T&unit=PC_ACT"}
JOBS |= {"eurostat-purse.json": EUROSTAT + "gov_10a_main?format=JSON&lang=EN&unit=PC_GDP&sector=S13&na_item=TR&na_item=TE&na_item=D41PAY", "eurostat-debt.json": EUROSTAT + "gov_10dd_edpt1?format=JSON&lang=EN&unit=PC_GDP&sector=S13&na_item=GD"}
JOBS |= {"taiwan-purse.csv": "https://web02.mof.gov.tw/njswww/webMain.aspx?sys=220&ym=6300&kind=21&type=1&funid=i0101&cycle=4&outmode=12&compmode=00&outkind=11&fldspc=0%2C10%2C&utf=1", "taiwan-debt.csv": "https://lgd.nta.gov.tw/newlgd/opendata/D3-09.csv"}
JOBS |= {"taiwan-accounts.xml": TAIWAN + "230514/na8101a1a.xml", "taiwan-prices.xml": TAIWAN + "230555/pr0101a1m.xml", "taiwan-unemployment.xml": TAIWAN + "230038/mp0101a07.xml", "ecb": "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-hist.xml"}
REUSED = set("AUT BEL BGR HRV CYP CZE DNK EST FIN FRA DEU GRC HUN IRL ITA LVA LTU LUX MLT NLD POL PRT ROU SVK SVN ESP SWE ISL LIE NOR CHE ALB BIH GEO MDA MNE MKD SRB TUR UKR KOS GBR".split())
world = json.loads(WORLD.read_text())
ISOS = [c["iso3"] for c in world]
HOME = {c["iso3"]: c for c in world}
FIELDS = {"gdp_musd": 1, "gdp_pc_ppp": 1, "growth": 5, "inflation": 5, "unemployment": 5, "debt_gdp": 5, "gov_rev_gdp": 5, "gov_exp_gdp": 5, "tax_gdp": 5}
PURSE = ("debt_gdp", "gov_rev_gdp", "gov_exp_gdp")


def fetch():
    for name, url in JOBS.items():
        path = RAW / "ecb/eurofxref-hist.xml" if name == "ecb" else HERE / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if path.exists(): continue
        subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "300", "-H", "Accept: application/vnd.sdmx.data+csv" if "oecd" in name else "Accept: */*", "-o", str(path), url], check=True)


def eurostat(name, scale=0.01, item=None):
    j = json.loads((HERE / name).read_text())
    ids, size = j["id"], j["size"]
    names = [{v: k for k, v in j["dimension"][d]["category"]["index"].items()} for d in ids]
    codes = {"EL": "GRC", "UK": "GBR"} | {c["iso2"]: c["iso3"] for c in world}
    out = collections.defaultdict(dict)
    for k, v in j["value"].items():
        place, k = [], int(k)
        for s in reversed(size): place.append(k % s); k //= s
        d = {a: names[n][p] for n, (a, p) in enumerate(zip(ids, reversed(place)))}
        if codes.get(d["geo"]) in REUSED and item in (None, d.get("na_item")): out[codes[d["geo"]]][int(d["time"][:4])] = v * scale
    return out


def outlook(measure, scale=0.01, name="oecd-outlook.csv"):
    out = collections.defaultdict(dict)
    for r in csv.DictReader(open(HERE / name)):
        if r["MEASURE"] == measure and r["OBS_VALUE"] and r["REF_AREA"] in HOME: out[r["REF_AREA"]][int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"]) * scale
    return out


def ameco(part, tail):
    out = collections.defaultdict(dict)
    with zipfile.ZipFile(HERE / f"ameco{part}.zip") as z: lines = z.read(z.namelist()[0]).decode("latin-1").split("\n")
    years = [(n, int(x)) for n, x in enumerate(lines[0].split(";")) if x.strip().isdigit()]
    for line in lines[1:]:
        cells = line.split(";")
        iso, _, rest = cells[0].partition(".")
        iso = {"ROM": "ROU"}.get(iso, iso)
        if rest != tail or iso not in HOME: continue
        for n, y in years:
            if n < len(cells) and re.fullmatch(r"-?[\d.]+", cells[n].strip()): out[iso][y] = float(cells[n])
    return out


def change(levels): return {i: {y: v / d[y - 1] - 1 for y, v in d.items() if d.get(y - 1)} for i, d in levels.items()}


def taiwan():
    text = (HERE / "taiwan-accounts.xml").read_text(encoding="utf-8")
    out = collections.defaultdict(dict)
    for name, y, v in re.findall(r"<Item>([^<]*)</Item><TIME_PERIOD>(\d{4})</TIME_PERIOD><FREQ>Y</FREQ><TYPE>原始值</TYPE>\s*<Item_VALUE>([-\d.]+)</Item_VALUE>", text): out[name][int(y)] = float(v)
    return out


def taiwan_prices():
    text = (HERE / "taiwan-prices.xml").read_text(encoding="utf-8")
    found = re.findall(r"<Item>總指數[^<]*</Item><TIME_PERIOD>(\d{4})M(\d\d)</TIME_PERIOD><FREQ>M</FREQ><TYPE>(原始值|年增率\(%\))</TYPE>\s*<Item_VALUE>([-\d.]+)</Item_VALUE>", text)
    levels = collections.defaultdict(list)
    for y, m, kind, v in found:
        if kind == "原始值": levels[int(y)].append(float(v))
    mean = {y: sum(v) / 12 for y, v in levels.items() if len(v) == 12}
    return {int(y): float(v) / 100 for y, m, kind, v in found if m == "12" and kind != "原始值"}, {y: v / mean[y - 1] - 1 for y, v in mean.items() if y - 1 in mean}


def taiwan_unemployment(): return {int(y): float(v) / 100 for y, v in re.findall(r"<年月別_Year_and_month>(\d{4})</年月別_Year_and_month>\s*<總計_Total_百分比>([\d.]+)<", (HERE / "taiwan-unemployment.xml").read_text(encoding="utf-8"))}


def taiwan_purse():
    rows = {int(r["項目別"].removesuffix("年度")) + 1911: r for r in csv.DictReader(open(HERE / "taiwan-purse.csv", encoding="utf-8-sig")) if r["項目別"].endswith("年度")}
    return {k: {y: float(r[f"{name}占GDP比率"]) / 100 for y, r in rows.items() if r[f"{name}占GDP比率"].replace(".", "").isdigit()} for k, name in (("rev", "歲入淨額"), ("exp", "歲出淨額"))}


def taiwan_debt(output):
    rows = [r for r in csv.reader(open(HERE / "taiwan-debt.csv", encoding="utf-8-sig")) if r[1] == "合計"]
    return {y: float(r[6].replace(",", "")) / output[y] for r in rows if (y := int(r[0]) + 1911) in output}


def percent(text): return [(year(w), float(v.replace(",", "")) / 100) for v, w in re.findall(r"((?:(?<![\d%])-)?[\d,.]*\d)\s*%[^()%]{0,40}(?:\(of GDP\)\s*)?\(([^)]*)\)", text)]


def dollars(text): return [(year(w), float(v.replace(",", "")) * SCALE[s or None]) for v, s, w in re.findall(r"\$\s?([\d.,]*\d)\s*(trillion|billion|million)?[^()$]{0,20}\(([^)]*)\)", text)]


HEADS = {"gdp": r"GDP \(official exchange rate\)", "ppp": r"(?:Real GDP|GDP|GDP -) ?(?:- )?per capita(?: \(PPP\))?", "inflation": r"Inflation rate \(consumer prices\)", "unemployment": r"Unemployment rate", "debt": r"Public debt", "budget": r"Budget"}


def old_book(y, code):
    lines, now, out = (HERE / f"factbook-{y}.txt").read_text(errors="ignore").split("\n"), None, []
    for n, line in enumerate(lines):
        if line.startswith("@") or y < 2008 and re.match(r"^[A-Z][A-Za-z,.'()& -]+$", line):
            found = code(re.split(r"[:(]", line.lstrip("@"))[0])
            if found or line.startswith("@"): now = found
        if not now: continue
        head = next((k for k, h in HEADS.items() if re.match(rf"^ *{h}:", line)), None)
        if not head: continue
        body = [line.split(":", 1)[1]]
        for x in lines[n + 1:n + 14]:
            if re.match(r"^ *[A-Z][A-Za-z (),/$-]{3,60}:", x) or head == "budget" and not x.strip(): break
            body.append(x.strip())
        out.append((now, head, re.split(r"country comparison", " ".join(body))[0]))
    return out


def new_book(y, code):
    out = []
    with tarfile.open(HERE / f"factbook-{y}.tgz") as t:
        for m in t:
            if not m.isfile() or not m.name.endswith(".json") or m.size > 2_000_000: continue
            try: j = json.load(t.extractfile(m))
            except ValueError: continue
            if not isinstance(j, dict): continue
            names = (j.get("Government") or {}).get("Country name") or {}
            text = lambda k: names[k].get("text", "") if isinstance(names.get(k), dict) else ""
            iso = code(text("conventional short form").split(";")[0]) or code(text("conventional long form"))
            if not iso: continue
            for name, entry in (j.get("Economy") or {}).items():
                head = next((k for k, h in HEADS.items() if re.fullmatch(h, name)), None)
                if head and isinstance(entry, dict):
                    words = [entry.get("text", "")] + [f"{k}: {v.get('text', '')}" if head == "budget" else v.get("text", "") for k, v in entry.items() if isinstance(v, dict)]
                    out.append((iso, head, re.sub(r"<[^>]+>|\+\+", " ", " ".join(words))))
    return out


def factbook(prices):
    known = NAMES | {c["name_en"].lower(): c["iso3"] for c in world}
    code = lambda n: known.get(re.sub(r"\s+", " ", n).strip().lower())
    out = {k: collections.defaultdict(dict) for k in (*HEADS, "rev", "exp")}
    for y in sorted(EDITIONS | COMMITS):
        for iso, head, text in (old_book if y in EDITIONS else new_book)(y, code):
            if head == "budget":
                sums = {k: re.search(rf"{word}:?\s*\$([\d.,]*\d)\s*(trillion|billion|million)?", text) for k, word in (("rev", "revenues"), ("exp", "expenditures"))}
                when = [w for x in re.findall(r"\(([^)]*)\)", text) if (w := year(x))]
                for k, m in sums.items():
                    if m: out[k][iso][when[-1] if when else y - 1] = float(m[1].replace(",", "")) * SCALE[m[2]]
                continue
            base = re.search(r"data are in (\d{4})(?: US)? dollars", text)
            new = {}
            for w, v in dollars(text) if head in ("gdp", "ppp") else percent(text):
                if not w: continue
                if base and head == "ppp": v *= math.prod(1 + prices[q] for q in range(int(base[1]) + 1, w + 1)) / math.prod(1 + prices[q] for q in range(w + 1, int(base[1]) + 1))
                new.setdefault(w, v)
            out[head][iso] |= new
    return out


def quarterly():
    out = collections.defaultdict(dict)
    for r in sorted(json.loads((HERE / "quarterly-debt.json").read_text())[1], key=lambda r: r["date"]):
        iso = next((k for k, x in wb_code.items() if x == r["countryiso3code"]), r["countryiso3code"])
        if r["value"] and iso in HOME: out[iso][int(r["date"][:4])] = r["value"] / 100
    return out


def usual(d):
    middle = statistics.median(d.values()) if len(d) > 2 else None
    return d if middle is None else {y: v for y, v in d.items() if middle / RULES["odd"] <= v <= middle * RULES["odd"]}


def bank(name, scale=1.0): return {i: {y: v * scale for y, v in d.items()} for i, d in ((next((k for k, x in wb_code.items() if x == j), j), d) for j, d in (output(name) if name in ("NY.GDP.MKTP.CD", "NY.GDP.MKTP.CN") else series(name)).items())}


class Sources:
    def __init__(self):
        own = taiwan()
        two = outlook("PGDP_ANNPCT")["USA"]
        self.mended = mended()
        self.dollar = bank("NY.GDP.DEFL.KD.ZG", 0.01)["USA"] | {y: v for y, v in two.items() if y > max(bank("NY.GDP.DEFL.KD.ZG")["USA"])}
        self.book = factbook(self.dollar)
        tables = {
            "gdp": bank("NY.GDP.MKTP.CD", 1e-6) | {"TWN": own["國內生產毛額GDP(名目值，百萬美元)"]},
            "local": bank("NY.GDP.MKTP.CN", 1e-6) | {"TWN": own["國內生產毛額GDP(名目值，百萬元)"]},
            "ppp": bank("NY.GDP.PCAP.PP.CD"),
            "growth": bank("NY.GDP.MKTP.KD.ZG", 0.01) | {"TWN": {y: v / 100 for y, v in own["經濟成長率(%)"].items()}},
            "people": bank("SP.POP.TOTL"),
        }
        self.__dict__.update(tables)
        book = {k: {i: {y: v / 1e6 if k == "gdp" else v for y, v in d.items()} for i, d in t.items()} for k, t in self.book.items()}
        self.december, self.harmonised = eurostat("eurostat-december.json"), eurostat("eurostat-prices.json")
        self.december["TWN"], self.harmonised["TWN"] = taiwan_prices()
        self.cpi = bank("FP.CPI.TOTL.ZG", 0.01)
        self.read = {
            "gdp_musd": [("bank", self.gdp), ("book", book["gdp"])],
            "gdp_pc_ppp": [("bank", self.ppp), ("book", book["ppp"])],
            "inflation": [("bank", self.cpi), ("book", book["inflation"])],
            "unemployment": [("eurostat", eurostat("eurostat-unemployment.json")), ("oecd", outlook("UNR")), ("taiwan", {"TWN": taiwan_unemployment()}), ("bank", bank("SL.UEM.TOTL.ZS", 0.01)), ("national", bank("SL.UEM.TOTL.NE.ZS", 0.01)), ("book", book["unemployment"])],
        }
        share = lambda k: {i: usual({y: v / 1e6 / self.gdp[i][y] for y, v in d.items() if self.gdp.get(i, {}).get(y)}) for i, d in self.book[k].items()}
        self.tax, self.central, self.social = outlook("TAX_REV", name="oecd-tax.csv"), bank("GC.TAX.TOTL.GD.ZS", 0.01), bank("GC.REV.SOCL.ZS", 0.01)
        euro = lambda item: eurostat("eurostat-purse.json", item=item)
        union = lambda part, tail: {i: {y: v / 100 for y, v in d.items()} for i, d in ameco(part, f"1.0.319.0.{tail}").items()}
        island = taiwan_purse()
        owed = bank("DT.DOD.DPPG.CD", 1e-6)
        self.read |= {
            "debt_gdp": [("eurostat", eurostat("eurostat-debt.json")), ("ameco", union(18, "UDGG")), ("oecd", outlook("GGFLQ")), ("taiwan", {"TWN": taiwan_debt(self.local["TWN"])}), ("quarterly", quarterly()), ("book", book["debt"]), ("bank", bank("GC.DOD.TOTL.GD.ZS", 0.01))],
            "gov_rev_gdp": [("eurostat", euro("TR")), ("ameco", union(16, "URTG")), ("oecd", outlook("YRGTQ")), ("taiwan", {"TWN": island["rev"]}), ("book", share("rev")), ("bank", bank("GC.REV.XGRT.GD.ZS", 0.01))],
            "gov_exp_gdp": [("eurostat", euro("TE")), ("ameco", union(16, "UUTG")), ("oecd", outlook("YPGTQ")), ("taiwan", {"TWN": island["exp"]}), ("book", share("exp")), ("bank", bank("GC.XPN.TOTL.GD.ZS", 0.01))],
        }
        self.abroad = {i: {y: v / self.gdp[i][y] for y, v in d.items() if self.gdp.get(i, {}).get(y)} for i, d in owed.items()}
        for path, x in KEPT["aside"].items():
            field, iso, source = path.split(".")
            if field == "interest": continue
            table = self.growth if field == "growth" else {"oecd": self.tax, "bank": self.central}[source] if field == "tax" else dict(self.read[field])[source]
            table[iso] = {y: v for y, v in table[iso].items() if not x["years"][0] <= y <= x["years"][1]}
        self.other = {i: {y: max(0, v * (1 - self.social.get(i, {}).get(y, 0)) - self.central[i][y]) for y, v in d.items() if y in self.central.get(i, {})} for i, d in bank("GC.REV.XGRT.GD.ZS", 0.01).items()}
        self.ahead = {
            "growth": [("oecd", outlook("GDPV_ANNPCT")), ("ameco", change(ameco(6, "1.1.0.0.OVGD")))],
            "inflation": [("oecd", outlook("CPI_YTYPCT")), ("oecd", outlook("CPIH_YTYPCT")), ("ameco", change(ameco(2, "3.0.0.0.ZCPIH"))), ("ameco", change(ameco(2, "3.0.0.0.ZCPIN")))],
            "unemployment": [("oecd", outlook("UNR")), ("ameco", {i: {y: v / 100 for y, v in d.items()} for i, d in ameco(1, "1.0.0.0.ZUTN").items()})],
        }


WORDS = {
    ("bank", "gdp_musd"): "World Bank, NY.GDP.MKTP.CD", ("bank", "gdp_pc_ppp"): "World Bank, NY.GDP.PCAP.PP.CD", ("bank", "inflation"): "World Bank, FP.CPI.TOTL.ZG", ("bank", "unemployment"): "World Bank, SL.UEM.TOTL.ZS", ("bank", "growth"): "World Bank, NY.GDP.MKTP.KD.ZG",
    ("eurostat", "debt_gdp"): "Eurostat, gov_10dd_edpt1", ("eurostat", "gov_rev_gdp"): "Eurostat, gov_10a_main, TR", ("eurostat", "gov_exp_gdp"): "Eurostat, gov_10a_main, TE",
    ("ameco", "debt_gdp"): "AMECO, UDGG", ("ameco", "gov_rev_gdp"): "AMECO, URTG", ("ameco", "gov_exp_gdp"): "AMECO, UUTG",
    ("oecd", "debt_gdp"): "OECD Economic Outlook, GGFLQ", ("oecd", "gov_rev_gdp"): "OECD Economic Outlook, YRGTQ", ("oecd", "gov_exp_gdp"): "OECD Economic Outlook, YPGTQ",
    ("quarterly", "debt_gdp"): "World Bank, Quarterly Public Sector Debt, DP.DOD.DECT.CR.GG.Z1, general government",
    ("bank", "debt_gdp"): "World Bank, GC.DOD.TOTL.GD.ZS, central government", ("bank", "gov_rev_gdp"): "World Bank, GC.REV.XGRT.GD.ZS, central government", ("bank", "gov_exp_gdp"): "World Bank, GC.XPN.TOTL.GD.ZS, central government",
    ("national", "unemployment"): "World Bank, SL.UEM.TOTL.NE.ZS", ("eurostat", "unemployment"): "Eurostat, une_rt_a", ("oecd", "unemployment"): "OECD Economic Outlook, UNR",
}


def named(source, field, iso=None):
    if source == "taiwan" and field in PURSE: return "Ministry of Finance of Taiwan"
    if source == "taiwan" or source == "bank" and iso == "TWN" and field in ("gdp_musd", "growth"): return "Directorate-General of Budget, Accounting and Statistics of Taiwan"
    return "Factbook" if source == "book" else WORDS[source, field]


Row = collections.namedtuple("Row", "value kind words")


def spread(field): return geo if field == "gdp_musd" else (lambda a, b: a / 4 + 3 * b / 4) if field == "inflation" else (lambda a, b: (a + b) / 2)


def reading(src, start, field, iso, reach):
    if field == "growth":
        d = src.growth.get(iso, {})
        got = [d[y] for y in range(start - RULES["years"], start) if y in d]
        return Row(sum(got) / len(got), "read" if len(got) == RULES["years"] else "estimate", f"{named('bank', field, iso)}, mean of {len(got)} of the {RULES['years']} years before the start") if got else None
    if field == "inflation" and start - 1 in src.december.get(iso, {}) and start in src.harmonised.get(iso, {}):
        return Row((src.december[iso][start - 1] + src.harmonised[iso][start]) / 2, "read", ("Directorate-General of Budget, Accounting and Statistics of Taiwan, consumer prices" if iso == "TWN" else "Eurostat, prc_hicp_manr and prc_hicp_aind") + f", the middle of December {start - 1} and the mean of {start}")
    for far in reach:
        for source, table in src.read[field]:
            d = table.get(iso, {})
            v, moved = pair(d, start, spread(field), far)
            if v is None: continue
            years = f"{start - 1} and {start}" if not moved else ", ".join(map(str, sorted({min(d, key=lambda q: (abs(q - y), q)) for y in (start - 1, start)})))
            again = [q for q in (start - 1, start) if (iso, q) in src.mended] if source == "bank" and field == "gdp_musd" else []
            if again: return Row(v, "estimate", f"{named(source, field, iso)}, {years}, the year {again[0]} counted again from its neighbours by growth and consumer prices")
            return Row(v, "read" if not moved else "estimate", f"{named(source, field, iso)}, {years}")
    return None


def by_hand(start, field, iso):
    v = KEPT["hand"].get(str(start), {}).get(field, {}).get(iso)
    return None if v is None else Row(v, "estimate", "written by hand, no reading")


def beside(table, start, iso, part):
    v = pair(table.get(part, {}), start, geo, 5)[0]
    if v is not None: return v
    both = sorted(set(table.get(part, {})) & set(table.get(iso, {})))
    own = pair(table.get(iso, {}), start, geo, 5)[0]
    return own * table[part][both[0]] / table[iso][both[0]] if both and own else 0


def owed(src, start, iso):
    y = start - 1
    for near in (0, RULES["near"]["debt_gdp"]):
        for source, table in src.read["debt_gdp"]:
            v, moved = at(table.get(iso, {}), y, near)
            if v is None: continue
            when = str(y) if not moved else ", ".join(sorted({str(min(table[iso], key=lambda q: (abs(q - y), q)))}))
            return Row(v, "read" if not moved else "estimate", f"{named(source, 'debt_gdp', iso)}, {when}")
    found = [(abs(k - y), n, named(source, "debt_gdp", iso), k, v) for n, (source, table) in enumerate(src.read["debt_gdp"]) for k, v in table.get(iso, {}).items() if -RULES["back"] <= k - y <= RULES["far"]["debt_gdp"]]
    if found: return Row(min(found)[4], "estimate", f"{min(found)[2]}, {min(found)[3]}, as it stood")
    v, moved = at(src.abroad.get(iso, {}), y, RULES["near"]["debt_gdp"])
    if v is not None: return Row(v, "estimate", "World Bank, DT.DOD.DPPG.CD over output, public debt abroad only")
    return by_hand(start, "debt_gdp", iso)


def given(start, field, iso):
    x = KEPT["given"].get(str(start), {}).get(iso, {}).get(field)
    if x is None: return None
    path = f"given.{start}.{iso}"
    kind, words = next((k, w) for k, d in KEPT["sources"].items() for p, w in d.items() if path in p.split(", ") or f"{path}.{field}" in p.split(", "))
    return Row(x, kind, "as under given")


def budget(src, start, iso):
    tables = {s: (t.get(iso, {}), dict(src.read["gov_exp_gdp"])[s].get(iso, {})) for s, t in src.read["gov_rev_gdp"]}
    near, far = RULES["near"]["gov_rev_gdp"], RULES["far"]["gov_rev_gdp"]
    for source, reach in [(s, r) for r in (0, near) for s in ("eurostat", "ameco", "oecd", "taiwan")] + [("book", 0), ("bank", 0), ("book", near), ("bank", near), ("hand", 0), ("book", far), ("bank", far), ("book", RULES["back"]), ("bank", RULES["back"])]:
        if source == "hand":
            both = [by_hand(start, f, iso) for f in PURSE[1:]]
            if all(both): return both
            continue
        a, b = tables[source]
        years = set(a) & set(b)
        (rev, moved), (exp, _) = (pair({y: t[y] for y in years}, start, gap=reach) for t in (a, b))
        if rev is None: continue
        when = f"{start - 1} and {start}" if not moved else ", ".join(map(str, sorted({min(years, key=lambda q: (abs(q - y), q)) for y in (start - 1, start)})))
        rows = [Row(v, "estimate" if moved else "read", f"{named(source, f, iso)}, {when}") for f, v in zip(PURSE[1:], (rev, exp))]
        if source not in ("book", "bank"): return rows
        tax, other = (pair(t.get(iso, {}), start, gap=max(near, reach))[0] for t in (src.tax, src.other))
        more = max(0, (tax or 0) + (other or 0) - rev)
        if more < RULES["narrow"]: return rows
        return [Row(r.value + more, "estimate", r.words + ", widened to all government by the tax the OECD counts for it") for r in rows]
    return None, None


def purse(src, start, rows):
    for iso in ISOS:
        if iso in absent(start): continue
        found = dict(zip(PURSE, (owed(src, start, iso), *budget(src, start, iso))))
        for f in PURSE:
            r = given(start, f, iso) or found[f]
            if r: rows[f][iso] = r


def taxed(src, start, rows, here):
    lo, hi = RULES["limits"]["tax_gdp"]
    for iso in here:
        d = src.central.get(iso, {})
        v = d[max(d)] if start == 2027 and d and max(d) >= 2012 else pair(d, start)[0] if start != 2027 else None
        rev, own = rows["gov_rev_gdp"][iso].value, by_hand(start, "tax_gdp", iso)
        most = RULES["limits"]["gov_rev_gdp"][1]
        rows["tax_gdp"][iso] = own or Row(min(hi, max(lo, max(v or 0, RULES["part"] * rev) if rev < most else v or 0.1)), "estimate", "World Bank, GC.TAX.TOTL.GD.ZS, central government, or the part of revenue under rules, whichever is more")


def past(src, start):
    rows = {f: {} for f in FIELDS}
    for iso in ISOS:
        if iso in absent(start): continue
        for f in (f for f in FIELDS if f not in (*PURSE, "tax_gdp")):
            r = reading(src, start, f, iso, (0, RULES["near"].get(f, 0))) or by_hand(start, f, iso) or reading(src, start, f, iso, (RULES["far"].get(f, 0),))
            if r: rows[f][iso] = r
        if iso not in rows["gdp_pc_ppp"] and iso in src.gdp and iso in src.people:
            v = pair({y: 1e6 * v / src.people[iso][y] for y, v in src.gdp[iso].items() if y in src.people[iso]}, start)[0]
            if v: rows["gdp_pc_ppp"][iso] = Row(v, "estimate", "World Bank, output per head at market rates")
        more = parts(start, iso)
        r = rows["gdp_musd"].get(iso)
        extra = sum(beside(src.gdp, start, iso, x) for x in more)
        if r and extra: rows["gdp_musd"][iso] = r._replace(value=r.value + extra, words=r.words + ", with " + ", ".join(more))
        if len(more) > len(FOLD.get(iso, [])):
            heads = {x: pair(src.people[x], start, geo, 5)[0] for x in [iso, *more]}
            wealth = {x: beside(src.ppp, start, iso, x) for x in more} | {iso: rows["gdp_pc_ppp"][iso].value}
            rows["gdp_pc_ppp"][iso] = Row(sum(heads[x] * wealth[x] for x in heads) / sum(heads.values()), "estimate", rows["gdp_pc_ppp"][iso].words + ", with " + ", ".join(more) + " by heads")
    purse(src, start, rows)
    return rows


def forecast(src, iso, what, y):
    for source, table in src.ahead[what]:
        if y in table.get(iso, {}): return table[iso][y], source
    if what == "growth":
        d = src.growth.get(iso, {})
        got = [d[q] for q in sorted(d)[-RULES["years"]:] if q > y - 4 - RULES["years"]]
        lo, hi = RULES["limits"]["growth"]
        return (min(hi, max(lo, statistics.median(got))), "own") if got else (None, None)
    if what == "inflation":
        tables = [d for x in (src.cpi, src.read["inflation"][1][1]) if (d := x.get(iso))]
        found = lambda first: next(((d[max(d)], "own") for d in tables if max(d) >= first), None)
        v = by_hand(2027, "inflation", iso)
        return found(RULES["fresh"]) or (v and (v.value, "hand")) or found(RULES["oldest"]) or (None, None)
    return None, None


OF = {"oecd": "OECD Economic Outlook", "ameco": "AMECO", "own": "the state's own recent years", "hand": "a figure written by hand"}


def carried(src, iso, table, field, oldest=RULES["oldest"]):
    d = {y: v for y, v in table.get(iso, {}).items() if y <= 2026}
    if not d or max(d) < oldest: return None
    last, used = max(d), set()
    people = src.people.get(iso, {})
    grows = (people[max(people)] / people[max(people) - 1] - 1) if field == "gdp_pc_ppp" and len(people) > 1 and max(people) - 1 in people else 0
    steps = []
    for y in range(last + 1, 2028):
        g, a = forecast(src, iso, "growth", y)
        if g is None: return None
        p, b = forecast(src, iso, "inflation", y) if field == "local" else (src.dollar[y], None)
        if p is None: return None
        used |= {a, b} - {None}
        steps.append((1 + g) * (1 + p) / (1 + grows))
    return d[last] * math.prod(steps[:-1]) * math.sqrt(steps[-1]), last, " and ".join(OF[x] for x in sorted(used))


def ahead(src):
    rows, rates, per_usd = {f: {} for f in FIELDS}, {}, per_dollar(RULES["day"])
    for iso in ISOS:
        money = HOME[iso]["currency"]["code"]
        for field, tables in (("gdp_musd", src.read["gdp_musd"]), ("gdp_pc_ppp", src.read["gdp_pc_ppp"])):
            got = max((r for s, t in tables if (r := carried(src, iso, t, field)) and (r := (*r, s))), key=lambda r: r[1], default=None)
            if got: rows[field][iso] = Row(got[0], "estimate", f"{named(got[3], field, iso)}, {got[1]}, carried to the end of 2026 by growth ({got[2]}) and prices in the United States")
            elif by_hand(2027, field, iso): rows[field][iso] = by_hand(2027, field, iso)
            elif got := max((r for s, t in tables if (r := carried(src, iso, t, field, 0)) and (r := (*r, s))), key=lambda r: r[1], default=None): rows[field][iso] = Row(got[0], "estimate", f"{named(got[3], field, iso)}, {got[1]}, carried to the end of 2026 by growth ({got[2]}) and prices in the United States")
        local, r = carried(src, iso, src.local, "local"), rows["gdp_musd"].get(iso)
        if local and r and "by hand" not in r.words and money != "USD":
            rate = local[0] / r.value
            if money not in per_usd and money not in HARD and money not in LOOSE and (money not in FX or 0.7 < rate / FX[money] < 1.4): rates[iso] = float(f"{rate:.6g}")
            if money in per_usd and 0.6 < rate / per_usd[money] < 1.6:
                rows["gdp_musd"][iso] = Row(local[0] / per_usd[money], "estimate", f"{'national accounts of Taiwan' if iso == 'TWN' else 'World Bank, NY.GDP.MKTP.CN'}, {local[1]}, carried to the end of 2026 by growth and prices ({local[2]}) and changed at the rate of the European Central Bank of {RULES['day']}")
        if iso in rows["gdp_musd"]:
            r = rows["gdp_musd"][iso]
            k = r.value / src.gdp[iso][max(src.gdp[iso])] if src.gdp.get(iso) else 1
            extra = sum(k * src.gdp[x][max(src.gdp[x])] for x in FOLD.get(iso, []) if src.gdp.get(x))
            if extra: rows["gdp_musd"][iso] = r._replace(value=r.value + extra, words=r.words + ", with " + ", ".join(FOLD[iso]))
        g, a = forecast(src, iso, "growth", 2027)
        if a in ("oecd", "ameco"): rows["growth"][iso] = Row(g, "read", f"{OF[a]}, forecast for 2027")
        elif g is not None and max(src.growth[iso]) >= RULES["oldest"]: rows["growth"][iso] = Row(g, "estimate", f"{named('bank', 'growth', iso)}, median of the last {RULES['years']} years")
        elif by_hand(2027, "growth", iso): rows["growth"][iso] = by_hand(2027, "growth", iso)
        (p, a), (q, b) = forecast(src, iso, "inflation", 2026), forecast(src, iso, "inflation", 2027)
        if q is not None: rows["inflation"][iso] = Row(p / 4 + 3 * q / 4, "read" if {a, b} <= {"oecd", "ameco"} else "estimate", f"{OF[b]}, forecast for 2026 and 2027" if b in ("oecd", "ameco") else "written by hand, no reading" if b == "hand" else "the last reading, carried")
        (p, a), (q, b) = forecast(src, iso, "unemployment", 2026), forecast(src, iso, "unemployment", 2027)
        if known := given(2027, "unemployment", iso): rows["unemployment"][iso] = known
        elif p is not None and q is not None: rows["unemployment"][iso] = Row((p + q) / 2, "read", f"{OF[b]}, forecast for 2026 and 2027")
        else:
            last = max(((max(t[iso]), -n, s, t[iso][max(t[iso])]) for n, (s, t) in enumerate(src.read["unemployment"]) if t.get(iso) and max(t[iso]) >= RULES["oldest"]), default=None)
            if last: rows["unemployment"][iso] = Row(last[3], "estimate", f"{named(last[2], 'unemployment', iso)}, {last[0]}, carried")
            elif by_hand(2027, "unemployment", iso): rows["unemployment"][iso] = by_hand(2027, "unemployment", iso)
    purse(src, 2027, rows)
    return rows, rates


def fill(rows, here):
    income = {i: r.value for i, r in rows["gdp_pc_ppp"].items()}
    lack = [i for i in here if i not in income or i not in rows["gdp_musd"]]
    assert not lack, lack
    for f in (f for f in FIELDS if f != "tax_gdp"):
        found = dict(rows[f])
        for i in here:
            if i in found: continue
            off = lambda j: (abs(math.log(income[i] / income[j])) + (HOME[i]["continent"] != HOME[j]["continent"]), j)
            near = sorted((j for j in found if j != i), key=off)[:RULES["peers"]]
            rows[f][i] = Row(statistics.median(found[j].value for j in near), "estimate", "median of " + ", ".join(near))


def bounded(f, v):
    lo, hi = RULES["limits"].get(f, (-math.inf, math.inf))
    return round(min(hi, max(lo, v)), FIELDS[f])


def street(start):
    official, out = series("PA.NUS.FCRF"), {}
    for iso, rate in paid(start).items():
        iso = next((k for k, x in wb_code.items() if x == iso), iso)
        if iso not in HOME or iso in absent(start) or HOME[iso]["currency"]["code"] in ("USD", "EUR"): continue
        coin = KEPT["coins"].get(iso, {})
        printed = pair(official.get(wb_code.get(iso, iso), {}), start, geo, 0)[0]
        if not printed: continue
        true, printed = rate * coin.get("own", 1), printed / (coin["printed"] if start <= coin.get("until", 0) else 1)
        if true / printed > RULES["official"]: out[iso] = float(f"{true:.6g}")
    return out


def lines(kept):
    dump = lambda v: json.dumps(v, ensure_ascii=False)
    nest = lambda d, depth, pad: dump(d) if depth == 0 else "{\n" + ",\n".join(f"{pad} {dump(k)}: {nest(v, depth - 1, pad + ' ')}" for k, v in d.items()) + "\n" + pad + "}"
    return "{\n" + ",\n".join(f" {dump(k)}: {nest(v, dict(rules=0, aside=1, hand=2, starts=2, sources=2).get(k, 1), ' ')}" for k, v in kept.items()) + "\n}\n"


def ship(starts, kinds, rates):
    base = {}
    for s in ("2027", *(str(y) for y in STARTS[:-1])):
        path = WORLD if s == "2027" else ROOT / f"data/scenarios/{s}/countries.json"
        text = path.read_text().split("\n")
        for n, line in enumerate(text):
            body, tail = line.removesuffix(","), "," * line.endswith(",")
            if body[:1] not in ("{", '"') or len(body) < 2: continue
            whole = body[0] == "{"
            row = json.loads(body if whole else "{" + body + "}")
            iso, state = (row["iso3"], row) if whole else next(iter(row.items()))
            marks = state["estimated"] if state and "estimated" in state else base.get(iso, [None])[0]
            if state is None: continue
            for f, t in starts[s].items():
                state["ind"][f] = t[iso]
                marks = [m for m in marks if m != f] + [f] * (kinds[s][f][iso] == "estimate")
            if s == "2027" and iso in rates: state["currency"]["per_usd"] = rates[iso]
            if iso in KEPT["paid"].get(s, {}):
                state["currency"] = dict(state.get("currency") or HOME[iso]["currency"], per_usd=KEPT["paid"][s][iso])
                marks = [m for m in marks if m != "currency.per_usd"]
            if whole: base[iso] = (sorted(marks), sorted(state["estimated"])); state["estimated"] = sorted(marks)
            elif sorted(marks) != base[iso][0] or "estimated" in state: place(state, sorted(marks), base[iso][0])
            out = json.dumps(row, ensure_ascii=False)
            text[n] = (out if whole else out[1:-1]) + tail
        path.write_text("\n".join(text))


def place(state, marks, base):
    if marks == base: state.pop("estimated", None)
    elif "estimated" in state: state["estimated"] = marks
    else:
        late = {k: state.pop(k) for k in ("guessed", "specialties", "name_pl", "name_en") if k in state}
        state["estimated"] = marks
        state.update(late)


def main():
    fetch()
    src = Sources()
    rows = {str(y): past(src, y) for y in STARTS[:-1]}
    rows["2027"], rates = ahead(src)
    for s, t in rows.items():
        here = [i for i in ISOS if i not in absent(int(s))]
        fill(t, here)
        taxed(src, int(s), t, here)
    KEPT["starts"] = {s: {f: {i: bounded(f, t[f][i].value) for i in ISOS if i in t[f]} for f in FIELDS} for s, t in rows.items()}
    KEPT["rates"] = rates
    KEPT["paid"] = {str(y): street(y) for y in STARTS[:-1]}
    for d in KEPT["sources"].values():
        for p in [p for p in d if p.startswith(("starts.", "rates"))]: del d[p]
    KEPT["sources"]["estimate"]["rates"] = "local money over dollars, both carried to the end of 2026, World Bank, NY.GDP.MKTP.CN and NY.GDP.MKTP.CD; for currencies the European Central Bank prints no rate of and no peg settles, unless it is far from the rate written by hand"
    for s, t in rows.items():
        for f in FIELDS:
            groups = collections.defaultdict(list)
            for i in [i for i in ISOS if i in t[f]]: groups[t[f][i].kind, t[f][i].words].append(i)
            main_group = max(groups, key=lambda k: len(groups[k]))
            for (kind, words), found in groups.items():
                key = f"starts.{s}.{f}" if (kind, words) == main_group else ", ".join(f"starts.{s}.{f}.{i}" for i in found)
                KEPT["sources"][kind][key] = words
    FILE.write_text(lines(KEPT))
    if "--ship" in sys.argv: ship(KEPT["starts"], {s: {f: {i: r.kind for i, r in t[f].items()} for f in FIELDS} for s, t in rows.items()}, rates)
    for s, t in rows.items(): print(s, {f: dict(collections.Counter(r.kind for r in t[f].values())) for f in FIELDS})


if __name__ == "__main__": main()

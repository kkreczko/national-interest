import csv, json, math, pathlib, re, statistics, sys, urllib.request, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
MAIN = ROOT if (ROOT / "data/raw").exists() else ROOT.parent.parent
RAW, BOOK = MAIN / "data/raw/homes", ROOT / "data/economy/housing.json"
EURO = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/"
JOBS = {
    "tenure.json": EURO + "ilc_lvho02?format=JSON&lang=en&sinceTimePeriod=2019",
    "size.json": EURO + "ilc_lvph01?format=JSON&lang=en",
    "parents.json": EURO + "ilc_lvps08?format=JSON&lang=en&age=Y18-34&sex=T",
    "crowd.json": EURO + "ilc_lvho05a?format=JSON&lang=en&age=TOTAL&sex=T",
    "cens.json": EURO + "cens_21dwob_r3?format=JSON&lang=en&geoLevel=country",
    "move.json": EURO + "ilc_hcmp05?format=JSON&lang=en",
    "bs.json": EURO + "nama_10_nfa_bs?format=JSON&lang=en&asset10=N111N&unit=CP_MNAC",
    "land.json": EURO + "nama_10_nfa_bs?format=JSON&lang=en&asset10=N211N&unit=CP_MNAC",
    "gdp.json": EURO + "nama_10_gdp?format=JSON&lang=en&na_item=B1GQ&unit=CP_MNAC",
    "share.json": EURO + "ilc_mded01?format=JSON&lang=en",
    "permits.json": EURO + "sts_cobp_a?format=JSON&lang=en&indic_bt=BPRM_DW",
    "hhn.json": EURO + "lfst_hhnhtych?format=JSON&lang=en",
    "oecdhp.csv": "https://sdmx.oecd.org/public/rest/data/OECD.ECO.MPD,DSD_AN_HOUSE_PRICES@DF_HOUSE_PRICES,1.0/all?startPeriod=1970&format=csvfile",
    "fred_PERMIT.csv": "https://fred.stlouisfed.org/graph/fredgraph.csv?id=PERMIT",
    "un_hh.xlsx": "https://population.un.org/household/assets/UNDESA_PD_2026_hh-size-composition.xlsx",
}
LAND = 8
STARTS = [2000, 2008, 2014, 2022, 2027]
CODE = {"EL": "GRC", "UK": "GBR", "XK": "KOS"}


def fetch():
    RAW.mkdir(parents=True, exist_ok=True)
    for name, url in JOBS.items():
        if (RAW / name).exists(): continue
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "game-data-build"}), timeout=180) as r: (RAW / name).write_bytes(r.read())


def euro(name, codes, **want):
    v = json.loads((RAW / name).read_text())
    ids, size = v["id"], v["size"]
    index = [v["dimension"][i]["category"]["index"] for i in ids]
    step = [1] * len(size)
    for i in range(len(size) - 2, -1, -1): step[i] = step[i + 1] * size[i + 1]
    base = sum(index[n][want[i]] * step[n] for n, i in enumerate(ids) if i in want)
    g, t = ids.index("geo"), ids.index("time")
    out = {}
    for place, a in index[g].items():
        for year, b in index[t].items():
            x = v["value"].get(str(base + a * step[g] + b * step[t]))
            if x is not None and place in codes: out.setdefault(codes[place], {})[int(year)] = x
    return out


def sheet(name, wanted):
    z = zipfile.ZipFile(RAW / name)
    text = ["".join(re.findall(r"<t[^>]*>([^<]*)</t>", m[1])) for m in re.finditer(r"<si>(.*?)</si>", z.read("xl/sharedStrings.xml").decode(), re.S)]
    names = re.findall(r'<sheet [^>]*name="([^"]+)"', z.read("xl/workbook.xml").decode())
    page = z.read(f"xl/worksheets/sheet{names.index(wanted) + 1}.xml").decode()
    for r in re.finditer(r"<row [^>]*>(.*?)</row>", page, re.S):
        row = {}
        for c in re.finditer(r'<c r="([A-Z]+)\d+"([^>]*?)(?:/>|>(.*?)</c>)', r[1], re.S):
            v = c[3] and re.search(r"<v>([^<]*)</v>", c[3])
            if v: row[c[1]] = text[int(v[1])] if 't="s"' in c[2] else v[1]
        yield row


def near(d, y): return d[min(d, key=lambda t: (abs(t - y), -t))]
def last(d): return d[max(d)]


def solve(rows, goal):
    n = len(rows[0])
    m = [[sum(a[i] * a[j] for a in rows) for j in range(n)] + [float(i == j) for j in range(n)] + [sum(a[i] * y for a, y in zip(rows, goal))] for i in range(n)]
    for i in range(n):
        m[i] = [v / m[i][i] for v in m[i]]
        for r in range(n):
            if r != i: m[r] = [u - m[r][i] * v for u, v in zip(m[r], m[i])]
    fit = [m[i][-1] for i in range(n)]
    rest = sum((y - sum(p * q for p, q in zip(fit, a))) ** 2 for a, y in zip(rows, goal)) / max(len(goal) - n, 1)
    return fit, [math.sqrt(rest * m[i][n + i]) for i in range(n)]


def builders(two):
    built, price = euro("permits.json", two, cpa2_1="CPA_F41001_X_410014", unit="THS"), {}
    for r in csv.DictReader((RAW / "oecdhp.csv").open()):
        if r["FREQ"] == "A" and r["MEASURE"] == "RHP": price.setdefault(r["REF_AREA"], {})[int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    months = {}
    for r in list(csv.reader((RAW / "fred_PERMIT.csv").open()))[1:]: months.setdefault(int(r[0][:4]), []).append(float(r[1]))
    built["USA"] = {y: statistics.mean(v) for y, v in months.items()}
    own = {}
    for i, d in built.items():
        if i not in price: continue
        known = sorted(price[i])
        land, over = math.log(price[i][known[0]]), {}
        for y in known:
            over[y] = math.log(price[i][y]) - land
            land += over[y] / LAND
        years = [y for y in d if d[y] > 0 and y in over and 1995 <= y <= 2024 and y > known[0] + 4]
        if len(years) < 15: continue
        fit, doubt = solve([[1.0, over[y]] for y in years], [math.log(d[y]) for y in years])
        own[i] = (fit[1], doubt[1])
    usual = statistics.median(a for a, _ in own.values())
    apart = max(statistics.pvariance([a for a, _ in own.values()]) - statistics.mean(b * b for _, b in own.values()), 1e-3)
    return {i: round((a / b ** 2 + usual / apart) / (1 / b ** 2 + 1 / apart), 2) for i, (a, b) in own.items()}


def fitted(two):
    share, let = euro("share.json", two, rskpovth="TOTAL", hhcomp="TOTAL"), euro("tenure.json", two, rskpovth="TOTAL", hhcomp="TOTAL", tenure="RENT_MKT")
    both = [i for i in share if i in let]
    rent = solve([[1.0, last(let[i]) / 100] for i in both], [last(share[i]) / 100 for i in both])[0]
    homes, built, stock = euro("hhn.json", two, agechild="TOTAL", n_child="TOTAL", phhcomp="TOTAL"), euro("permits.json", two, cpa2_1="CPA_F41001_X_410014", unit="THS"), euro("cens.json", two, housing="DW", building="TOTAL")
    rows, goal = [], []
    for i in built:
        if i not in homes or i not in stock: continue
        years = [y for y in homes[i] if 2009 <= y <= 2024]
        a, b = min(years), max(years)
        part = [built[i][y] for y in built[i] if a <= y <= b]
        if len(part) < 8: continue
        rows.append([1.0, math.log(homes[i][b] / homes[i][a]) / (b - a)])
        goal.append(statistics.mean(part) * 1000 / last(stock[i]))
    return {"upkeep": round(rent[0], 3), "rent": round(rent[1], 3), "wear": round(solve(rows, goal)[0][0], 4)}


def gather():
    world = json.loads((ROOT / "data/world/countries.json").read_text())
    known = {c["iso3"] for c in world}
    two = {c["iso2"]: c["iso3"] for c in world if c.get("iso2")} | CODE
    size, place = {}, {}
    for r in sheet("un_hh.xlsx", "HH size and composition 2026"):
        iso, year, v = r.get("C", ""), r.get("I", ""), r.get("K", "")
        if len(iso) == 3 and iso.isupper(): place[iso] = r["F"]
        if iso in known and year.isdigit() and re.fullmatch(r"\d+(\.\d+)?", v): size.setdefault(iso, {})[int(year)] = float(v)
    here = euro("size.json", two)
    for iso, d in here.items(): size[iso] = size.get(iso, {}) | d
    far = {p: statistics.median(last(size[i]) for i in size if place.get(i) == p) for p in set(place.values()) if any(place.get(i) == p for i in size)}
    plain = statistics.median(last(d) for d in size.values())
    out = {"size": {i: [round(near(d, y), 2) for y in STARTS] for i, d in size.items()}}
    lost = {i: round(far.get(place.get(i), plain), 2) for i in known if i not in size}
    out["size"] |= {i: [v] * len(STARTS) for i, v in lost.items()}
    share = lambda f, **k: {i: round(last(d) / 100, 3) for i, d in euro(f, two, **k).items()}
    out["owners"] = share("tenure.json", rskpovth="TOTAL", hhcomp="TOTAL", tenure="OWN")
    out["social"] = share("tenure.json", rskpovth="TOTAL", hhcomp="TOTAL", tenure="RENT_FR")
    out["parents"] = share("parents.json")
    out["crowded"] = share("crowd.json", rskpovth="TOTAL")
    all_homes, lived = euro("cens.json", two, housing="DW", building="TOTAL"), euro("cens.json", two, housing="DW_OC", building="TOTAL")
    out["empty"] = {i: round(1 - last(lived[i]) / last(all_homes[i]), 3) for i in all_homes if i in lived}
    homes, land, gdp = euro("bs.json", two, sector="S1"), euro("land.json", two, sector="S14_S15"), euro("gdp.json", two)
    least = json.loads(BOOK.read_text()).get("rules", {}).get("least", 0.6)
    out["worth"] = {}
    for i in homes:
        years = [y for y in homes[i] if y in land.get(i, {}) and y in gdp.get(i, {})]
        if years and homes[i][max(years)] / gdp[i][max(years)] >= least: y = max(years); out["worth"][i] = round((homes[i][y] + land[i][y]) / gdp[i][y], 2)
    moved = euro("move.json", two, deg_urb="TOTAL", tenure="RENT_MKT")
    out["moved"] = {i: round(last(d) / 100, 3) for i, d in moved.items()}
    out["elastic"] = builders(two)
    return {k: {i: v for i, v in sorted(d.items()) if i in known} for k, d in out.items()}, sorted(lost), fitted(two)


if __name__ == "__main__":
    fetch()
    got, lost, fit = gather()
    old = json.loads(BOOK.read_text())
    hand = old.get("hand") or {"owners": {i: v for i, v in old["owners"].items() if i not in got["owners"]}, "fixed": old["fixed"]}
    first = {k: round(statistics.median(d.values()), 3) for k, d in got.items() if k not in ("size", "owners")} | {"fixed": 0.35, "owners": 0.7}
    book = {
        "starts": STARTS, "rules": {"least": 0.6}, "default": first, "hand": hand, "fit": fit, **got,
        "sources": {
            "read": {
                "size": "UN DESA, Database on Household Size and Composition 2026 (CC BY 3.0 IGO) and Eurostat ilc_lvph01: members of a household at the reading nearest to each start",
                "owners": "Eurostat ilc_lvho02, share of people living in a home they own, last year", "social": "Eurostat ilc_lvho02, tenants at a reduced rent or free, last year",
                "parents": "Eurostat ilc_lvps08, people of 18 to 34 living with their parents, last year", "crowded": "Eurostat ilc_lvho05a, overcrowding rate, last year",
                "empty": "Eurostat cens_21dwob_r3, dwellings not lived in at the census of 2021, holiday homes included", "moved": "Eurostat ilc_hcmp05, tenants at market rent who moved within five years, 2012",
                "worth": "Eurostat nama_10_nfa_bs and nama_10_gdp: net stock of dwellings of the whole economy and land of households over output, last year; a state whose dwellings are booked under rules.least of its output keeps the default"},
            "physical": {"starts": "the years a game can begin in"},
            "fitted": {
                "elastic": "rise of dwellings permitted for one percent of real house price above its own mean of eight years, 1995-2024, by state (Eurostat sts_cobp_a, FRED PERMIT of the US Census Bureau, OECD analytical house prices), each drawn to the median of all by its own doubt",
                "fit.upkeep,fit.rent": "cost of housing in the income of households against the share of tenants at market rent over 35 states (Eurostat ilc_mded01, ilc_lvho02): what an owner pays too, and what a tenant pays on top",
                "fit.wear": "dwellings permitted a year against the stock where the number of households stands still, over 27 states 2009-2024 (Eurostat sts_cobp_a, lfst_hhnhtych, cens_21dwob_r3)",
                "default": "medians of the states in the tables below, for states the tables do not have"},
            "estimate": {
                "rules.least": "under this the dwellings are booked at an old cost, not at a price (Poland 0.32, Romania 0.42)", "default.fixed": "", "default.owners": "",
                "hand": "written by hand from public figures of 2022-2024 without a table named", **{f"size.{i}": "the median of its part of the world" for i in lost}}},
    }
    BOOK.write_text(re.sub(r"\[\n\s+([^\]]*?)\n\s+\]", lambda m: "[" + re.sub(r"\s*\n\s*", " ", m[1]) + "]", json.dumps(book, indent=1, ensure_ascii=False)) + "\n")
    print({k: len(v) for k, v in got.items()}, first, "no size:", lost)

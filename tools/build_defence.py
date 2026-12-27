import csv, json, math, pathlib, re, statistics, tarfile, urllib.request, zipfile
from xml.etree import ElementTree

from country_common import mark_guessed

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW, WORLD = ROOT / "data/raw/defence", ROOT / "data/world/countries.json"
GIT = "https://codeload.github.com/factbook/factbook.json/tar.gz/"
BOOKS = {2000: 3672, 2001: 27638, 2002: 6344, 2003: 27558, 2008: 29233, 2009: 35829, 2010: 35830}
COMMITS = {2015: "063979f7f7b74cb8253572a3665ee6408334084d", 2017: "1c4de10e5c419b7cbcf159b643d857a66f570ce7", 2020: "24b4d8dbbd4072d90af2d10e15587f85d6165285", 2026: "144d6977b2b01ac1cbd220de754c0a005616760b"}
UK = "https://assets.publishing.service.gov.uk/media/6b1809d48f1d95dc3c104198/Data_tables_relating_to_finance_and_economics_annual_statistical_bulletin_international_defence_2025.ods"
STARTS = {2000: (1999, 2000), 2008: (2007, 2008), 2014: (2013, 2014), 2022: (2021, 2022), 2027: (2026, 2026)}
BOOK = ROOT / "data/world/defence.json"
RULES = json.loads(BOOK.read_text())["rules"]
FAR, ODD, NEAR = RULES["far"], RULES["odd"], RULES["near"]
OECD = "https://sdmx.oecd.org/public/rest/data/OECD.SDD.NAD,DSD_NAAG_VI@DF_NAAG_OTEF,1.0/all?startPeriod=1995"
GDP = ROOT / "data/raw/wb_series/NY.GDP.MKTP.CD.json"
SCALE = {"trillion": 1e12, "billion": 1e9, "million": 1e6, None: 1}
NAMES = {"burma": "MMR", "korea, south": "KOR", "south korea": "KOR", "korea, north": "PRK", "north korea": "PRK", "turkey": "TUR", "turkey (turkiye)": "TUR", "türkiye": "TUR", "united states": "USA", "usa": "USA", "united kingdom": "GBR", "uk": "GBR", "russia": "RUS", "cote d'ivoire": "CIV", "c&ocirc;te d'ivoire": "CIV", "congo, democratic republic of the": "COD", "democratic republic of the congo": "COD", "drc": "COD", "congo, republic of the": "COG", "congo (brazzaville)": "COG", "congo (kinshasa)": "COD", "macedonia": "MKD", "macedonia, the former yugoslav republic of": "MKD", "macedonia, the former yugoslav republic": "MKD", "holy see": "VAT", "north macedonia": "MKD", "serbia and montenegro": "SRB", "yugoslavia": "SRB", "serbia": "SRB", "czech republic": "CZE", "czechia": "CZE", "slovak republic": "SVK", "swaziland": "SWZ", "eswatini": "SWZ", "cape verde": "CPV", "cabo verde": "CPV", "gambia, the": "GMB", "the gambia": "GMB", "bahamas, the": "BHS", "the bahamas": "BHS", "east timor": "TLS", "timor-leste": "TLS", "micronesia, federated states of": "FSM", "sao tome and principe": "STP", "bosnia and herzegovina": "BIH", "uae": "ARE", "united arab emirates": "ARE", "taiwan": "TWN", "vietnam": "VNM", "iran": "IRN", "syria": "SYR", "laos": "LAO", "brunei": "BRN", "kosovo": "KOS", "palestine": "PSE"}


def fetch():
    RAW.mkdir(parents=True, exist_ok=True)
    jobs = {f"factbook-{y}.txt": f"https://www.gutenberg.org/cache/epub/{n}/pg{n}.txt" for y, n in BOOKS.items()}
    jobs |= {f"factbook-{y}.tgz": GIT + c for y, c in COMMITS.items()} | {"uk-mod-2026.ods": UK, "oecd-naag.csv": OECD}
    for name, url in jobs.items():
        if not (RAW / name).exists():
            with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "game-data-build", **({"Accept": "application/vnd.sdmx.data+csv"} if url == OECD else {})}), timeout=180) as r: (RAW / name).write_bytes(r.read())


def year(s):
    m = re.search(r"((?:19|20)\d\d)", s)
    if m: return int(m[1])
    m = re.search(r"(?:FY|CY)\s?(\d\d)", s)
    return None if not m else (1900 if int(m[1]) > 50 else 2000) + int(m[1])


def shares(text): return [(year(y), float(v.replace(",", ""))) for v, y in re.findall(r"([\d.]+)%\s*(?:of GDP)?\s*\(([^)]*)\)", text)]


def money(text):
    m = re.search(r"\$([\d.,]*\d)\s*(trillion|billion|million)?\s*\(([^)]*)\)", text)
    return (year(m[3]), float(m[1].replace(",", "")) * SCALE[m[2]]) if m and year(m[3]) else None


def plain(v, stated): return v < 60 and (not stated or 1 / ODD < v / max(stated[1], 1e-9) < ODD)


def book(y, code, gdp):
    lines, now, share, dollars, size = (RAW / f"factbook-{y}.txt").read_text(errors="ignore").split("\n"), None, {}, {}, {}
    for i, line in enumerate(lines):
        m = re.match(r"^@([^:(]+?)\s*(?::.*|\(.*)?$", line) or (re.match(r"^Military ([A-Z].+)$", line) if y == 2002 else None)
        if m or line.startswith("@"): now = code(m[1]) if m else None
        if not now: continue
        body = re.split(r"country comparison|Transnational|Military -", " ".join(x.strip() for x in [line[9:]] + lines[i + 1:i + 7]))[0]
        if re.match(r"^Military expenditures - dollar", line) and money(body): dollars.setdefault(now, money(body))
        elif re.match(r"^Military expenditures( - percent of GDP)?:", line) and shares(body) and shares(body)[0][0]: share.setdefault(now, shares(body)[0])
        elif re.match(r"^GDP \(official exchange rate\):", line) and money(body): size.setdefault(now, money(body))
    out = {}
    for c in set(share) | set(dollars):
        g = gdp.get(c, {})
        if c in dollars and dollars[c][0] in g and plain(100 * dollars[c][1] / g[dollars[c][0]], share.get(c)): out[c] = {dollars[c][0]: 100 * dollars[c][1] / g[dollars[c][0]]}
        elif c in share: out[c] = {share[c][0]: share[c][1] * (size[c][1] / g[size[c][0]] if c in size and size[c][0] in g else 1)}
    return out


def pages(y, code):
    out = {}
    with tarfile.open(RAW / f"factbook-{y}.tgz") as t:
        for m in t:
            if not m.isfile() or not m.name.endswith(".json") or m.size > 2_000_000: continue
            try: j = json.load(t.extractfile(m))
            except ValueError: continue
            if not isinstance(j, dict): continue
            g = (j.get("Government") or {}).get("Country name") or {}
            text = lambda k: (g.get(k) or {}).get("text", "") if isinstance(g.get(k), dict) else ""
            c = code(text("conventional short form").split(";")[0]) or code(text("conventional long form"))
            s = j.get("Military and Security") or j.get("Military") or {}
            e = s.get("Military expenditures")
            if not c or not e: continue
            if "text" in e: found = [p for x in re.split(r"\+\+|/ ", e["text"]) for p in shares(x)]
            else: found = [(year(k), float(p[1])) for k, v in e.items() if isinstance(v, dict) and (p := re.search(r"([\d.]+)%", v.get("text", "")))]
            for k, v in found:
                if k: out.setdefault(c, {}).setdefault(k, v)
    return out


def sheet(name):
    T, O = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}", "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}"
    root = ElementTree.fromstring(zipfile.ZipFile(RAW / "uk-mod-2026.ods").read("content.xml"))
    table = next(t for t in root.iter(T + "table") if t.get(T + "name") == name)
    return [[c.get(O + "value") or "".join(c.itertext()) for c in r] for r in table.iter(T + "table-row")]


def allies(code):
    out, head = {}, None
    for v in sheet("Table_2"):
        if v and v[0] == "Country": head = [year(x) for x in v]
        elif head and code(v[0]): out[code(v[0])] = {y: float(x) for y, x in zip(head[1:], v[1:]) if y and re.fullmatch(r"[\d.]+", x)}
    head = None
    for v in sheet("Table_6"):
        if v and v[0] == "Year": head = [code(re.sub(r"\(.*", "", x)) for x in v]
        elif head and re.match(r"\d{4}", v[0]):
            for c, x in zip(head[1:], v[1:]):
                if c and re.fullmatch(r"[\d.]+", x): out[c].setdefault(int(v[0][:4]), float(x))
    return out


def accounts():
    out = {}
    for r in csv.DictReader(open(RAW / "oecd-naag.csv")):
        if r["EXPENDITURE"] == "GF02" and r["UNIT_MEASURE"] == "PT_B1GQ": out.setdefault(r["REF_AREA"], {})[int(r["TIME_PERIOD"])] = float(r["OBS_VALUE"])
    return out


def at(d, y):
    if y in d: return d[y], y
    lo, hi = max((k for k in d if k < y), default=None), min((k for k in d if k > y), default=None)
    if lo and hi and max(y - lo, hi - y) <= FAR: return d[lo] + (d[hi] - d[lo]) * (y - lo) / (hi - lo), y
    k = min((k for k in (lo, hi) if k and abs(k - y) <= FAR), key=lambda k: (abs(k - y), k), default=None)
    return (None, None) if k is None else (d[k], k)


def steady(d):
    out, ys = {}, sorted(d)
    for i, y in enumerate(ys):
        v, edition = d[y]
        beside = [d[k][0] for k in ys[max(0, i - 1):i] + ys[i + 1:i + 2]]
        off = len(beside) == 2 and edition <= 2010 and (all(v > ODD * b for b in beside) or all(v * ODD < b for b in beside))
        if not off: out[y] = v
    return out


def gather():
    world = json.loads(WORLD.read_text())
    known = {c["name_en"].lower(): c["iso3"] for c in world} | NAMES
    code = lambda n: known.get(re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]|\*", "", n)).strip().lower())
    cia, gdp = {}, {i: {int(y): float(v) for y, v in d.items() if v} for i, d in json.loads(GDP.read_text()).items()}
    for y in sorted(BOOKS) + sorted(COMMITS):
        for c, d in (book(y, code, gdp) if y in BOOKS else pages(y, code)).items():
            for k, v in d.items(): cia.setdefault(c, {})[k] = (v, y)
    return world, {c: steady(d) for c, d in cia.items()}, allies(code), accounts()


def linked(own, later):
    both = [y for y in range(RULES["link"][0], RULES["link"][1] + 1) if y in own and y in later]
    if not both or not sum(own[y] for y in both): return {}
    k = sum(later[y] for y in both) / sum(own[y] for y in both)
    return {y: v * k for y, v in own.items()}


def wide(d, y):
    v, k = at(d, y)
    if v is not None or not d: return v, k
    lo, hi = max((k for k in d if k < y), default=None), min((k for k in d if k > y), default=None)
    if lo and hi: return d[lo] + (d[hi] - d[lo]) * (y - lo) / (hi - lo), lo
    return d[lo or hi], lo or hi


def reading(c, s, years, kept, cia, nato, oecd):
    along = kept["along"].get(c, {})
    if str(s) in along.get("own", {}):
        a, b = along["years"]
        k = statistics.mean(cia[c][y] for y in range(a, b + 1)) / along["later"]
        return {"value": round(along["own"][str(s)] / 100 * k, 5), "kind": "fitted", "words": f"the state's own share, laid on the Factbook's of {a}-{b}"}
    if c in kept["given"].get(str(s), {}):
        path = f"given.{s}.{c}"
        kind = next(k for k in kept["sources"] if path in kept["sources"][k])
        return {"value": kept["given"][str(s)][c], "kind": kind, "words": "given"}
    own = cia.get(c, {})
    along = linked(oecd.get(c, {}), nato.get(c) or own) if s < 2014 else {}
    for d, name, near in ((nato.get(c, {}), "uk_mod", 1), (along, "oecd", 0), (own, "factbook", FAR), (oecd.get(c, {}), "oecd", FAR)):
        got = [at(d, y) for y in years]
        if all(v is not None and abs(k - y) <= near for (v, k), y in zip(got, years)): return row(got, "fitted" if d is along else "read", name)
    return row([wide(own, y) for y in years], "estimate", "factbook") if own else None


NAMED = {"uk_mod": "NATO, as the UK Ministry of Defence publishes it", "oecd": "OECD national accounts", "factbook": "Factbook"}


def row(got, kind, name):
    words = f"{NAMED[name]}, {', '.join(map(str, sorted({k for _, k in got})))}"
    if kind == "fitted": words += f", laid on the later series of {RULES['link'][0]}-{RULES['link'][1]}"
    return {"value": round(sum(v for v, _ in got) / len(got) / 100, 5), "kind": kind, "words": words}


def rebuild(kept):
    world, cia, nato, oecd = gather()
    out = {}
    for s, years in STARTS.items():
        rows = out[str(s)] = {c["iso3"]: r for c in world if (r := reading(c["iso3"], s, years, kept, cia, nato, oecd))}
        found = [c for c in world if rows.get(c["iso3"], {}).get("value")]
        off = lambda a, b: abs(math.log(a["ind"]["population"] / b["ind"]["population"])) + abs(math.log(a["ind"]["gdp_pc_ppp"] / b["ind"]["gdp_pc_ppp"])) + (a["continent"] != b["continent"])
        extra = {}
        for c in world:
            if c["iso3"] in rows: continue
            if c["ind"]["mil_personnel"] < 200: extra[c["iso3"]] = {"value": 0, "kind": "estimate", "words": "no forces to speak of"}; continue
            near = sorted(found, key=lambda b: (off(c, b), b["iso3"]))[:NEAR]
            extra[c["iso3"]] = {"value": round(statistics.median(rows[b["iso3"]]["value"] for b in near), 5), "kind": "estimate", "words": "median of " + ", ".join(b["iso3"] for b in near)}
        rows.update(extra)
        out[str(s)] = {c["iso3"]: rows[c["iso3"]] for c in world}
    return out


def lines(kept):
    dump = lambda v: json.dumps(v, ensure_ascii=False)
    block = lambda d, pad: "{\n" + ",\n".join(f'{pad} "{k}": {dump(v)}' for k, v in d.items()) + "\n" + pad + "}"
    part = {k: dump(kept[k]) for k in ("rules", "along")} | {k: block(kept[k], " ") for k in ("given", "starts")}
    part["sources"] = "{\n" + ",\n".join(f'  "{k}": {block(v, "  ")}' for k, v in kept["sources"].items()) + "\n }"
    return "{\n" + ",\n".join(f' "{k}": {v}' for k, v in part.items()) + "\n}\n"


def ship(starts):
    for s, rows in starts.items():
        path = WORLD if s == "2027" else ROOT / f"data/scenarios/{s}/countries.json"
        text = path.read_text().split("\n")
        for i, line in enumerate(text):
            m = re.match(r'"([A-Z]{3})": |\{"iso3": "([A-Z]{3})"', line)
            if not m: continue
            r = rows[m[1] or m[2]]
            line, n = re.subn(r'"mil_gdp": [-\d.e]+', f'"mil_gdp": {json.dumps(r["value"])}', line)
            assert n == 1 or "ind" not in line, (s, m[0])
            e = re.search(r'"estimated": (\[[^\]]*\])', line)
            if e:
                marks = [k for k in json.loads(e[1]) if k != "mil_gdp"]
                if r["kind"] == "estimate": marks.insert(next((n for n, k in enumerate(marks) if k > "mil_gdp"), len(marks)), "mil_gdp")
                line = line.replace(e[1], json.dumps(marks))
            text[i] = line
        path.write_text("\n".join(text))
    mark_guessed(ROOT / "data", json.loads(BOOK.read_text()))


if __name__ == "__main__":
    fetch()
    kept = json.loads(BOOK.read_text())
    starts = rebuild(kept)
    kept["starts"] = {s: {c: r["value"] for c, r in rows.items()} for s, rows in starts.items()}
    for kind, d in kept["sources"].items():
        for path in [p for p in d if p.startswith("starts.")]: del d[path]
        d.update({f"starts.{s}.{c}": r["words"] for s, rows in starts.items() for c, r in rows.items() if r["kind"] == kind})
    BOOK.write_text(lines(kept))
    ship(starts)
    for s, rows in starts.items():
        kinds = [r["kind"] for r in rows.values()]
        print(s, {k: kinds.count(k) for k in sorted(set(kinds))}, "estimates:", " ".join(c for c, r in rows.items() if r["kind"] == "estimate"))

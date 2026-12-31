import collections, json, pathlib, re, sys, time, unicodedata, urllib.error, urllib.parse, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
RAW = pathlib.Path(ARGS[0]) if ARGS else ROOT / "data/raw/names"
MAP = ROOT / "data/people/cultures.json"
OUT = ROOT / "data/people/names/nations"
SHARED = {"southeast_asian", "south_asian", "caribbean", "central_asian", "caucasian", "east_african", "west_african", "southern_african", "pacific", "arabic", "gulf", "latin"}
AGENT = {"User-Agent": "names-table-reader/1.0", "Accept": "application/sparql-results+json"}
KINDS = {"politicians": "wdt:P106 wd:Q82955"}
COUNT = "SELECT ?iso (COUNT(?p) AS ?n) WHERE {{ VALUES ?iso {{ {isos} }} ?c wdt:P298 ?iso . ?p wdt:P27 ?c; {kind} }} GROUP BY ?iso"
READ = """SELECT ?iso ?p ?g ?en ?pl ?n WHERE {{ VALUES ?iso {{ {isos} }} ?c wdt:P298 ?iso . ?p wdt:P27 ?c; {kind}; wdt:P21 ?g; wikibase:sitelinks ?n; rdfs:label ?en . FILTER(LANG(?en) = "en") OPTIONAL {{ ?p wdt:P569 ?b }} FILTER(!BOUND(?b) || YEAR(?b) >= 1930) OPTIONAL {{ ?p rdfs:label ?pl FILTER(LANG(?pl) = "pl") }} }} LIMIT {most}"""
MOST = 8000
FEW = 100
MANY = 4900
SOME = 1500
PAUSE = 110
MOSTLY = 0.4
SIZE = {"male": 60, "female": 40, "last": 120}
WANT = {"male": 30, "female": 20, "last": 40}
LEAST = {"male": 8, "female": 6, "last": 10}
SEX = {"Q6581097": "male", "Q6581072": "female"}
GOOD = re.compile(r"[^\W\d_]+(?:['\u2019-][^\W\d_]+)*'?")
TITLES = set("jr sr ii iii iv v dr prof sir dame lord lady sheikh shaikh sheik shaykh prince princess king queen sultan emir general colonel major captain haji hajj hadji hadzi al-haj alhaji imam sayyid mr mrs ms st bin ibn ben bint binti ould mint wuld uld datuk dato tun tan-sri thero pasha bey phraya phra hj hjh hajah dk ak datin".split())
JOINS = set("al el ul ur abd abdul abdel abdal abdol abu abou ag van von der den de da do dos das del della la las los le du di san santa saint dela e y".split())
FAMILY_FIRST = {"VNM", "KHM"}
CHINESE_AMONG = {"MYS", "SGP"}
CHINESE = set("Tan Lim Lee Ng Wong Chan Goh Ong Teo Koh Chua Low Yap Chong Cheah Khoo Liew Loh Ooi Lau Leong Cheong Chin Chew Foo Fong Gan Heng Ho Hoo Hong Kok Kong Kwek Lai Lam Law Liow Loke Mah Ngoh Pang Phua Quek See Seah Sim Sng Soh Soon Tay Teh Teng Teoh Tham Ting Toh Tong Wee Woo Yeo Yeoh Yong Yeow Yee Chang Chen Chia Chiam Chiew Choo Chow Fu Han Hsu Hu Huang Kang Lin Liu Lu Tang Wang Wu Xie Yang Yu Zhang Zhou Zhu Chee Eu Hon Kuan Kho Tiong Hii Lo Nga Sia Ang Baey Cai Chay Chor Jek Kee Ker Khaw Lew Liang Ling Lui Poh Seet Thio".split())
GENDERED = {"KAZ", "KGZ", "UZB", "TJK", "TKM", "AZE"}


def ask(name, form, isos, kind):
    file = RAW / f"{name}.json"
    if file.exists(): return json.loads(file.read_text())
    query = urllib.parse.urlencode({"format": "json", "query": form.format(isos=" ".join(f'"{i}"' for i in isos), kind=KINDS[kind], most=MOST)})
    for _ in range(4):
        time.sleep(PAUSE)
        try:
            with urllib.request.urlopen(urllib.request.Request("https://query.wikidata.org/sparql?" + query, headers=AGENT), timeout=120) as r: rows = json.load(r)["results"]["bindings"]
            break
        except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as e:
            print(name, e, flush=True)
            if getattr(e, "code", 0) in (401, 403): raise
            time.sleep(min(600, int(e.headers.get("Retry-After") or 0)) if getattr(e, "headers", None) and (e.headers.get("Retry-After") or "").isdigit() else PAUSE)
    else: return None
    rows = [{k: v["value"].rsplit("/", 1)[-1] if v["type"] == "uri" else v["value"] for k, v in r.items()} for r in rows]
    file.write_text(json.dumps(rows, ensure_ascii=False))
    print(name, isos, len(rows), flush=True)
    return rows


def search(name, words, most):
    file = RAW / f"{name}.json"
    if file.exists(): return json.loads(file.read_text())
    out, at = [], 0
    while at < most:
        query = urllib.parse.urlencode({"action": "query", "format": "json", "formatversion": 2, "generator": "search", "gsrsearch": " ".join(f"haswbstatement:{w}" for w in words), "gsrlimit": 500, "gsroffset": at, "gsrnamespace": 0, "prop": "entityterms", "wbetterms": "label", "wbetlanguage": "en", "maxlag": 5})
        time.sleep(8)
        try:
            with urllib.request.urlopen(urllib.request.Request("https://www.wikidata.org/w/api.php?" + query, headers=AGENT), timeout=120) as r: got = json.load(r)
        except urllib.error.HTTPError as e:
            if e.code != 429: raise
            print(name, "told to wait", e.headers.get("Retry-After"), flush=True)
            time.sleep(max(60, int(e.headers.get("Retry-After") or 0)))
            continue
        if "error" in got:
            print(name, got["error"].get("info"), flush=True)
            time.sleep(30)
            continue
        out += [(p["title"], p["entityterms"]["label"][0]) for p in got.get("query", {}).get("pages", []) if "entityterms" in p]
        if "continue" not in got: break
        at = got["continue"]["gsroffset"]
    file.write_text(json.dumps(out, ensure_ascii=False))
    print(name, len(out), flush=True)
    return out


def look(iso, kind):
    state = search(f"state_{iso}", [f"P298={iso}"], 500)
    rows = [{"iso": iso, "p": p, "g": g, "en": label} for g in SEX if state for p, label in search(f"search_{kind}_{iso}_{SEX[g]}", [f"P27={state[0][0]}", f"P21={g}", {"politicians": "P106=Q82955", "people": "P31=Q5"}[kind]], SOME)]
    (RAW / f"{kind}_{iso}.json").write_text(json.dumps(rows, ensure_ascii=False))


def mostly(mix): return sum(v for k, v in mix.items() if k in SHARED) >= MOSTLY


def nations():
    known = {c["iso3"] for f in ("countries", "dormant") for c in json.loads((ROOT / f"data/world/{f}.json").read_text())}
    return sorted(k for k, v in json.loads(MAP.read_text())["countries"].items() if mostly(v) and k in known)


def packs(count):
    out, left = [], 0
    for iso, n in sorted(count.items(), key=lambda x: (x[1], x[0])):
        if n > left: out.append([]); left = MOST
        out[-1].append(iso)
        left -= n
    return out


def fetch():
    RAW.mkdir(parents=True, exist_ok=True)
    count = {r["iso"]: int(r["n"]) for r in ask("count_politicians", COUNT, nations(), "politicians") or []}
    for pack in packs({k: n for k, n in count.items() if n < MANY}): ask(f"politicians_{pack[0]}_{len(pack)}", READ, pack, "politicians")
    for iso in sorted(nations(), key=lambda x: (-count.get(x, 0), x)):
        if count.get(iso, 0) >= MANY: look(iso, "politicians")
        if 0 < count.get(iso, 0) < FEW: look(iso, "people")


def lines():
    seen, out = set(), collections.defaultdict(list)
    for file in sorted(RAW.glob("politicians_*.json")) + sorted(RAW.glob("people_*.json")):
        for r in json.loads(file.read_text()):
            if (r["iso"], r["p"]) in seen or r["g"] not in SEX: continue
            seen.add((r["iso"], r["p"]))
            out[r["iso"]].append(r)
    return out


def plain(word):
    if all(ord(c) < 0x180 for c in word): return word
    return "".join(c for c in unicodedata.normalize("NFD", word.replace("\u2019", "'").replace("\u02bb", "'").replace("\u0259", "a").replace("\u018f", "A")) if not unicodedata.combining(c))


def bare(word): return "".join(c for c in unicodedata.normalize("NFD", word.replace("Đ", "D").replace("đ", "d")) if not unicodedata.combining(c))


def words(label):
    label = re.sub(r"\(.*?\)|,.*", "", label)
    parts = [plain(x) for x in label.split()]
    parts = [x.capitalize() if x.isupper() and len(x) > 2 else x for x in parts]
    parts = [x for x in parts if x.lower().strip(".") not in TITLES and not (x.isupper() and len(x) < 3) and len(x.strip(".'")) > 1 and "." not in x and all(ord(c) < 0x180 for c in x) and GOOD.fullmatch(x)]
    out = []
    for x in parts:
        if out and out[-1].split()[-1].lower() in JOINS: out[-1] += " " + x
        else: out.append(x)
    return [x for x in out if x.lower() not in JOINS and any(c.isupper() for c in x)]


def halves(label, iso):
    if re.search(r"\bof\b", label): return None
    parts = words(label)
    if len(parts) < 2: return None
    if iso == "VNM": parts = [bare(x) for x in parts]
    if iso in FAMILY_FIRST: return parts[-1], parts[0]
    return parts[0], parts[-1]


def chinese(label, iso):
    if iso not in CHINESE_AMONG: return None
    parts = words(label)
    own = [x for x in parts if len(x) <= 6 or "-" in x]
    if len(parts) in (2, 3) and own == parts and parts[0] in CHINESE: return " ".join(parts[1:]), parts[0]
    for i, x in enumerate(parts):
        if x in CHINESE and 0 < i < len(parts): return parts[0], x
    return None


def stem(word, iso):
    if iso not in GENDERED: return word
    m = re.fullmatch(r"(.+(?:ov|ev|ow|ew))a", word)
    return m[1] if m else word


def shown(word, others, iso, last):
    pl, n = others.most_common(1)[0] if others else (word, 0)
    if n < 2 or 2 * n < sum(others.values()): pl = word
    pair = lambda x: f"{x}/{x}a" if last and iso in GENDERED and re.search(r"(ov|ev|ow|ew)$", x) else x
    return pair(word) if pl == word else f"{pair(pl)}|{pair(word)}"


def pool(rows, iso):
    count = {k: collections.Counter() for k in SIZE}
    polish = collections.defaultdict(collections.Counter)
    women = collections.Counter(stem(last, iso) for r, (_, last), _ in rows if SEX[r["g"]] == "female")
    for r, (first, last), other in rows:
        last = stem(last, iso)
        for k, x, i in ((SEX[r["g"]], first, 0), ("last", last, 1)):
            count[k][x] += 1
            if other: polish[k, x][stem(other[i], iso) if i else other[i]] += 1
    for x, n in women.items():
        if n >= 2 and n > 4 * (count["last"][x] - n): del count["last"][x]
    out = {}
    for k, most in SIZE.items():
        for least in (3, 2, 1):
            got = [x for x, n in sorted(count[k].items(), key=lambda x: (-x[1], x[0])) if n >= least][:most]
            if len(got) >= WANT[k]: break
        out[k] = got
    named = {(f, l) for k in ("male", "female") for f in out[k] for l in out["last"]}
    real = sorted({f"{f} {l}" for _, (f, l), _ in rows if (f, stem(l, iso)) in named})
    done = {k: [shown(x, polish[k, x], iso, k == "last") for x in v] for k, v in out.items()}
    return {**done, "denied": real}


def build():
    book = json.loads(MAP.read_text())
    out, nations_ = {}, {}
    for iso, rows in sorted(lines().items()):
        if not mostly(book["countries"].get(iso, {})): continue
        sides = collections.defaultdict(list)
        for r in rows:
            c = chinese(r["en"], iso)
            got = c or halves(r["en"], iso)
            if not got: continue
            other = halves(r["pl"], iso) if "pl" in r and not c else None
            sides["chinese" if c else ""].append((r, got, other))
        total = sum(map(len, sides.values()))
        made = {f"{iso}_{s}" if s else iso: (pool(v, iso), len(v) / total) for s, v in sides.items()}
        good = all(len(p[k]) >= LEAST[k] for p, _ in made.values() for k in SIZE)
        print(iso, total, {k: [len(p[x]) for x in SIZE] + [len(p["denied"]), round(w, 2)] for k, (p, w) in made.items()}, "" if good else "TOO FEW", flush=True)
        if not good: continue
        nations_[iso] = {k: round(w, 2) for k, (_, w) in made.items()}
        out.update({k: p for k, (p, _) in made.items()})
    for c in json.loads((ROOT / "data/world/dormant.json").read_text()):
        home = c["regions"][0].split("-")[0] if c.get("regions") else ""
        if c["iso3"] not in nations_ and home in nations_ and mostly(book["countries"].get(c["iso3"], {})): nations_[c["iso3"]] = {k: v for k, v in nations_[home].items()}
    OUT.mkdir(exist_ok=True)
    for f in OUT.glob("*.json"): f.unlink()
    for k, p in out.items(): (OUT / f"{k}.json").write_text(json.dumps(p, ensure_ascii=False, indent=0) + "\n")
    book = {"countries": book["countries"], "nations": nations_, **{k: v for k, v in book.items() if k not in ("countries", "nations")}}
    MAP.write_text(json.dumps(book, ensure_ascii=False, indent=0) + "\n")


if "--fetch" in sys.argv: fetch()
build()

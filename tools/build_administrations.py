import json, pathlib, re, subprocess, sys, tarfile

from build_defence import BOOKS, COMMITS, GIT, NAMES

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/state"
PATH, WORLD = ROOT / "data/state/administrations.json", ROOT / "data/world/countries.json"
EDITIONS = {2000: BOOKS[2000], 2008: BOOKS[2008], 2015: COMMITS[2015], 2022: "3e89b2b612ecd985e32f1c8990955be9fbe1342e", 2026: COMMITS[2026]}
MONTHS = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"]
DATE = re.compile(r"(?:\b(\d{1,2}(?:st|nd|rd|th)?)\s+)?(?:\b(" + "|".join(MONTHS) + r")\b(?:\s+\d{1,2},)?\s+)?\b(1[0-9]{3}|20[0-2][0-9])\b", re.I)


def fetch(year, source):
    path = RAW / f"factbook-{year}.{'txt' if year < 2015 else 'tgz'}"
    if not path.exists():
        url = f"https://www.gutenberg.org/cache/epub/{source}/pg{source}.txt" if year < 2015 else GIT + source
        subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "300", "-o", str(path), url], check=True)
    return path


def dates(text): return [(int(m[3]), MONTHS.index(m[2].lower()) + 1 if m[2] else 7) for m in DATE.finditer(text)]


def independence(text):
    found = dates(re.split(r"notable|\bnote\b", re.sub(r"\s+", " ", text))[0])
    return list(found[0]) if found else None


def book(path, code):
    out, now, lines = {}, None, path.read_text(errors="ignore").split("\n")
    for i, line in enumerate(lines):
        m = re.match(r"^@([^:(]+?)\s*(?::.*|\(.*)?$", line)
        if m or line.startswith("@"): now = code(m[1]) if m else None
        m = re.match(r"^Independence:", line)
        if not now or not m or now in out: continue
        body = [line[len(m[0]):]]
        for x in lines[i + 1:i + 40]:
            if re.match(r"^[A-Z][A-Za-z ()-]+:", x): break
            body.append(x)
        out[now] = " ".join(x.strip() for x in body)
    return out


def pages(path, code):
    out = {}
    with tarfile.open(path) as t:
        for m in t:
            if not m.isfile() or not m.name.endswith(".json") or m.size > 2_000_000: continue
            try: g = json.load(t.extractfile(m)).get("Government") or {}
            except (ValueError, AttributeError): continue
            read = lambda x: x.get("text", "") if isinstance(x, dict) else ""
            n = g.get("Country name") or {}
            c = code(read(n.get("conventional short form")).split(";")[0]) or code(read(n.get("conventional long form")))
            if not c: continue
            out[c] = read(g.get("Independence"))
    return out


def gather():
    known = {c["name_en"].lower(): c["iso3"] for c in json.loads(WORLD.read_text())} | NAMES
    code = lambda n: known.get(re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]|\*", "", n)).strip().lower())
    return {y: (book if y < 2015 else pages)(fetch(y, s), code) for y, s in EDITIONS.items()}


def rebuild(kept):
    editions, out, words = gather(), {}, {}
    for c in (x["iso3"] for x in json.loads(WORLD.read_text())):
        words[c] = next((t[c] for t in reversed(editions.values()) if independence(t.get(c, ""))), "")
        hand = kept["took_over"].get(c) or kept["given"].get(c)
        out[c] = hand["since"] if hand else independence(words[c])
    return out, words


if __name__ == "__main__":
    kept = json.loads(PATH.read_text())
    out, words = rebuild(kept)
    if "--show" in sys.argv:
        for c, d in out.items(): print(c, d, "|", words[c][:200])
        sys.exit()
    block = lambda d: "{\n" + ",\n".join(f'  "{k}": {json.dumps(v, ensure_ascii=False)}' for k, v in d.items()) + "\n }"
    PATH.write_text("{\n" + ",\n".join(f' "{k}": {block(v)}' for k, v in ({"since": out} | {k: v for k, v in kept.items() if k != "since"}).items()) + "\n}\n")
    print(len(out), "states, without a date:", [c for c, d in out.items() if not d])

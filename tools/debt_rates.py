import json, re

from build_accounts import KEPT, RULES, WORLD, Sources, ameco, bank, eurostat, fetch, given, owed as standing
from country_common import ROOT

YEARS = {2027: WORLD, **{y: ROOT / f"data/scenarios/{y}/countries.json" for y in (2000, 2008, 2014, 2022)}}


def table():
    src = Sources()
    paid = bank("GC.XPN.INTP.CN", 1e-6)
    central = {i: {y: v / src.local[i][y] for y, v in d.items() if src.local.get(i, {}).get(y)} for i, d in paid.items()}
    for path, x in KEPT["aside"].items():
        field, iso, _ = path.split(".")
        if field == "interest": central[iso] = {y: v for y, v in central[iso].items() if not x["years"][0] <= y <= x["years"][1]}
    union = {i: {y: v / 100 for y, v in d.items()} for i, d in ameco(16, "1.0.319.0.UYIG").items()}

    def stock(iso, y, start, narrow):
        tables = src.read["debt_gdp"]
        for _, t in reversed(tables) if narrow else tables:
            d = t.get(iso, {})
            if y in d: return (d[y] + (d.get(y - 1) or d[y])) / 2
        r = given(start, "debt_gdp", iso) or standing(src, start, iso)
        return r.value if r and "by hand" not in r.words and "abroad" not in r.words else None

    def rate(iso, start):
        known = given(start, "debt_rate", iso)
        if known: return known.value
        for source in (eurostat_paid, union, central):
            d = source.get(iso, {})
            for y in (*range(start - 1, start - 1 - RULES["far"]["debt_gdp"], -1), start, start + 1):
                owed = stock(iso, y, start, source is central) if y in d else None
                if owed and owed > 0.02: return round(min(d[y] / owed, 0.6), 4)
        return None

    eurostat_paid = eurostat("eurostat-purse.json", item="D41PAY")
    return rate


def main():
    fetch()
    rate = table()
    for start, f in YEARS.items():
        text, known, missing = f.read_text().splitlines(keepends=True), 0, []
        for n, line in enumerate(text):
            m = re.search(r'"iso3": "(\w{3})"', line) or re.match(r'"(\w{3})": ', line)
            if not m: continue
            line = re.sub(r', "debt_rate": [\d.]+', "", line)
            v = rate(m.group(1), start)
            if v is None: missing.append(m.group(1))
            else:
                line, done = re.subn(r'("debt_gdp": [\d.]+)', rf'\1, "debt_rate": {v}', line, count=1)
                known += done
            text[n] = line
        f.write_text("".join(text))
        json.loads(f.read_text())
        print(start, "known", known, "missing", " ".join(missing))


if __name__ == "__main__": main()

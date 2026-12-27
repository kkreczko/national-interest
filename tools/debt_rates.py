import json, pathlib, re, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data/raw"
YEARS = {2027: "data/world/countries.json", 2000: "data/scenarios/2000/countries.json", 2008: "data/scenarios/2008/countries.json", 2014: "data/scenarios/2014/countries.json", 2022: "data/scenarios/2022/countries.json"}
CODES = {"PSE": "WBG", "XKX": "UVK"}


def fetch(path, url):
    f = RAW / path
    if not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(urllib.request.urlopen(url, timeout=90).read())
    return json.loads(f.read_text())


def imf(name):
    d = fetch(f"imf/{name}.json", f"https://www.imf.org/external/datamapper/api/v1/{name}")["values"][name]
    return {i: {int(y): v for y, v in s.items() if v is not None} for i, s in d.items()}


def bank(name):
    d = fetch(f"wb/{name}.series.json", f"https://api.worldbank.org/v2/country/all/indicator/{name}?format=json&per_page=20000&date=1995:2026")[1]
    out = {}
    for r in d:
        if r["value"] is not None: out.setdefault(r["countryiso3code"], {})[int(r["date"])] = r["value"]
    return out


def table():
    general, debt = imf("ie"), imf("GGXWDG_NGDP")
    paid, output = bank("GC.XPN.INTP.CN"), bank("NY.GDP.MKTP.CN")
    central = {i: {y: 100 * v / output[i][y] for y, v in s.items() if output.get(i, {}).get(y)} for i, s in paid.items()}

    def rate(iso, start):
        owed = debt.get(CODES.get(iso, iso), {})
        for source in (general.get(CODES.get(iso, iso), {}), central.get(iso, {})):
            for y in (*range(start - 1, start - 6, -1), start, start + 1):
                if y in source and y in owed:
                    stock = (owed[y] + (owed.get(y - 1) or owed[y])) / 2
                    if stock > 2: return round(min(source[y] / stock, 0.6), 4)
        return None

    return rate


def main():
    rate = table()
    for start, path in YEARS.items():
        f = ROOT / path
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

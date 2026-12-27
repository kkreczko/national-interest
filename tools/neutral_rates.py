import json, pathlib, re, sys, urllib.request
from debt_rates import CODES, YEARS, imf

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data/raw"
URL = "https://api.db.nomics.world/v22/series/BIS/WS_CBPOL?observations=1&limit=1000&dimensions=%7B%22FREQ%22%3A%5B%22M%22%5D%7D"
WINDOW, LEAST = 10, 5
EURO = {"AUT": 1999, "BEL": 1999, "FIN": 1999, "FRA": 1999, "DEU": 1999, "IRL": 1999, "ITA": 1999, "LUX": 1999, "NLD": 1999, "PRT": 1999, "ESP": 1999, "GRC": 2001, "SVN": 2007, "CYP": 2008, "MLT": 2008, "SVK": 2009, "EST": 2011, "LVA": 2014, "LTU": 2015, "HRV": 2023, "BGR": 2026}


def median(v):
    v = sorted(v)
    return (v[(len(v) - 1) // 2] + v[len(v) // 2]) / 2


def policy():
    f = RAW / "bis/policy_rates.json"
    if not f.exists():
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(urllib.request.urlopen(URL, timeout=90).read())
    out = {}
    for s in json.loads(f.read_text())["series"]["docs"]:
        years = {}
        for p, v in zip(s["period"], s["value"]):
            if isinstance(v, (int, float)): years.setdefault(int(p[:4]), []).append(v)
        out[s["dimensions"]["REF_AREA"]] = {y: sum(v) / 12 for y, v in years.items() if len(v) == 12}
    return out


def table(short):
    rates, prices = policy(), imf("PCPIPCH")

    def real(iso, start):
        own, euro, paid = rates.get(short.get(iso, ""), {}), rates["XM"], prices.get(CODES.get(iso, iso), {})
        gaps = []
        for y in range(start - 1, 1980, -1):
            v = euro.get(y) if y >= EURO.get(iso, 9999) else own.get(y)
            if v is not None and y in paid: gaps.append(v - paid[y])
            if len(gaps) == WINDOW or y < start - WINDOW - 2: break
        return round(median(gaps) / 100, 4) if len(gaps) >= LEAST else None

    return real


def main():
    real = table({c["iso3"]: c["iso2"] for c in json.loads((ROOT / YEARS[2027]).read_text())})
    for start, path in YEARS.items():
        f = ROOT / path
        text, known = f.read_text().splitlines(keepends=True), []
        for n, line in enumerate(text):
            m = re.search(r'"iso3": "(\w{3})"', line) or re.match(r'"(\w{3})": ', line)
            if not m: continue
            line = re.sub(r', "real_rate": -?[\d.]+', "", line)
            v = real(m.group(1), start)
            if v is not None:
                line, done = re.subn(r'("debt_gdp": [\d.]+)', rf'\1, "real_rate": {v}', line, count=1)
                if done: known.append(f"{m.group(1)} {v}")
            text[n] = line
        if "--write" in sys.argv: f.write_text("".join(text))
        print(start, len(known), ", ".join(known))


if __name__ == "__main__": main()

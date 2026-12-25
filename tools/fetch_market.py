import json, pathlib, urllib.request
OUT = pathlib.Path(__file__).resolve().parent.parent / "data/raw/market"
UA = {"User-Agent": "curl/8.0"}
INDICATORS = "CM.MKT.LDOM.NO CM.MKT.TRAD.GD.ZS CM.MKT.TRNR CM.MKT.INDX.ZG CM.MKT.LCAP.GD.ZS".split()
PRICES = "https://raw.githubusercontent.com/datasets/s-and-p-500/main/data/data.csv"

def load(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=120)

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for ind in INDICATORS:
        path = OUT / f"{ind}.json"
        if path.exists(): continue
        head, rows = json.load(load(f"https://api.worldbank.org/v2/country/all/indicator/{ind}?date=1975:2025&format=json&per_page=20000"))[:2]
        if head["pages"] > 1: raise SystemExit(f"{ind}: too many pages")
        out = {}
        for r in rows or []:
            if r["countryiso3code"] and r["value"] is not None: out.setdefault(r["countryiso3code"], {})[r["date"]] = r["value"]
        path.write_text(json.dumps(out))
        print(ind, sum(map(len, out.values())))
    path = OUT / "shiller.csv"
    if not path.exists(): path.write_bytes(load(PRICES).read())

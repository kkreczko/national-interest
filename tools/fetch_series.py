import concurrent.futures as cf, json, pathlib, urllib.request
from fetch_wb import IND
OUT = pathlib.Path(__file__).resolve().parent.parent / "data/raw/wb_series"
UA = {"User-Agent": "curl/8.0"}
YEARS = "1995:2026"
EXTRA = "ER.FSH.PROD.MT PA.NUS.FCRF NY.GDP.DEFL.KD.ZG FR.INR.LEND NY.GDP.MKTP.CN SL.UEM.TOTL.NE.ZS GC.XPN.INTP.CN DT.DOD.DPPG.CD GC.REV.SOCL.ZS".split()

def get(ind):
    path = OUT / f"{ind}.json"
    if path.exists(): return ind, "present"
    url = f"https://api.worldbank.org/v2/country/all/indicator/{ind}?date={YEARS}&format=json&per_page=20000"
    if ind.endswith(".EST"): url += "&source=3"
    err = None
    for _ in range(4):
        try:
            head, rows = json.load(urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=120))[:2]
            if head["pages"] > 1: return ind, "ERROR too many pages"
            out = {}
            for r in rows or []:
                if r["countryiso3code"] and r["value"] is not None: out.setdefault(r["countryiso3code"], {})[r["date"]] = r["value"]
            path.write_text(json.dumps(out))
            return ind, sum(map(len, out.values()))
        except Exception as e: err = e
    return ind, f"ERROR {err}"

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    with cf.ThreadPoolExecutor(4) as ex:
        for r in ex.map(get, dict.fromkeys(IND + EXTRA)): print(*r)

"""Pobiera źródła uzupełniające: IMF DataMapper (prognozy 2026-27), Eurostat (regiony NUTS3), FAOSTAT (uprawy, drewno), EBC (kursy), Bank Światowy (ryby, PKB w walucie krajowej).
Pliki trafiają do data/raw/{imf,eurostat,fao,ecb,wb}. Istniejące pliki są pomijane (usuń, żeby pobrać ponownie)."""
import concurrent.futures as cf, json, pathlib, sys, urllib.request
RAW = pathlib.Path(__file__).resolve().parent.parent / "data/raw"
UA = {"User-Agent": "curl/8.0"}
IMF = "NGDPD NGDP_RPCH PPPPC PCPIPCH PCPIEPCH LUR GGXWDG_NGDP LP BCA_NGDPD rev exp"
ES = {"nama_10r_3gdp": "unit=MIO_EUR&sinceTimePeriod=2021", "demo_r_pjanaggr3": "sex=T&age=TOTAL&unit=NR&sinceTimePeriod=2023", "tgs00099": "", "nama_10r_2gdp": "unit=MIO_EUR&sinceTimePeriod=2021"}
JOBS = {f"imf/{i}.json": f"https://www.imf.org/external/datamapper/api/v1/{i}" for i in IMF.split()}
JOBS |= {f"eurostat/{k}.json": f"https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/{k}?format=JSON&lang=EN&{v}" for k, v in ES.items() if v}
JOBS |= {f"fao/{n}.zip": f"https://bulks-faostat.fao.org/production/{n}_E_All_Data_(Normalized).zip" for n in ("Production_Crops_Livestock", "Forestry")}
JOBS |= {"ecb/eurofxref-daily.xml": "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml"}
JOBS |= {f"wb/{i}.json": i for i in ("ER.FSH.PROD.MT", "AG.LND.TOTL.K2", "NY.GDP.MKTP.CN")}
def get(kv):
    path, url = RAW / kv[0], kv[1]
    if path.exists(): return kv[0], "jest"
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        if not url.startswith("http"):
            d = json.load(urllib.request.urlopen(urllib.request.Request(f"https://api.worldbank.org/v2/country/all/indicator/{url}?mrnev=1&format=json&per_page=400", headers=UA), timeout=60))
            path.write_text(json.dumps({r["countryiso3code"]: [r["date"], r["value"]] for r in d[1] if r["countryiso3code"]}))
        else:
            tmp = path.with_suffix(".part"); tmp.write_bytes(urllib.request.urlopen(urllib.request.Request(url.replace(" ", "%20"), headers=UA), timeout=300).read()); tmp.rename(path)
        return kv[0], path.stat().st_size
    except Exception as e: return kv[0], f"BŁĄD {e}"
with cf.ThreadPoolExecutor(6) as ex: res = list(ex.map(get, JOBS.items()))
for r in res: print(*r)
sys.exit(any(str(r[1]).startswith("BŁĄD") for r in res))

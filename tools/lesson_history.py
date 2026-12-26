import json
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw" / "lessons"
OUT = ROOT / "data" / "lessons" / "history"
AGENT = {"User-Agent": "data-client/1.0"}
DBNOMICS = "https://api.db.nomics.world/v22/series/%s?observations=1"
BIS = "Bank for International Settlements, "
BANK = "World Bank, World Development Indicators"


def ask(name, url, body=None):
    RAW.mkdir(parents=True, exist_ok=True)
    at = RAW / (name + ".json")
    if not at.exists():
        head = dict(AGENT, **({"Content-Type": "application/json"} if body else {}))
        r = urllib.request.Request(url, json.dumps(body).encode() if body else None, head)
        with urllib.request.urlopen(r, timeout=90) as x:
            at.write_bytes(x.read())
        time.sleep(1)
    stamp = time.strftime("%Y-%m-%d", time.localtime(at.stat().st_mtime))
    return json.loads(at.read_text()), stamp


def months(a, b):
    y, m = map(int, a.split("-"))
    end = tuple(map(int, b.split("-")))
    out = []
    while (y, m) <= end:
        out.append("%04d-%02d" % (y, m))
        y, m = (y + 1, 1) if m == 12 else (y, m + 1)
    return out


def series(kind, unit, every, start, values, source, address, code, fetched, digits):
    return {"id": kind, "unit": unit, "from": start, "every": every, "values": [None if v is None else round(v, digits) for v in values], "source": source, "address": address, "code": code, "fetched": fetched}


def mirror(kind, unit, path, a, b, source, scale=1.0, digits=4):
    d, day = ask(path.replace("/", "_"), DBNOMICS % path)
    s = d["series"]["docs"][0]
    have = {}
    for p, v in zip(s["period"], s["value"]):
        if v == "NA":
            continue
        key = p + "-01" if len(p) == 4 else p[:7] if "Q" not in p else "%s-%02d" % (p[:4], int(p[-1]) * 3 - 2)
        have.setdefault(key, []).append(v)
    every = 12 if len(s["period"][0]) == 4 else 3 if "-Q" in s["period"][0] else 1
    keys = months(a, b)[::every]
    values = [sum(have[k]) / len(have[k]) * scale if k in have else None for k in keys]
    return series(kind, unit, every, a, values, source, "https://db.nomics.world/" + path, path, day, digits)


def bank(kind, unit, code, iso, a, b, scale=0.01, digits=4):
    d, day = ask("wb_%s_%s" % (code, iso), "https://api.worldbank.org/v2/country/%s/indicator/%s?format=json&per_page=100" % (iso, code))
    have = {int(r["date"]): r["value"] for r in d[1]}
    values = [None if have.get(y) is None else have[y] * scale for y in range(a, b + 1)]
    return series(kind, unit, 12, "%d-01" % a, values, BANK, "https://data.worldbank.org/indicator/%s?locations=%s" % (code, iso), code, day, digits)


def bls(a, b, second="LNS14000000"):
    ids = ["CUUR0000SA0", second]
    d, day = ask("bls_%d" % a, "https://api.bls.gov/publicAPI/v1/timeseries/data/", {"seriesid": ids, "startyear": str(a), "endyear": str(b)})
    out = {}
    for s in d["Results"]["series"]:
        out[s["seriesID"]] = {"%s-%s" % (x["year"], x["period"][1:]): float(x["value"]) for x in s["data"] if x["period"] != "M13" and x["value"] != "-"}
    return out[ids[0]], out[ids[1]], day


def euro(kind, unit, table, query, a, b, digits=4):
    d, day = ask("eurostat_%s_%s" % (table, kind), "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/%s?format=JSON&%s" % (table, query))
    index = d["dimension"]["time"]["category"]["index"]
    have = {k: d["value"].get(str(i)) for k, i in index.items()}
    values = [None if have.get(k) is None else have[k] / 100 for k in months(a, b)]
    return series(kind, unit, 1, a, values, "Eurostat", "https://ec.europa.eu/eurostat/databrowser/view/%s" % table, table, day, digits)


def weimar():
    book = "Statistisches Reichsamt, Zahlen zur Geldentwertung in Deutschland 1914 bis 1923 (1925)"
    link = "https://www.statistischebibliothek.de/mir/servlets/MCRFileNodeServlet/DEMonografie_derivate_00001667/WiSta-Sonderheft-01.pdf"
    prices = [11.79, 11.47, 11.38, 11.27, 11.20, 11.67, 12.50, 13.33, 13.74, 15.04, 17.75, 19.28, 20.41, 24.49, 28.97, 34.36, 38.03, 41.47, 53.92, 77.65, 133.19, 220.66, 446.10, 685.06, 1120.27, 2643, 2854, 2954, 3816, 7650, 37651, 586045, 15.0e6, 3657e6, 657e9, 1247e9]
    notes = [12.98, 13.20, 13.25, 13.38, 13.47, 13.99, 14.28, 14.64, 15.64, 16.44, 18.00, 20.26, 20.50, 21.26, 23.15, 24.84, 26.78, 29.78, 33.48, 41.66, 54.79, 79.85, 126.77, 213.38, 329.4, 582.6, 913.2, 1088.1, 1424.0, 2865.4, 7231.1, 110180.9, 4653114.6, 412.7e6, 65953.6e6, 81809.8e6]
    worth = [5473.5, 5813.6, 6009.9, 6125.2, 6248.9, 6215.4, 6068.9, 4634.0, 4593.2, 4057.4, 3198.5, 3526.3, 3395.0, 3144.4, 2585.9, 2372.2, 2517.0, 2571.4, 2020.5, 1316.8, 1158.3, 856.3, 668.5, 878.2, 718.0, 633.2, 1133.9, 1267.3, 1058.0, 897.2, 586.9, 708.4, 1179.4, 353.1, 551.7, 393.6]
    day = "2026-12-26"
    return [
        series("prices", "index", 1, "1921-01", prices, book, link, "p. 33, cost of living in paper marks, 1913/14 = 1", day, 2),
        series("money", "index", 1, "1921-01", notes, book, link, "pp. 46-47, currency in circulation at the end of the month, 1913 = 1", day, 2),
        series("real_money", "index", 1, "1921-01", worth, book, link, "pp. 46-47, currency in circulation, million gold marks by the wholesale index", day, 1),
    ]


def easing():
    return [
        mirror("balance", "level", "FED/H41/RESPPA_N.WW", "2007-01", "2025-05", "Federal Reserve, H.4.1, total assets, million dollars", digits=0),
        mirror("inflation", "rate", "BIS/WS_LONG_CPI/M.US.771", "2007-01", "2025-05", BIS + "consumer prices", 0.01),
    ]


def volcker():
    cpi, jobless, day = bls(1977, 1986)
    span = months("1978-01", "1986-12")
    before = lambda k: "%04d%s" % (int(k[:4]) - 1, k[4:])
    site = "https://data.bls.gov/timeseries/"
    return [
        mirror("policy_rate", "rate", "FED/H15/RIFSPFF_N.M", "1978-01", "1986-12", "Federal Reserve, H.15, effective federal funds rate", 0.01),
        series("inflation", "rate", 1, "1978-01", [cpi[k] / cpi[before(k)] - 1 for k in span], "US Bureau of Labor Statistics, CPI-U, change over 12 months", site + "CUUR0000SA0", "CUUR0000SA0", day, 4),
        series("unemployment", "rate", 1, "1978-01", [jobless[k] / 100 for k in span], "US Bureau of Labor Statistics, unemployment rate", site + "LNS14000000", "LNS14000000", day, 4),
    ]


def sterling():
    return [
        mirror("dollar", "level", "BIS/WS_XRU/M.GB.GBP.A", "1990-01", "1995-12", BIS + "pounds per US dollar, monthly average"),
        mirror("mark", "level", "BIS/WS_XRU/M.DE.EUR.A", "1990-01", "1995-12", BIS + "German currency per US dollar in euro at the fixed rate, monthly average"),
        mirror("policy_rate", "rate", "BIS/WS_CBPOL/M.GB", "1990-01", "1995-12", BIS + "central bank policy rates", 0.01),
        mirror("inflation", "rate", "BIS/WS_LONG_CPI/M.GB.771", "1990-01", "1995-12", BIS + "consumer prices", 0.01),
        bank("unemployment", "rate", "SL.UEM.TOTL.ZS", "GBR", 1991, 1996),
        bank("growth", "rate", "NY.GDP.MKTP.KD.ZG", "GBR", 1990, 1996),
    ]


def argentina():
    return [
        mirror("dollar", "level", "BIS/WS_XRU/M.AR.ARS.A", "1999-01", "2004-12", BIS + "pesos per US dollar, monthly average"),
        mirror("inflation", "rate", "BIS/WS_LONG_CPI/M.AR.771", "1999-01", "2004-12", BIS + "consumer prices", 0.01),
        bank("unemployment", "rate", "SL.UEM.TOTL.ZS", "ARG", 1998, 2005),
        bank("growth", "rate", "NY.GDP.MKTP.KD.ZG", "ARG", 1998, 2005),
    ]


def greece():
    return [
        euro("bond_yield", "rate", "irt_lt_mcby_m", "geo=EL&int_rt=MCBY&sinceTimePeriod=2006-01", "2007-01", "2019-12"),
        euro("unemployment", "rate", "une_rt_m", "geo=EL&s_adj=SA&age=TOTAL&sex=T&unit=PC_ACT&sinceTimePeriod=2004-01", "2007-01", "2019-12"),
        bank("growth", "rate", "NY.GDP.MKTP.KD.ZG", "GRC", 2007, 2019),
    ]


def poland():
    return [
        mirror("inflation", "rate", "BIS/WS_LONG_CPI/M.PL.771", "1990-01", "1996-12", BIS + "consumer prices", 0.01),
        bank("unemployment", "rate", "SL.UEM.TOTL.ZS", "POL", 1991, 1998),
        bank("growth", "rate", "NY.GDP.MKTP.KD.ZG", "POL", 1991, 1998),
    ]


def houses():
    out = [mirror("house_prices_" + n, "index", "BIS/WS_SPP/Q.%s.R.628" % c, a, b, BIS + "residential property prices, real, 2010 = 100") for n, c, a, b in [("spain", "ES", "1997-01", "2014-12"), ("japan", "JP", "1983-01", "2004-12"), ("ireland", "IE", "1997-01", "2014-12"), ("america", "US", "1997-01", "2014-12")]]
    return out + [bank("unemployment", "rate", "SL.UEM.TOTL.ZS", "ESP", 1997, 2014)]


def turkey():
    return [
        mirror("policy_rate", "rate", "BIS/WS_CBPOL/M.TR", "2020-01", "2025-05", BIS + "central bank policy rates", 0.01),
        mirror("inflation", "rate", "BIS/WS_LONG_CPI/M.TR.771", "2020-01", "2025-05", BIS + "consumer prices", 0.01),
        mirror("dollar", "level", "BIS/WS_XRU/M.TR.TRY.A", "2020-01", "2025-05", BIS + "lira per US dollar, monthly average"),
    ]


def washers():
    everything, machines, day = bls(2016, 2021, "CUUR0000SS30021")
    span = months("2017-01", "2019-12")
    site = "https://data.bls.gov/timeseries/"
    who = "US Bureau of Labor Statistics, CPI-U, "
    return [
        series("machines", "index", 1, "2017-01", [machines[k] for k in span], who + "laundry equipment", site + "CUUR0000SS30021", "CUUR0000SS30021", day, 3),
        series("everything", "index", 1, "2017-01", [everything[k] for k in span], who + "all items", site + "CUUR0000SA0", "CUUR0000SA0", day, 3),
    ]


def oil():
    cpi, jobless, day = bls(1971, 1977)
    span = months("1972-01", "1976-12")
    before = lambda k: "%04d%s" % (int(k[:4]) - 1, k[4:])
    site = "https://data.bls.gov/timeseries/"
    return [
        mirror("crude", "level", "WB/commodity_prices/FCRUDE_PETRO-1W", "1972-01", "1976-12", "World Bank, Commodity Price Data, crude oil, average of the year, dollars a barrel", digits=2),
        series("inflation", "rate", 1, "1972-01", [cpi[k] / cpi[before(k)] - 1 for k in span], "US Bureau of Labor Statistics, CPI-U, change over 12 months", site + "CUUR0000SA0", "CUUR0000SA0", day, 4),
        series("unemployment", "rate", 1, "1972-01", [jobless[k] / 100 for k in span], "US Bureau of Labor Statistics, unemployment rate", site + "LNS14000000", "LNS14000000", day, 4),
    ]


def banks():
    cpi, jobless, day = bls(2006, 2012)
    span = months("2007-01", "2012-12")
    site = "https://data.bls.gov/timeseries/"
    return [
        series("unemployment", "rate", 1, "2007-01", [jobless[k] / 100 for k in span], "US Bureau of Labor Statistics, unemployment rate", site + "LNS14000000", "LNS14000000", day, 4),
        mirror("loans", "index", "FED/H8/B1020NCBAM", "2007-01", "2012-12", "Federal Reserve, H.8, loans and leases of commercial banks", digits=1),
        bank("growth", "rate", "NY.GDP.MKTP.KD.ZG", "USA", 2007, 2012),
    ]


CASES = {"weimar": weimar, "easing": easing, "volcker": volcker, "sterling": sterling, "argentina": argentina, "greece": greece, "poland": poland, "houses": houses, "turkey": turkey, "washers": washers, "oil": oil, "banks": banks}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or CASES:
        rows = CASES[name]()
        (OUT / (name + ".json")).write_text(json.dumps({"id": name, "series": rows}, ensure_ascii=False, indent=1) + "\n")
        for r in rows:
            v = [x for x in r["values"] if x is not None]
            print(name, r["id"], r["from"], len(r["values"]), "missing", len(r["values"]) - len(v), "first", v[0], "top", max(v), "last", v[-1])


main()

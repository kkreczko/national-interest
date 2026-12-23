"""Pobiera wskaźniki Banku Światowego (CC BY 4.0) równolegle do data/raw/wb."""
import json, sys, urllib.request, concurrent.futures as cf, pathlib
OUT = pathlib.Path(__file__).resolve().parent.parent / "data/raw/wb"
IND = """NY.GDP.MKTP.CD NY.GDP.PCAP.PP.CD SP.POP.TOTL SP.POP.0014.TO.ZS SP.POP.65UP.TO.ZS SP.URB.TOTL.IN.ZS
SP.DYN.TFRT.IN SP.DYN.LE00.IN SP.DYN.CBRT.IN SP.DYN.CDRT.IN SM.POP.NETM FP.CPI.TOTL.ZG SL.UEM.TOTL.ZS SL.TLF.TOTL.IN SL.TLF.CACT.ZS
SL.AGR.EMPL.ZS SL.IND.EMPL.ZS SL.SRV.EMPL.ZS NV.AGR.TOTL.ZS NV.IND.TOTL.ZS NV.IND.MANF.ZS NV.SRV.TOTL.ZS
NE.EXP.GNFS.ZS NE.IMP.GNFS.ZS NE.CON.GOVT.ZS NE.CON.PRVT.ZS NE.GDI.TOTL.ZS GC.DOD.TOTL.GD.ZS GC.TAX.TOTL.GD.ZS GC.REV.XGRT.GD.ZS GC.XPN.TOTL.GD.ZS
MS.MIL.XPND.GD.ZS MS.MIL.TOTL.P1 SE.XPD.TOTL.GD.ZS SH.XPD.GHED.GD.ZS SE.TER.ENRR SE.SEC.ENRR GB.XPD.RSDV.GD.ZS IP.PAT.RESD TX.VAL.TECH.MF.ZS
IT.NET.USER.ZS SI.POV.GINI FI.RES.TOTL.CD NY.GDP.MKTP.KD.ZG NY.GDP.TOTL.RT.ZS NY.GDP.PETR.RT.ZS NY.GDP.NGAS.RT.ZS NY.GDP.MINR.RT.ZS NY.GDP.COAL.RT.ZS
AG.LND.ARBL.ZS AG.LND.FRST.ZS AG.PRD.CREL.MT PA.NUS.FCRF FS.AST.PRVT.GD.ZS CM.MKT.LCAP.GD.ZS BX.KLT.DINV.WD.GD.ZS EG.ELC.ACCS.ZS IS.RRS.TOTL.KM IS.SHP.GOOD.TU
GOV_WGI_CC.EST GOV_WGI_GE.EST GOV_WGI_PV.EST GOV_WGI_RL.EST GOV_WGI_RQ.EST GOV_WGI_VA.EST""".split()
def get(ind):
    u = f"https://api.worldbank.org/v2/country/all/indicator/{ind}?mrnev=1&format=json&per_page=400"
    if ind.endswith(".EST"): u += "&source=3"
    for _ in range(4):
        try:
            d = json.load(urllib.request.urlopen(u, timeout=40))
            rows = d[1] or []
            (OUT / f"{ind}.json").write_text(json.dumps({r["countryiso3code"]: [r["date"], r["value"]] for r in rows if r["countryiso3code"]}))
            return ind, len(rows)
        except Exception as e: err = e
    return ind, f"BŁĄD {err}"
OUT.mkdir(parents=True, exist_ok=True)
with cf.ThreadPoolExecutor(6) as ex:
    res = list(ex.map(get, IND))
print("ok", sum(isinstance(n, int) and n > 50 for _, n in res), "/", len(res)); print([r for r in res if not (isinstance(r[1], int) and r[1] > 50)])

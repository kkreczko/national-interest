"""Buduje data/world/countries.json z Banku Światowego, IMF, OWID, FAOSTAT, EBC i profili z world_countries.py. Poziom wartości: styczeń 2027."""
import collections, csv, io, json, math, pathlib, re, statistics as st, sys, zipfile
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import world_countries as W
ROOT = pathlib.Path(__file__).resolve().parent.parent; RAW = ROOT / "data/raw"; OUT = ROOT / "data/world"; OUT.mkdir(exist_ok=True)
INDS = {i["id"]: i for i in json.load(open(ROOT / "data/industries.json"))}; GOODS = {g["id"] for g in json.load(open(ROOT / "data/goods.json"))}
prof = W.parse(); ISOS = sorted(prof)
wb_code = {"KOS": "XKX"}; imf_code = {"KOS": "UVK", "PSE": "WBG"}; owid_code = {"KOS": "OWID_KOS"}
FOLD = {"CHN": ["HKG", "MAC"], "USA": ["PRI", "VIR", "GUM", "ASM", "MNP"], "DNK": ["GRL", "FRO"], "FRA": ["NCL", "PYF"], "NLD": ["ABW", "CUW"], "GBR": ["IMN", "BMU", "CYM", "CHI", "GIB", "TCA", "VGB"]}
def wb(n):
    try: return json.load(open(RAW / f"wb/{n}.json"))
    except FileNotFoundError: return {}
def imf(n): return json.load(open(RAW / f"imf/{n}.json"))["values"][n]
WBI = dict(gdp="NY.GDP.MKTP.CD", ppp="NY.GDP.PCAP.PP.CD", population="SP.POP.TOTL", pop_0_14="SP.POP.0014.TO.ZS", pop_65p="SP.POP.65UP.TO.ZS", urban="SP.URB.TOTL.IN.ZS", fertility="SP.DYN.TFRT.IN", life_exp="SP.DYN.LE00.IN",
    birth_rate="SP.DYN.CBRT.IN", death_rate="SP.DYN.CDRT.IN", net_migration="SM.POP.NETM", inflation="FP.CPI.TOTL.ZG", unemployment="SL.UEM.TOTL.ZS", labor_force="SL.TLF.TOTL.IN", emp_agr="SL.AGR.EMPL.ZS", emp_ind="SL.IND.EMPL.ZS",
    emp_srv="SL.SRV.EMPL.ZS", va_agr="NV.AGR.TOTL.ZS", va_ind="NV.IND.TOTL.ZS", va_manuf="NV.IND.MANF.ZS", va_srv="NV.SRV.TOTL.ZS", exports_gdp="NE.EXP.GNFS.ZS", imports_gdp="NE.IMP.GNFS.ZS", gov_cons="NE.CON.GOVT.ZS",
    priv_cons="NE.CON.PRVT.ZS", invest="NE.GDI.TOTL.ZS", debt_gdp="GC.DOD.TOTL.GD.ZS", tax_gdp="GC.TAX.TOTL.GD.ZS", gov_rev_gdp="GC.REV.XGRT.GD.ZS", gov_exp_gdp="GC.XPN.TOTL.GD.ZS", mil_gdp="MS.MIL.XPND.GD.ZS", mil_personnel="MS.MIL.TOTL.P1",
    edu_gdp="SE.XPD.TOTL.GD.ZS", health_gdp="SH.XPD.GHED.GD.ZS", tertiary="SE.TER.ENRR", secondary="SE.SEC.ENRR", rnd_gdp="GB.XPD.RSDV.GD.ZS", patents="IP.PAT.RESD", hightech_exp="TX.VAL.TECH.MF.ZS", internet="IT.NET.USER.ZS", gini="SI.POV.GINI",
    reserves_musd="FI.RES.TOTL.CD", growth="NY.GDP.MKTP.KD.ZG", arable="AG.LND.ARBL.ZS", forest="AG.LND.FRST.ZS", credit_gdp="FS.AST.PRVT.GD.ZS", mktcap_gdp="CM.MKT.LCAP.GD.ZS",
    corruption="GOV_WGI_CC.EST", gov_eff="GOV_WGI_GE.EST", stability="GOV_WGI_PV.EST", rule_of_law="GOV_WGI_RL.EST", reg_quality="GOV_WGI_RQ.EST", voice="GOV_WGI_VA.EST")
RAWWB = {k: wb(v) for k, v in WBI.items()}; IMF = {k: imf(k) for k in "NGDPD NGDP_RPCH PPPPC PCPIPCH PCPIEPCH LUR GGXWDG_NGDP LP rev exp".split()}
WGI = "corruption gov_eff stability rule_of_law reg_quality voice".split(); RAWN = "population labor_force mil_personnel patents net_migration fertility life_exp".split()
INTENS = {"mil_personnel": "population", "patents": "population", "labor_force": "population", "reserves_musd": "gdp_musd", "net_migration": "population"}  # szacowane przez natężenie
def conv(k, v): return (max(-2.5, min(2.5, v)) + 2.5) / 5 if k in WGI else v if k in RAWN else v / 1000 if k.endswith("_rate") else v / 1e6 if k == "reserves_musd" else v / 100
# Ręczne wartości: brak danych, dane przedawnione lub zmiana po dacie danych (źródło: opisane w SOURCES.md). Klucz -> {iso: wartość}
MAN = dict(
 gdp_musd=dict(PRK=30000, CUB=48000, ERI=2900, SYR=24000, AFG=18500, YEM=17500, LBN=36000, SSD=6500, VAT=300, MCO=11500, LIE=9200, SOM=13500, PSE=16500, BTN=3700, SMR=2350),
 gdp_pc_ppp=dict(PRK=2000, CUB=9500, ERI=1700, SYR=4200, AFG=2250, YEM=1700, LBN=13500, SSD=900, VAT=90000, MCO=270000, LIE=210000, PSE=4800),
 population=dict(VAT=900, UKR=39.0e6, TWN=23.15e6, PSE=5.35e6), net_migration=dict(UKR=150000, SYR=350000, SDN=-150000, POL=20000, CZE=25000, DEU=250000, TUR=-50000, LTU=8000, EST=1000, LVA=-2000, ROU=-20000, BGR=5000, HUN=10000, SVK=0, AUT=35000, HRV=8000, MDA=-20000, RUS=60000, BLR=-10000, TWN=5000, VAT=0, LBN=-40000, VEN=-60000),
 inflation=dict(PRK=.12, CUB=.13, ERI=.06, SYR=.12, AFG=.02, YEM=.2, LBN=.13, SSD=.45, VAT=.02, MCO=.02, LIE=.01, IRN=.52, UKR=.085, RUS=.058, TUR=.26, ARG=.25, VEN=2.2),
 growth=dict(PRK=.02, CUB=-.02, ERI=.029, SYR=.05, AFG=.02, YEM=.005, LBN=.02, SSD=.05, VAT=0, MCO=.02, LIE=.012),
 unemployment=dict(PRK=.04, CUB=.03, UKR=.105, ERI=.06, TWN=.034, KOS=.11, AFG=.14, SYR=.14, LBN=.2, YEM=.17, VAT=.0, MCO=.02, LIE=.02, SMR=.045, AND=.017),
 debt_gdp=dict(PRK=.05, CUB=.9, ERI=2.1, SYR=.6, AFG=.08, YEM=.75, LBN=1.6, SOM=.07, SSD=.5, VAT=0, MCO=0, LIE=.005, IRN=.39, VEN=1.6),
 labor_force=dict(UKR=14.8e6, TWN=12.05e6, KOS=.62e6, AND=48000, MCO=57000, LIE=42000, SMR=24000, VAT=900, RUS=75.5e6),
 gov_rev_gdp=dict(TWN=.17, PRK=.8, CUB=.45, UKR=.41, IRN=.13, VEN=.17, SYR=.12, ERI=.3, KOS=.3, SOM=.05, AFG=.17, YEM=.07, LBN=.16, SSD=.3, VAT=.9, AND=.38, MCO=.19, LIE=.22, SMR=.24, RUS=.355, ARE=.27, QAT=.27, KWT=.5, SAU=.26, OMN=.27, BHR=.17, TKM=.13, IND=.2, CHN=.258, USA=.305),
 gov_exp_gdp=dict(TWN=.17, PRK=.8, CUB=.52, UKR=.63, IRN=.18, VEN=.21, SYR=.14, ERI=.33, KOS=.32, SOM=.09, AFG=.18, YEM=.1, LBN=.16, SSD=.32, VAT=1.0, AND=.36, MCO=.18, LIE=.19, SMR=.25, RUS=.385, ARE=.25, QAT=.27, KWT=.57, SAU=.31, OMN=.27, BHR=.25, TKM=.13, IND=.275, CHN=.342, USA=.375),
 tax_gdp=dict(TWN=.135, RUS=.29, SAU=.09, ARE=.07, QAT=.05, KWT=.015, OMN=.07, BHR=.05, IRN=.07, IRQ=.02, LBY=.02, NGA=.08, DZA=.12, AGO=.1, NOR=.41, CHN=.2, USA=.27, IND=.185, UKR=.33, PRK=.08, SOM=.04, CUB=.35, TKM=.1, AZE=.15, VEN=.09, COG=.1, GNQ=.05, GAB=.11, BRN=.02, TLS=.05, KAZ=.17),
 mil_gdp=dict(UKR=.36, RUS=.073, POL=.048, LTU=.054, LVA=.049, EST=.052, DEU=.028, SWE=.028, DNK=.035, NOR=.033, FIN=.026, NLD=.025, FRA=.0215, GBR=.0245, ITA=.02, ESP=.02, BEL=.02, PRT=.02, CZE=.021, GRC=.031, ROU=.025, ISR=.075, TWN=.031, JPN=.0185, KOR=.025, IRN=.045, PRK=.25, CUB=.03, ERI=.1, SYR=.04, AFG=.03, TKM=.02, UZB=.02, ARE=.045, QAT=.05, YEM=.05, VEN=.01, SOM=.06, LIE=0, MCO=0, SMR=0, AND=0, VAT=0, ISL=.002, CRI=0, PAN=0, KOS=.018, VNM=.018, LAO=.002, BTN=.01, SUR=.012, CAN=.02, BLR=.021, SAU=.072),
 mil_personnel=dict(UKR=880000, RUS=1450000, POL=218000, DEU=185000, FRA=203000, GBR=138000, ITA=165000, USA=1320000, CHN=2035000, IND=1475000, ISR=175000, IRN=610000, TUR=355000, KOR=450000, PRK=1280000, JPN=223000, TWN=165000, SWE=26000, FIN=24000, KOS=3700, LTU=24000, LVA=9000, EST=7800, ROU=70000, GRC=133000,
     SYR=100000, AFG=170000, AND=0, LIE=0, MCO=0, SMR=80, VAT=110, ISL=0, CRI=0, PAN=0, MMR=250000, DNK=16000, NLD=43000, ESP=122000, CZE=28000, HUN=32000, BLR=48000, CHE=22000, AUT=22000, BEL=24000, NOR=25000, SRB=28000, BGR=37000, PRT=24000, SAU=257000, ARE=63000, QAT=17000, KWT=17000, BHR=8200, OMN=42000, CAN=65000, BRA=367000, KAZ=39000, LBY=32000, PSE=30000),
 reserves_musd=dict(RUS=740000, IRN=24000, TWN=600000, VEN=10500, SYR=300, AFG=4000, PRK=5000, CUB=5000, UKR=59000, LBN=36000, YEM=1200, ERI=200, SSD=70, VAT=50, MCO=100, LIE=8000, AND=400, SMR=700, KOS=1500, TKM=30000, SOM=250, ZWE=900, SDN=300, PSE=1500),
 gini=dict(PRK=.35, CUB=.38, TWN=.34, SAU=.42, KWT=.38, BHR=.38, OMN=.31, QAT=.41, AND=.31, SGP=.38, LIE=.3, MCO=.35, SMR=.3, VAT=.1, NZL=.33, AFG=.3, ERI=.4, LBY=.35, HKG=.5, BHS=.45, CHN=.37),
 tertiary=dict(TWN=.87, PRK=.27), secondary=dict(TWN=.98, PRK=.93), rnd_gdp=dict(TWN=.041, PRK=.01, LIE=.055, VEN=.003), patents=dict(TWN=18500, PRK=2500, VAT=0), hightech_exp=dict(TWN=.62, PRK=.02),
 internet=dict(TWN=.955, PRK=.01, VAT=.95), credit_gdp=dict(TWN=1.6, IRN=.6, RUS=.58, PRK=.1, CAN=1.25, VEN=.1, UKR=.17), mktcap_gdp=dict(TWN=2.6, UKR=.03, RUS=.27, PRK=0, CUB=0, AFG=0, ALB=0, KOS=0, MDA=.0, AND=0, ERI=0, SOM=0, BIH=.2, GBR=1.05, FRA=1.0, SWE=1.7, DNK=1.1, FIN=1.0, ITA=.42, NOR=.8, LVA=.01, LTU=.06, EST=.12, NLD=1.7, BEL=.7, PRT=.32, BLR=.02, VAT=0, MCO=0, SMR=0, LIE=.4, CZE=.35, SVK=.03, BGR=.15, MNE=.4, MKD=.25, SRB=.06, ALG=0),
 edu_gdp=dict(TWN=.045, PRK=.05, LIE=.026, MCO=.012, VAT=.05), health_gdp=dict(TWN=.045, PRK=.03, KOS=.03, VAT=.05),
 pop_0_14=dict(TWN=.115, VAT=.02), pop_65p=dict(TWN=.205, VAT=.3), urban=dict(TWN=.80, VAT=1), fertility=dict(TWN=.79, VAT=0.05), life_exp=dict(TWN=80.9, VAT=84), birth_rate=dict(TWN=.0049, VAT=0), death_rate=dict(TWN=.0088, VAT=.01),
 emp_agr=dict(TWN=.045, KOS=.05, AND=.005, UKR=.145, VAT=0), emp_ind=dict(TWN=.35, KOS=.27, AND=.12, UKR=.235, VAT=.05), emp_srv=dict(TWN=.605, KOS=.68, AND=.875, UKR=.62, VAT=.95),
 va_agr=dict(TWN=.013, PRK=.21, CUB=.03, VAT=0), va_ind=dict(TWN=.39, PRK=.37, VAT=.05), va_manuf=dict(TWN=.35, PRK=.22, CHN=.245, VAT=.02, CAN=.09, ISR=.11), va_srv=dict(TWN=.597, PRK=.42, VAT=.95),
 exports_gdp=dict(TWN=.72, PRK=.06, AFG=.1, VAT=.3, CUB=.12, ERI=.2, SYR=.12, YEM=.08), imports_gdp=dict(TWN=.58, PRK=.1, AFG=.45, VAT=.3, CUB=.16, ERI=.27, SYR=.3, YEM=.45), gov_cons=dict(TWN=.125, PRK=.35, VAT=.8, CUB=.33), priv_cons=dict(TWN=.45, PRK=.44, VAT=.1, CUB=.6), invest=dict(TWN=.285, PRK=.25, VAT=.1, CUB=.11),
 arable=dict(TWN=.165, VAT=0, KOS=.27), forest=dict(TWN=.607, VAT=0, KOS=.42),
 stability=dict(IRN=.12, VEN=.25))
MANR = {(i, k) for k, d in MAN.items() for i in d}
ne = {f["properties"]["ADM0_A3"]: f["properties"] for f in json.load(open(RAW / "ne/ne_10m_admin_0_countries.geojson"))["features"]}
ne["PSE"] = ne.get("PSE") or ne.get("PSX"); ne["SSD"] = ne.get("SSD") or ne.get("SDS")
NAMES = {"USA": ("Stany Zjednoczone", "United States"), "KOS": ("Kosowo", "Kosovo"), "TWN": ("Tajwan", "Taiwan"), "PSE": ("Palestyna", "Palestine"), "CHN": ("Chiny", "China"), "GBR": ("Wielka Brytania", "United Kingdom"), "COD": ("Demokratyczna Republika Konga", "DR Congo"), "COG": ("Kongo", "Republic of the Congo"),
    "SWZ": ("Eswatini", "Eswatini"), "MKD": ("Macedonia Północna", "North Macedonia"), "CIV": ("Wybrzeże Kości Słoniowej", "Ivory Coast"), "FSM": ("Mikronezja", "Micronesia"), "VAT": ("Watykan", "Vatican City"), "CZE": ("Czechy", "Czechia"), "TUR": ("Turcja", "Türkiye"), "TLS": ("Timor Wschodni", "East Timor"), "CPV": ("Republika Zielonego Przylądka", "Cape Verde"),
    "KOR": ("Korea Południowa", "South Korea"), "PRK": ("Korea Północna", "North Korea"), "RUS": ("Rosja", "Russia"), "NLD": ("Holandia", "Netherlands"), "BHS": ("Bahamy", "Bahamas"), "SRB": ("Serbia", "Serbia"), "TZA": ("Tanzania", "Tanzania"), "STP": ("Wyspy Świętego Tomasza i Książęca", "São Tomé and Príncipe"), "BLR": ("Białoruś", "Belarus"),
    "ARE": ("Zjednoczone Emiraty Arabskie", "United Arab Emirates"), "SYR": ("Syria", "Syria"), "VCT": ("Saint Vincent i Grenadyny", "Saint Vincent and the Grenadines"), "KNA": ("Saint Kitts i Nevis", "Saint Kitts and Nevis"), "IRL": ("Irlandia", "Ireland"), "MDA": ("Mołdawia", "Moldova"), "FRA": ("Francja", "France"), "MMR": ("Mjanma", "Myanmar")}
CONT = {"MUS": "Africa", "SYC": "Africa", "MDV": "Asia", "CYP": "Europe", "TUR": "Asia"}
PAL = ["#c9705f", "#d9a05b", "#c9b85c", "#8fae5d", "#5f9e6e", "#58a39b", "#5e93b8", "#6f7fbf", "#9271b5", "#b76a9c", "#a98467", "#7d9a8c", "#b88a8a"]
COL = dict(POL="#d6455b", DEU="#8a8f98", RUS="#4f8f5a", USA="#4a78c2", CHN="#d9a441", FRA="#3f5fae", GBR="#c44f4f", UKR="#e3c64a", IND="#e08b45", JPN="#c98fa3", TUR="#a5473f", BRA="#57a65a", CAN="#c76d62", IRN="#6f9f86", SAU="#7aa35a", ITA="#6fae7f", ESP="#d9ba55", KOR="#6d79c9", ISR="#7fb2dc", SWE="#5d86c4", NOR="#a86464", AUT="#d8c7bd")
def look(k, i):
    c = wb_code.get(i, i); v = RAWWB[k].get(c)
    return None if not v or v[1] is None or int(v[0]) < 2012 else float(v[1])
def im(k, i, f=lambda a, b: (a + b) / 2):
    d = IMF[k].get(imf_code.get(i, i), {}); a, b = d.get("2026"), d.get("2027")
    return f(a, b) if a is not None and b is not None else None
E = {i: {} for i in ISOS}; EST = {i: set() for i in ISOS}
for i in ISOS:
    e = E[i]
    # ludność: połowa 2025 -> styczeń 2027 (1,5 roku)
    p = look("population", i); mig = MAN["net_migration"].get(i, look("net_migration", i) or 0)
    if p: e["population"] = p * (1 + ((look("birth_rate", i) or 10) - (look("death_rate", i) or 8)) / 1000 + max(-.02, min(.02, mig / p))) ** 1.5
    g = im("NGDPD", i, lambda a, b: math.sqrt(a * b) * 1000)
    if g is None and look("gdp", i): g = look("gdp", i) / 1e6 * (1 + max(-.02, min(.06, (look("growth", i) or 2) / 100)) + .022) ** 1.5; EST[i].add("gdp_musd")
    if g: e["gdp_musd"] = g
    for x in FOLD.get(i, []):
        if p and RAWWB["population"].get(x): e["population"] += RAWWB["population"][x][1]
        gx = IMF["NGDPD"].get(x, {}).get("2026"); gx = gx * 1000 if gx else (RAWWB["gdp"].get(x) or [0, 0])[1] / 1e6
        if g: e["gdp_musd"] += gx
    q = im("PPPPC", i) or (look("ppp", i) or 0) * 1.07
    if q: e["gdp_pc_ppp"] = q
    a, b = IMF["PCPIEPCH"].get(imf_code.get(i, i), {}).get("2026"), IMF["PCPIPCH"].get(imf_code.get(i, i), {}).get("2027")
    inf = (a + b) / 200 if a is not None and b is not None else None
    e["inflation"] = inf if inf is not None else (look("inflation", i) / 100 if look("inflation", i) is not None else None)
    gr = IMF["NGDP_RPCH"].get(imf_code.get(i, i), {}).get("2027"); e["growth"] = gr / 100 if gr is not None else None
    u = im("LUR", i); e["unemployment"] = u / 100 if u is not None else (look("unemployment", i) / 100 if look("unemployment", i) is not None else None)
    d = im("GGXWDG_NGDP", i); e["debt_gdp"] = d / 100 if d is not None else (look("debt_gdp", i) / 100 if look("debt_gdp", i) else None)
    for k, m in (("gov_rev_gdp", "rev"), ("gov_exp_gdp", "exp")):
        s = {y: v for y, v in IMF[m].get(imf_code.get(i, i), {}).items() if v is not None and int(y) >= 2018}
        v = s[max(s)] / 100 if s else None; e[k] = v if v is not None else (look(k, i) / 100 if look(k, i) is not None else None)
    for k in WBI:
        if k in ("gdp", "ppp", "population", "inflation", "growth", "unemployment", "debt_gdp", "gov_rev_gdp", "gov_exp_gdp"): continue
        v = look(k, i); e[k] = conv(k, v) if v is not None else None
    # podatki razem ze składkami: dane BŚ obejmują tylko rząd centralny, więc bierzemy większą z wartości BŚ i 0,85 dochodów sektora publicznego
    if e.get("gov_rev_gdp"): e["tax_gdp"] = max(e.get("tax_gdp") or 0, .85 * e["gov_rev_gdp"]) if e["gov_rev_gdp"] < .75 else (e.get("tax_gdp") or .1); EST[i].add("tax_gdp")
    if e.get("tertiary"): e["tertiary"] = min(1.0, e["tertiary"])
    if e.get("secondary"): e["secondary"] = min(1.0, e["secondary"])
for k, d in MAN.items():
    for i, v in d.items():
        if i in E: E[i][k] = v; EST[i].add(k)
# kursy walut: PKB z IMF przeliczamy na kurs z grudnia 2026 (jednostka gry = 1 USD ze stycznia 2027)
ecb = dict(re.findall(r"currency='(\w+)' rate='([\d.]+)'", (RAW / "ecb/eurofxref-daily.xml").read_text())); usd = float(ecb["USD"]); fxw = wb("PA.NUS.FCRF"); lcu = wb("NY.GDP.MKTP.CN")
def ecbrate(c):
    if c == "USD": return 1.0
    if c == "EUR": return 1 / usd
    if c in ecb: return float(ecb[c]) / usd
    p = dict(XOF=655.957, XAF=655.957, BAM=1.95583, CVE=110.265, KMF=491.97, STN=24.5, MKD=61.6, RSD=117.2, ALL=0, BND=float(ecb["SGD"]))
    return p[c] / usd if p.get(c) else None
HARD = dict(AED=3.6725, SAR=3.75, QAR=3.64, BHD=.376, OMR=.3845, KWD=.3065, JOD=.709, XCD=2.7, BSD=1, BBD=2, BZD=2, PAB=1, DJF=177.721, IQD=1310, TMT=3.5, MVR=15.42)
for a, b, m in (("NAD", "ZAR", 1), ("LSL", "ZAR", 1), ("SZL", "ZAR", 1), ("BTN", "INR", 1), ("NPR", "INR", 1.6)): HARD[a] = float(ecb[b]) / usd * m
FXR = {}
for i in ISOS:
    c = prof[i]["cur"]; r = ecbrate(c); k = imf_code.get(i, i); v = lcu.get(wb_code.get(i, i))
    gy = [IMF[n].get(k, {}) for n in ("NGDP_RPCH", "PCPIPCH")]; loc = None
    if v and v[1] and v[0] in ("2024", "2025") and i not in MAN["gdp_musd"] and all(g.get("2026") is not None and g.get("2027") is not None for g in gy):
        f = lambda y: (1 + gy[0][y] / 100) * (1 + gy[1][y] / 100)
        loc = v[1] / 1e6 * (f("2025") if v[0] == "2024" else 1) * f("2026") * math.sqrt(f("2027"))
    imp = loc / E[i]["gdp_musd"] if loc else None  # kurs wynikający z danych IMF
    if r and loc and i not in ("USA",) and .6 < imp / r < 1.6:
        own = E[i]["gdp_musd"]; base = im("NGDPD", i, lambda a, b: math.sqrt(a * b) * 1000) or own; E[i]["gdp_musd"] = loc / r + (own - base); EST[i].add("gdp_musd")
    if c in HARD: FXR[i] = (HARD[c], False); continue
    FXR[i] = (r, False) if r else (imp, True) if imp and c not in ("IRR", "VES", "ARS", "SYP", "LBP", "SDG", "SSP", "YER") and (c not in W.FX or .7 < imp / W.FX[c] < 1.4) else (W.FX.get(c) or (fxw.get(wb_code.get(i, i)) or [0, None])[1], True)
# braki: mediana 7 najbliższych państw pod względem dochodu, z premią za ten sam region
FIELDS = ["gdp_musd", "gdp_pc_ppp"] + [k for k in WBI if k not in ("gdp", "ppp")]
def dist(i, j):
    a, b = E[i]["gdp_pc_ppp"], E[j]["gdp_pc_ppp"]; n, m = ne[i], ne[j]
    return abs(math.log(a / b)) + (0 if n["SUBREGION"] == m["SUBREGION"] else .4 if n["REGION_UN"] == m["REGION_UN"] else .9)
for i in ISOS:
    for k in ("gdp_musd", "population", "gdp_pc_ppp"): assert E[i].get(k), (i, k)
MISS = {}
for i in ISOS:
    for k in FIELDS:
        if E[i].get(k) is None:
            c = sorted((j for j in ISOS if j != i and E[j].get(k) is not None and (j, k) not in MISS and j not in ("VAT",)), key=lambda j: dist(i, j))[:7]
            r = INTENS.get(k); v = st.median(E[j][k] / (E[j][r] if r else 1) for j in c) * (E[i][r] if r else 1)
            MISS[i, k] = v; EST[i].add(k)
for (i, k), v in MISS.items(): E[i][k] = v
for i in ISOS:
    e = E[i]; s = e["emp_agr"] + e["emp_ind"] + e["emp_srv"]
    for k in ("emp_agr", "emp_ind", "emp_srv"): e[k] /= s
    s = e["va_agr"] + e["va_ind"] + e["va_srv"]
    for k in ("va_agr", "va_ind", "va_srv", "va_manuf"): e[k] /= s
    e["va_manuf"] = min(e["va_manuf"], e["va_ind"] * .95)
    # tożsamość PKB: C + G + I + X - M = 1; różnicę dzielimy między inwestycje i spożycie prywatne
    d = 1 - (e["priv_cons"] + e["gov_cons"] + e["invest"] + e["exports_gdp"] - e["imports_gdp"])
    if abs(d) > .02: EST[i] |= {"priv_cons", "invest"}
    di = max(-.4 * e["invest"], min(d * .4, .5 * e["invest"])); e["invest"] += di; e["priv_cons"] += d - di
    if e["priv_cons"] < .15: x = .15 - e["priv_cons"]; e["priv_cons"] = .15; e["imports_gdp"] += x; EST[i].add("imports_gdp")
    e["labor_force"] = min(e["labor_force"], e["population"] * .72)
    e["unemployment"] = min(e["unemployment"], .45); e["birth_rate"] = max(e["birth_rate"], .004); e["fertility"] = max(e["fertility"], .6); e["gini"] = max(e["gini"], .2); e["pop_0_14"] = max(e["pop_0_14"], .08)
    e["population"] = round(e["population"]); 
# energia
ow = {}
for r in csv.DictReader(open(RAW / "energy/owid_energy.csv")):
    if r["iso_code"] and int(r["year"]) >= 2019: ow.setdefault(r["iso_code"], {})[int(r["year"])] = r
def last(i, k):
    for y in sorted(ow.get(owid_code.get(i, i), {}), reverse=True):
        v = ow[owid_code.get(i, i)][y][k]
        if v not in ("", None): return float(v)
MIXK = dict(coal="coal_electricity", gas="gas_electricity", oil="oil_electricity", nuclear="nuclear_electricity", hydro="hydro_electricity", wind="wind_electricity", solar="solar_electricity", other="other_renewable_electricity")
MANMIX = {"AND": (.1, dict(hydro=.85, solar=.05, other=.1)), "LIE": (.09, dict(hydro=.8, solar=.2)), "KOS": (6.4, dict(coal=.9, hydro=.03, wind=.05, solar=.02)), "LSO": (.5, dict(hydro=.97, solar=.03)), "MCO": (.02, dict(other=1)), "SMR": (.01, dict(solar=1)), "VAT": (.001, dict(solar=1)), "FSM": (.07, dict(oil=.9, solar=.1)), "MHL": (.08, dict(oil=.95, solar=.05)), "PLW": (.09, dict(oil=.8, solar=.2)), "TUV": (.01, dict(oil=.7, solar=.3))}
MANFOS = dict(crude_oil_twh=dict(TKM=140, PNG=20, NER=60, GNQ=45, TCD=85, SSD=60, COG=155, GAB=130, TTO=30, DNK=40, UKR=22, BHR=110, CIV=30, GHA=80, SEN=55, CUB=25, BOL=12, TUR=80, POL=11, ROU=33, HUN=11, HRV=6, SRB=9, ALB=7, DEU=18, FRA=6, NLD=6, ESP=.1, AUT=6, NZL=6, JPN=2, PAK=40, MNG=9, BLR=19, UZB=35, BRN=50, TLS=5, PHL=5, MMR=3, SVK=.1, CZE=.8, GRC=.5, LTU=.3, BGR=.3, BLZ=.3, TWN=.02, SUR=9, GTM=3, MRT=1, NOR=1060, QAT=870),
               natural_gas_twh=dict(MOZ=60, GNQ=55, COG=8, AGO=50, GHA=28, CIV=22, CMR=22, TZA=22, SEN=22, MRT=15, TUN=12, HUN=16, HRV=6, SRB=3, SVK=.5, AUT=5, CZE=2, FRA=.2, ESP=.5, IRL=11, BGR=.2, SVN=.1, ALB=.5, JPN=20, NZL=28, CHL=11, CUB=8, JOR=2, TLS=1, PNG=120, YEM=1, BRB=.1, GEO=.1, TUR=25, SWZ=0, TWN=1, MKD=0, BLR=.7, SYR=30, PHL=15, ISR=265, RUS=6150, ZAF=1),
               coal_twh=dict(MOZ=125, BWA=20, ZWE=30, ZMB=5, TZA=8, NGA=2, NER=2, MWI=.5, SWZ=1, LAO=45, KGZ=14, TJK=8, MMR=3, AFG=14, PRK=130, BIH=32, SRB=68, KOS=22, MKD=10, MNE=5, GRC=12, ROU=22, BGR=32, SVN=5, SVK=.8, HUN=8, ALB=.1, GBR=1, NOR=1, EST=18, GEO=2, IRN=12, NPL=.1, BGD=5, CHL=2, PER=2, VEN=3, BRA=22, ARG=.5, MEX=20, NZL=15, JPN=4, KOR=6, PHL=70, ESP=0, ETH=4, MYS=20, PAK=65, MDG=.1, BTN=1))
prod = {}
for i in ISOS:
    if i in MANMIX: el, mix = MANMIX[i][0], MANMIX[i][1]; EST[i].add("production")
    else:
        v = {k: max(0, last(i, c) or 0) for k, c in MIXK.items()}; el = last(i, "electricity_generation") or sum(v.values()); s = sum(v.values()) or 1; mix = {k: x / s for k, x in v.items()}
        if not el: print("brak energii", i)
    if i == "UKR": EST[i].add("production")
    mix = {k: round(mix.get(k, 0), 4) for k in MIXK}; b = max(mix, key=mix.get); mix[b] = round(mix[b] + 1 - sum(mix.values()), 4)
    f = {k: (max(0, last(i, c) or 0) or MANFOS[k].get(i, 0)) for k, c in (("crude_oil_twh", "oil_production"), ("natural_gas_twh", "gas_production"), ("coal_twh", "coal_production"))}
    prod[i] = {k: round(v, 3) for k, v in f.items()} | {"electricity_twh": round(el, 3), "mix": mix}
# kopaliny
mins = {i: {} for i in ISOS}
for g, t in W.MINERALS.items():
    s = W.shares(t); T = sum(s.values())
    for i, v in s.items(): mins[i][g] = v / T
for g, k in (("crude_oil", "crude_oil_twh"), ("natural_gas", "natural_gas_twh"), ("coal", "coal_twh")):
    T = sum(p[k] for p in prod.values())
    for i in ISOS:
        if prod[i][k] / T > 1e-6: mins[i][g] = prod[i][k] / T
agg = {i: E[i]["population"] ** .5 * (E[i]["gdp_pc_ppp"] * E[i]["population"]) ** .5 * E[i]["invest"] for i in ISOS}; T = sum(agg.values())
for i in ISOS: mins[i]["aggregates"] = agg[i] / T
# uprawy
m49 = {}
for a, p in ne.items():
    t = a if a in prof else {x: k for k, v in FOLD.items() for x in v}.get(a)
    if t and p.get("ISO_N3_EH", "-99") != "-99": m49[p["ISO_N3_EH"]] = t
m49 |= {"156": "CHN", "158": "TWN", "728": "SSD", "275": "PSE", "250": "FRA", "578": "NOR", "446": "CHN", "344": "CHN", "254": "FRA", "312": "FRA", "474": "FRA", "638": "FRA", "630": "USA", "540": "FRA", "234": "DNK"}
GR = {15: ("cereals", 1), 56: ("cereals", .85), 44: ("cereals", .85), 83: ("cereals", .85), 79: ("cereals", 1), 75: ("cereals", .9), 71: ("cereals", .8), 97: ("cereals", .85), 89: ("cereals", 1), 92: ("cereals", 1), 101: ("cereals", 1), 103: ("cereals", 1), 27: ("rice", 1), 236: ("oilseeds", 1), 270: ("oilseeds", 1.1), 267: ("oilseeds", 1.1), 242: ("oilseeds", 1.6), 254: ("oilseeds", .32), 289: ("oilseeds", 3), 260: ("oilseeds", 1.3), 249: ("oilseeds", .4), 333: ("oilseeds", 1.1),
      1735: ("fruit_veg", 1), 1738: ("fruit_veg", 1.2), 1720: ("fruit_veg", .35), 1729: ("fruit_veg", 6), 1726: ("fruit_veg", 1.2), 156: ("sugar_crops", .75), 157: ("sugar_crops", 1), 328: ("cotton_fibers", 1), 780: ("cotton_fibers", .6), 773: ("cotton_fibers", 1), 656: ("coffee_cocoa", 4), 661: ("coffee_cocoa", 5), 667: ("coffee_cocoa", .5), 836: ("rubber", 1), 1806: ("livestock", 5), 1807: ("livestock", 5.5), 1808: ("livestock", 1.8), 1055: ("livestock", 2), 1035: ("livestock", 2.4), 1780: ("livestock", .42), 1783: ("livestock", 1.5)}
TEA = {667}
crops = {}
def fao(name, sel, elem, crop=None):
    z = zipfile.ZipFile(RAW / f"fao/{name}.zip"); f = f"{name}_E_All_Data_(Normalized).csv"; best = {}
    for r in csv.DictReader(io.TextIOWrapper(z.open(f), "utf-8", errors="replace")):
        it = int(r["Item Code"])
        if it in sel and r["Element"] == elem and int(r["Year"]) >= 2021 and r["Unit"] in ("t", "m3", "m³"):
            a = m49.get(r["Area Code (M49)"].strip("'").zfill(3))
            if a in prof and int(r["Area Code"]) < 5000 and r["Area Code"] != "351": best.setdefault((a, r["Area Code"], it), []).append(float(r["Value"] or 0))
    for (a, _, it), v in best.items():
        g, w = sel[it]; crops.setdefault(g, {}); crops[g][a] = crops[g].get(a, 0) + w * sum(v[-3:]) / len(v[-3:])
fao("Production_Crops_Livestock", GR, "Production"); fao("Forestry", {1865: ("timber", 1), 1864: ("timber", .12)}, "Removals quantity")
fish = {i: (json.load(open(RAW / "wb/ER.FSH.PROD.MT.json")).get(wb_code.get(i, i)) or [0, 0])[1] or 0 for i in ISOS}; fish["TWN"] = 9.5e5; fish["NOR"] *= 1.5; crops["fish"] = {i: v for i, v in fish.items() if v}
for g, d in crops.items():
    T = sum(d.values()); crops[g] = {i: v / T for i, v in d.items() if v / T > 2e-6}
# rynki nielegalne
ill = {i: {} for i in ISOS}
for g, t in W.ILLEGAL.items():
    s = W.shares(t); T = sum(s.values()); rest = {i: E[i]["population"] * prof[i]["shadow"]["organized_crime"] for i in ISOS if i not in s} if g != "opiates" and g != "cocaine" else {}
    extra = {"cannabis": .13, "synthetic_drugs": .05, "illicit_arms": .06}.get(g, 0); R = sum(rest.values()) or 1
    for i in ISOS: ill[i][g] = round((s.get(i, 0) / T) * (1 - extra) + extra * rest.get(i, 0) / R, 6)
out = []
for i in ISOS:
    p = prof[i]; n = ne[i]; c = p["cur"]; r, est = FXR[i]; assert r, (i, c)
    if est: EST[i].add("currency.per_usd")
    e = E[i]; ind = {k: (round(e[k]) if k in ("population", "labor_force", "mil_personnel", "patents", "net_migration") else round(e[k], 1) if k in ("gdp_musd", "gdp_pc_ppp", "reserves_musd") else round(e[k], 5)) for k in FIELDS}
    sp = {k: max(.05, min(8.0, v)) for k, v in p["spec"].items() if INDS[k]["sector"] != "mining"}
    nm = NAMES.get(i) or (n["NAME_PL"], n["NAME_EN"])
    out.append(dict(iso3=i, iso2={"KOS": "XK"}.get(i, n["ISO_A2_EH"]), name_pl=nm[0], name_en=nm[1], tier="Full" if i in W.FULL else "Simple", continent=CONT.get(i, n["CONTINENT"]), capital_region="", currency=dict(code=c, name_pl=W.CUR[c][0], name_en=W.CUR[c][1], per_usd=float(f"{r:.6g}")),
        color=COL.get(i) or PAL[int(n["MAPCOLOR13"]) - 1], blocs=p["blocs"], nuclear=i in W.NUCLEAR, ind=ind, production=prod[i], minerals={g: float(f"{v:.5g}") for g, v in sorted(mins[i].items())}, crops={g: float(f"{d[i]:.5g}") for g, d in sorted(crops.items()) if i in d},
        specialties=sp, shadow={k: v for k, v in p["shadow"].items() if k == "share_gdp"} | ill[i] | {k: v for k, v in p["shadow"].items() if k != "share_gdp"}, estimated=sorted(EST[i] | {"minerals", "shadow", "specialties"})))
old = {}
f = OUT / "countries.json"
if f.exists(): old = {c["iso3"]: c["capital_region"] for c in json.load(open(f))}
for c in out: c["capital_region"] = old.get(c["iso3"], "") or f"{c['iso3']}-00"
f.write_text("[\n" + ",\n".join(json.dumps(c, ensure_ascii=False) for c in out) + "\n]\n")
if __name__ == "__main__":
    print(len(out), "państw", collections.Counter(c["tier"] for c in out), "braków uzupełnionych", len(MISS))
    print("PKB świata [mld]", round(sum(c["ind"]["gdp_musd"] for c in out) / 1000), "ludność [mln]", round(sum(c["ind"]["population"] for c in out) / 1e6))

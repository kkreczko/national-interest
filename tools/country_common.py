import json, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent; RAW = ROOT / "data/raw"
wb_code = {"KOS": "XKX"}; imf_code = {"KOS": "UVK", "PSE": "WBG"}; owid_code = {"KOS": "OWID_KOS"}
FOLD = {"CHN": ["HKG", "MAC"], "USA": ["PRI", "VIR", "GUM", "ASM", "MNP"], "DNK": ["GRL", "FRO"], "FRA": ["NCL", "PYF"], "NLD": ["ABW", "CUW"], "GBR": ["IMN", "BMU", "CYM", "CHI", "GIB", "TCA", "VGB"]}
WBI = dict(gdp="NY.GDP.MKTP.CD", ppp="NY.GDP.PCAP.PP.CD", population="SP.POP.TOTL", pop_0_14="SP.POP.0014.TO.ZS", pop_65p="SP.POP.65UP.TO.ZS", urban="SP.URB.TOTL.IN.ZS", fertility="SP.DYN.TFRT.IN", life_exp="SP.DYN.LE00.IN",
    birth_rate="SP.DYN.CBRT.IN", death_rate="SP.DYN.CDRT.IN", net_migration="SM.POP.NETM", inflation="FP.CPI.TOTL.ZG", unemployment="SL.UEM.TOTL.ZS", labor_force="SL.TLF.TOTL.IN", emp_agr="SL.AGR.EMPL.ZS", emp_ind="SL.IND.EMPL.ZS",
    emp_srv="SL.SRV.EMPL.ZS", va_agr="NV.AGR.TOTL.ZS", va_ind="NV.IND.TOTL.ZS", va_manuf="NV.IND.MANF.ZS", va_srv="NV.SRV.TOTL.ZS", exports_gdp="NE.EXP.GNFS.ZS", imports_gdp="NE.IMP.GNFS.ZS", gov_cons="NE.CON.GOVT.ZS",
    priv_cons="NE.CON.PRVT.ZS", invest="NE.GDI.TOTL.ZS", debt_gdp="GC.DOD.TOTL.GD.ZS", tax_gdp="GC.TAX.TOTL.GD.ZS", gov_rev_gdp="GC.REV.XGRT.GD.ZS", gov_exp_gdp="GC.XPN.TOTL.GD.ZS", mil_personnel="MS.MIL.TOTL.P1",
    edu_gdp="SE.XPD.TOTL.GD.ZS", health_gdp="SH.XPD.GHED.GD.ZS", tertiary="SE.TER.ENRR", secondary="SE.SEC.ENRR", rnd_gdp="GB.XPD.RSDV.GD.ZS", patents="IP.PAT.RESD", hightech_exp="TX.VAL.TECH.MF.ZS", internet="IT.NET.USER.ZS", gini="SI.POV.GINI",
    reserves_musd="FI.RES.TOTL.CD", growth="NY.GDP.MKTP.KD.ZG", arable="AG.LND.ARBL.ZS", forest="AG.LND.FRST.ZS", credit_gdp="FS.AST.PRVT.GD.ZS", mktcap_gdp="CM.MKT.LCAP.GD.ZS",
    corruption="GOV_WGI_CC.EST", gov_eff="GOV_WGI_GE.EST", stability="GOV_WGI_PV.EST", rule_of_law="GOV_WGI_RL.EST", reg_quality="GOV_WGI_RQ.EST", voice="GOV_WGI_VA.EST")
WGI = "corruption gov_eff stability rule_of_law reg_quality voice".split(); RAWN = "population labor_force mil_personnel patents net_migration fertility life_exp".split()
INTENS = {"mil_personnel": "population", "patents": "population", "labor_force": "population", "reserves_musd": "gdp_musd", "net_migration": "population"}
def conv(k, v): return (max(-2.5, min(2.5, v)) + 2.5) / 5 if k in WGI else v if k in RAWN else v / 1000 if k.endswith("_rate") else v / 1e6 if k == "reserves_musd" else v / 100
GR = {15: ("cereals", 1), 56: ("cereals", .85), 44: ("cereals", .85), 83: ("cereals", .85), 79: ("cereals", 1), 75: ("cereals", .9), 71: ("cereals", .8), 97: ("cereals", .85), 89: ("cereals", 1), 92: ("cereals", 1), 101: ("cereals", 1), 103: ("cereals", 1), 27: ("rice", 1), 236: ("oilseeds", 1), 270: ("oilseeds", 1.1), 267: ("oilseeds", 1.1), 242: ("oilseeds", 1.6), 254: ("oilseeds", .32), 289: ("oilseeds", 3), 260: ("oilseeds", 1.3), 249: ("oilseeds", .4), 333: ("oilseeds", 1.1),
      1735: ("fruit_veg", 1), 1738: ("fruit_veg", 1.2), 1720: ("fruit_veg", .35), 1729: ("fruit_veg", 6), 1726: ("fruit_veg", 1.2), 156: ("sugar_crops", .75), 157: ("sugar_crops", 1), 328: ("cotton_fibers", 1), 780: ("cotton_fibers", .6), 773: ("cotton_fibers", 1), 656: ("coffee_cocoa", 4), 661: ("coffee_cocoa", 5), 667: ("coffee_cocoa", .5), 836: ("rubber", 1), 1806: ("livestock", 5), 1807: ("livestock", 5.5), 1808: ("livestock", 1.8), 1055: ("livestock", 2), 1035: ("livestock", 2.4), 1780: ("livestock", .42), 1783: ("livestock", 1.5)}
MIXK = dict(coal="coal_electricity", gas="gas_electricity", oil="oil_electricity", nuclear="nuclear_electricity", hydro="hydro_electricity", wind="wind_electricity", solar="solar_electricity", other="other_renewable_electricity")
def m49_map(ne, prof):
    m49 = {}
    for a, p in ne.items():
        t = a if a in prof else {x: k for k, v in FOLD.items() for x in v}.get(a)
        if t and p.get("ISO_N3_EH", "-99") != "-99": m49[p["ISO_N3_EH"]] = t
    m49 |= {"156": "CHN", "158": "TWN", "728": "SSD", "275": "PSE", "250": "FRA", "578": "NOR", "446": "CHN", "344": "CHN", "254": "FRA", "312": "FRA", "474": "FRA", "638": "FRA", "630": "USA", "540": "FRA", "234": "DNK"}
    return m49
UNREPORTED = {"PRK", "CUB", "SYR", "ERI", "AFG", "YEM", "SOM", "SSD", "VEN"}


def guessed(start, iso, book):
    return ["mil_gdp"] if iso in UNREPORTED and f"given.{start}.{iso}" in book["sources"]["estimate"] else []


def mark_guessed(data, book):
    base = {}
    for start in ("2027", "2000", "2008", "2014", "2022"):
        path = data / ("world/countries.json" if start == "2027" else f"scenarios/{start}/countries.json")
        text = path.read_text().split("\n")
        for n, line in enumerate(text):
            body, tail = line.removesuffix(","), "," * line.endswith(",")
            if body[:1] not in ("{", '"') or len(body) < 2: continue
            whole = body[0] == "{"
            row = json.loads(body if whole else "{" + body + "}")
            iso, state = (row["iso3"], row) if whole else next(iter(row.items()))
            if state is None: continue
            state.pop("guessed", None)
            marks = guessed(start, iso, book)
            if whole:
                base[iso] = marks
                if marks: state["guessed"] = marks
            elif marks != base.get(iso, []):
                late = {k: state.pop(k) for k in ("specialties", "name_pl", "name_en") if k in state}
                state["guessed"] = marks
                state.update(late)
            out = json.dumps(row, ensure_ascii=False)
            text[n] = (out if whole else out[1:-1]) + tail
        path.write_text("\n".join(text))

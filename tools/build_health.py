import json, math, pathlib, statistics, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/health"
STARTS = [2000, 2008, 2014, 2022, 2027]
FIELDS = {
    "comm": ("SH.DTH.COMM.ZS", 0.01, 6), "ncd": ("SH.DTH.NCOM.ZS", 0.01, 6), "injury": ("SH.DTH.INJR.ZS", 0.01, 6), "suicide": ("SH.STA.SUIC.P5", 1.0, 6), "road": ("SH.STA.TRAF.P5", 1.0, 8),
    "under5": ("SH.DYN.MORT", 0.001, 5), "smoke": ("SH.PRV.SMOK", 0.01, 12), "alcohol": ("SH.ALC.PCAP.LI", 1.0, 12), "pm25": ("EN.ATM.PM25.MC.M3", 1.0, 10), "diabetes": ("SH.STA.DIAB.ZS", 0.01, 30),
    "measles": ("SH.IMM.MEAS", 0.01, 5), "dpt": ("SH.IMM.IDPT", 0.01, 5), "hiv": ("SH.DYN.AIDS.ZS", 0.01, 5), "art": ("SH.HIV.ARTC.ZS", 0.01, 5), "tb": ("SH.TBS.INCD", 0.01, 5), "tbfound": ("SH.TBS.DTEC.ZS", 0.01, 5),
    "malaria": ("SH.MLR.INCD.P3", 1.0, 6), "hunger": ("SN.ITK.DEFC.ZS", 0.01, 6), "doctors": ("SH.MED.PHYS.ZS", 1.0, 25), "nurses": ("SH.MED.NUMW.P3", 1.0, 25), "water": ("SH.H2O.BASW.ZS", 0.01, 8), "toilets": ("SH.STA.BASS.ZS", 0.01, 8),
    "pocket": ("SH.XPD.OOPC.CH.ZS", 0.01, 8),
}
ZERO = {"malaria": 0.0, "hiv": 0.001, "art": 0.4, "hunger": 0.025}

def series(code):
    out = {}
    for r in json.loads((RAW / "wb" / f"{code}.json").read_text())[1] or []:
        if r["countryiso3code"] and r["value"] is not None: out.setdefault(r["countryiso3code"], {})[int(r["date"])] = float(r["value"])
    return out

def near(s, year, reach):
    best = min(s, key=lambda y: (abs(y - year), -y), default=None)
    return s[best] if best is not None and abs(best - year) <= reach else None

def incomes(year):
    if year == 2027: return {c["iso3"]: c["ind"]["gdp_pc_ppp"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    return {k: v["ind"]["gdp_pc_ppp"] for k, v in json.loads((ROOT / f"data/scenarios/{year}/countries.json").read_text()).items() if v}

def main():
    raw = {k: series(code) for k, (code, _, _) in FIELDS.items()}
    kcal = {}
    for line in (RAW / "owid/daily-per-capita-caloric-supply.csv").read_text().splitlines()[1:]:
        cell = line.rsplit(",", 3)
        if len(cell) == 4 and cell[1]: kcal.setdefault(cell[1], {})[int(cell[2])] = float(cell[3])
    out, gaps = {"fields": list(FIELDS) + ["kcal"], "starts": {}}, {}
    for start in STARTS:
        money = incomes(start)
        table = {iso: {} for iso in money}
        year = min(start, 2024)
        for k, (_, unit, reach) in FIELDS.items():
            for iso in money:
                v = near(raw[k].get(iso, {}), year, reach)
                if v is not None: table[iso][k] = v * unit
        for iso in money:
            v = near(kcal.get(iso, {}), year, 8)
            if v is not None: table[iso]["kcal"] = v
        for k in out["fields"]:
            known = [(math.log(money[i]), t[k]) for i, t in table.items() if k in t]
            for iso, t in table.items():
                if k in t: continue
                gaps.setdefault(str(start), {}).setdefault(k, []).append(iso)
                if k in ZERO: t[k] = ZERO[k]; continue
                x = math.log(money[iso])
                t[k] = statistics.median(v for _, v in sorted(known, key=lambda q: abs(q[0] - x))[:15])
        for t in table.values():
            s = t["comm"] + t["ncd"] + t["injury"]
            for k in ("comm", "ncd", "injury"): t[k] /= s
        out["starts"][str(start)] = {iso: [float(f"{t[k]:.4g}") for k in out["fields"]] for iso, t in table.items()}
    out["filled"] = {y: {k: len(v) for k, v in g.items()} for y, g in gaps.items()}
    text = json.dumps(out, separators=(",", ":")).replace('},"', '},\n"').replace('],"', '],\n"')
    (ROOT / "data/society/health.json").write_text(text + "\n")
    print(len(text), json.dumps(out["filled"]))

if __name__ == "__main__": main()

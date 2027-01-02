import json, pathlib
R = pathlib.Path(__file__).resolve().parent.parent
C = {c["iso3"]: c for c in json.load(open(R / "data/world/countries.json"))}
bloc = lambda b: [k for k, c in C.items() if b in c["blocs"]]
rel = {}
def r(txt, v):
    for p in txt.split():
        a, b = p.split("-")
        for x in b.split("/"):
            assert a in C and x in C, p
            rel["-".join(sorted((a, x)))] = v
WEST = sorted(set(bloc("EU")) | {"USA", "GBR", "CAN", "NOR", "ISL", "CHE", "JPN", "AUS", "NZL", "KOR", "UKR"})
for a in WEST:
    for b in WEST:
        if a < b: rel[f"{a}-{b}"] = 48
for a in bloc("EU"):
    for b in bloc("EU"):
        if a < b: rel[f"{a}-{b}"] = 62
for a in WEST:
    rel["-".join(sorted((a, "RUS")))] = -68; rel["-".join(sorted((a, "PRK")))] = -62; rel["-".join(sorted((a, "IRN")))] = -52; rel["-".join(sorted((a, "BLR")))] = -48; rel["-".join(sorted((a, "CHN")))] = -12
r("RUS-UKR", -98); r("USA-RUS", -45); r("USA-IRN", -88); r("ISR-IRN", -97); r("USA-CHN", -42); r("USA-PRK", -65); r("KOR-PRK", -78); r("JPN-PRK", -80); r("CHN-TWN", -72); r("USA-TWN", 58); r("JPN-CHN", -45); r("IND-PAK", -82); r("IND-CHN", -28)
r("HUN-RUS SVK-RUS", -12); r("SRB-RUS", 48); r("SRB-KOS", -84); r("SRB-CHN", 45); r("HUN-UKR", -30); r("HUN-CHN", 25); r("POL-RUS EST-RUS LVA-RUS LTU-RUS", -84); r("POL-BLR LTU-BLR", -66); r("POL-UKR", 42); r("POL-USA", 66); r("DEU-FRA", 72); r("POL-DEU", 44); r("GBR-USA", 72); r("CAN-USA", 34); r("DNK-USA", 18); r("AUS-USA NZL-USA", 62); r("GBR-CAN GBR-AUS GBR-NZL CAN-AUS", 74)
r("USA-ISR", 76); r("DEU-ISR", 42); r("ESP-ISR IRL-ISR", -30); r("TUR-ISR", -62); r("ISR-SAU", -12); r("ISR-ARE ISR-BHR", 22); r("ISR-PSE", -90); r("ISR-LBN ISR-SYR", -70); r("ISR-YEM", -78); r("EGY-ISR JOR-ISR", -8); r("SAU-IRN", -40); r("ARE-IRN BHR-IRN KWT-IRN", -42); r("QAT-IRN OMN-IRN", 8); r("SAU-USA ARE-USA QAT-USA KWT-USA BHR-USA", 48); r("OMN-USA", 32)
r("SAU-ARE", 32); r("SAU-QAT QAT-ARE", 34); r("SAU-KWT SAU-BHR", 72); r("SAU-PAK", 62); r("TUR-GRC", -32); r("TUR-CYP", -72); r("TUR-ARM", -28); r("TUR-AZE", 84); r("ARM-AZE", -46); r("TUR-USA", 20); r("TUR-RUS", 14); r("TUR-QAT", 62); r("GRC-CYP", 88); r("GRC-ISR CYP-ISR", 40)
r("RUS-BLR", 86); r("RUS-CHN", 62); r("RUS-PRK", 74); r("RUS-IRN", 58); r("CHN-PRK", 52); r("CHN-IRN", 42); r("CHN-PAK", 74); r("RUS-IND", 46); r("RUS-KAZ", 40); r("RUS-ARM", -5); r("RUS-GEO", -42); r("RUS-MDA", -58); r("ROU-MDA", 84); r("ROU-RUS", -66); r("RUS-VEN RUS-CUB RUS-NIC RUS-SYR", 30); r("USA-CUB", -66); r("USA-VEN", -25); r("COL-VEN", -28); r("GUY-VEN", -58)
r("IND-USA", 28); r("IND-FRA IND-JPN", 48); r("IND-RUS", 46); r("BRA-USA", 0); r("BRA-CHN", 38); r("BRA-ARG", 22); r("MEX-USA", 14); r("JPN-USA", 70); r("KOR-USA", 66); r("KOR-JPN", 30); r("PHL-USA", 56); r("PHL-CHN", -46); r("VNM-CHN", -14); r("VNM-USA", 24); r("THA-KHM", -58); r("AFG-PAK", -56); r("AFG-USA", -52); r("ETH-ERI", -62); r("ETH-EGY", -46); r("COD-RWA", -76); r("DZA-MAR", -66); r("SDN-ARE", -52)
r("BIH-SRB", -14); r("HRV-SRB", -16); r("ALB-KOS", 90); r("ALB-SRB", -22); r("KOS-USA", 62); r("MNE-SRB", 26); r("BGR-MKD", -14); r("NOR-SWE NOR-DNK SWE-FIN DNK-SWE", 88); r("BEL-NLD BEL-LUX", 86); r("CZE-SVK", 74); r("ESP-PRT", 84); r("AND-ESP AND-FRA", 80); r("AUT-DEU", 80); r("EST-FIN EST-LVA LVA-LTU", 86); r("POL-LTU POL-CZE", 72)
for a in bloc("GCC"):
    for b in bloc("GCC"):
        k = "-".join(sorted((a, b)))
        if a < b and k not in rel: rel[k] = 60
T = []
t = lambda kind, m, name=None: T.append(dict(kind=kind, members=m if isinstance(m, list) else m.split(), name=name))
t("Alliance", bloc("NATO"), "NATO"); t("DefensePact", bloc("CSTO"), "CSTO"); t("DefensePact", bloc("EU"), "EU"); t("CustomsUnion", bloc("EU"), "EU"); t("CustomsUnion", bloc("EAEU"), "EAEU"); t("DefensePact", bloc("GCC"), "GCC"); t("CustomsUnion", bloc("GCC"), "GCC"); t("CustomsUnion", "ARG BRA PRY URY", "Mercosur"); t("CustomsUnion", "BWA LSO NAM SWZ ZAF", "SACU")
t("FreeTrade", sorted(set(bloc("EU")) | set(bloc("EFTA")))); t("FreeTrade", "USA CAN MEX", "USMCA"); t("IntelSharing", "USA GBR CAN AUS NZL", "Five Eyes"); T[-1]["scope"] = "all"
for p in "USA JPN|USA KOR|USA PHL|USA AUS|RUS BLR|TUR AZE".split("|"): t("Alliance", p)
for p in "RUS PRK|CHN PRK|PAK SAU".split("|"): t("DefensePact", p)
for e in bloc("EU"):
    for o in "GBR JPN KOR CAN UKR CHL SGP VNM NZL".split(): pass
t("FreeTrade", bloc("EU") + ["GBR"]); 
for o in "JPN KOR CAN UKR CHL SGP VNM NZL".split(): t("FreeTrade", bloc("EU") + [o])
for p in "USA ISR|USA KOR|USA AUS|CHN PAK|IND ARE|GBR JPN|GBR AUS".split("|"): t("FreeTrade" if p != "GBR JPN" else "FreeTrade", p)
t("BasingRights", "USA DEU"); t("BasingRights", "USA QAT"); t("BasingRights", "USA BHR"); t("BasingRights", "RUS SYR"); t("IntelSharing", "USA ISR")
NUKES = {"RUS": [4300, .8], "USA": [3700, .97], "CHN": [600, .9], "FRA": [290, .96], "GBR": [225, .93], "IND": [180, .82], "PAK": [170, .78], "ISR": [90, .92], "PRK": [50, .5]}
MIL = {"UKR": dict(equipment=165, training=.72, morale=.7, supplies=.66, mobilization=2), "RUS": dict(equipment=430, training=.52, morale=.52, supplies=.66, mobilization=1), "PRK": dict(equipment=70, training=.4), "ISR": dict(training=.85), "USA": dict(training=.88), "TWN": dict(equipment=90)}
TECH = "semiconductors advanced_chips chip_equipment computers telecom_equipment instruments robots machinery aircraft vehicle_parts electrical_equipment small_arms military_vehicles advanced_weapons drones warships".split()
S = []
coalition = [c for c in WEST if c not in ("CHE", "ISL", "NZL")] + ["CHE"]
for a in coalition:
    for b in ("RUS", "BLR"):
        for g in TECH: S.append([a, b, g])
    for g in ("coal", "steel", "crude_oil", "motor_fuels", "finance"):
        if not (a in ("HUN", "SVK") and g == "crude_oil") and not (a in ("JPN",) and g == "crude_oil"): S.append([a, "RUS", g])
    if a not in ("HUN", "SVK", "JPN", "KOR"): S.append([a, "RUS", "natural_gas"])
    for g in TECH + ["finance"]: S.append([a, "IRN", g])
    S.append([a, "PRK", None])
for g in ("crude_oil", "natural_gas", "motor_fuels", "plastics", "basic_chemicals", "steel"): S.append(["USA", "IRN", g])
S.append(["USA", "CUB", None])
for g in ("advanced_chips", "chip_equipment", "advanced_weapons"): S += [["USA", "CHN", g]]
for c in ("NLD", "JPN"): S += [[c, "CHN", "chip_equipment"]]
S += [["UKR", "RUS", None], ["RUS", "UKR", None], ["ISR", "IRN", None], ["IRN", "ISR", None], ["SRB", "KOS", None], ["IND", "PAK", None], ["PAK", "IND", None], ["ARM", "AZE", None], ["AZE", "ARM", None]]
W = [dict(name="war.rus_ukr", attackers=["RUS"], defenders=["UKR"], since="2022-02", goal="regions", targets=["UKR-CRI", "UKR-LUH", "UKR-DON", "UKR-ZAP", "UKR-KHE"], occupied=["UKR-CRI", "UKR-LUH", "UKR-DON"], front={"UKR-ZAP": .55, "UKR-KHE": .5, "UKR-KHA": .12, "UKR-DNI": .05, "UKR-SUM": .06}, score=12, before={'men': [1075000, 250000], 'aid': [0, 346400], 'energy': [[], [0.406, 0.429, 0.425]],
          'displaced': {'UKR': 3871.0}}, losses=[1590000, 600000], civilian=60000,
          damage={"UKR-DON": .6, "UKR-LUH": .5, "UKR-ZAP": .35, "UKR-KHE": .4, "UKR-KHA": .35, "UKR-DNI": .15, "UKR-SUM": .2, "UKR-MYK": .15, "UKR-ODE": .12, "UKR-KYI": .1, "UKR-CHN": .12, "UKR-POL": .08, "RUS-BEL": .08})]
ids = {x["id"] for x in json.load(open(R / "data/world/regions.json"))}
for w in W: assert set(w["targets"]) | set(w["front"]) | set(w["damage"]) <= ids
goods = {g["id"] for g in json.load(open(R / "data/goods.json"))}; assert all(g is None or g in goods for _, _, g in S)
GDP = json.load(open(R / "data/world/accounts.json"))["starts"]["2027"]["gdp_musd"]
UNION = [c for c in bloc("EU") if c not in ("CZE", "HUN", "SVK")]
FROM_UNION = (854.94 + 476.9) * 23999 / 997.6 + 668
MONEY = {c: FROM_UNION * GDP[c] / sum(GDP[u] for u in UNION) for c in UNION} | {"CAN": 142.7 * 23999 / 997.6, "GBR": 2000, "JPN": 453}
SUPPORT = [{"from": c, "to": "UKR", "musd": round(v, 1), "since": "2025-01", "until": "2028-01"} for c, v in MONEY.items()]
MARKS = {"relations": "", "nukes": "", "military": "", "wars": "front, score, losses and the dead of wars under way, from general knowledge"}
READ = {
        "support": "the budget support Ukraine received in 2025, millions of dollars: Treasury and Ministry of Finance of Ukraine on the Government portal: from the Union 854.94 billion hryvnias under the G7 loans and 476.9 billion of the loans of the Ukraine Facility, turned into dollars at the 24.0 billion the same table gives for 997.6 billion hryvnias, and 668 million of grants; from Canada 142.7 billion hryvnias; from Japan 453 million dollars; from the United Kingdom 1.5 billion of its 2.26 billion pounds, which the Ministry gives as about 3 billion dollars; the part of each member in what the Union pays is its part in the output of the 24 states that answer for the loan of 2026 and 2027 (Council Decision (EU) 2026/258: without Czechia, Hungary and Slovakia); the loan is borrowed on the market against the budget of the Union, which the game does not have, so the members pay it as it is paid out. The end is the end of the years that loan covers, and for the other three it is taken to be the same",
        "wars.0.before.men": "men under arms before the war, attacker first: CIA, The World Factbook, state of 17 February 2022: Russia 850 thousand in the armed forces and 200 to 250 thousand in the National Guard, taken at the middle; Ukraine 200 and 50 thousand",
        "wars.0.before.aid": "help from abroad to each side over the war so far, millions of dollars: the European Union and its members 123.1 billion of arms and 153.1 billion of money and emergency aid by 15 December 2026 (European External Action Service); the United States 19.8 billion through the Ukraine Security Assistance Initiative, 18.9 billion of stocks replaced and 31.5 billion of economic support paid out by 30 June 2026 (Special Inspector General for Operation Atlantic Resolve). The other donors are missing",
        "wars.0.before.energy": "each wave of strikes on power plants as the part of the plants standing before it that was put out: International Energy Agency, reports on Ukraine's energy security of 2024, 2025 and 2026: 13 of 32 GW in the first year (19 GW lost of 38, less the 6 GW of the occupied nuclear plant), 9 of 21 GW in the spring of 2024, 8.5 of 20 GW in the winter of 2025 and 2026. Strikes on Russia's refineries are not in it",
        "wars.0.before.displaced": "people who fled inside the country and have not gone home, thousands: UNHCR, Refugee Data Finder, middle of 2026"}
json.dump(dict(sources=dict(read=READ, second_hand={"wars.0.losses": "Russian dead and wounded from the estimate of CSIS of July 2026 as reported by the press, carried on to the end of the year at its monthly pace; the Ukrainian ones lie within the range of the same estimate"}, estimate=MARKS), relations=rel, treaties=T, nukes=NUKES, military=MIL, embargoes=S, wars=W, support=SUPPORT), open(R / "data/nations/setup.json", "w"), ensure_ascii=False)
print(len(rel), len(T), len(S))

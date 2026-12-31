import era_tables as T

TECH = "semiconductors advanced_chips chip_equipment computers telecom_equipment instruments robots machinery aircraft vehicle_parts electrical_equipment small_arms military_vehicles advanced_weapons drones warships".split()
ARMS = "small_arms military_vehicles advanced_weapons drones warships".split()
DUAL = ARMS + "semiconductors advanced_chips chip_equipment instruments nuclear_fuel".split()

STANCE = {
    2000: dict(west=50, eu=66, RUS=0, CHN=8, IRN=-22, PRK=-45, BLR=-22, IRQ=-55, SRB=-55, LBY=-30, CUB=0, SYR=-10, MMR=-35, AFG=-60),
    2008: dict(west=52, eu=68, RUS=2, CHN=10, IRN=-38, PRK=-50, BLR=-35, IRQ=20, SRB=8, LBY=5, CUB=-5, SYR=-22, MMR=-45, AFG=30),
    2014: dict(west=52, eu=66, RUS=-8, CHN=4, IRN=-38, PRK=-58, BLR=-28, IRQ=25, SRB=22, LBY=20, CUB=-2, SYR=-68, MMR=5, AFG=35),
    2022: dict(west=50, eu=62, RUS=-42, CHN=-18, IRN=-40, PRK=-60, BLR=-55, IRQ=15, SRB=15, LBY=5, CUB=-12, SYR=-60, MMR=-50, AFG=-50),
}

PAIRS = """
USA-GBR 78 76 72 72
USA-CAN 66 62 68 62
USA-AUS 64 72 70 72
USA-NZL 42 48 55 58
USA-JPN 64 68 68 72
USA-KOR 60 60 66 66
USA-FRA 48 36 54 48
USA-DEU 58 48 46 54
USA-POL 66 72 60 58
USA-ISR 74 76 64 70
USA-TUR 58 28 38 2
USA-RUS -8 -18 -28 -58
USA-CHN -4 4 -8 -44
USA-TWN 48 40 46 62
USA-PRK -58 -58 -65 -66
USA-IRN -66 -76 -58 -74
USA-IRQ -90 42 40 30
USA-AFG -62 50 42 -58
USA-CUB -68 -68 -55 -66
USA-VEN 18 -48 -46 -72
USA-LBY -68 -5 25 8
USA-SYR -35 -52 -78 -72
USA-SRB -72 -5 18 18
USA-BLR -25 -45 -38 -65
USA-IND 10 38 42 48
USA-PAK 12 40 12 0
USA-SAU 58 54 48 34
USA-EGY 58 48 25 36
USA-MEX 40 40 46 36
USA-BRA 34 36 14 22
USA-UKR 38 46 25 55
USA-GEO 40 66 58 50
USA-VNM 2 18 30 38
USA-PHL 48 48 56 34
USA-SDN -65 -58 -45 0
USA-MMR -40 -52 12 -45
USA-ZWE -10 -50 -38 -35
USA-NIC 20 -5 -10 -48
USA-BOL 28 -30 -42 5
USA-ECU 34 0 -22 28
USA-COL 52 62 58 48
USA-KOS 40 72 68 62
USA-ALB 58 72 68 66
USA-ARE 50 54 54 46
USA-QAT 42 48 44 52
USA-KWT 66 62 58 54
USA-BHR 58 58 48 50
USA-OMN 44 44 44 40
USA-YEM 10 22 32 -30
USA-ETH 38 48 42 -8
RUS-BLR 82 66 72 86
RUS-UKR 18 -8 8 -88
RUS-KAZ 62 68 72 62
RUS-ARM 68 72 66 48
RUS-AZE 8 34 34 38
RUS-GEO -28 -58 -58 -40
RUS-MDA 10 -10 -14 -28
RUS-LTU -20 -38 -42 -62
RUS-LVA -32 -35 -34 -58
RUS-EST -32 -50 -36 -60
RUS-POL -12 -24 -22 -62
RUS-CZE 0 2 2 -52
RUS-DEU 30 36 18 -30
RUS-FRA 16 28 12 -22
RUS-ITA 32 38 28 -8
RUS-GBR 6 -28 -14 -62
RUS-FIN 24 26 24 -10
RUS-GRC 34 40 34 4
RUS-CYP 40 48 48 28
RUS-BGR 5 26 16 -24
RUS-SRB 42 48 52 50
RUS-HUN 8 18 32 28
RUS-CHN 38 48 56 64
RUS-IND 58 60 60 52
RUS-IRN 34 32 36 44
RUS-SYR 40 46 68 78
RUS-IRQ 42 18 24 18
RUS-CUB 22 28 40 44
RUS-VEN 6 48 52 58
RUS-NIC 0 32 42 48
RUS-PRK 28 24 26 30
RUS-JPN -4 0 6 -18
RUS-TUR 4 34 38 22
RUS-UZB 24 52 34 48
RUS-TJK 68 60 58 60
RUS-KGZ 62 58 60 60
RUS-TKM 24 32 14 30
RUS-VNM 44 48 52 52
RUS-ISR 12 16 26 20
RUS-SAU -14 14 -18 28
RUS-AFG -76 10 8 4
UKR-POL 40 52 42 46
UKR-LTU 36 48 42 58
UKR-GEO 40 62 38 48
UKR-MDA 28 28 24 40
UKR-ROU -2 -8 6 30
UKR-HUN 30 28 24 -14
UKR-BLR 28 18 26 -45
UKR-DEU 24 28 18 34
UKR-GBR 24 34 20 60
UKR-CAN 38 42 34 60
POL-DEU 48 38 62 38
POL-CZE 58 64 68 62
POL-LTU 52 58 38 72
POL-HUN 66 68 68 52
POL-GBR 56 52 52 58
POL-BLR -8 -18 -14 -72
LTU-BLR 2 -4 0 -74
LTU-LVA 74 78 80 84
LVA-EST 76 80 82 84
EST-FIN 82 82 82 84
CZE-SVK 66 82 84 82
HUN-SVK 14 4 26 58
HUN-ROU 28 48 42 46
HUN-SRB 0 28 40 62
DEU-FRA 76 70 70 74
DEU-AUT 34 78 78 78
FRA-AUT 0 62 64 64
FRA-GBR 60 60 62 34
DEU-GBR 62 60 60 46
DEU-GRC 56 56 18 48
FRA-ITA 64 58 60 64
ESP-PRT 78 80 82 84
BEL-NLD 84 84 84 86
SWE-FIN 86 86 86 88
SWE-NOR 86 86 88 88
DNK-SWE 84 84 86 84
GRC-TUR -28 -14 -10 -48
CYP-TUR -76 -70 -68 -78
GRC-CYP 88 88 88 88
GRC-MKD -30 -34 -36 30
BGR-MKD 10 0 -10 -26
TUR-AZE 74 76 80 88
TUR-ARM -58 -52 -48 -36
ARM-AZE -84 -82 -84 -88
TUR-ISR 56 38 -34 -24
TUR-SYR -20 40 -74 -72
TUR-IRQ -8 0 -4 14
TUR-EGY 20 26 -52 -28
TUR-ARE 14 22 0 4
TUR-SAU 22 38 10 -14
TUR-QAT 18 30 52 72
TUR-IRN 0 24 14 14
TUR-UKR 24 26 28 48
TUR-GEO 38 48 52 54
SRB-HRV -44 4 12 -4
SRB-BIH -30 -8 6 -12
SRB-KOS -88 -90 -60 -72
SRB-ALB -66 -28 -12 6
SRB-MNE 24 36 28 8
SRB-CHN 40 34 40 60
SRB-GBR -72 -12 6 8
SRB-DEU -64 4 18 22
SRB-FRA -56 8 24 26
HRV-BIH 6 28 30 28
HRV-SVN 26 14 34 48
ALB-KOS 84 86 88 86
ALB-MKD 20 38 42 56
MKD-KOS 0 38 40 50
IND-PAK -78 -34 -52 -76
IND-CHN -8 4 6 -48
IND-BGD 24 10 44 46
IND-LKA 28 28 14 26
IND-NPL 38 30 32 18
IND-BTN 76 78 78 76
IND-JPN 14 44 58 66
IND-FRA 36 46 52 66
IND-GBR 38 46 46 50
IND-AUS 14 24 40 62
IND-RUS 58 60 60 52
IND-IRN 26 28 26 24
IND-ISR 36 48 54 64
IND-ARE 22 36 42 66
IND-VNM 38 42 48 52
CHN-PAK 74 78 80 80
CHN-JPN -2 -4 -64 -38
CHN-KOR 32 42 44 12
CHN-PRK 44 42 24 46
CHN-TWN -70 -58 -28 -78
CHN-VNM 4 24 -6 -4
CHN-PHL -10 24 -48 -8
CHN-AUS 20 34 28 -58
CHN-CAN 24 14 24 -48
CHN-GBR 16 28 20 -28
CHN-DEU 34 30 42 10
CHN-FRA 34 34 36 8
CHN-LTU 14 14 10 -68
CHN-IRN 30 38 42 48
CHN-SAU 22 38 42 50
CHN-BRA 28 36 44 34
CHN-KAZ 26 42 54 50
CHN-MMR 58 58 32 38
CHN-KHM 38 62 68 78
CHN-LAO 42 58 62 72
CHN-AFG -20 24 28 18
CHN-ETH 24 48 58 56
CHN-SDN 44 54 48 34
CHN-ZWE 38 54 50 54
CHN-VEN 14 44 54 48
CHN-CUB 34 40 46 48
KOR-PRK -58 -38 -72 -66
KOR-JPN 28 24 -14 -24
JPN-PRK -58 -74 -70 -74
JPN-TWN 40 40 52 66
JPN-AUS 50 58 62 74
JPN-VNM 32 42 54 60
ISR-IRN -86 -92 -92 -94
ISR-SYR -80 -78 -80 -78
ISR-LBN -66 -76 -70 -76
ISR-PSE -34 -80 -68 -80
ISR-IRQ -92 -56 -52 -52
ISR-SAU -56 -44 -32 -18
ISR-ARE -40 -26 -16 48
ISR-BHR -38 -28 -18 42
ISR-MAR 0 -14 -12 42
ISR-EGY 0 2 10 22
ISR-JOR 32 22 18 4
ISR-LBY -74 -56 -46 -36
ISR-SDN -72 -74 -66 0
ISR-DEU 48 54 50 50
ISR-FRA 28 38 28 32
IRN-IRQ -52 42 58 40
IRN-SAU 6 -20 -48 -44
IRN-ARE -14 0 -18 -18
IRN-BHR 0 -18 -44 -48
IRN-KWT 0 4 -10 -14
IRN-QAT 18 22 20 34
IRN-OMN 28 34 40 42
IRN-SYR 62 74 82 80
IRN-LBN 38 38 38 38
IRN-AFG -74 34 26 -6
IRN-PAK 0 14 6 10
IRN-ARM 50 52 50 48
IRN-AZE -18 -8 -10 -22
IRN-VEN 12 58 48 62
SAU-IRQ -74 -22 -22 24
SAU-KWT 66 66 68 70
SAU-BHR 76 76 82 80
SAU-ARE 62 58 74 50
SAU-QAT 24 24 14 40
SAU-OMN 42 42 34 50
SAU-EGY 54 46 72 64
SAU-JOR 40 54 62 54
SAU-YEM -8 34 34 -72
SAU-PAK 66 64 66 58
SAU-SYR 26 -26 -76 -30
SAU-LBN 46 32 28 -42
SAU-LBY -4 -34 10 10
SAU-MAR 48 52 58 54
ARE-QAT 44 40 14 8
ARE-EGY 46 46 74 72
ARE-YEM 14 28 30 -72
KWT-IRQ -92 4 18 30
EGY-SDN 0 24 14 44
EGY-ETH 4 0 -40 -58
EGY-LBY 38 40 14 4
EGY-QAT 28 14 -56 0
ETH-ERI -92 -78 -72 44
ETH-SDN 0 34 44 -36
ETH-SOM -18 -4 26 20
ETH-KEN 38 44 52 50
SDN-SSD -72 -12 -18 24
SDN-TCD 14 -68 24 28
SDN-UGA -52 -10 -18 24
SDN-ERI -48 28 28 -10
SSD-UGA 48 48 62 58
SSD-KEN 42 48 48 48
COD-RWA -88 -38 -56 -12
COD-UGA -76 -14 -10 30
COD-BDI -44 24 28 24
COD-AGO 60 46 38 40
COD-ZWE 62 38 34 32
COD-NAM 56 34 32 32
RWA-UGA -34 34 28 -34
RWA-BDI 32 38 18 -14
RWA-ZWE -48 0 8 14
RWA-AGO -42 8 14 28
UGA-ZWE -28 8 16 20
DZA-MAR -36 -38 -48 -78
DZA-FRA 22 26 34 -28
MAR-FRA 58 58 58 8
MAR-ESP 14 30 40 -22
AFG-PAK 60 -18 -22 18
AFG-IND -62 58 58 -18
AFG-UZB -58 22 24 14
AFG-TJK -58 28 28 -42
COL-VEN 14 -36 4 -74
COL-ECU 38 -10 28 30
VEN-CUB 40 82 84 80
VEN-BRA 34 44 48 -56
VEN-ARG 28 58 62 0
VEN-GUY -24 -8 -8 -46
VEN-BOL 24 70 72 48
VEN-ECU 26 54 58 -36
BRA-ARG 36 48 40 12
ARG-GBR 4 -20 -40 -12
ARG-URY 42 -10 22 28
CHL-BOL -20 0 -34 -34
CHL-PER 8 -4 4 34
ECU-PER 20 42 48 40
CUB-MEX 28 34 42 48
THA-KHM 22 14 6 38
THA-MMR 0 24 30 24
VNM-KHM 24 38 32 42
IDN-AUS -14 34 18 42
IDN-TLS -28 34 42 46
IDN-MYS 38 34 38 46
AUS-TLS 62 44 28 44
AUS-FRA 44 52 54 -8
KGZ-UZB -8 -2 -10 38
KGZ-TJK 8 8 -14 -42
TJK-UZB -18 -34 -30 42
KAZ-UZB 22 34 36 58
AZE-GEO 42 58 60 62
ARM-GEO 30 34 34 34
ROU-MDA 38 34 52 80
CHE-DEU 62 62 62 62
CHE-FRA 58 58 54 58
ZAF-ZWE 28 34 34 32
NGA-CMR -20 24 30 36
PER-USA 46 54 52 48
VAT-ITA 78 78 80 78
"""

TREATY = {
    2000: dict(ally="USA-JPN USA-KOR USA-AUS USA-PHL USA-THA RUS-BLR", pact="CHN-PRK SYR-IRN SRB-MNE", basing="USA-DEU USA-KWT USA-SAU USA-BHR USA-TUR RUS-ARM RUS-TJK RUS-GEO RUS-UKR RUS-CUB", intel="USA-ISR", union="SRB-MNE TUR-EU", trade="USA-ISR CHL-MEX CHL-CAN COL-MEX IND-LKA MEX-EU TUN-EU ISR-EU MAR-EU ZAF-EU"),
    2008: dict(ally="USA-JPN USA-KOR USA-AUS USA-PHL USA-THA RUS-BLR", pact="CHN-PRK SYR-IRN", basing="USA-DEU USA-KWT USA-QAT USA-BHR USA-IRQ USA-AFG USA-KGZ RUS-ARM RUS-TJK RUS-UKR RUS-SYR RUS-KGZ", intel="USA-ISR", union="TUR-EU", trade="USA-ISR USA-AUS USA-CHL USA-SGP USA-MAR USA-BHR USA-JOR CHN-PAK CHN-CHL IND-LKA MEX-EU TUN-EU ISR-EU MAR-EU EGY-EU CHL-EU ZAF-EU MKD-EU HRV-EU ALB-EU JPN-SGP JPN-MEX AUS-THA AUS-SGP RUS-UKR"),
    2014: dict(ally="USA-JPN USA-KOR USA-AUS USA-PHL USA-THA RUS-BLR TUR-AZE", pact="CHN-PRK SYR-IRN RUS-ARM", basing="USA-DEU USA-KWT USA-QAT USA-BHR USA-AFG USA-ARE RUS-ARM RUS-TJK RUS-UKR RUS-SYR RUS-KGZ FRA-MLI", intel="USA-ISR", union="TUR-EU", trade="USA-ISR USA-AUS USA-CHL USA-SGP USA-MAR USA-BHR USA-JOR USA-KOR USA-COL USA-PER USA-PAN USA-OMN CHN-PAK CHN-CHL CHN-PER CHN-NZL CHN-CRI CHN-ISL IND-LKA IND-KOR IND-JPN MEX-EU TUN-EU ISR-EU MAR-EU EGY-EU CHL-EU ZAF-EU KOR-EU PER-EU COL-EU SRB-EU MKD-EU ALB-EU MNE-EU JPN-SGP JPN-MEX JPN-CHE AUS-THA AUS-SGP RUS-UKR RUS-SRB"),
    2022: dict(ally="USA-JPN USA-KOR USA-AUS USA-PHL USA-THA RUS-BLR TUR-AZE", pact="CHN-PRK SYR-IRN RUS-ARM", basing="USA-DEU USA-KWT USA-QAT USA-BHR USA-IRQ USA-POL USA-ARE RUS-ARM RUS-TJK RUS-SYR RUS-KGZ RUS-BLR", intel="USA-ISR IND-USA", union="TUR-EU", trade="USA-ISR USA-AUS USA-CHL USA-SGP USA-MAR USA-BHR USA-JOR USA-KOR USA-COL USA-PER USA-PAN USA-OMN CHN-PAK CHN-CHL CHN-PER CHN-NZL CHN-CRI CHN-ISL CHN-AUS CHN-KOR CHN-KHM IND-LKA IND-KOR IND-JPN MEX-EU TUN-EU ISR-EU MAR-EU EGY-EU CHL-EU ZAF-EU KOR-EU PER-EU COL-EU SRB-EU MKD-EU ALB-EU MNE-EU BIH-EU UKR-EU MDA-EU GEO-EU CAN-EU JPN-EU SGP-EU VNM-EU GBR-EU GBR-JPN GBR-AUS GBR-UKR GBR-TUR JPN-SGP JPN-MEX JPN-CHE AUS-THA AUS-SGP RUS-SRB RUS-VNM"),
}


def pair(a, b): return "-".join(sorted((a, b)))


def west(y): return sorted(set(T.members(y)["EU"]) | set("USA GBR CAN NOR ISL CHE JPN AUS NZL KOR".split()) | {"POL", "CZE", "HUN"} | (set("SVK SVN EST LVA LTU".split()) if y == 2000 else set()))


def relations(y):
    t, s, eu, w = T.YEARS.index(y), STANCE[y], set(T.members(y)["EU"]), west(y)
    out = {}
    for i, a in enumerate(w):
        for b in w[i + 1:]: out[pair(a, b)] = s["eu"] if a in eu and b in eu else s["west"]
        for b, v in s.items():
            if len(b) == 3: out[pair(a, b)] = v
    gcc = T.members(y)["GCC"]
    for i, a in enumerate(gcc):
        for b in gcc[i + 1:]: out[pair(a, b)] = 60
    for l in PAIRS.strip().splitlines():
        k, *v = l.split()
        out[pair(*k.split("-"))] = int(v[t])
    return dict(sorted(out.items()))


def treaties(y):
    m, x, out = T.members(y), TREATY[y], []

    def add(kind, who, name=None): out.append(dict(kind=kind, members=list(who), name=name))
    add("Alliance", m["NATO"], "NATO")
    if m["CSTO"]: add("DefensePact", m["CSTO"], "CSTO")
    if y >= 2014: add("DefensePact", m["EU"], "EU")
    add("CustomsUnion", m["EU"], "EU")
    if m["EAEU"]: add("CustomsUnion", m["EAEU"], "EAEU")
    add("DefensePact", m["GCC"], "GCC")
    if y >= 2008: add("CustomsUnion", m["GCC"], "GCC")
    add("FreeTrade", sorted(set(m["EU"]) | set(m["EFTA"])))
    add("FreeTrade", ("USA", "CAN", "MEX"), "USMCA" if y == 2022 else "NAFTA")
    add("CustomsUnion", ("BRA", "ARG", "URY", "PRY"), "Mercosur")
    add("FreeTrade", "IDN MYS PHL SGP THA VNM BRN LAO KHM MMR".split(), "ASEAN")
    add("IntelSharing", ("USA", "GBR", "CAN", "AUS", "NZL"), "Five Eyes")
    if y >= 2022: add("DefensePact", ("AUS", "GBR", "USA"), "AUKUS")
    for kind, key in (("Alliance", "ally"), ("DefensePact", "pact"), ("BasingRights", "basing"), ("IntelSharing", "intel"), ("CustomsUnion", "union"), ("FreeTrade", "trade")):
        for p in x[key].split():
            a, b = p.split("-")
            add(kind, [a] + m["EU"] if b == "EU" else (a, b))
    return out


def embargoes(y):
    out, eu, w = [], T.members(y)["EU"], west(y)

    def put(who, on, goods=None):
        for a in who.split() if isinstance(who, str) else who:
            for b in on.split():
                if a == b: continue
                for g in goods or [None]:
                    if [a, b, None] not in out and [a, b, g] not in out: out.append([a, b, g])
    put("USA", "CUB")
    put("ARM", "AZE")
    put("AZE", "ARM")
    put("TUR", "ARM")
    put("ISR", "IRN SYR LBN")
    put("SYR LBN IRN LBY" + ("" if y > 2000 else " IRQ SAU ARE KWT SDN"), "ISR")
    put(["USA"] if y < 2008 else w, "PRK")
    if y == 2000:
        put("USA", "IRN LBY SDN AFG SRB PRK")
        put(w, "IRQ", TECH)
        put([a for a in w if a != "USA"], "SRB", ARMS + ["crude_oil", "motor_fuels"])
        put("USA GBR CAN JPN AUS", "IND PAK", ARMS + ["nuclear_fuel", "aircraft"])
        put(w, "CHN AFG SDN", ARMS)
        put("ERI", "ETH")
        put("ETH", "ERI")
        put("KWT", "IRQ")
    if y == 2008:
        put("USA", "IRN SDN SYR")
        put("USA", "BLR ZWE", ARMS + ["finance"])
        put(w, "IRN", DUAL)
        put(w, "CHN SDN MMR ZWE", ARMS)
        put("USA", "MMR")
        put("RUS", "GEO", ["beverages", "fruit_veg", "alcohol"])
        put("ERI", "ETH")
        put("ETH", "ERI")
    if y == 2014:
        put("USA", "IRN SDN SYR")
        put(eu + ["GBR", "CHE", "NOR", "CAN", "AUS", "JPN", "KOR"], "IRN", DUAL)
        put(eu + ["CAN", "AUS"], "IRN", ["crude_oil", "natural_gas", "finance"])
        put(eu + ["CHE", "NOR", "CAN", "AUS", "JPN", "TUR", "SAU", "QAT", "ARE"], "SYR", ARMS + ["crude_oil", "motor_fuels", "finance"])
        put(eu + ["USA"], "BLR ZWE", ARMS)
        put(w, "CHN SDN MMR", ARMS)
        put("ERI", "ETH")
        put("ETH", "ERI")
    if y == 2022:
        put("USA", "IRN SYR")
        put("USA", "VEN", ["crude_oil", "motor_fuels", "finance", "precious_metals"])
        put(eu, "VEN", ARMS)
        put([a for a in w if a not in ("KOR", "ISL")], "RUS", ARMS)
        put("UKR", "RUS", ARMS + ["coal", "steel", "aircraft", "finance", "crude_oil", "vehicle_parts"])
        put("RUS", "UKR", ARMS + ["coal", "crude_oil", "motor_fuels", "steel"])
        put("RUS", " ".join(a for a in w if a not in ("JPN", "KOR", "NZL", "CHE")), ["meat_dairy", "fruit_veg", "fish"])
        put([a for a in w if a not in ("JPN", "KOR", "NZL")], "BLR", ARMS + ["fertilizers", "motor_fuels", "finance"])
        put([a for a in w if a not in ("KOR",)], "IRN", ARMS)
        put([a for a in w if a not in ("KOR", "NZL")], "SYR", ARMS + ["crude_oil", "finance"])
        put(w, "MMR CHN SDN", ARMS)
        put("USA", "CHN", ["advanced_chips", "chip_equipment"])
        put("IND", "PAK")
        put("PAK", "IND")
        put("SRB", "KOS", ARMS)
        put("DZA", "MAR")
    return out


def setup(y, regions, goods, isos):
    nukes = {k: [int(n), float(r)] for k, n, r in (x.split() for x in T.WARHEADS[y].split(","))}
    trouble = {k: [float(a), float(b)] for k, a, b in (x.split() for x in T.TROUBLE[y].split(","))}
    marks = dict(relations="", nukes="", military="")
    if T.WARS[y]: marks["wars"] = "front, score, losses and the dead of wars under way, from general knowledge"
    if trouble: marks["trouble"] = ""
    for i, _ in enumerate(T.WARS[y]): marks[f"wars.{i}.exhaustion"] = "how worn each side is at the start, attacker first: set by hand, without a record behind it"
    o = dict(sources=dict(estimate=marks), relations=relations(y), treaties=treaties(y), nukes=nukes, military=T.FORCES[y], embargoes=embargoes(y), trouble=trouble, wars=T.WARS[y])
    known = set(isos)
    bad = [k for k in o["relations"] if not set(k.split("-")) <= known] + [m for t in o["treaties"] for m in t["members"] if m not in known]
    bad += [k for k in trouble if k not in regions] + [r for w in o["wars"] for r in w["targets"] + w["occupied"] + list(w["front"]) if r not in regions]
    bad += [e for e in o["embargoes"] if e[0] not in known or e[1] not in known or (e[2] and e[2] not in goods)]
    assert not bad, (y, bad)
    return o

"""Buduje data/world/network.json: akweny, cieśniny, drogi, koleje, porty, rurociągi i linie przesyłowe. Wymaga countries.json i regions.json."""
import collections, json, math
import numpy as np, shapely
from shapely.geometry import shape
import geo, build_regions as BR
from geo import ROOT, RAW
OUT = ROOT / "data/world"; REG = json.load(open(OUT / "regions.json")); CO = {c["iso3"]: c for c in json.load(open(OUT / "countries.json"))}
IX = {r["id"]: j for j, r in enumerate(REG)}; _, geoms, R = geo.load(); BP = {b["id"]: b for b in BR.BAS}
E = []; SEEN = collections.Counter()
def pos(k): r = REG[IX[k]] if k in IX else BP[k]; return (r["city_lat"], r["city_lon"]) if k in IX else (r["lat"], r["lon"])
def rid(k): k = k.strip(); return k if k in IX or k in BP else k + "-00" if k + "-00" in IX else next(r["id"] for r in REG if r["iso3"] == k)
def add(a, b, mode, cap, km=None, pl=None, en=None, status=None, **kw):
    a, b = rid(a), rid(b); assert a != b, a
    f = {"road": 1.25, "rail": 1.2, "sea": 1.1}.get(mode, 1.08); e = dict(a=a, b=b, mode=mode, km=round(km or max(8, geo.km(pos(a), pos(b)) * f)), capacity=float(f"{cap:.4g}"))
    if pl: e["name_pl"], e["name_en"] = pl, en
    if status: e["status"] = status
    e.update(kw); E.append(e)
# ---------- morze: przejścia między akwenami (Mt/rok) ----------
STR = """marmara-black|700|Bosfor|Bosphorus;aegean-marmara|700|Dardanele|Dardanelles;azov-black|60|Cieśnina Kerczeńska|Kerch Strait;aegean-ionian|1200||;aegean-eastmed|1200||;ionian-eastmed|2500||;ionian-tyrrhenian|500|Cieśnina Mesyńska|Strait of Messina;adriatic-ionian|500|Cieśnina Otranto|Strait of Otranto;ionian-westmed|2500|Cieśnina Sycylijska|Strait of Sicily;tyrrhenian-westmed|800||
westmed-canary|3000|Cieśnina Gibraltarska|Strait of Gibraltar;eastmed-redsea|1600|Kanał Sueski|Suez Canal;redsea-arabian|2200|Bab al-Mandab|Bab al-Mandab;gulf-arabian|4000|Cieśnina Ormuz|Strait of Hormuz;canary-biscay|3000||;biscay-channel|3000||;channel-northsea|2800|Cieśnina Kaletańska (Dover)|Strait of Dover;channel-irish|300|Kanał Świętego Jerzego|St George's Channel;irish-iceland|300|Kanał Północny|North Channel;northsea-norwegian|600||;northsea-iceland|400|Przejście Fair Isle|Fair Isle Channel;norwegian-iceland|500||;norwegian-barents|300||;barents-arctic|60|Północna Droga Morska|Northern Sea Route
arctic-bering|40|Cieśnina Beringa|Bering Strait;bering-nwpac|500||;bering-alaska|300||;kattegat-northsea|1500|Skagerrak|Skagerrak;baltic-kattegat|1000|Cieśniny Duńskie (Sund i Wielki Bełt)|Danish Straits (Øresund and Great Belt);baltic-northsea|100|Kanał Kiloński|Kiel Canal;baltic-bothnia|400||;iceland-biscay|1500||;iceland-channel|1200||;iceland-useast|1500||;iceland-labrador|100||;biscay-useast|2500||;channel-useast|2500||;canary-useast|2500||;canary-caribbean|2000||;canary-guiana|3000||;canary-guinea|2500||
useast-stlawrence|300|Cieśnina Cabota|Cabot Strait;stlawrence-greatlakes|45|Droga Wodna Świętego Wawrzyńca|St Lawrence Seaway;stlawrence-labrador|50|Cieśnina Belle Isle|Strait of Belle Isle;useast-labrador|100||;useast-gom|1500|Cieśnina Florydzka|Straits of Florida;useast-caribbean|1500|Cieśnina Windward|Windward Passage;gom-caribbean|1500|Kanał Jukatański|Yucatan Channel;caribbean-guiana|2000||;caribbean-camerica|520|Kanał Panamski|Panama Canal;camerica-sepac|1500||;camerica-nepac|1500||;camerica-hawaii|1000||;hawaii-nepac|1500||;nepac-alaska|500||;alaska-nwpac|2000||;nepac-nwpac|2500||
guiana-brazil|3000||;guiana-guinea|1500||;brazil-satl|3000||;brazil-guinea|1500||;brazil-sepac|600|Cieśnina Magellana i Przylądek Horn|Strait of Magellan and Cape Horn;guinea-satl|2500||;satl-swindian|3500|Przylądek Dobrej Nadziei|Cape of Good Hope;swindian-arabian|2000||;swindian-laccadive|2500||;swindian-southaus|1200||;arabian-laccadive|4000||;laccadive-bengal|2000||;laccadive-malacca|4000||;bengal-malacca|1200||;malacca-scs|3500|Cieśnina Malakka|Strait of Malacca;laccadive-java|1500|Cieśniny Sunda i Lombok|Sunda and Lombok Straits;laccadive-southaus|1500||
scs-java|1500|Cieśnina Karimata|Karimata Strait;siam-scs|900||;scs-ecs|4000|Cieśnina Tajwańska|Taiwan Strait;scs-philippine|2500|Cieśnina Luzon|Luzon Strait;java-philippine|1800|Cieśnina Makasarska i Morze Celebes|Makassar Strait and Celebes Sea;java-timor|800||;ecs-yellow|3500||;ecs-japan|900|Cieśnina Koreańska|Korea Strait;ecs-philippine|2500|Cieśnina Osumi|Osumi Strait;ecs-nwpac|2500||;philippine-nwpac|2500||;philippine-hawaii|1500||;philippine-coral|2000||;japan-nwpac|400|Cieśnina Tsugaru|Tsugaru Strait;japan-okhotsk|200|Cieśnina La Pérouse'a|La Pérouse Strait;okhotsk-nwpac|200|Cieśniny Kurylskie|Kuril Straits
hawaii-nwpac|1500||;hawaii-spac|800||;southaus-timor|1800||;southaus-java|1800||;southaus-tasman|900||;timor-coral|300|Cieśnina Torresa|Torres Strait;coral-tasman|1000||;coral-spac|500||;coral-nwpac|1500||;tasman-spac|500||;spac-sepac|600||;spac-camerica|600||;caspian-azov|17|Kanał Wołga-Don|Volga-Don Canal;barents-bothnia|6|Kanał Białomorsko-Bałtycki|White Sea-Baltic Canal""".replace("\n", ";")
KMS = {"eastmed-redsea": 1250, "caribbean-camerica": 1900, "gulf-arabian": 1700, "caspian-azov": 1600, "barents-bothnia": 2300, "malacca-scs": 2300, "brazil-sepac": 7200, "westmed-canary": 2900, "satl-swindian": 7600, "canary-biscay": 2300, "stlawrence-greatlakes": 2300, "ionian-westmed": 1500, "scs-ecs": 2100, "arabian-laccadive": 2300, "redsea-arabian": 3000}
def seas():
    for s in STR.split(";"):
        k, c, pl, en = s.split("|"); a, b = k.split("-"); kw = {}
        if k == "gulf-arabian": kw = dict(status="disrupted", capacity_now=800.0)  # XII 2026: ruch ok. 80% poniżej poziomu sprzed konfliktu
        if k == "azov-black": kw = dict(status="restricted")
        if k == "redsea-arabian" or k == "eastmed-redsea": kw = dict(status="reduced")
        add(a, b, "sea", float(c), KMS.get(k), pl or None, en or None, **kw)
# ---------- porty: przepustowość Mt/rok; dodatkowe akweny po ":" ----------
PORT = """ALB-NO 6;ALB-SO 2;ALB-TR 1;ARE-AZ 210;ARE-DU 230;ARE-SHJ 25;ARE-RKF 130 gulf:60;BEL-VLG 340;BGR-NE 16;BGR-SE 28;BHR 45;BIH-FBH .5;BRA-BA 60;BRA-CE 45;BRA-ES 180;BRA-MA 260;BRA-PA 110;BRA-PE 35;BRA-PR 80;BRA-RJ 230;BRA-RS 60;BRA-SC 75;BRA-SP 250;CAN-BC 230 alaska:35;CAN-MB 1;CAN-NB 35;CAN-NL 60 labrador:30;CAN-NOR 8;CAN-NS 35;CAN-ON 65;CAN-QC 170;CHN-FJ 850;CHN-GD 2300;CHN-GX 480;CHN-HE 1450;CHN-HI 230;CHN-HK 420;CHN-JS 950;CHN-LN 850;CHN-SD 2100;CHN-SH 800;CHN-TJ 620;CHN-ZJ 1750;CYP-N 3;CYP-S 9;DEU-HB 85;DEU-HH 130;DEU-MV 40;DEU-NI 65;DEU-SH 28 northsea:14
DNK-81 10;DNK-82 14;DNK-83 30 baltic:12;DNK-84 14;DNK-85 26;DNK-GL 2;ESP-AN 110 canary:130;ESP-AS 25;ESP-CB 8;ESP-CN 45;ESP-CT 115;ESP-GA 42;ESP-IB 18;ESP-MC 42;ESP-PV 42;ESP-VC 115;EST-HA 25;EST-LA 3;EST-VI 12;FIN-18 38;FIN-N 12;FIN-S 40;FIN-W 18;FRA-BRE 12 channel:5;FRA-COR 3;FRA-HDF 100;FRA-NAQ 20;FRA-NOR 110;FRA-OCC 10;FRA-OM 10 swindian:10,spac:14;FRA-PAC 90;FRA-PDL 32;GBR-EE 75;GBR-EM 5;GBR-LND 55;GBR-NE 38;GBR-NIR 32;GBR-NW 50;GBR-SCT 55 iceland:12;GBR-SE 95;GBR-SW 25 channel:8;GBR-WLS 48;GBR-YH 85;GRC-AEG 8;GRC-AMT 8;GRC-ATT 85;GRC-CMA 28;GRC-EPW 5;GRC-KRI 12;GRC-PWG 22 aegean:12;GRC-THE 25;HRV-JA 28
IND-AP 210;IND-GJ 680;IND-KA 60;IND-KL 45;IND-MH 260;IND-OR 280;IND-TN 200 laccadive:45;IND-WB 75;IRL-EM 35;IRL-NW 2;IRL-S 24;IRN-BUS 160;IRN-CAS 9;IRN-HOR 150 arabian:40;IRN-KHZ 60;IRN-SIB 9;ISL-LB 5;ISL-SV 5;ISR-D 4;ISR-HA 34;ISR-M 24;ITA-ABR 3;ITA-BAS 3;ITA-CAL 42 ionian:8;ITA-CAM 32;ITA-EMR 30;ITA-FVG 65;ITA-LAZ 18;ITA-LIG 75;ITA-MAR 11;ITA-MOL 1;ITA-PUG 25 ionian:22;ITA-SAR 48;ITA-SIC 55 tyrrhenian:22;ITA-TOS 45;ITA-VEN 34;JPN-CGK 60 nwpac:240;JPN-HOK 80 japan:20;JPN-HOR 45;JPN-KIN 330;JPN-KIT 95;JPN-KYU 220 japan:40,nwpac:60;JPN-OKI 20;JPN-SHI 75;JPN-TKA 330;JPN-TOH 90 japan:20;JPN-TOK 560;KOR-BUS 380 ecs:320;KOR-CHC 150;KOR-GAN 65;KOR-GSB 70;KOR-JEJ 20;KOR-JLB 380;KOR-SEO 320
KWT 180;LTU-KL 45;LVA-KU 22;LVA-RI 28;MLT 9;MNE-PC 3;NLD-NB 14;NLD-NH 110;NLD-NN 16;NLD-ZE 45;NLD-ZH 470;NOR-NN 45;NOR-OS 22;NOR-RO 30;NOR-SO 22;NOR-TR 12;NOR-VE 85;OMN-DHO 65;OMN-MUN 2;OMN-MUS 120;POL-PM 105;POL-ZP 48;PRT-AG 1;PRT-AL 55;PRT-CE 9;PRT-LI 22;PRT-NO 18;QAT 210;ROU-SE 95;RUS-ARK 12;RUS-CAU 9;RUS-KAR 75;RUS-KDA 270 azov:18;RUS-KGD 12;RUS-KHA 90;RUS-KYA 8;RUS-PRI 170;RUS-ROS 45;RUS-SA 1;RUS-SAK 40;RUS-SAR 7;RUS-SPE 280;RUS-YAN 55
SAU-EST 420;SAU-MAK 140;SAU-MED 270;SAU-NTH 6;SAU-STH 22;SVN-ZH 25;SWE-MN 10;SWE-NM 12;SWE-OM 22;SWE-ON 20;SWE-SK 32 kattegat:12;SWE-SM 10;SWE-SO 14;SWE-VS 65;TUR-TR1 35 black:12;TUR-TR2 40 aegean:25;TUR-TR3 130;TUR-TR4 110 black:18;TUR-TR6 190;TUR-TR8 42;TUR-TR9 8;UKR-CRI 6 azov:3;UKR-KHE 1;UKR-MYK 5;UKR-ODE 110;UKR-DON 5;UKR-ZAP 2;USA-AK 25 bering:6,arctic:1;USA-AL 65;USA-CA 270;USA-FL 45 gom:65;USA-GA 60;USA-HI 25;USA-IL 25;USA-IN 30;USA-LA 620;USA-MA 18;USA-MDD 55;USA-MI 55;USA-MN 45;USA-MS 40;USA-NC 10;USA-NJ 120;USA-NNE 14;USA-NY 45 greatlakes:8;USA-OH 45;USA-OR 35;USA-PR 14;USA-SC 32;USA-SNE 14;USA-TX 720;USA-VA 95;USA-WA 130;USA-WI 28
AGO 85;ARG 150;AUS 950 timor:420,coral:320,tasman:110;AZE 25;BEN 14;BGD 145;BHS 25;BLZ 1.5;BRB 2;BRN 12;CHL 160;CIV 45;CMR 14;COD 8;COG 45;COL 110 camerica:22;COM .5;CPV 2.5;CRI 14 camerica:5;CUB 18 gom:9;DJI 16;DOM 38;DZA 130;ECU 65;EGY 170 redsea:75;ERI 1.2;FJI 3;GAB 35;GEO 16;GHA 36;GIN 210;GMB 2.8;GNB 1;GNQ 14;GTM 16 camerica:22;GUY 60;HND 17 camerica:2;HTI 4.5;IDN 750 scs:220,laccadive:120,philippine:60,timor:40;IRQ 200;JAM 17;JOR 20;KAZ 12;KEN 42;KHM 13;LBN 9;LBR 9;LBY 70;LKA 70 laccadive:60;MAR 130 westmed:130;MDG 9;MDV 2.5;MEX 230 camerica:95;MMR 32;MOZ 65;MRT 28;MUS 9;MYS 420 scs:220;NAM 9;NGA 150;NIC 5 caribbean:.6;NZL 34 spac:24;OMN 100;PAK 95;PAN 85 camerica:60;PER 130;PHL 170 philippine:90;PNG 16;PRK 12 japan:6;PSE .3;SDN 14;SEN 30;SGP 520 malacca:180;SLB 2;SLE 16;SLV 6;SOM 5 swindian:3;SUR 5;SYC 1.2;SYR 9;TGO 32;THA 300 malacca:14;TKM 14;TLS 1 timor:.6;TTO 45;TUN 22 westmed:10;TWN 260 scs:240;TZA 34;URY 24;VEN 55;VNM 850;YEM 9 redsea:14;ZAF 190 satl:110;ISR-TA .2;SUR 4""".replace("\n", ";")
def ports():
    done = set()
    for s in PORT.split(";"):
        t = s.split(); r = rid(t[0]); 
        if r in done or r not in IX or r == "OMN-DHO" and t[0] == "OMN": continue
        if t[0] in ("OMN",): continue
        done.add(r); o = REG[IX[r]]
        if not o["coastal"]: print("port w regionie bez morza", r); continue
        add(r, o["sea"], "sea", float(t[1]) * 1.25)
        for x in (t[2].split(",") if len(t) > 2 else []): b, c = x.split(":"); add(r, b, "sea", float(c) * 1.25)
    small = []
    for o in REG:
        if o["coastal"] and o["id"] not in done:
            g = CO[o["iso3"]]["ind"]["gdp_musd"] * o["gdp_share"] / 1000; add(o["id"], o["sea"], "sea", max(.3, min(8, g * 1.3))); small.append(o["id"])
    print("porty ze wzoru:", *small)
# ---------- ląd ----------
def borders():
    """Długość wspólnej granicy (km) i przejścia dróg oraz kolei z Natural Earth."""
    f = geo.CACHE / "borders.json";
    if f.exists() and f.stat().st_mtime > (geo.CACHE / "geo.pkl").stat().st_mtime: d = json.load(open(f)); return [{tuple(map(int, k.split(","))): v for k, v in x.items()} for x in d]
    L = collections.Counter(); lat = np.cos(np.radians(90 - (np.arange(geo.GH) + .5) * geo.STEP)) * geo.STEP * 111.2
    for ax in (0, 1):
        A = R; B = np.roll(R, -1, 1 - ax); m = (A != B) & (A > 0) & (B > 0); 
        if ax == 1: m[-1] = False
        ys, xs = np.nonzero(m); a = A[ys, xs].astype(np.int64); b = B[ys, xs].astype(np.int64); k = np.minimum(a, b) * 2000 + np.maximum(a, b); u, inv = np.unique(k, return_inverse=True)
        w = np.full(len(ys), geo.STEP * 111.2) if ax == 0 else lat[ys]; s = np.bincount(inv, w)
        for q, v in zip(u.tolist(), s.tolist()): L[(q // 2000 - 1, q % 2000 - 1)] += v * .8
    def cross(name, wf, gap):
        C = collections.Counter()
        for ft in json.load(open(RAW / f"ne/ne_10m_{name}.geojson"))["features"]:
            if not ft["geometry"]: continue
            w = wf(ft["properties"])
            if not w: continue
            for g in shapely.get_parts(shape(ft["geometry"])):
                p = shapely.get_coordinates(shapely.segmentize(g, .01)); y = np.clip(((90 - p[:, 1]) / geo.STEP).astype(int), 0, geo.GH - 1); x = np.clip(((p[:, 0] + 180) / geo.STEP).astype(int), 0, geo.GW - 1); v = R[y, x].astype(int)
                nz = np.nonzero(v)[0]
                if len(nz) < 2: continue
                q = v[nz]; t = np.nonzero(q[1:] != q[:-1])[0]
                for i in t.tolist():
                    if nz[i + 1] - nz[i] <= gap: a, b = q[i] - 1, q[i + 1] - 1; C[(min(a, b), max(a, b))] += w
        return C
    RW = {"Major Highway": 3, "Beltway": 3, "Secondary Highway": 1.2, "Road": .6, "Bypass": 1}
    rd = cross("roads", lambda p: 0 if "Ferry" in (p["featurecla"] or "") or "Ferry" in (p["type"] or "") else RW.get(p["type"], .3), 25)
    rl = cross("railroads", lambda p: 0 if p["category"] == 0 else 2 if p["mult_track"] == 1 else 1, 25)
    d = [dict(L), {k: float(v) for k, v in rd.items()}, {k: float(v) for k, v in rl.items()}]
    json.dump([{f"{a},{b}": v for (a, b), v in x.items()} for x in d], open(f, "w")); return d
RAIL = dict(x.split() for x in """RUS 1120,CHN 5200,USA 1450,IND 1650,DEU 335,POL 225,UKR 160,FRA 80,ITA 90,AUT 95,CZE 92,SVK 42,HUN 48,ROU 46,BGR 17,SVN 19,HRV 14,SRB 12,LTU 26,LVA 11,EST 4,BLR 115,BEL 60,NLD 38,LUX 6,CHE 65,ESP 24,PRT 9,GBR 68,IRL 1,DNK 9,SWE 68,NOR 33,FIN 27,TUR 36,IRN 50,ISR 7,SAU 30,ARE 45,KAZ 300,UZB 75,MNG 32,AUS 1300,ZAF 180,BRA 540,MEX 125,CAN 345,JPN 39,KOR 30,VNM 6,IDN 72,THA 11,PAK 9,BGD 5,EGY 7,DZA 6,MAR 20,TUN 3,KGZ 9,TJK 6,TKM 22,AZE 19,GEO 14,ARM 3,MDA 4,BIH 7,MKD 2,MNE 1,ALB .3,GRC 1.5,KOS .3,PRK 30,ARG 23,CHL 25,COL 28,PER 9,BOL 3,GAB 10,MRT 15,GIN 110,LBR 14,CIV 1.5,SEN 3,MLI 1,BFA 1,ETH 2,DJI 2,KEN 9,UGA 2,TZA 2,ZMB 4,ZWE 3,MOZ 26,BWA 2,NAM 2,SWZ 8,COD 1.5,COG 1,AGO 2,CMR 2,NGA 1,SDN 1,IRQ 3,SYR 1,JOR 2,MYS 6,MMR 2,LKA 2,KHM 1,LAO 6,TWN 8,URY 3,CUB 10,NZL 17,GHA 1.5,TGO 2,BEN .5,LBY .1""".split(",")); RAIL = {k: float(v) for k, v in RAIL.items()}
SCH = set("AUT BEL BGR HRV CZE DNK EST FIN FRA DEU GRC HUN ITA LVA LTU LUX MLT NLD NOR POL PRT ROU SVK SVN ESP SWE CHE ISL LIE".split()); EU = SCH | {"IRL", "CYP", "AND", "MCO", "SMR", "VAT"}; EFTAN = {"GBR", "SRB", "BIH", "MNE", "ALB", "MKD", "KOS", "MDA", "UKR", "TUR"}; EAEU = {"RUS", "BLR", "KAZ", "KGZ", "ARM"}
CLOSED = {frozenset(x.split("-")) for x in "RUS-UKR BLR-UKR RUS-FIN PRK-KOR ARM-AZE ARM-TUR DZA-MAR ISR-LBN ISR-SYR IND-PAK RUS-NOR RUS-EST RUS-LVA RUS-LTU RUS-POL BLR-LTU BLR-LVA BLR-POL BIH-X AFG-PAK SAU-YEM KHM-THA SDN-SSD COL-VEN ERI-ETH ISR-PSE SSD-X RWA-COD SRB-KOS BEN-NER GEO-RUS PSE-EGY LBY-TCD KWT-IRQ QAT-X CHN-BTN CHN-IND PRK-RUS TUR-SYR ISR-JOR ISR-EGY IRN-IRQ".split()}
FR = {"RUS-UKR": 0, "BLR-UKR": 0, "RUS-FIN": 0, "KOR-PRK": 0, "ARM-AZE": .02, "ARM-TUR": .01, "DZA-MAR": 0, "ISR-LBN": 0, "ISR-SYR": 0, "IND-PAK": 0, "NOR-RUS": .05, "EST-RUS": .06, "LVA-RUS": .08, "LTU-RUS": .12, "POL-RUS": .03, "BLR-LTU": .1, "BLR-LVA": .12, "BLR-POL": .15, "AFG-PAK": .12, "SAU-YEM": .05, "KHM-THA": .05, "SDN-SSD": .08, "COL-VEN": .12, "ERI-ETH": .01, "KOS-SRB": .2, "CHN-IND": .01, "BTN-CHN": 0, "PRK-RUS": .05, "CHN-PRK": .12, "EGY-PSE": .1, "ISR-PSE": .3, "EGY-ISR": .06, "RWA-COD": .1, "BEN-NER": .08}
def nat(c): i = CO[c]["ind"]; P = i["gdp_pc_ppp"] * i["population"] / 1e9; return .6 * P * min(1.9, (30000 / i["gdp_pc_ppp"]) ** .4)
def ppp(j): i = CO[REG[j]["iso3"]]["ind"]; return i["gdp_pc_ppp"] * i["population"] / 1e9 * REG[j]["gdp_share"]
# kolejowe korytarze towarowe, których wzór nie odda (Mt/rok)
RAILX = {"RUS-IRK,RUS-KYA": 180, "RUS-IRK,RUS-ZAB": 170, "RUS-KHA,RUS-ZAB": 170, "RUS-KHA,RUS-PRI": 125, "RUS-KEM,RUS-NVS": 260, "RUS-KEM,RUS-KYA": 190, "RUS-NVS,RUS-OMS": 260, "CHN-HE,CHN-SX": 950, "CHN-SN,CHN-SX": 420, "CHN-NM,CHN-SX": 420, "CHN-NM,CHN-SN": 420, "CHN-BJ,CHN-HE": 260, "CHN-HE,CHN-TJ": 330, "USA-MTW,USA-NEK": 330, "USA-DAK,USA-MTW": 110, "USA-IA,USA-NEK": 260, "USA-MO,USA-NEK": 200, "CHN-GS,CHN-XJ": 280, "CAN-AB,CAN-BC": 190, "CAN-AB,CAN-SK": 130, "CAN-MB,CAN-SK": 130, "CAN-MB,CAN-ON": 85, "CAN-ON,CAN-QC": 80, "KAZ-00,CHN-XJ": 60, "MNG-00,CHN-NM": 45, "RUS-ZAB,CHN-NM": 35, "RUS-PRI,CHN-HL": 20, "RUS-KHA,CHN-HL": 25, "DEU-NI,DEU-NW": 90, "DEU-HH,DEU-NI": 70, "NLD-ZH,NLD-GE": 0, "UKR-DNI,UKR-ZAP": 25, "BRA-MA,BRA-PA": 260, "BRA-ES,BRA-MG": 180, "BRA-MG,BRA-RJ": 170, "SWE-ON,NOR-NN": 30, "IND-JH,IND-OR": 220, "IND-CT,IND-OR": 200, "IND-CT,IND-MH": 200}
RAILX |= {"CHN-HL,RUS-ZAB": 3, "RUS-SA,RUS-ZAB": 35, "RUS-KO,RUS-PER": 15, "RUS-ARK,RUS-PER": 45, "AZE-00,RUS-CAU": 12, "GEO-00,RUS-KDA": 0.5, "MEX-00,USA-TX": 95, "MEX-00,USA-CA": 5, "MEX-00,USA-AZ": 14, "CAN-ON,USA-MI": 40, "CAN-BC,USA-WA": 18}
# przejścia drogowe przez góry, pustynie i terytoria zamorskie, gdzie wzór zawyża (Mt/rok)
ROADX = {"CHN-XJ,PAK-00": 3, "AFG-00,CHN-XJ": .1, "CHN-HL,RUS-ZAB": 6, "CHN-NM,RUS-ZAB": 9, "CHN-XZ,NPL-00": 3, "CHN-YN,MMR-00": 14, "IND-NES,MMR-00": 1, "BGD-00,IND-NES": 6, "FRA-OM,NLD-ZH": .5, "BRA-PA,FRA-OM": .3, "FRA-OM,SUR-00": .3, "ESP-AN,GBR-SE": 2, "CHN-XJ,KGZ-00": 8, "CHN-XJ,TJK-00": 3, "CHN-XJ,KAZ-00": 35, "BRA-AM,COL-00": .3, "BRA-AM,PER-00": 1, "BRA-AM,VEN-00": 1.5, "COL-00,PAN-00": .05, "RUS-SA,RUS-KYA": .3, "CAN-BC,USA-AK": 1, "RUS-KYA,RUS-YAN": 1, "RUS-KO,RUS-YAN": .5, "GEO-00,RUS-CAU": 9, "GEO-00,RUS-KDA": .5}
ROADX = {",".join(sorted(k.split(","))): v for k, v in ROADX.items()}
# mosty i tunele: tryb, a, b, Mt/rok, km, nazwa
LINK = """rail FRA-HDF GBR-SE 25 50 Eurotunel|Channel Tunnel;road FRA-HDF GBR-SE 30 50 Eurotunel (przewóz ciężarówek)|Channel Tunnel (truck shuttle);road DNK-84 SWE-SK 25 40 Most nad Sundem|Øresund Bridge;rail DNK-84 SWE-SK 12 40 Most nad Sundem|Øresund Bridge;road DNK-83 DNK-85 35 120 Most nad Wielkim Bełtem|Great Belt Bridge;rail DNK-83 DNK-85 12 120 Most nad Wielkim Bełtem|Great Belt Bridge;road JPN-HOK JPN-TOH 1 500 Prom Aomori-Hakodate|Aomori-Hakodate ferry;rail JPN-HOK JPN-TOH 6 460 Tunel Seikan|Seikan Tunnel;road JPN-CGK JPN-KYU 90 250 Most Kanmon|Kanmon Bridge;rail JPN-CGK JPN-KYU 10 250 Tunel Kanmon|Kanmon Tunnel;road JPN-CGK JPN-SHI 45 150 Wielki Most Seto|Great Seto Bridge;rail JPN-CGK JPN-SHI 4 150 Wielki Most Seto|Great Seto Bridge;road JPN-KIN JPN-SHI 35 200 Most Akashi Kaikyo|Akashi Kaikyo Bridge;road ITA-CAL ITA-SIC 12 40 Prom Villa San Giovanni-Mesyna|Messina ferry;rail ITA-CAL ITA-SIC 2 40 Prom kolejowy Mesyna|Messina train ferry
road RUS-KDA UKR-CRI 20 280 Most Krymski|Crimean Bridge;rail RUS-KDA UKR-CRI 12 280 Most Krymski|Crimean Bridge;road BHR SAU-EST 25 45 Grobla Króla Fahda|King Fahd Causeway;road MYS SGP 60 350 Grobla Johor|Johor Causeway;road CHN-GD CHN-HK 60 130 Most Hongkong-Zhuhai-Makau i przejścia lądowe|Hong Kong-Zhuhai-Macau Bridge and land crossings;road CHN-GD CHN-HI 14 500 Prom Qiongzhou|Qiongzhou ferry;rail CHN-GD CHN-HI 6 500 Prom kolejowy Qiongzhou|Qiongzhou train ferry;road CYP-N CYP-S .5 30 Zielona Linia|Green Line crossings;road FIN-S SWE-SM 4 400 Prom Turku-Sztokholm|Turku-Stockholm ferry;road EST-HA FIN-18 6 85 Prom Tallinn-Helsinki|Tallinn-Helsinki ferry;road USA-MI CAN-ON 90 380 Most Ambassador i Most Gordie Howe|Ambassador and Gordie Howe Bridges;road USA-NY CAN-ON 60 600 Mosty na Niagarze|Niagara bridges;road TUR-TR1 TUR-TR4 160 240 Mosty przez Bosfor|Bosphorus bridges;rail TUR-TR1 TUR-TR4 12 240 Marmaray|Marmaray;road TUR-TR2 TUR-TR4 60 150 Most Çanakkale 1915 i Marmara Południowa|1915 Çanakkale Bridge corridor
road ESP-AN MAR 9 500 Prom Algeciras-Tanger|Algeciras-Tangier ferry;road CAN-NB CAN-NS 30 260||;road RUS-YAN RUS-TYU 25 1100 Zimnik i droga Surgut-Salechard|Surgut-Salekhard road"""
# ---------- rurociągi: rodzaj | a>b>c | TWh | nazwa | stan ----------
# ropa: 1 mln t = 11,63 TWh; gaz: 1 mld m3 = 9,8 TWh
PIPE = """oil|RUS-SAM>RUS-SAR>RUS-BEL>RUS-SMO>BLR-HO|700|Przyjaźń (odcinek rosyjski)|Druzhba (Russian section)|reduced
oil|BLR-HO>BLR-BR>POL-MZ|0|Przyjaźń Północna|Druzhba North|offline|580
oil|POL-MZ>POL-LB>DEU-BB|270|Przyjaźń (Płock-Schwedt)|Druzhba (Płock-Schwedt)|reduced
oil|POL-PM>POL-MZ|350|Rurociąg Pomorski|Pomeranian Pipeline|
oil|BLR-HO>UKR-ZHY>UKR-LVI>UKR-ZAK|190|Przyjaźń Południowa|Druzhba South|reduced
oil|UKR-ZAK>SVK-VY>SVK-BL|70|Przyjaźń Południowa (Słowacja)|Druzhba South (Slovakia)|reduced
oil|UKR-ZAK>HUN-EM>HUN-KM|100|Przyjaźń Południowa (Węgry)|Druzhba South (Hungary)|reduced
oil|HRV-JA>HRV-ZG>HRV-PA>HUN-KM|160|Rurociąg Adria (JANAF)|Adria Pipeline (JANAF)|
oil|HRV-PA>SRB-VO|0|JANAF - odnoga serbska|JANAF - Serbian branch|
oil|HUN-KM>SVK-ST>SVK-BL|70|Przyjaźń-Adria|Friendship-Adria|
oil|ITA-FVG>AUT-KT>AUT-OO>DEU-BY|500|Rurociąg Transalpejski (TAL)|Transalpine Pipeline (TAL)|
oil|DEU-BY>CZE-JZ>CZE-SZ|95|Rurociąg IKL|IKL Pipeline|
oil|DEU-BY>DEU-BW|160|TAL (odnoga Karlsruhe)|TAL (Karlsruhe branch)|
oil|FRA-PAC>FRA-ARA>FRA-BFC>FRA-GES|270|Rurociąg Południowoeuropejski (SPSE)|South European Pipeline (SPSE)|
oil|NLD-ZH>NLD-NB>DEU-NW|210|Rurociąg Rotterdam-Ren|Rotterdam-Rhine Pipeline|
oil|DEU-NI>DEU-NW|230|Nord-West Oelleitung|Nord-West Oelleitung|
oil|DEU-MV>DEU-BB|80|Rostock-Schwedt|Rostock-Schwedt|
oil|NLD-ZH>BEL-VLG|330|Rurociąg Rotterdam-Antwerpia|Rotterdam-Antwerp Pipeline|
oil|FRA-NOR>FRA-IDF|180|Rurociąg LHP|LHP Pipeline|
oil|UKR-ODE>UKR-VIN>UKR-TER>UKR-LVI|100|Odessa-Brody|Odesa-Brody|reduced
oil|RUS-YAR>RUS-NGP>RUS-SPE|1450|Bałtycki System Przesyłowy|Baltic Pipeline System|
oil|RUS-BEL>RUS-SMO>RUS-NGP|400|Bałtycki System Przesyłowy 2|Baltic Pipeline System 2|
oil|RUS-SAR>RUS-ROS>RUS-KDA|600|Rurociąg do Noworosyjska|Novorossiysk Pipeline|
oil|RUS-KHM>RUS-TYU>RUS-SVE>RUS-BA>RUS-SAM|2400|Magistrala Zachodniosyberyjska|West Siberian Trunkline|
oil|RUS-KHM>RUS-TYU>RUS-OMS|700|Ust-Bałyk-Omsk|Ust-Balyk-Omsk|
oil|RUS-YAN>RUS-KHM|500|Zapolarie-Purpe-Samotłor|Zapolyarye-Purpe-Samotlor|
oil|RUS-PER>RUS-NIZ>RUS-YAR|1100|Surgut-Połock|Surgut-Polotsk|
oil|RUS-SVE>RUS-PER|1100|Surgut-Połock (Ural)|Surgut-Polotsk (Urals)|
oil|RUS-SAM>RUS-SAR|800|Samara-Tichorieck|Samara-Tikhoretsk|
oil|RUS-SAM>RUS-NIZ>RUS-MOW|350|Samara-Riazań-Moskwa|Samara-Ryazan-Moscow|
oil|RUS-OMS>RUS-KEM>RUS-KYA>RUS-IRK>RUS-ZAB>RUS-KHA>RUS-PRI|930|Wschodnia Syberia-Ocean Spokojny (ESPO)|Eastern Siberia-Pacific Ocean (ESPO)|
oil|RUS-ZAB>CHN-HL|350|ESPO - odnoga do Daqingu|ESPO Daqing branch|
oil|CHN-HL>CHN-JL>CHN-LN>CHN-HE>CHN-BJ|500|Daqing-Tieling-Pekin|Daqing-Tieling-Beijing|
oil|KAZ>RUS-SAR|780|Konsorcjum Kaspijskie (CPC)|Caspian Pipeline Consortium|reduced
oil|RUS-SAR>RUS-STA>RUS-KDA|960|Konsorcjum Kaspijskie (CPC, Noworosyjsk)|Caspian Pipeline Consortium (Novorossiysk)|reduced
oil|KAZ>RUS-SAM|200|Atyrau-Samara|Atyrau-Samara|
oil|KAZ>CHN-XJ|230|Atasu-Alaszankou|Atasu-Alashankou|
oil|CHN-XJ>CHN-GS|300|Magistrala zachodnia Chin|Western China Trunkline|
oil|CHN-GS>CHN-SN>CHN-HA|200|Lanzhou-Zhengzhou|Lanzhou-Zhengzhou|
oil|MMR>CHN-YN|255|Mjanma-Chiny|Myanmar-China|
oil|CHN-SD>CHN-JS>CHN-SH|400|Rurociąg Lu-Ning|Lu-Ning Pipeline|
oil|CHN-SD>CHN-HE|300|Rizhao-Yizheng i sieć Szantungu|Shandong network|
oil|AZE>GEO>TUR-TRA>TUR-TRB>TUR-TR6|580|Baku-Tbilisi-Ceyhan|Baku-Tbilisi-Ceyhan|
oil|AZE>GEO|60|Baku-Supsa|Baku-Supsa|reduced
oil|IRQ>TUR-TRC>TUR-TR6|250|Kirkuk-Ceyhan|Kirkuk-Ceyhan|reduced
oil|TUR-TR6>TUR-TR5|80|Ceyhan-Kırıkkale|Ceyhan-Kırıkkale|
oil|SAU-EST>SAU-RIY>SAU-MED|4000|Wschód-Zachód (Petroline)|East-West Pipeline (Petroline)|
oil|SAU-EST>BHR|205|Aramco-Bapco|Aramco-Bapco|
oil|ARE-AZ>ARE-RKF|1040|Habszan-Fudżajra (ADCOP)|Habshan-Fujairah (ADCOP)|
oil|IRN-KHZ>IRN-HOR|350|Goreh-Dżask|Goreh-Jask|
oil|IRN-KHZ>IRN-CEN>IRN-TEH|350|Ahwaz-Teheran|Ahvaz-Tehran|
oil|IRN-KHZ>IRN-ESF|230|Marun-Isfahan|Marun-Isfahan|
oil|IRN-KHZ>IRN-BUS|1800|Magistrala na wyspę Chark|Kharg Island Trunkline|
oil|CAN-AB>CAN-SK>CAN-MB>USA-MN>USA-WI|1700|Enbridge Mainline|Enbridge Mainline|
oil|USA-WI>USA-IL|1400|Enbridge Lakehead|Enbridge Lakehead|
oil|USA-WI>USA-MI>CAN-ON|310|Linia 5|Line 5|
oil|USA-IL>USA-MO>USA-OK|450|Spearhead i Flanagan South|Flanagan South|
oil|CAN-AB>USA-MTW>USA-NEK>USA-OK|360|Keystone|Keystone|
oil|CAN-AB>CAN-BC|520|Trans Mountain|Trans Mountain|
oil|CAN-BC>USA-WA|140|Puget Sound|Puget Sound|
oil|USA-OK>USA-TX|1500|Seaway i Marketlink|Seaway and Marketlink|
oil|USA-TX>USA-LA|1200|Zatoka: Houston-Luizjana|Gulf Coast: Houston-Louisiana|
oil|USA-DAK>USA-IA>USA-IL|440|Dakota Access|Dakota Access|
oil|USA-NM>USA-TX|1900|Permian-Zatoka|Permian-Gulf|
oil|USA-LA>USA-MS>USA-TN>USA-KYW>USA-IL|700|Capline i Mid-Valley|Capline and Mid-Valley|
oil|USA-TX>USA-AR>USA-TN|300|Pegasus i sieć Memphis|Memphis network|
oil|USA-MTW>USA-CO>USA-OK|350|Rockies-Cushing|Rockies-Cushing|
oil|USA-MTW>USA-IDU|150|Rockies-Salt Lake City|Rockies-Salt Lake City|
oil|USA-TX>USA-LA>USA-AL>USA-GA>USA-SC>USA-NC>USA-VA>USA-MDD>USA-NJ|1250|Colonial (paliwa)|Colonial Pipeline (products)|
oil|USA-IL>USA-IN>USA-OH>USA-PA|500|Sieć Środkowego Zachodu|Midwest network|
oil|USA-NM>USA-AZ|110|SFPP (paliwa)|SFPP (products)|
oil|CAN-ON>CAN-QC|150|Linia 9|Line 9|
oil|TCD>CMR|130|Czad-Kamerun|Chad-Cameroon|
oil|SSD>SDN|80|Wielki Nil|Greater Nile|reduced
oil|NER>BEN|50|Niger-Benin|Niger-Benin|reduced
oil|UGA>TZA|140|EACOP|EACOP|construction|140
oil|EGY>ISR-D|0|Ejlat-Aszkelon (odwrót)|Eilat-Ashkelon|
oil|ISR-D>ISR-M|300|Ejlat-Aszkelon|Eilat-Ashkelon|
oil|COL>ECU|20|Połączenie Kolumbia-Ekwador|Colombia-Ecuador link|
oil|BOL>CHL|12|Sica Sica-Arica|Sica Sica-Arica|
oil|ARG>CHL|60|Trasandino (OTASA)|Trasandino (OTASA)|
oil|BRA-RJ>BRA-SP|500|Osbra i sieć Transpetro|Transpetro network|
oil|BRA-RJ>BRA-MG|100|Orbel|Orbel|
oil|IND-GJ>IND-RJ>IND-HR>IND-PB|500|Mundra-Panipat|Mundra-Panipat|
oil|IND-OR>IND-WB>IND-BR>IND-UP|350|Paradip-Haldia-Barauni|Paradip-Haldia-Barauni|
oil|IND-NES>IND-AS>IND-BR|60|Naharkatia-Barauni|Naharkatia-Barauni|
oil|IND-GJ>IND-MP|70|Vadinar-Bina|Vadinar-Bina|
oil|ESP-MC>ESP-CM|100|Kartagena-Puertollano|Cartagena-Puertollano|
oil|GBR-SCT>GBR-NE|60|Forties i sieć krajowa|Forties and domestic network|
oil|ROU-SE>ROU-SM|140|Konstanca-Ploeszti|Constanța-Ploiești|
oil|BLR-HO>BLR-VI|130|Unecza-Połock|Unecha-Polotsk|
oil|GRC-CMA>MKD-SK|0|Saloniki-Skopje|Thessaloniki-Skopje|offline|30
gas|RUS-YAN>RUS-KHM>RUS-TYU>RUS-SVE>RUS-PER>RUS-NIZ|3400|Magistrale Urengoj-Centrum|Urengoy-Centre Trunklines|
gas|RUS-YAN>RUS-KO>RUS-ARK>RUS-YAR|1500|Bowanienkowo-Uchta-Torżok|Bovanenkovo-Ukhta-Torzhok|
gas|RUS-YAR>RUS-NGP>RUS-SPE|1200|Griazowiec-Wyborg|Gryazovets-Vyborg|
gas|RUS-YAR>RUS-MOW|700|Pierścień moskiewski|Moscow Ring|
gas|RUS-NIZ>RUS-TUL>RUS-MOW|900|Urengoj-Centrum|Urengoy-Centre|
gas|RUS-NIZ>RUS-SAM|600|Magistrala nadwołżańska|Volga Trunkline|
gas|RUS-SAM>RUS-SAR>RUS-BEL|900|Korytarz Południowy|Southern Corridor|
gas|RUS-SAR>RUS-ROS>RUS-KDA|900|Korytarz Południowy (Kubań)|Southern Corridor (Kuban)|
gas|RUS-KDA>RUS-STA>RUS-CAU|300|Magistrala północnokaukaska|North Caucasus Trunkline|
gas|RUS-TYU>RUS-CHE>RUS-BA|400|Uralska sieć gazowa|Urals network|
gas|RUS-KHM>RUS-OMS>RUS-NVS>RUS-KEM|250|Niżniewartowsk-Kuzbas|Nizhnevartovsk-Kuzbass|
gas|RUS-ORE>RUS-SAM|350|Orenburg-Samara|Orenburg-Samara|
gas|RUS-PER>RUS-TA|300|Perm-Kazań|Perm-Kazan|
gas|RUS-NGP>RUS-SMO>BLR-VI>BLR-MI>BLR-HR|450|Jamał-Europa (odcinek wschodni)|Yamal-Europe (eastern section)|reduced
gas|BLR-HR>POL-PD|0|Jamał-Europa|Yamal-Europe|offline|320
gas|POL-PD>POL-MZ>POL-KP>POL-WP>POL-LB|320|Jamał-Europa (odcinek polski)|Yamal-Europe (Polish section)|
gas|POL-LB>DEU-BB|110|Mallnow (rewers)|Mallnow (reverse flow)|
gas|BLR-MI>LTU-VL|105|Mińsk-Wilno|Minsk-Vilnius|reduced
gas|LTU-VL>LTU-KU>RUS-KGD|25|Tranzyt do Kaliningradu|Kaliningrad transit|
gas|RUS-SPE>DEU-MV|0|Nord Stream|Nord Stream|offline|540
gas|RUS-SPE>DEU-MV|0|Nord Stream 2|Nord Stream 2|offline|540
gas|RUS-KDA>TUR-TR1|154|TurkStream|TurkStream|
gas|TUR-TR1>TUR-TR2>BGR-SE|190|TurkStream (odnoga europejska)|TurkStream (European leg)|
gas|BGR-SE>BGR-NC>BGR-NW>SRB-JI>SRB-BG>SRB-VO>HUN-DA|130|Balkan Stream|Balkan Stream|
gas|RUS-KDA>TUR-TR8|157|Blue Stream|Blue Stream|
gas|TUR-TR8>TUR-TR5|180|Samsun-Ankara|Samsun-Ankara|
gas|RUS-BEL>UKR-SUM|0|Tranzyt przez Ukrainę (Sudża)|Ukraine transit (Sudzha)|offline|900
gas|UKR-SUM>UKR-POL>UKR-CHK>UKR-VIN>UKR-TER>UKR-IVF>UKR-ZAK|600|Urengoj-Pomary-Użhorod|Urengoy-Pomary-Uzhhorod|reduced
gas|UKR-KHA>UKR-POL>UKR-KYI>UKR-ZHY>UKR-RIV>UKR-LVI|350|Sojuz i sieć krajowa|Soyuz and domestic network|
gas|UKR-KHA>UKR-DNI>UKR-ZAP|150|Szebelinka-Dniepr|Shebelinka-Dnipro|
gas|UKR-DNI>UKR-KIR>UKR-MYK>UKR-ODE|150|Magistrala południowa|Southern Trunkline|
gas|UKR-ZAK>SVK-VY>SVK-ST>SVK-ZA|480|Eustream|Eustream|
gas|SVK-ZA>AUT-NO|420|Baumgarten|Baumgarten|
gas|SVK-ZA>CZE-JV|350|Lanžhot|Lanžhot|
gas|CZE-JV>CZE-SV>CZE-ST>CZE-SZ|350|Net4Gas|Net4Gas|
gas|CZE-SZ>DEU-SN|420|Gazela i EUGAL|Gazelle and EUGAL|
gas|DEU-MV>DEU-BB>DEU-SN|600|OPAL i EUGAL|OPAL and EUGAL|
gas|HUN-EM>SVK-ST|50|Velké Zlievce|Velké Zlievce|
gas|HUN-EM>UKR-ZAK|100|Bereg|Bereg|
gas|SVK-VY>POL-PK|55|Interkonektor Polska-Słowacja|Poland-Slovakia Interconnector|
gas|POL-LU>UKR-VOL|0|Hrubieszów|Hrubieszów|
gas|POL-PK>UKR-LVI|65|Hermanowice|Hermanowice|
gas|POL-PD>LTU-KU|25|GIPL|GIPL|
gas|LTU-SP>LVA-ZE|40|ELLI|ELLI|
gas|LTU-KL>LTU-SP|40|Kłajpeda-Kiemenai|Klaipėda-Kiemėnai|
gas|LTU-SP>LTU-VL|40|Sieć litewska|Lithuanian network|
gas|LVA-ZE>LVA-RI>LVA-VI>EST-TA>EST-HA|30|Balticconnector (dojście)|Baltic network|
gas|EST-HA>FIN-18|26|Balticconnector|Balticconnector|
gas|RUS-SPE>FIN-18|0|Imatra|Imatra|offline|80
gas|NOR-RO>DNK-83|100|Baltic Pipe (Europipe II)|Baltic Pipe (Europipe II tie-in)|
gas|DNK-83>DNK-85>POL-ZP|100|Baltic Pipe|Baltic Pipe|
gas|POL-ZP>POL-WP|120|Świnoujście-Lwówek|Świnoujście-Lwówek|
gas|POL-ZP>POL-PM>POL-KP|80|Szczecin-Gdańsk|Szczecin-Gdańsk|
gas|POL-WP>POL-LD>POL-SL|150|Lwówek-Odolanów-Tworzeń|Lwówek-Odolanów-Tworzeń|
gas|POL-WP>POL-DS>POL-OP>POL-SL|140|Sieć śląska|Silesian network|
gas|POL-SL>POL-MA>POL-PK|140|Tworzeń-Strachocina|Tworzeń-Strachocina|
gas|POL-MZ>POL-SK>POL-PK|60|Rembelszczyzna-Hermanowice|Rembelszczyzna-Hermanowice|
gas|POL-PK>POL-LU|50|Jarosław-Lublin|Jarosław-Lublin|
gas|DNK-83>DEU-SH|45|Ellund|Ellund|
gas|DNK-83>DNK-82>DNK-81|40|Sieć duńska|Danish network|
gas|DNK-83>SWE-VS|20|Dragør|Dragør|
gas|NOR-RO>DEU-NI|540|Europipe i Norpipe|Europipe and Norpipe|
gas|NOR-RO>GBR-YH|260|Langeled|Langeled|
gas|NOR-RO>GBR-SCT|140|Vesterled|Vesterled|
gas|NOR-RO>FRA-HDF|190|Franpipe|Franpipe|
gas|NOR-RO>BEL-VLG|150|Zeepipe|Zeepipe|
gas|NOR-TR>NOR-VE>NOR-RO|700|Sieć Gassco|Gassco network|
gas|NOR-RO>NOR-SO>NOR-OS|10|Sieć krajowa Norwegii|Norwegian domestic network|
gas|GBR-EE>BEL-VLG|250|Interconnector|Interconnector|
gas|GBR-EE>NLD-NH|150|BBL|BBL|
gas|GBR-SCT>GBR-NIR|40|SNIP|SNIP|
gas|GBR-SCT>IRL-EM|110|Moffat|Moffat|
gas|IRL-EM>IRL-S|60|Sieć irlandzka|Irish network|
gas|IRL-NW>IRL-S|35|Corrib|Corrib|
gas|GBR-SCT>GBR-NE>GBR-YH>GBR-EM>GBR-EE>GBR-LND>GBR-SE|700|National Transmission System|National Transmission System|
gas|GBR-NE>GBR-NW>GBR-WM>GBR-SW|450|National Transmission System (zachód)|National Transmission System (west)|
gas|GBR-WLS>GBR-WM|250|South Wales Pipeline|South Wales Pipeline|
gas|NLD-NN>DEU-NI|250|Oude Statenzijl|Oude Statenzijl|
gas|NLD-NN>NLD-OV>NLD-GE>NLD-LI>DEU-NW|400|Sieć Gasunie|Gasunie network|
gas|NLD-NN>NLD-NH>NLD-ZH>NLD-ZE>BEL-VLG|400|Sieć Gasunie (zachód)|Gasunie network (west)|
gas|NLD-GE>NLD-UT>NLD-NB|300|Sieć Gasunie (środek)|Gasunie network (central)|
gas|BEL-VLG>BEL-WAL>DEU-NW|280|Eynatten|Eynatten|
gas|BEL-VLG>BEL-BRU|60|Fluxys|Fluxys|
gas|BEL-WAL>LUX|18|Bras-Pétange|Bras-Pétange|
gas|FRA-HDF>BEL-WAL|270|Alveringem i Quévy|Quévy and Alveringem|
gas|FRA-HDF>FRA-IDF>FRA-CVL>FRA-BFC>FRA-ARA>FRA-PAC|350|Sieć NaTran|NaTran network|
gas|FRA-IDF>FRA-NOR>FRA-BRE|100|Sieć NaTran (zachód)|NaTran network (west)|
gas|FRA-PDL>FRA-CVL|150|Montoir|Montoir|
gas|FRA-GES>FRA-BFC|300|Łuk Val-de-Saône|Val-de-Saône|
gas|DEU-SL>FRA-GES|200|Obergailbach|Obergailbach|
gas|FRA-PAC>FRA-OCC>FRA-NAQ|220|Teréga|Teréga|
gas|FRA-NAQ>FRA-CVL|200|Artère du Centre|Artère du Centre|
gas|FRA-NAQ>ESP-PV|165|VIP Pirineos (Irun)|VIP Pirineos (Irun)|
gas|FRA-NAQ>ESP-NC|70|VIP Pirineos (Larrau)|VIP Pirineos (Larrau)|
gas|FRA-GES>CHE-NW|60|Oltingue|Oltingue|
gas|DEU-NI>DEU-NW>DEU-RP>DEU-BW>CHE-NW|350|TENP|TENP|
gas|CHE-NW>CHE-ZS>CHE-TI>ITA-LOM|200|Transitgas|Transitgas|
gas|CHE-NW>CHE-ZH>CHE-OS|40|Swissgas (wschód)|Swissgas (east)|
gas|CHE-NW>CHE-MI>CHE-LG|40|Swissgas (zachód)|Swissgas (west)|
gas|DEU-NI>DEU-ST>DEU-SN>DEU-TH>DEU-BY|350|Sieć niemiecka (środek)|German network (central)|
gas|DEU-NI>DEU-HH>DEU-SH|200|Sieć niemiecka (północ)|German network (north)|
gas|DEU-NI>DEU-HB|80|Sieć Bremy|Bremen network|
gas|DEU-NW>DEU-HE>DEU-BY|350|MEGAL i MIDAL|MEGAL and MIDAL|
gas|DEU-RP>DEU-SL|200|MEGAL|MEGAL|
gas|DEU-BB>DEU-BE|80|Sieć berlińska|Berlin network|
gas|DEU-BY>AUT-OO|150|Penta West|Penta West|
gas|AUT-NO>AUT-OO|150|West-Austria-Gasleitung|West-Austria-Gasleitung|
gas|AUT-NO>AUT-W|60|Sieć wiedeńska|Vienna network|
gas|AUT-NO>AUT-ST>AUT-KT>ITA-FVG|450|Trans Austria Gasleitung (TAG)|Trans Austria Gasleitung (TAG)|
gas|AUT-ST>SVN-VZ|55|Murfeld|Murfeld|
gas|SVN-VZ>SVN-ZH|40|Sieć słoweńska|Slovenian network|
gas|SVN-VZ>HRV-ZG|30|Rogatec|Rogatec|
gas|HRV-JA>HRV-ZG>HRV-PA>HUN-DD|60|Krk-Węgry|Krk-Hungary|
gas|AUT-NO>HUN-ND>HUN-KM|50|HAG|HAG|
gas|HUN-DA>HUN-KM>HUN-EM|200|FGSZ|FGSZ|
gas|HUN-KM>HUN-KD>HUN-DD|60|FGSZ (zachód)|FGSZ (west)|
gas|HUN-EM>HUN-EA|80|FGSZ (wschód)|FGSZ (east)|
gas|HUN-DA>ROU-VE|28|Arad-Szeged|Arad-Szeged|
gas|ROU-VE>ROU-SV>ROU-SM>BGR-NC|45|BRUA|BRUA|
gas|ROU-CE>ROU-SM>ROU-BI>ROU-SE|140|Transgaz|Transgaz|
gas|ROU-CE>ROU-NV|60|Transgaz (Kluż)|Transgaz (Cluj)|
gas|ROU-CE>ROU-NE>MDA-CE|20|Jassy-Kiszyniów|Iași-Chișinău|
gas|UKR-ODE>ROU-SE>BGR-NE|150|Korytarz Transbałkański|Trans-Balkan Corridor|reduced
gas|UKR-ODE>MDA-TR|0|Zasilanie Naddniestrza|Transnistria supply|reduced
gas|MDA-CE>MDA-TR|20|Tyraspol|Tiraspol|reduced
gas|MDA-CE>MDA-NO|10|Sieć mołdawska (północ)|Moldovan network (north)|
gas|MDA-CE>MDA-SO|10|Sieć mołdawska (południe)|Moldovan network (south)|
gas|BGR-NC>BGR-SW>MKD-SK|20|Kiustendił-Skopje|Kyustendil-Skopje|
gas|BGR-SE>BGR-SC>BGR-SW|100|Bulgartransgaz|Bulgartransgaz|
gas|BGR-SW>SRB-JI|18|Interkonektor Bułgaria-Serbia|Bulgaria-Serbia Interconnector|
gas|GRC-AMT>BGR-SC|30|IGB|IGB|
gas|GRC-CMA>BGR-SW|65|Sidirokastro|Sidirokastro|
gas|GRC-AMT>GRC-CMA>GRC-THE>GRC-ATT|80|DESFA|DESFA|
gas|GRC-ATT>GRC-PWG|30|DESFA (Peloponez)|DESFA (Peloponnese)|
gas|SRB-BG>SRB-SZ>BIH-SRP>BIH-FBH|7|Zvornik-Sarajewo|Zvornik-Sarajevo|
gas|AZE>GEO|260|Kaukaz Południowy (SCP)|South Caucasus Pipeline (SCP)|
gas|GEO>TUR-TRA>TUR-TRB>TUR-TR7>TUR-TR5>TUR-TR4>TUR-TR2>GRC-AMT|160|TANAP|TANAP|
gas|GRC-AMT>GRC-CMA>GRC-EPW>ALB-SO>ITA-PUG|110|Gazociąg Transadriatycki (TAP)|Trans Adriatic Pipeline (TAP)|
gas|RUS-CAU>GEO|60|Mozdok-Tbilisi|Mozdok-Tbilisi|
gas|GEO>ARM|25|Tranzyt do Armenii|Armenia transit|
gas|IRN-AZE>ARM|23|Iran-Armenia|Iran-Armenia|
gas|IRN-AZE>TUR-TRB|95|Tebriz-Ankara|Tabriz-Ankara|
gas|TUR-TR5>TUR-TR3|100|BOTAŞ (Izmir)|BOTAŞ (Izmir)|
gas|TUR-TR5>TUR-TR6|100|BOTAŞ (Antalya)|BOTAŞ (Antalya)|
gas|TUR-TR6>TUR-TRC|100|BOTAŞ (Gaziantep)|BOTAŞ (Gaziantep)|
gas|TUR-TRC>SYR|20|Kilis-Aleppo|Kilis-Aleppo|
gas|TUR-TRA>TUR-TR9|20|BOTAŞ (Trabzon)|BOTAŞ (Trabzon)|
gas|TUR-TR4>TUR-TR1|200|BOTAŞ (Stambuł)|BOTAŞ (Istanbul)|
gas|LBY>ITA-SIC|110|Greenstream|Greenstream|reduced
gas|DZA>TUN>ITA-SIC|320|Transmed|Transmed|
gas|ITA-SIC>ITA-CAL>ITA-BAS>ITA-CAM>ITA-LAZ>ITA-TOS>ITA-EMR>ITA-LOM|350|Sieć Snam|Snam network|
gas|ITA-PUG>ITA-MOL>ITA-ABR>ITA-MAR>ITA-EMR|250|Snam (Adriatyk)|Snam (Adriatic line)|
gas|ITA-FVG>ITA-VEN>ITA-LOM>ITA-PIE|350|Snam (Nizina Padańska)|Snam (Po Valley)|
gas|ITA-VEN>ITA-TAA|30|Snam (Trydent)|Snam (Trento)|
gas|ITA-PIE>ITA-LIG|90|Snam (Liguria)|Snam (Liguria)|
gas|ITA-PIE>ITA-VDA|8|Snam (Aosta)|Snam (Aosta)|
gas|ITA-LAZ>ITA-UMB|40|Snam (Umbria)|Snam (Umbria)|
gas|DZA>ESP-AN|105|Medgaz|Medgaz|
gas|MAR>ESP-AN|0|Maghreb-Europa|Maghreb-Europe|offline|120
gas|ESP-AN>MAR|10|Maghreb-Europa (rewers)|Maghreb-Europe (reverse)|
gas|ESP-AN>ESP-CM>ESP-MD>ESP-CL>ESP-PV|250|Enagás|Enagás|
gas|ESP-AN>ESP-MC>ESP-VC>ESP-CT>ESP-AR>ESP-NC|250|Enagás (wschód)|Enagás (east)|
gas|ESP-PV>ESP-CB>ESP-AS>ESP-GA|80|Enagás (północ)|Enagás (north)|
gas|ESP-NC>ESP-RI|30|Enagás (Rioja)|Enagás (Rioja)|
gas|ESP-VC>ESP-IB|17|Denia-Ibiza|Denia-Ibiza|
gas|ESP-EX>PRT-AL>PRT-LI>PRT-CE>PRT-NO|60|REN|REN|
gas|ESP-AN>ESP-EX|80|Enagás (Estremadura)|Enagás (Extremadura)|
gas|RUS-SA>RUS-ZAB>CHN-HL|430|Siła Syberii|Power of Siberia|
gas|RUS-IRK>RUS-SA|250|Kowykta-Czajanda|Kovykta-Chayanda|
gas|RUS-SAK>RUS-KHA>RUS-PRI|250|Sachalin-Władywostok|Sakhalin-Vladivostok|
gas|RUS-KHA>CHN-HL|0|Trasa dalekowschodnia|Far Eastern route|construction|117
gas|CHN-HL>CHN-JL>CHN-LN>CHN-HE>CHN-TJ>CHN-SD>CHN-JS>CHN-SH|400|Wschodnia trasa Rosja-Chiny|China-Russia Eastern Route|
gas|CHN-HE>CHN-BJ|400|Sieć pekińska|Beijing network|
gas|TKM>UZB>KAZ>CHN-XJ|540|Azja Środkowa-Chiny|Central Asia-China|
gas|TKM>IRN-KHO|80|Dauletabad-Sarachs|Dauletabad-Sarakhs|reduced
gas|TKM>KAZ|60|Azja Środkowa-Centrum|Central Asia-Centre|reduced
gas|RUS-ORE>KAZ|300|Azja Środkowa-Centrum (rewers)|Central Asia-Centre (reverse)|
gas|UZB>TJK|20|Uzbekistan-Tadżykistan|Uzbekistan-Tajikistan|
gas|UZB>KGZ|20|Buchara-Taszkent-Biszkek|Bukhara-Tashkent-Bishkek|
gas|CHN-XJ>CHN-GS>CHN-NX>CHN-SN>CHN-SX>CHN-HA>CHN-AH>CHN-JS|750|Zachód-Wschód|West-East Pipeline|
gas|CHN-SN>CHN-BJ|500|Shaan-Jing|Shaan-Jing|
gas|CHN-HA>CHN-HB>CHN-HN>CHN-GD>CHN-GX|300|Zachód-Wschód II|West-East II|
gas|CHN-GD>CHN-HK|40|Połączenie Hongkongu|Hong Kong link|
gas|CHN-SC>CHN-CQ>CHN-HB>CHN-JX>CHN-ZJ>CHN-SH|250|Syczuan-Wschód|Sichuan-East|
gas|CHN-ZJ>CHN-FJ|100|Zhejiang-Fujian|Zhejiang-Fujian|
gas|CHN-NM>CHN-SX|150|Shaan-Jing (Mongolia Wewn.)|Shaan-Jing (Inner Mongolia)|
gas|CHN-QH>CHN-GS|80|Sebei-Lanzhou|Sebei-Lanzhou|
gas|MMR>CHN-YN>CHN-GZ>CHN-GX|120|Mjanma-Chiny|Myanmar-China|
gas|CHN-SC>CHN-YN|60|Syczuan-Junnan|Sichuan-Yunnan|
gas|CHN-HI>CHN-GD|80|Yacheng|Yacheng|
gas|MMR>THA|100|Yadana i Yetagun|Yadana and Yetagun|
gas|MYS>SGP|45|Malezja-Singapur|Malaysia-Singapore|
gas|IDN>SGP|80|Natuna i Grissik-Singapur|Natuna and Grissik-Singapore|
gas|MYS>THA|60|Trans Thailand-Malaysia|Trans Thailand-Malaysia|
gas|QAT>ARE-AZ|340|Dolphin|Dolphin|
gas|ARE-AZ>ARE-DU>ARE-SHJ>ARE-RKF|250|Sieć ZEA|UAE network|
gas|ARE-AZ>OMN-MUS|30|Dolphin (Oman)|Dolphin (Oman)|
gas|OMN-MUS>OMN-DHO|70|Sieć omańska|Omani network|
gas|OMN-MUN>ARE-RKF|15|Bukha|Bukha|
gas|IRN-KHZ>IRQ|180|Iran-Irak|Iran-Iraq|reduced
gas|IRN-BUS>IRN-FAR>IRN-ESF>IRN-CEN>IRN-TEH>IRN-CAS|1500|Iran Gas Trunkline|Iran Gas Trunkline|
gas|IRN-BUS>IRN-KHZ|700|IGAT (Chuzestan)|IGAT (Khuzestan)|
gas|IRN-CEN>IRN-AZE|500|IGAT (Azerbejdżan)|IGAT (Azerbaijan)|
gas|IRN-CEN>IRN-KOR|250|IGAT (Kurdystan)|IGAT (Kurdistan)|
gas|IRN-FAR>IRN-KER>IRN-SIB|300|IGAT 7|IGAT 7|
gas|IRN-HOR>IRN-KER|300|IGAT (Kerman)|IGAT (Kerman)|
gas|IRN-CAS>IRN-KHO|250|IGAT (Chorasan)|IGAT (Khorasan)|
gas|SAU-EST>SAU-RIY>SAU-MED>SAU-MAK|900|Master Gas System|Master Gas System|
gas|SAU-MAK>SAU-STH|60|Master Gas System (południe)|Master Gas System (south)|
gas|ISR-HA>JOR|70|Lewiatan-Jordania|Leviathan-Jordan|
gas|ISR-D>EGY|110|EMG|EMG|
gas|ISR-M>ISR-D|100|INGL|INGL|
gas|ISR-HA>ISR-M>ISR-TA|120|INGL (północ)|INGL (north)|
gas|ISR-M>ISR-JM|40|INGL (Jerozolima)|INGL (Jerusalem)|
gas|ISR-HA>ISR-Z|40|INGL (Galilea)|INGL (Galilee)|
gas|EGY>JOR>SYR>LBN|60|Gazociąg Arabski|Arab Gas Pipeline|reduced
gas|NGA>BEN>TGO>GHA|50|Gazociąg Zachodnioafrykański|West African Gas Pipeline|
gas|MOZ>ZAF|80|Sasol (ROMPCO)|Sasol (ROMPCO)|
gas|TZA>KEN|0|Dar es Salaam-Mombasa|Dar es Salaam-Mombasa|construction|20
gas|BOL>BRA-MS>BRA-SP>BRA-PR>BRA-SC>BRA-RS|300|Gasbol|Gasbol|
gas|BOL>ARG|60|Juana Azurduy|Juana Azurduy|
gas|ARG>CHL|110|GasAndes|GasAndes|
gas|ARG>URY|18|Cruz del Sur|Cruz del Sur|
gas|ARG>BRA-RS|28|Uruguaiana|Uruguaiana|
gas|BRA-SP>BRA-RJ>BRA-ES>BRA-BA>BRA-PE>BRA-CE|200|GASENE|GASENE|
gas|BRA-RJ>BRA-MG|60|Gasbel|Gasbel|
gas|COL>VEN|0|Antonio Ricaurte|Antonio Ricaurte|offline|50
gas|USA-TX>MEX|900|Sur de Texas-Tuxpan i pozostałe|Sur de Texas-Tuxpan and others|
gas|USA-AZ>MEX|150|Sonora|Sonora|
gas|CAN-AB>CAN-SK>CAN-MB>CAN-ON>CAN-QC|700|TC Canadian Mainline|TC Canadian Mainline|
gas|CAN-QC>USA-NNE|60|PNGTS|PNGTS|
gas|CAN-QC>CAN-NB>CAN-NS|0|Brak połączenia (projekt)|No link (proposed)|
gas|USA-NNE>CAN-NB|70|Maritimes and Northeast|Maritimes and Northeast|
gas|CAN-AB>CAN-BC>USA-WA|450|Westcoast i GTN|Westcoast and GTN|
gas|CAN-BC>CAN-AB|400|NGTL (Montney)|NGTL (Montney)|
gas|USA-WA>USA-OR>USA-CA|250|GTN|GTN|
gas|CAN-SK>USA-DAK>USA-IA>USA-IL|250|Northern Border|Northern Border|
gas|CAN-SK>USA-MTW>USA-DAK>USA-MN>USA-WI>USA-IL|320|Alliance i Viking|Alliance and Viking|
gas|USA-NY>CAN-ON|150|Niagara|Niagara|
gas|USA-MI>CAN-ON|350|Dawn|Dawn|
gas|USA-TX>USA-LA|3000|Magistrale Zatoki|Gulf Coast trunklines|
gas|USA-OK>USA-TX|900|Midcontinent-Zatoka|Midcontinent-Gulf|
gas|USA-NM>USA-TX|900|Permian-Zatoka|Permian-Gulf|
gas|USA-NM>USA-AZ>USA-CA|700|El Paso i Transwestern|El Paso and Transwestern|
gas|USA-MTW>USA-IDU>USA-NV>USA-CA|300|Kern River i Ruby|Kern River and Ruby|
gas|USA-MTW>USA-CO>USA-NEK>USA-MO>USA-IL>USA-IN>USA-OH|400|Rockies Express|Rockies Express|
gas|USA-OK>USA-NEK>USA-IA>USA-MN|500|Northern Natural|Northern Natural|
gas|USA-OK>USA-AR>USA-TN|400|Fayetteville Express|Fayetteville Express|
gas|USA-LA>USA-MS>USA-AL>USA-GA>USA-SC>USA-NC>USA-VA>USA-MDD>USA-NJ>USA-NY|1500|Transco|Transco|
gas|USA-LA>USA-MS>USA-TN>USA-KYW>USA-OH|900|Tennessee Gas i Columbia Gulf|Tennessee Gas and Columbia Gulf|
gas|USA-AL>USA-FL|500|Sabal Trail i FGT|Sabal Trail and FGT|
gas|USA-PA>USA-NJ|900|Transco Leidy|Transco Leidy|
gas|USA-PA>USA-NY>USA-SNE>USA-MA>USA-NNE|400|Algonquin i Tennessee Gas|Algonquin and Tennessee Gas|
gas|USA-PA>USA-OH>USA-MI|700|Rover i Nexus|Rover and Nexus|
gas|USA-PA>USA-KYW>USA-VA|600|Mountain Valley i Columbia Gas|Mountain Valley and Columbia Gas|
gas|USA-IL>USA-WI|200|Guardian|Guardian|
gas|IND-GJ>IND-MP>IND-UP>IND-DL>IND-HR>IND-PB|250|Hazira-Vijaipur-Jagdishpur|Hazira-Vijaipur-Jagdishpur|
gas|IND-GJ>IND-MH>IND-KA|150|Dabhol-Bengaluru|Dabhol-Bengaluru|
gas|IND-AP>IND-TG>IND-MH|120|East-West Pipeline|East-West Pipeline|
gas|IND-UP>IND-BR>IND-JH>IND-WB>IND-OR|100|Pradhan Mantri Urja Ganga|Pradhan Mantri Urja Ganga|
gas|IND-GJ>IND-RJ|60|Sieć Radżasthanu|Rajasthan network|
gas|IND-BR>IND-AS>IND-NES|30|Barauni-Guwahati|Barauni-Guwahati|
gas|IND-KA>IND-KL|30|Koczin-Mangaluru|Kochi-Mangaluru|
gas|IND-AP>IND-TN|40|Nellore-Ćennaj|Nellore-Chennai|
gas|KOR-CHC>KOR-SEO>KOR-GAN|250|KOGAS|KOGAS|
gas|KOR-CHC>KOR-JLB>KOR-BUS>KOR-GSB|200|KOGAS (południe)|KOGAS (south)|
gas|JPN-HOR>JPN-TOK|40|Niigata-Tokio|Niigata-Tokyo|
gas|RUS-MOW>RUS-SMO|400|Pierścień moskiewski-Białoruś|Moscow Ring-Belarus|
gas|RUS-TUL>RUS-BEL|600|Jelec-Kursk|Yelets-Kursk|
gas|BLR-MI>BLR-MA|60|Sieć białoruska (wschód)|Belarusian network (east)|
gas|BLR-MI>BLR-BR>BLR-HO|60|Sieć białoruska (południe)|Belarusian network (south)|"""
# ---------- energetyka: pary państw, MW (NTC w przybliżeniu, kierunek większy) ----------
NTC = """DEU-FRA 3000,DEU-NLD 5000,DEU-CHE 4600,DEU-AUT 5400,DEU-CZE 2100,DEU-POL 3000,DEU-DNK 3500,DEU-LUX 2300,DEU-BEL 1000,FRA-BEL 4300,FRA-ITA 4350,FRA-CHE 3200,FRA-ESP 2800,FRA-LUX 400,BEL-NLD 3400,BEL-LUX 700,CHE-ITA 4200,CHE-AUT 1200,AUT-ITA 500,AUT-SVN 950,AUT-HUN 1000,AUT-CZE 900,CZE-SVK 2500,CZE-POL 1500,POL-SVK 1300,POL-LTU 500,POL-UKR 1500,SVK-HUN 2600,SVK-UKR 900,HUN-UKR 1000,HUN-ROU 1700,HUN-SRB 1000,HUN-HRV 1700,HUN-SVN 1200,SVN-HRV 2000,SVN-ITA 700,HRV-BIH 1200,HRV-SRB 600,BIH-SRB 800,BIH-MNE 600,SRB-ROU 1300,SRB-BGR 600,SRB-MKD 600,SRB-KOS 500,SRB-MNE 500,KOS-ALB 500,KOS-MKD 400,KOS-MNE 300,ALB-MNE 400,ALB-GRC 400,MKD-GRC 1000,MKD-BGR 500,MKD-ALB 0,BGR-ROU 2500,BGR-GRC 1700,BGR-TUR 700,GRC-TUR 600,ROU-UKR 700,ROU-MDA 900,UKR-MDA 1200,ESP-PRT 4200,ESP-MAR 900,ESP-AND 200,FRA-AND 100,LTU-LVA 1300,LVA-EST 1200,SWE-NOR 3800,SWE-FIN 2600,NOR-FIN 100,RUS-BLR 1000,RUS-KAZ 2000,RUS-GEO 700,RUS-AZE 400,RUS-MNG 300,RUS-CHN 750,GEO-TUR 1050,GEO-AZE 700,GEO-ARM 300,ARM-IRN 1000,AZE-IRN 600,IRN-TUR 600,IRN-IRQ 1250,IRN-TKM 400,IRN-AFG 250,IRN-PAK 200,TUR-IRQ 600,TUR-SYR 500,KAZ-UZB 1500,KAZ-KGZ 1000,UZB-KGZ 1000,UZB-TJK 800,UZB-TKM 800,UZB-AFG 500,TJK-AFG 300,TJK-KGZ 500,TKM-AFG 200,TJK-PAK 0,IND-NPL 2000,IND-BTN 3000,IND-BGD 2660,CHN-MMR 700,CHN-VNM 1000,CHN-LAO 1500,CHN-MNG 300,CHN-PRK 200,LAO-THA 6500,LAO-VNM 2800,LAO-KHM 500,THA-MYS 600,THA-KHM 0,VNM-KHM 250,MYS-SGP 1000,MYS-IDN 230,USA-CAN 21000,USA-MEX 1500,MEX-GTM 240,GTM-SLV 300,GTM-HND 300,SLV-HND 300,HND-NIC 300,NIC-CRI 300,CRI-PAN 300,COL-ECU 500,ECU-PER 110,COL-VEN 300,VEN-BRA 200,BRA-ARG 2200,BRA-URY 570,ARG-URY 2000,ARG-PRY 3000,BRA-PRY 7000,ARG-CHL 200,GUY-SUR 0,EGY-LBY 200,EGY-SDN 300,EGY-JOR 550,JOR-SYR 800,SYR-LBN 300,ISR-JOR 200,ISR-PSE 900,JOR-IRQ 150,SAU-KWT 1200,SAU-BHR 600,SAU-QAT 750,SAU-ARE 1200,SAU-JOR 0,ARE-OMN 700,KWT-IRQ 500,MAR-DZA 0,DZA-TUN 700,TUN-LBY 300,SEN-MLI 300,SEN-MRT 250,CIV-GHA 327,CIV-MLI 200,CIV-BFA 200,CIV-LBR 240,CIV-GIN 240,GHA-TGO 600,GHA-BFA 250,TGO-BEN 600,BEN-NGA 600,NGA-NER 300,GIN-SEN 300,GIN-SLE 200,SLE-LBR 200,GMB-SEN 100,GNB-SEN 50,ETH-SDN 300,ETH-KEN 2000,ETH-DJI 200,KEN-UGA 300,KEN-TZA 1000,UGA-RWA 200,RWA-BDI 100,RWA-COD 100,TZA-RWA 90,TZA-ZMB 0,ZMB-COD 550,ZMB-ZWE 1400,ZMB-NAM 300,ZWE-ZAF 600,ZWE-MOZ 500,ZWE-BWA 650,MOZ-ZAF 2500,ZAF-BWA 800,ZAF-NAM 700,ZAF-LSO 230,ZAF-SWZ 1400,MOZ-SWZ 1000,COD-COG 60,TCD-CMR 0,AGO-NAM 0"""
CABLE = """DEU-NI NOR-RO 1400 NordLink|NordLink;NLD-NN NOR-SO 700 NorNed|NorNed;NLD-NN DNK-83 700 COBRAcable|COBRAcable;GBR-NE NOR-RO 1400 North Sea Link|North Sea Link;GBR-EM DNK-83 1400 Viking Link|Viking Link;GBR-SE FRA-HDF 3000 IFA i ElecLink|IFA and ElecLink;GBR-SE FRA-NOR 1000 IFA2|IFA2;GBR-SE NLD-ZH 1000 BritNed|BritNed;GBR-SE BEL-VLG 1000 Nemo Link|Nemo Link;GBR-WLS IRL-EM 1000 EWIC i Greenlink|EWIC and Greenlink;GBR-SCT GBR-NIR 500 Moyle|Moyle;GBR-NIR IRL-EM 600 Łącze Louth-Tandragee|Louth-Tandragee tie;GBR-SCT GBR-WLS 2200 Western Link|Western Link;NOR-SO DNK-82 1700 Skagerrak|Skagerrak;DNK-81 SWE-VS 700 Konti-Skan|Konti-Skan;DNK-84 SWE-SK 1700 Øresund|Øresund;DNK-83 DNK-85 600 Storebælt|Great Belt;DNK-85 DEU-MV 1000 Kontek i Kriegers Flak|Kontek and Kriegers Flak;SWE-SK DEU-SH 600 Baltic Cable|Baltic Cable;SWE-SK POL-PM 600 SwePol|SwePol;SWE-SO LTU-KL 700 NordBalt|NordBalt;EST-HA FIN-18 1000 Estlink|Estlink;SWE-NM FIN-S 1200 Fenno-Skan|Fenno-Skan
ITA-SAR ITA-LAZ 1000 SAPEI|SAPEI;ITA-SAR FRA-COR 400 SACOI|SACOI;FRA-COR ITA-TOS 300 SACOI|SACOI;ITA-SIC ITA-CAL 2000 Sorgente-Rizziconi|Sorgente-Rizziconi;ITA-SIC ITA-CAM 500 Tyrrhenian Link|Tyrrhenian Link;ITA-SIC MLT 200 Malta-Sycylia|Malta-Sicily;ITA-ABR MNE-PC 600 MONITA|MONITA;ITA-PUG GRC-EPW 500 GRITA|GRITA;GRC-ATT GRC-KRI 1000 Ariadne|Ariadne Interconnector;GRC-ATT GRC-AEG 400 Cyklady|Cyclades link;ESP-VC ESP-IB 400 Rómulo|Rómulo;SAU-MED EGY 1500 Łącze Egipt-Arabia Saudyjska|Egypt-Saudi link;JPN-HOK JPN-TOH 900 Kitahon|Kitahon;JPN-CGK JPN-KYU 2800 Łącze Kanmon|Kanmon link;JPN-CGK JPN-SHI 1200 Honshi|Honshi link;JPN-KIN JPN-SHI 1400 Kii Channel|Kii Channel;KOR-JLB KOR-JEJ 900 Jeju HVDC|Jeju HVDC;CHN-HI CHN-GD 1200 Łącze Hajnanu|Hainan link;IND-TN LKA 0 Projekt Indie-Sri Lanka|India-Sri Lanka project;RUS-KDA UKR-CRI 850 Most energetyczny na Krym|Crimea energy bridge;RUS-ROS UKR-DON 1200 Łącze Rostów-Donieck|Rostov-Donetsk link;RUS-ROS UKR-LUH 800 Łącze Rostów-Ługańsk|Rostov-Luhansk link;CYP-N CYP-S 50 Łącze przez Zieloną Linię|Green Line tie
CHN-SC CHN-SH 14000 Xiangjiaba-Szanghaj i Jinping-Sunan UHVDC|Xiangjiaba-Shanghai and Jinping-Sunan UHVDC;CHN-SC CHN-ZJ 16000 Xiluodu i Baihetan UHVDC|Xiluodu and Baihetan UHVDC;CHN-XJ CHN-AH 12000 Changji-Guquan UHVDC|Changji-Guquan UHVDC;CHN-XJ CHN-HA 8000 Hami-Zhengzhou UHVDC|Hami-Zhengzhou UHVDC;CHN-NM CHN-SD 20000 UHV Mongolia Wewn.-Szantung|Inner Mongolia-Shandong UHV;CHN-NM CHN-JS 10000 Ximeng-Taizhou UHVDC|Ximeng-Taizhou UHVDC;CHN-YN CHN-GD 25000 Junnan-Guangdong UHVDC|Yunnan-Guangdong UHVDC;CHN-NX CHN-ZJ 8000 Lingzhou-Shaoxing UHVDC|Lingzhou-Shaoxing UHVDC;CHN-GS CHN-HN 8000 Jiuquan-Hunan UHVDC|Jiuquan-Hunan UHVDC;CHN-QH CHN-HA 8000 Qinghai-Henan UHVDC|Qinghai-Henan UHVDC;CHN-HB CHN-GD 6000 Trzy Przełomy-Guangdong|Three Gorges-Guangdong
BRA-PA BRA-SP 4000 Belo Monte UHVDC|Belo Monte UHVDC;BRA-PA BRA-RJ 4000 Belo Monte UHVDC 2|Belo Monte UHVDC 2;BRA-AM BRA-SP 6300 Rio Madeira HVDC|Rio Madeira HVDC;IND-CT IND-HR 3000 Champa-Kurukshetra HVDC|Champa-Kurukshetra HVDC;IND-CT IND-TN 6000 Raigarh-Pugalur HVDC|Raigarh-Pugalur HVDC;IND-AS IND-UP 6000 Biswanath-Agra HVDC|Biswanath-Agra HVDC;USA-OR USA-CA 7900 Pacific Intertie|Pacific Intertie;USA-IDU USA-CA 2400 Intermountain|Intermountain Power;CAN-QC USA-MA 2000 Québec-New England HVDC|Québec-New England HVDC;CAN-QC USA-NY 1250 Champlain Hudson|Champlain Hudson Power Express;CAN-NL CAN-NS 500 Maritime Link|Maritime Link;CAN-NL CAN-QC 5400 Churchill Falls|Churchill Falls;DEU-SH DEU-BY 0 SuedLink (w budowie)|SuedLink (under construction)"""
def land():
    L, rd, rl = borders(); nb = collections.defaultdict(set); dom = collections.defaultdict(list); xs = collections.defaultdict(list)
    linked = {frozenset(rid(x) for x in s.split()[1:3]) for s in LINK.replace("\n", ";").split(";")}
    # samotne enklawy bez granicy w rastrze
    for (a, b), km in L.items(): nb[a].add(b); nb[b].add(a)
    for j, r in enumerate(REG):
        if not nb[j] and not r["coastal"]: k = min((k for k in range(len(REG)) if k != j), key=lambda k: geoms[k].distance(geoms[j])); L[(min(j, k), max(j, k))] = 10.; nb[j].add(k); print("enklawa", r["id"], REG[k]["id"])
    for p, km in L.items(): (dom if REG[p[0]]["iso3"] == REG[p[1]]["iso3"] else xs)[tuple(sorted({REG[p[0]]["iso3"], REG[p[1]]["iso3"]}))].append(p)
    deg = collections.Counter(); wr = {}
    lp = {k: math.sqrt(max(.02, ppp(k))) for k in range(len(REG))}
    for p, km in L.items(): wr[p] = (rd.get(p, 0) + .15 + km / 400) ** .7 * math.sqrt(min(1, km / 15))
    OCC = {r["id"] for r in REG if r.get("occupied_by")}
    def front(a, b): return "UKR" in (a[:3], b[:3]) and (a in OCC) != (b in OCC) and "RUS" not in (a[:3], b[:3])  # linia frontu
    def road(p, c, st=None):
        a, b = (REG[k]["id"] for k in p)
        if front(a, b): c, st = 0, "closed"
        elif {a, b} & OCC and "RUS" in (a[:3], b[:3]): c, st = 15, "restricted" 
        if frozenset((a, b)) in linked: return
        c = ROADX.get(",".join(sorted((a, b))), c); add(a, b, "road", c, status=st)
    def railcap(p, c, st=None):
        a, b = sorted(REG[k]["id"] for k in p); c = RAILX.get(f"{a},{b}", RAILX.get(f"{b},{a}", c))
        if front(a, b): c, st = 0, "closed"
        elif {a, b} & OCC and "RUS" in (a[:3], b[:3]): c, st = 12, "restricted"
        if st == "closed": add(a, b, "rail", 0, status=st); return
        if c and not (frozenset((a, b)) in linked and any(s.startswith("rail " + x) for s in LINK.replace("\n", ";").split(";") for x in (f"{a} {b}", f"{b} {a}"))): add(a, b, "rail", c, status=st)
    for (iso,), ps in ((k, v) for k, v in dom.items() if len(k) == 1):
        # każdy region wysyła na zewnątrz część swojego tonażu; krawędź = średnia przydziałów z obu końców
        i = CO[iso]["ind"]; T = nat(iso); js = {k for p in ps for k in p}; out = {}
        for k in js:
            q = [p for p in ps if k in p]; w = [wr[p] * lp[p[0] if p[1] == k else p[1]] for p in q]; s = sum(w); sh = .55 * REG[k]["gdp_share"] + .45 * REG[k]["population"] / i["population"]; t = T * .85 * sh ** .85 * len(js) ** -.0
            for p, x in zip(q, w): out[p] = out.get(p, 0) + t * x / s / 2
        for p in ps: road(p, max(.3, out[p]) * 1.0)
        rp = [p for p in ps if rl.get(p)]; N = RAIL.get(iso, 0)
        if rp and N:
            w = [math.sqrt(rl[p]) * (lp[p[0]] * lp[p[1]]) ** .5 for p in rp]; tot = N * max(1, .45 * math.sqrt(len(js))) * 1.7
            for p, x in zip(rp, w): railcap(p, max(.2, tot * x / sum(w)))
    for (A, B), ps in ((k, v) for k, v in xs.items() if len(k) == 2):
        fr = FR.get(f"{A}-{B}", FR.get(f"{B}-{A}", 1 if A in EU and B in EU else .6 if {A, B} <= {"USA", "CAN", "MEX"} or {A, B} <= EAEU else .5 if (A in EU or A in EFTAN) and (B in EU or B in EFTAN) else .3))
        X = .06 * math.sqrt(nat(A) * nat(B)) * fr; w = [wr[p] * math.sqrt(lp[p[0]] * lp[p[1]]) for p in ps]
        rp = [p for p in ps if rl.get(p)]; NR = .12 * math.sqrt(RAIL.get(A, 0) * RAIL.get(B, 0)) * (fr if fr < .3 else 1); wrl = {p: math.sqrt(rl[p]) * math.sqrt(lp[p[0]] * lp[p[1]]) for p in rp}
        st = "closed" if fr == 0 else "restricted" if fr < .15 else None
        for p, x in zip(ps, w): road(p, 0 if fr == 0 else max(.05, X * x / sum(w)), st)
        for p in rp:
            if NR or fr == 0: railcap(p, max(0 if fr == 0 else .1, NR * wrl[p] / sum(wrl.values())), st)
    for s in LINK.replace("\n", ";").split(";"):
        t = s.split(" ", 5); pl, en = (t[5].split("|") + [""])[:2] if len(t) > 5 else ("", ""); 
        if not pl and "||" in t[4]: t[4] = t[4].replace("||", "")
        add(t[1], t[2], t[0], float(t[3]), float(t[4].split("|")[0]), pl or None, en or None)
    # ---- przesył energii: w państwie według zapotrzebowania i mocy sąsiadów
    peak = {}
    for j, r in enumerate(REG): c = CO[r["iso3"]]; i = c["ind"]; peak[j] = c["production"]["electricity_twh"] * 1e6 / 8760 * 1.5 * (.5 * r["gdp_share"] + .5 * r["population"] / i["population"]); peak[j] = max(peak[j], .5 * sum(v * (.4 if k in ("solar", "wind") else .8) for k, v in r["plants_mw"].items()))
    have = set()
    cables = [s for s in CABLE.replace("\n", ";").split(";")]
    for s in cables: a, b, c, n = s.split(" ", 3); pl, en = n.split("|"); add(a, b, "power", float(c), None, pl, en, **({"status": "construction"} if float(c) == 0 else {})); have.add(frozenset((rid(a), rid(b))))
    for key, ps in dom.items():
        for p in ps:
            if L[p] < 6 or front(*(REG[k]["id"] for k in p)): continue
            d = min(len(nb[p[0]]), len(nb[p[1]]), 6); e = frozenset(REG[k]["id"] for k in p)
            if e not in have: add(REG[p[0]]["id"], REG[p[1]]["id"], "power", max(5, 1.1 * math.sqrt(peak[p[0]] * peak[p[1]]) / max(1.5, d ** .7)))
    miss = []
    for s in NTC.split(","):
        k, c = s.split(); A, B = k.split("-"); ps = xs.get(tuple(sorted((A, B))))
        if float(c) == 0: continue
        if not ps: miss.append(k); add(A, B, "power", float(c)); continue
        ps = [p for p in ps if frozenset(REG[q]["id"] for q in p) not in have and (REG[p[0]]["id"], REG[p[1]]["id"]) not in (("X", "X"),)]; w = [math.sqrt(L[p]) * math.sqrt(math.sqrt(peak[p[0]] * peak[p[1]])) for p in ps]
        for p, x in zip(ps, w):
            if x > .06 * sum(w): add(REG[p[0]]["id"], REG[p[1]]["id"], "power", float(c) * x / sum(w))
    # Mikropaństwa zasilane w całości przez sąsiada
    pw = {e[k] for e in E if e["mode"] == "power" for k in "ab"}
    for j, r in enumerate(REG):
        if r["id"] not in pw and nb[j]: k = max(nb[j], key=lambda k: L[(min(j, k), max(j, k))]); add(r["id"], REG[k]["id"], "power", max(5, min(200, .4 * peak[j])))
    if miss: print("NTC bez wspólnej granicy:", miss)
def pipes():
    for l in PIPE.splitlines():
        t = l.split("|"); path = t[1].split(">"); st = (t[5] if len(t) > 5 else "") or None; cap = float(t[2]); des = float(t[6]) if len(t) > 6 and t[6] else None
        if cap == 0 and not des: continue
        for a, b in zip(path, path[1:]): add(a, b, "pipeline_" + t[0], cap, None, t[3], t[4], st, **({"design": des} if des else {}))
def main():
    seas(); ports(); land(); pipes()
    bas = [{k: b[k] for k in ("id", "name_pl", "name_en", "lat", "lon")} for b in BR.BAS]
    (OUT / "network.json").write_text('{"basins":[\n' + ",\n".join(json.dumps(b, ensure_ascii=False) for b in bas) + '\n],\n"edges":[\n' + ",\n".join(json.dumps(e, ensure_ascii=False) for e in E) + "\n]}\n")
    print(len(bas), "akwenów", len(E), "krawędzi", collections.Counter(e["mode"] for e in E))
if __name__ == "__main__": main()

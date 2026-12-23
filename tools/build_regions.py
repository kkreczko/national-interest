"""Buduje data/world/regions.json i uzupełnia capital_region w countries.json. Wymaga tools/build_countries.py."""
import collections, csv, json, math, sys, unicodedata
import numpy as np, shapely
from shapely.geometry import Point
import geo, world_regions as WR
from geo import ROOT, RAW
OUT = ROOT / "data/world"; C = json.load(open(OUT / "countries.json")); CO = {c["iso3"]: c for c in C}
regs, geoms, R = geo.load(); IDX = {r["id"]: j for j, r in enumerate(regs)}
BYC = collections.defaultdict(list)
for j, r in enumerate(regs): BYC[r["iso3"]].append(j)
# Akweny: id, nazwy, środek (lat, lon), prostokąty (lon0, lat0, lon1, lat1) w kolejności sprawdzania
B = """caspian|Morze Kaspijskie|Caspian Sea|42,50.5|46,36,55,48
azov|Morze Azowskie|Sea of Azov|46,36.5|34.8,45.3,39.6,47.4
marmara|Morze Marmara|Sea of Marmara|40.7,28|26.8,40.2,30,41.1
black|Morze Czarne|Black Sea|43.2,34|27.3,40.9,42,47
aegean|Morze Egejskie|Aegean Sea|38.6,25|22.8,36.4,28.4,41.2
adriatic|Morze Adriatyckie|Adriatic Sea|42.8,16|12,40.9,19.8,46;16.5,39.7,19.8,42;18.6,39.9,20.1,42
ionian|Morze Śródziemne Środkowe|Central Mediterranean|35.5,18|10,30,23.2,41;19,36,23.2,40;10.8,36.4,12.8,38.3
eastmed|Morze Śródziemne Wschodnie|Eastern Mediterranean|34,29.5|23.2,30.6,36.9,37.4
tyrrhenian|Morze Tyrreńskie|Tyrrhenian Sea|40,12|8.1,37.9,16.3,44.5
westmed|Morze Śródziemne Zachodnie|Western Mediterranean|39,4.5|-5.6,35,10,44.5
baltic|Bałtyk|Baltic Sea|56.8,18.5|9.4,53.5,30.5,60.0;10.4,54,13,56.2
bothnia|Zatoka Botnicka i Fińska|Gulfs of Bothnia and Finland|61.5,20|16.5,59.4,30.6,66
kattegat|Kattegat i Skagerrak|Kattegat and Skagerrak|57.8,10.5|7,56,13,59.8
northsea|Morze Północne|North Sea|56,3.5|-3.5,51,9.4,61.2
channel|Kanał La Manche|English Channel|50,-2.5|-5.8,48.4,1.8,51.2
irish|Morze Irlandzkie|Irish Sea|53.6,-4.8|-7.2,51,-2.6,55.6
biscay|Zatoka Biskajska i Atlantyk Iberyjski|Bay of Biscay and Iberian Atlantic|44,-10|-14,35.8,0,48.4
norwegian|Morze Norweskie|Norwegian Sea|66,4|-1,61.2,20,70.2
barents|Morze Barentsa i Białe|Barents and White Seas|73,38|20,63.5,68,82
arctic|Morza Syberyjskie|Siberian Arctic Seas|75,110|68,66,180,82
iceland|Atlantyk Północny|North Atlantic|58,-28|-75,55.6,-6,84;-14,48.4,-5.5,60
redsea|Morze Czerwone|Red Sea|20,38.5|32,12.8,43.4,30.2
gulf|Zatoka Perska|Persian Gulf|27,51.2|47,23.8,56.2,30.8
arabian|Morze Arabskie|Arabian Sea|15,63|43.3,8,77.8,27
laccadive|Ocean Indyjski Środkowy|Central Indian Ocean|2,78|50,-12,81,8.6
bengal|Zatoka Bengalska|Bay of Bengal|13,88|77.8,5.5,98.9,24
malacca|Morze Andamańskie|Andaman Sea|8,96|94,3,100.6,17
swindian|Ocean Indyjski Zachodni|Western Indian Ocean|-15,52|28,-36,65,8
siam|Zatoka Tajlandzka|Gulf of Thailand|9.5,101.8|99,6,105,14
scs|Morze Południowochińskie|South China Sea|13,113|100,1,121,23.6
java|Morze Jawajskie i Celebes|Java and Celebes Seas|-3.5,114|104.5,-9.5,127,1;116,-4,126,6
philippine|Morze Filipińskie|Philippine Sea|15,130|121,4,150,26
ecs|Morze Wschodniochińskie|East China Sea|28.5,124|116.8,23.6,131,33.2
yellow|Morze Żółte|Yellow Sea|36.5,122.8|117,31.5,127,41
japan|Morze Japońskie|Sea of Japan|40.5,134.5|127,33.2,142,52
okhotsk|Morze Ochockie|Sea of Okhotsk|54,149|140,43.8,162,62
nwpac|Pacyfik Północno-Zachodni|North-West Pacific|36,152|129,26,180,60
bering|Morze Beringa|Bering Sea|58,-176|160,52,180,66;-180,51,-157,72
alaska|Zatoka Alaska|Gulf of Alaska|56,-146|-157,54,-130,62
nepac|Pacyfik Północno-Wschodni|North-East Pacific|38,-132|-139,30,-116,56
hawaii|Pacyfik Środkowy|Central Pacific|12,-168|-180,-3,-140,30;150,-3,180,26
sepac|Pacyfik Południowo-Wschodni|South-East Pacific|-25,-80|-120,-57,-68,1.4
gom|Zatoka Meksykańska|Gulf of Mexico|25,-91|-98.5,17.8,-81,31
caribbean|Morze Karaibskie|Caribbean Sea|15,-73|-89,7.5,-59,22.6
useast|Atlantyk Północno-Zachodni|North-West Atlantic|37,-68|-82,22,-52,47
camerica|Pacyfik Środkowoamerykański|Central American Pacific|9,-96|-120,1.4,-77,33
greatlakes|Wielkie Jeziora|Great Lakes|44.5,-84.5|-92.3,41.2,-76,49
stlawrence|Zatoka Świętego Wawrzyńca|Gulf of Saint Lawrence|48.5,-61.5|-75,45,-52,52.5
labrador|Morze Labradorskie i Zatoka Hudsona|Labrador Sea and Hudson Bay|58,-56|-96,51,-52,75
guiana|Atlantyk Równikowy|Equatorial Atlantic|6,-42|-62,-3,-34,11
brazil|Atlantyk Południowo-Zachodni|South-West Atlantic|-24,-38|-70,-57,-30,-3
canary|Atlantyk Wschodni|Eastern Atlantic|25,-22|-32,8,-5,38.5
guinea|Zatoka Gwinejska|Gulf of Guinea|2,3|-17,-6,14,9
satl|Atlantyk Południowy|South Atlantic|-25,5|-20,-38,20,-6
timor|Morze Timorskie i Arafura|Timor and Arafura Seas|-11,129|112,-23,142,-8
coral|Morze Koralowe|Coral Sea|-16,154|140,-29,170,-1
tasman|Morze Tasmana|Tasman Sea|-38,160|140,-50,180,-28
southaus|Ocean Indyjski Południowo-Wschodni|South-East Indian Ocean|-34,120|105,-45,141,-23
spac|Pacyfik Południowy|South Pacific|-20,-172|165,-35,180,-3;-180,-35,-140,-3""".splitlines()
BAS = []
for l in B:
    i, pl, en, c, bx = l.split("|"); la, lo = map(float, c.split(",")); BAS.append(dict(id=i, name_pl=pl, name_en=en, lat=la, lon=lo, box=[tuple(map(float, x.split(","))) for x in bx.split(";")]))
def basin(lat, lon):
    for b in BAS:
        if any(x0 <= lon <= x1 and y0 <= lat <= y1 for x0, y0, x1, y1 in b["box"]): return b["id"]
    return min(BAS, key=lambda b: geo.km((lat, lon), (b["lat"], b["lon"])))["id"]
# wybrzeże: komórki regionu stykające się z oceanem (duże składowe wody)
from scipy import ndimage as nd
def coast():
    f = geo.CACHE / "coast.json"
    if f.exists() and f.stat().st_mtime > (geo.CACHE / "geo.pkl").stat().st_mtime and f.stat().st_mtime > __import__("pathlib").Path(__file__).stat().st_mtime: return json.load(open(f))
    W = R == 0; lab, n = nd.label(W); sz = np.bincount(lab.ravel()); sea = sz > 60000; sea[0] = False; S = sea[lab]
    out = collections.defaultdict(collections.Counter)
    for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
        N = np.roll(S, (dy, dx), (0, 1)) & ~W; ys, xs = np.nonzero(N); v = R[ys, xs]
        for y, x, r in zip(ys[::1].tolist(), xs.tolist(), v.tolist()): out[r - 1][(y // 10, x // 10)] += 1
    res = {}
    for r, c in out.items():
        cnt = collections.Counter()
        for (y, x), k in c.items(): cnt[basin(90 - (y + .5) * .2, (x + .5) * .2 - 180)] += k * math.cos(math.radians(90 - y * .2)) + .001
        res[r] = dict(cnt)
    json.dump(res, open(f, "w")); return json.load(open(f))
# wyjątki: główne morze regionu, gdy linia brzegowa myli (najważniejszy port)
SEA = {"ESP-CB": "biscay", "ESP-PV": "biscay", "ESP-AS": "biscay", "NLD-ZH": "northsea", "FRA-OM": "caribbean", "ITA-CAM": "tyrrhenian", "ITA-LAZ": "tyrrhenian", "USA-TX": "gom", "USA-LA": "gom", "USA-MS": "gom", "USA-AL": "gom", "USA-GA": "useast", "USA-SC": "useast", "BEL-VLG": "northsea",
    "CAN-ON": "greatlakes", "USA-MI": "greatlakes", "USA-OH": "greatlakes", "USA-IL": "greatlakes", "USA-IN": "greatlakes", "USA-WI": "greatlakes", "USA-MN": "greatlakes",
    "DEU-SH": "baltic", "DEU-MV": "baltic", "DEU-NI": "northsea", "DEU-HH": "northsea", "DEU-HB": "northsea", "FRA-NOR": "channel", "FRA-BRE": "biscay", "FRA-HDF": "channel", "ESP-AN": "westmed", "ESP-GA": "biscay", "RUS-KDA": "black", "RUS-ROS": "azov", "UKR-DON": "azov", "UKR-ZAP": "azov", "UKR-KHE": "black", "UKR-CRI": "black", "TUR-TR1": "marmara", "TUR-TR2": "marmara", "TUR-TR4": "marmara",
    "TUR-TR3": "aegean", "SWE-SK": "baltic", "SWE-VS": "kattegat", "SWE-SM": "baltic", "DNK-84": "kattegat", "DNK-85": "baltic", "DNK-83": "northsea", "DNK-82": "kattegat", "DNK-81": "kattegat", "DNK-GL": "iceland", "RUS-SPE": "bothnia", "FIN-18": "bothnia", "FIN-S": "bothnia", "EST-HA": "bothnia", "EST-VI": "bothnia", "GRC-ATT": "aegean", "GRC-PWG": "ionian", "GRC-THE": "aegean", "GRC-EPW": "ionian", "GRC-CMA": "aegean", "GRC-KRI": "aegean", "ITA-PUG": "adriatic", "ITA-CAL": "tyrrhenian", "ITA-SIC": "ionian", "ITA-BAS": "ionian", "ITA-LIG": "westmed", "ITA-TOS": "tyrrhenian", "ITA-SAR": "tyrrhenian",
    "GBR-SE": "channel", "GBR-SW": "irish", "GBR-LND": "northsea", "GBR-SCT": "northsea", "GBR-NIR": "irish", "GBR-NW": "irish", "GBR-WLS": "irish", "IRL-EM": "irish", "IRL-S": "iceland", "IRL-NW": "iceland", "NOR-OS": "kattegat", "NOR-SO": "kattegat", "NOR-RO": "northsea", "NOR-VE": "northsea", "RUS-KAR": "barents", "RUS-ARK": "barents", "RUS-YAN": "arctic", "RUS-KYA": "arctic", "RUS-SA": "arctic", "RUS-SAK": "okhotsk", "RUS-KHA": "japan", "RUS-PRI": "japan",
    "EGY-00": "eastmed", "ISR-D": "redsea", "ISR-M": "eastmed", "JOR-00": "redsea", "MAR-00": "canary", "MEX-00": "gom", "COL-00": "caribbean", "PAN-00": "caribbean", "CRI-00": "caribbean", "GTM-00": "caribbean", "HND-00": "caribbean", "NIC-00": "camerica", "THA-00": "siam", "MYS-00": "malacca", "SGP-00": "scs", "IDN-00": "java", "PHL-00": "scs", "VNM-00": "scs", "TWN-00": "ecs", "ZAF-00": "swindian", "AUS-00": "southaus", "NZL-00": "tasman", "MMR-00": "malacca", "YEM-00": "arabian", "SAU-MAK": "redsea", "SAU-EST": "gulf", "OMN-MUN": "gulf", "OMN-MUS": "arabian", "ARE-RKF": "arabian",
    "USA-FL": "useast", "USA-AK": "alaska", "USA-CA": "nepac", "USA-HI": "hawaii", "USA-PR": "caribbean", "CAN-NL": "useast", "CAN-QC": "stlawrence", "CAN-NS": "useast", "CAN-NB": "useast", "CHN-GD": "scs", "CHN-HK": "scs", "CHN-SH": "ecs", "CHN-JS": "yellow", "CHN-SD": "yellow", "CHN-ZJ": "ecs", "CHN-FJ": "ecs", "JPN-TOK": "nwpac", "JPN-TKA": "nwpac", "JPN-KIN": "nwpac", "JPN-CGK": "japan", "JPN-SHI": "nwpac", "JPN-KYU": "ecs", "JPN-OKI": "ecs", "JPN-HOK": "nwpac", "JPN-TOH": "nwpac", "JPN-HOR": "japan", "JPN-KIT": "nwpac", "KOR-BUS": "japan", "KOR-SEO": "yellow", "KOR-JLB": "yellow", "KOR-JEJ": "ecs", "KOR-GAN": "japan", "PRK-00": "yellow", "IND-TN": "bengal", "IND-KL": "laccadive", "LKA-00": "bengal", "FRA-PAC": "westmed", "FRA-COR": "tyrrhenian", "TUR-TR6": "eastmed", "CYP-S": "eastmed", "CYP-N": "eastmed", "ARG-00": "brazil", "CHL-00": "sepac", "BRA-MA": "guiana", "BRA-CE": "guiana", "ISL-SV": "iceland", "ISL-LB": "iceland", "IRN-HOR": "gulf", "IRN-SIB": "arabian", "PRT-AL": "biscay", "PRT-AG": "biscay", "PRT-LI": "biscay", "ESP-CN": "canary", "BGD-00": "bengal", "PAK-00": "arabian", "DZA-00": "westmed", "TUN-00": "ionian", "ALB-NO": "adriatic", "ALB-SO": "adriatic", "MLT-MT": "ionian", "SLE-00": "guinea"}
FAR = {"DNK-GL", "FRA-OM"}  # terytoria zamorskie: prawie bez upraw i nowych elektrowni
FORCE = {"DEU-HH", "GBR-LND", "CAN-ON", "USA-MI", "USA-OH", "USA-IL", "USA-IN", "USA-WI", "USA-MN"}  # porty w głębi lądu i na Wielkich Jeziorach
INLAND = {"BEL-WAL", "IRQ-X", "SVN-VZ", "ITA-UMB", "MNE-NO", "USA-PA", "COD-X", "LTU-KU", "UKR-DNI", "GEO-X", "AZE-X", "BIH-SRP", "PSE-X", "CHN-BJ", "DEU-BB", "FRA-X"}
FUELS = "coal gas oil nuclear hydro wind solar other".split(); CF = dict(coal=.5, gas=.4, oil=.3, nuclear=.82, hydro=.4, wind=.27, solar=.14, other=.55)
FM = {"Coal": "coal", "Petcoke": "coal", "Gas": "gas", "Oil": "oil", "Nuclear": "nuclear", "Hydro": "hydro", "Wind": "wind", "Solar": "solar", "Storage": None}
# źródła, których brak w bazie WRI (2021) albo które się zmieniły; udział w mocy kraju
PLANT = {"nuclear": {"ARE": {"ARE-AZ": 1}, "BLR": {"BLR-HR": 1}, "UKR": {"UKR-RIV": .36, "UKR-KHM": .26, "UKR-MYK": .38}, "FIN": {"FIN-W": .77, "FIN-18": .23}, "PAK": {"PAK-00": 1}, "TWN": {"TWN-00": 1}, "IRN": {"IRN-BUS": 1}, "SVK": {"SVK-ZA": 1}, "NLD": {"NLD-ZE": 1}, "JPN": {"JPN-KIN": .52, "JPN-KYU": .32, "JPN-SHI": .06, "JPN-TOH": .05, "JPN-CGK": .05},
    "SWE": {"SWE-VS": .55, "SWE-OM": .28, "SWE-SO": .17}, "CHE": {"CHE-NW": .85, "CHE-MI": .15}, "BEL": {"BEL-VLG": .5, "BEL-WAL": .5}, "ESP": {"ESP-CT": .43, "ESP-EX": .28, "ESP-VC": .15, "ESP-CM": .14}, "RUS": {"RUS-SPE": .15, "RUS-BEL": .23, "RUS-SAR": .14, "RUS-ROS": .14, "RUS-NGP": .14, "RUS-SMO": .1, "RUS-KAR": .06, "RUS-SVE": .04}}}
def nuts(f):
    d = json.load(open(RAW / f"eurostat/{f}.json")); g = d["dimension"]["geo"]["category"]["index"]; T = d["size"][-1]; v = d["value"]; o = {}
    for k, i in g.items():
        x = [v.get(str(i * T + t)) for t in range(T)]; x = [y for y in x if y is not None]
        if x: o[k] = x[-1]
    return o
GDP, POP = nuts("nama_10r_3gdp"), nuts("demo_r_pjanaggr3")
EXTRA = {"NO": ("NOZZ", {"NOR-RO": .5, "NOR-VE": .26, "NOR-TR": .13, "NOR-NN": .11}), "DK": ("DKZZ", {"DNK-83": 1})}  # wydobycie morskie doliczone do wybrzeża
places = [f["properties"] for f in json.load(open(RAW / "ne/ne_10m_populated_places_simple.geojson"))["features"]]
norm = lambda s: "".join(c for c in unicodedata.normalize("NFKD", (s or "").replace("ł", "l").replace("Ł", "L").replace("ø", "o").replace("ı", "i").replace("đ", "d").replace("ß", "ss")) if not unicodedata.combining(c)).lower().replace("saint", "st.").replace("-", " ").replace("’", "'").strip()
PR = collections.defaultdict(list)
for p in places:
    y, x = geo.cell(p["latitude"], p["longitude"]); r = int(R[y, x])
    if not r:
        w = R[max(0, y - 12):y + 13, max(0, x - 12):x + 13]; nz = np.argwhere(w > 0)
        if len(nz): k = nz[np.argmin(((nz - 12) ** 2).sum(1))]; r = int(w[k[0], k[1]])
    if r: PR[r - 1].append(p)
CITYPL = {l.split("=")[0]: l.split("=")[1] for l in """Nur-Sultan=Astana;Kabul=Kabul;Buenos Aires=Buenos Aires;Yerevan=Erywań;Canberra=Canberra;Baku=Baku;Dhaka=Dhaka;Thimphu=Thimphu;La Paz=La Paz;Gaborone=Gaborone;Bandar Seri Begawan=Bandar Seri Begawan;Ouagadougou=Wagadugu;Phnom Penh=Phnom Penh;Yaoundé=Jaunde;N'Djamena=Ndżamena;Santiago=Santiago;Bogota=Bogota;Bogotá=Bogota;Moroni=Moroni;Kinshasa=Kinszasa;Brazzaville=Brazzaville;San José=San José;Abidjan=Abidżan;Havana=Hawana;Djibouti=Dżibuti;Algiers=Algier;Cairo=Kair;Asmara=Asmara;Addis Ababa=Addis Abeba;Tbilisi=Tbilisi;Accra=Akra;Guatemala=Gwatemala;Conakry=Konakry;Jakarta=Dżakarta;Baghdad=Bagdad;Kingston=Kingston;Amman=Amman;Astana=Astana;Almaty=Ałmaty;Bishkek=Biszkek;Vientiane=Wientian;Beirut=Bejrut;Monrovia=Monrovia;Tripoli=Trypolis;Colombo=Kolombo;Rabat=Rabat;Antananarivo=Antananarywa;Mexico City=Meksyk;Ulaanbaatar=Ułan Bator;Maputo=Maputo;Nouakchott=Nawakszut;Lilongwe=Lilongwe;Kuala Lumpur=Kuala Lumpur;Windhoek=Windhuk;Niamey=Niamej;Abuja=Abudża;Lagos=Lagos;Kathmandu=Katmandu;Wellington=Wellington;Islamabad=Islamabad;Karachi=Karaczi;Panama City=Panama;Lima=Lima;Manila=Manila;Port Moresby=Port Moresby;Pyongyang=Pjongjang;Kigali=Kigali;Khartoum=Chartum;Dakar=Dakar;Singapore=Singapur;Mogadishu=Mogadiszu;Damascus=Damaszek;Bangkok=Bangkok;Dushanbe=Duszanbe;Ashgabat=Aszchabad;Tunis=Tunis;Taipei=Tajpej;Dodoma=Dodoma;Kampala=Kampala;Tashkent=Taszkent;Caracas=Caracas;Hanoi=Hanoi;Sanaa=Sana;Pretoria=Pretoria;Johannesburg=Johannesburg;Lusaka=Lusaka;Harare=Harare;Gaza=Gaza;Nairobi=Nairobi;Rangoon=Rangun;Naypyidaw=Naypyidaw;Vatican City=Watykan;Monaco=Monako;Praia=Praia;Victoria=Victoria;Male=Male;Malé=Male;Quito=Quito;Montevideo=Montevideo;Asunción=Asunción;Managua=Managua;Tegucigalpa=Tegucigalpa;San Salvador=San Salvador;Santo Domingo=Santo Domingo;Libreville=Libreville;Luanda=Luanda;Freetown=Freetown;Lomé=Lomé;Cotonou=Kotonu;Bangui=Bangi;Juba=Dżuba;Bujumbura=Bużumbura;São Tomé=São Tomé;Ho Chi Minh City=Ho Chi Minh""".split(";")}
CAPN = {"KAZ": "Astana", "MMR": "Naypyidaw", "PSE": "Ramallah", "LKA": "Colombo", "BOL": "La Paz", "BEN": "Cotonou", "TZA": "Dodoma", "CIV": "Abidjan", "NGA": "Abuja", "ZAF": "Pretoria", "SWZ": "Mbabane", "NLD": "Amsterdam", "YEM": "Sanaa"}
CAPR = dict(ALB="TR", AUT="W", BLR="MI", BEL="BRU", BIH="FBH", BGR="SW", HRV="ZG", CYP="S", CZE="PR", DNK="84", EST="HA", FIN="18", FRA="IDF", DEU="BE", GRC="ATT", HUN="KM", ISL="SV", IRL="EM", ITA="LAZ", KOS="PR", LVA="RI", LTU="VL", MDA="CE", MNE="PC", NLD="NH", MKD="SK", NOR="OS", POL="MZ", PRT="LI", ROU="BI", RUS="MOW", SRB="BG", SVK="BL", SVN="ZH", ESP="MD", SWE="SM", CHE="MI", UKR="KYI", GBR="LND", USA="MDD", CHN="BJ", IND="DL", JPN="TOK", KOR="SEO", CAN="ON", BRA="GO", TUR="TR5", ISR="JM", IRN="TEH", SAU="RIY", ARE="AZ", OMN="MUS", AND="AN", LUX="LU", MLT="MT", QAT="QA", KWT="KW", BHR="BH")
AR = {"CHN": "HL 17,JL 7.5,LN 5.2,NM 11.5,HE 6,SD 6.5,HA 7.5,JS 4.1,AH 5.5,SC 5.2,HN 3.6,HB 4.8,JX 2.7,YN 5.4,GZ 3.5,GX 3.3,GD 1.9,GS 5.2,SN 2.9,SX 3.9,XJ 7,NX 1.2,QH .56,XZ .44,CQ 1.9,ZJ 1.3,FJ .93,HI .49,BJ .1,TJ .33,SH .16,HK .002",
    "USA": "AK .03,AL 2.6,AR 7.6,AZ 1,CA 9,CO 11,DAK 47,FL 2.7,GA 4.3,HI .15,IA 26,IDU 7.5,IL 24,IN 13,KYW 7.5,LA 4,MA .2,MDD 1.9,MI 8,MN 21,MO 15.6,MS 5,MTW 19,NC 4.9,NEK 51,NJ .45,NM 1.8,NNE .9,NV .8,NY 4.3,OH 11,OK 11.5,OR 4.7,PA 4.6,PR .15,SC 2,SNE .15,TN 5.5,TX 29,VA 3,WA 7.5,WI 10",
    "DEU": "BB 1,BE .001,BW .8,BY 2,HB .002,HE .47,HH .005,MV 1.07,NI 1.9,NW 1.05,RP .41,SH .65,SL .035,SN .7,ST 1,TH .61", "POL": "DS 820,KP 950,LB 370,LU 1280,LD 900,MA 480,MZ 1700,OP 470,PK 430,PD 750,PM 700,SL 320,SK 400,WN 770,WP 1560,ZP 850",
    "IND": "RJ 18,UP 16.4,MH 16.9,MP 15.2,KA 10,GJ 9.8,AP 6,TG 5,TN 4.7,WB 5.2,BR 5.3,PB 4.1,HR 3.5,OR 4.1,CT 4.7,JH 1.4,AS 2.8,NES 1.6,HIM 1.2,JK .75,KL 1.2,DL .03", "NOR": "IN 200,OS 240,SO 90,RO 60,VE 60,TR 130,NN 60"}
AR = {k: {k + "-" + x.split()[0]: float(x.split()[1]) for x in v.split(",")} for k, v in AR.items()}  # powierzchnia upraw według statystyk krajowych (rząd wielkości)
PLANT["wind"] = {"DEU": {"DEU-" + k: v for k, v in dict(NI=.21, BB=.12, SH=.15, NW=.11, ST=.075, RP=.055, MV=.08, BY=.037, HE=.035, TH=.026, BW=.026, SN=.018, SL=.008, HB=.003, HH=.002).items()},
    "ITA": {"ITA-" + k: v for k, v in dict(PUG=.26, SIC=.19, CAM=.16, BAS=.13, CAL=.1, SAR=.1, MOL=.03, ABR=.02, TOS=.01).items()}}
def rnd(x): return float(f"{x:.5g}")
def split(total, w):
    s = sum(w) or 1; raw = [total * x / s for x in w]; n = [int(x) for x in raw]
    for k in sorted(range(len(w)), key=lambda k: n[k] - raw[k])[:int(total) - sum(n)]: n[k] += 1
    return n
def normed(w, d=6):
    s = sum(w); o = [round(x / s, d) for x in w]; k = max(range(len(o)), key=lambda k: o[k]); o[k] = round(o[k] + 1 - sum(o), d); return o
def main():
    co = {int(k): v for k, v in coast().items()}; plants = collections.defaultdict(collections.Counter)
    for p in csv.DictReader(open(RAW / "energy/power_plants.csv")):
        f = FM.get(p["primary_fuel"], "other")
        if not f: continue
        y, x = geo.cell(float(p["latitude"]), float(p["longitude"])); w = R[max(0, y - 5):y + 6, max(0, x - 5):x + 6]; r = int(R[y, x]) or int(w.max())
        if r: plants[r - 1][f] += float(p["capacity_mw"])
    out = [None] * len(regs); warn = []
    for iso, js in BYC.items():
        c = CO[iso]; ind = c["ind"]; full = c["tier"] == "Full"
        if full:
            pop, gdp = [], []
            for j in js:
                d = regs[j]["data"]
                if d.startswith("N:"):
                    ks = d[2:].split(",")
                    for k in ks:
                        if k not in GDP or k not in POP: warn.append(("brak NUTS", regs[j]["id"], k, k in GDP, k in POP))
                    pop.append(sum(POP.get(k, 0) for k in ks)); g = sum(GDP.get(k, 0) for k in ks)
                    for z, m in EXTRA.values(): g += GDP[z] * m.get(regs[j]["id"], 0)
                    gdp.append(g)
                else: p, x = map(float, d.split(",")); pop.append(p); gdp.append(p * x)
            if any(regs[j]["data"].startswith("N:") for j in js):  # wiersz ręczny (tys. osób, indeks) wśród danych Eurostatu
                nu = [regs[j]["data"].startswith("N:") for j in js]; pc = sum(g for g, n in zip(gdp, nu) if n) / sum(p for p, n in zip(pop, nu) if n)
                gdp = [g if n else g * 1000 * pc / 100 for g, n in zip(gdp, nu)]; pop = [p if n else p * 1000 for p, n in zip(pop, nu)]
        else: pop, gdp = [1], [1]
        pops = split(ind["population"], pop); gs = normed(gdp)
        area = []
        for j in js: area.append(shapely.area(shapely.transform(geoms[j], lambda a: np.c_[np.radians(a[:, 0]) * 6371.0, np.sin(np.radians(a[:, 1])) * 6371.0])))
        lat = [geoms[j].centroid.y for j in js]
        # miasta
        cities = []
        for j in js:
            r = regs[j]
            if full:
                q = norm(r["city_en"]); ql = norm(r["city_pl"]); m = [p for p in PR[j] if norm(p["name"]) in (q, ql) or norm(p["nameascii"]) in (q, ql) or q in norm(p["namealt"]).split("|")]
                if not m: m = [p for p in PR[j] if q.split(" (")[0][:5] in norm(p["name"])]
                if r["city_ll"]: la, lo = r["city_ll"]
                elif m: b = max(m, key=lambda p: p["pop_max"]); la, lo = b["latitude"], b["longitude"]
                else:
                    warn.append(("miasto?", r["id"], r["city_en"], [p["name"] for p in sorted(PR[j], key=lambda p: -p["pop_max"])[:4]])); pt = geoms[j].representative_point(); la, lo = pt.y, pt.x
                cities.append((r["city_pl"], r["city_en"], r["city_pop"], la, lo))
            else:
                m = PR[j]; b = [p for p in m if iso in CAPN and p["nameascii"] == CAPN[iso]] or [p for p in m if p["adm0cap"]] or sorted(m, key=lambda p: -p["pop_max"])[:1]
                if b: b = max(b, key=lambda p: p["pop_max"]); cities.append((CITYPL.get(b["name"], b["name"]), {"Nur-Sultan": "Astana", "Rangoon": "Yangon"}.get(b["name"], b["name"]), max(b["pop_max"], 500) * 1.12, b["latitude"], b["longitude"]))
                else: pt = geoms[j].representative_point(); cities.append((c["name_pl"], c["name_en"], pops[0] * .3, pt.y, pt.x)); warn.append(("bez miasta", iso))
        # urbanizacja: przesuwamy logit tak, by średnia ważona była równa krajowej
        den = [math.log(max(.1, p / a)) + .8 * math.log(max(.5, g / max(1e-9, p / ind["population"]))) for p, a, g in zip(pops, area, gs)]
        m = sum(d * p for d, p in zip(den, pops)) / sum(pops); lo, hi = -12, 12; U = min(.999, max(.02, ind["urban"]))
        fu = lambda t: [1 / (1 + math.exp(-(t + .45 * (d - m)))) for d in den]
        for _ in range(50):
            mid = (lo + hi) / 2
            if sum(u * p for u, p in zip(fu(mid), pops)) / sum(pops) < U: lo = mid
            else: hi = mid
        urb = fu(lo)
        # grunty orne: powierzchnia x szacowana żyzność (specjalizacje rolne, klimat)
        ar = []
        for j, a, la in zip(js, area, lat):
            s = regs[j].get("spec", {}); f = s.get("grain_farming", 1) + .4 * s.get("rice_farming", 0) + .3 * s.get("horticulture", 0) + .3 * s.get("cash_crops", 0); f *= 1 if abs(la) < 56 else .5 if abs(la) < 60 else .2 if abs(la) < 65 else .01
            if full: p = pops[js.index(j)] / a; f *= min(1, .15 + p / 40) if iso in ("RUS", "CAN", "BRA", "SAU", "IRN") else 1
            ar.append(max(1e-6, f * min(a, 6e5) * (.02 if regs[j]['id'] in FAR else 1)))
        if iso in AR: miss = {regs[j]["id"] for j in js} ^ set(AR[iso]); assert not miss, miss; ar = [AR[iso][regs[j]["id"]] for j in js]
        ar = normed(ar)
        # elektrownie
        el = c["production"]["electricity_twh"]; mw = [dict.fromkeys(FUELS, 0) for _ in js]
        for f in FUELS:
            T = el * c["production"]["mix"][f] * 1e6 / 8760 / CF[f]
            if T < .5: continue
            w = [plants[j][f] for j in js]; ov = PLANT.get(f, {}).get(iso)
            if ov: w = [ov.get(regs[j]["id"], 0) for j in js]
            elif f == "nuclear": pass
            else:  # część nowych mocy, których WRI nie zna: słońce i wiatr według powierzchni i ludności, reszta według ludności
                new = {"solar": .7, "wind": .3, "other": .4}.get(f, .08); s = sum(w); q = [math.sqrt(a) * math.sqrt(p) * (.03 if regs[j]['id'] in FAR else 1) for a, p, j in zip(area, pops, js)] if f in ("solar", "wind") else pops
                if f in ("coal", "hydro") and s: new = 0
                if f == "coal" and not s: q = [regs[j].get("spec", {}).get("power_coal", .01) * p for j, p in zip(js, pops)]
                if f == "hydro" and not s: q = [regs[j].get("spec", {}).get("power_renewable", 1) * a for j, a in zip(js, area)]
                if not s: new = 1
                Q = sum(q); w = [(1 - new) * x / (s or 1) + new * y / Q for x, y in zip(w, q)]
            if not sum(w): warn.append(("elektrownie", iso, f, round(T))); w = pops
            for k, x in enumerate(split(round(T), w)): mw[k][f] = x
        # kopaliny
        mi = [dict() for _ in js]
        for g in c["minerals"]:
            if not full: mi[0][g] = 1.0; continue
            if g == "aggregates": w = [p ** .5 * (x * 1e6) ** .5 * (1 + regs[j]["minerals"].get(g, 0)) for p, x, j in zip(pops, gs, js)]
            else:
                w = [regs[j]["minerals"].get(g, 0) for j in js]; s = sum(w)
                if s < .985: big = sorted(range(len(js)), key=lambda k: -area[k])[:3 if s else 1]; w = [x + ((1 - s) / len(big) if k in big else 0) for k, x in enumerate(w)]
                if not s and len(js) > 1: warn.append(("kopalina bez regionu", iso, g, c["minerals"][g]))
            for k, x in enumerate(normed(w, 5)):
                if x > 0: mi[k][g] = x
        for k, j in enumerate(js):
            r = regs[j]; seas = co.get(j, {}); coastal = (bool(seas) or r["id"] in FORCE) and r["id"] not in INLAND; rep = max(shapely.get_parts(geoms[j]).tolist(), key=lambda g: g.area); pt = shapely.maximum_inscribed_circle(rep.simplify(.02), tolerance=.05).coords[0] if rep.area > .05 else rep.representative_point().coords[0]
            sea = SEA.get(r["id"]) if coastal else None
            if coastal and not sea: sea = max(seas, key=seas.get)
            cp = cities[k]
            o = dict(id=r["id"], iso3=iso, name_pl=r.get("name_pl") or c["name_pl"], name_en=r.get("name_en") or c["name_en"], lat=round(pt[1], 3), lon=round(pt[0], 3), area_km2=max(.4, round(area[k], 1)), population=pops[k], gdp_share=gs[k], urban=round(urb[k], 4),
                city_pl=cp[0], city_en=cp[1], city_pop=min(round(cp[2]), pops[k]), city_lat=round(cp[3], 3), city_lon=round(cp[4], 3), coastal=coastal, sea=sea, arable=ar[k], plants_mw=mw[k], minerals=mi[k], specialties={a: max(.05, min(9., v)) for a, v in r.get("spec", {}).items()})
            if r["id"] in ("UKR-CRI", "UKR-LUH", "UKR-DON"): o["occupied_by"] = "RUS"
            out[j] = o
    (OUT / "regions.json").write_text("[\n" + ",\n".join(json.dumps(o, ensure_ascii=False) for o in out) + "\n]\n")
    for c in C: c["capital_region"] = f"{c['iso3']}-{CAPR.get(c['iso3'], '00')}"; assert c["capital_region"] in IDX, c["capital_region"]
    (OUT / "countries.json").write_text("[\n" + ",\n".join(json.dumps(c, ensure_ascii=False) for c in C) + "\n]\n")
    for w in warn: print(*w)
    print(len(out), "regionów, Full:", sum(CO[o["iso3"]]["tier"] == "Full" for o in out), "nadmorskich", sum(o["coastal"] for o in out))
if __name__ == "__main__":
    c = coast(); print("SEA bez wybrzeża:", [k for k in SEA if k in IDX and not c.get(str(IDX[k]))], "nieznane:", [k for k in SEA if k not in IDX]); main()

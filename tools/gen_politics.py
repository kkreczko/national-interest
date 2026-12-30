import json, os
from politics_names import NAMES, PARTIES
D = {}
D["POL"] = """Parliamentary|Sejm/Sejm|460|P|.05|2027-10|48|.667
KD|Koalicja Demokratyczna|Democratic Coalition|#f28c28|Marek Zawilski|5 -30 -30 -70|157|30.7|30|L|PM:.4,WP:.35,ZP:.3,LU:-.6,PK:-.8
PSO|Porządek i Solidarność|Order and Solidarity|#1f3a77|Wiesław Korbacz|-25 70 55 50|158|35.4|20||LU:.6,PK:.8,SK:.5,PD:.4,PM:-.4,WP:-.4
NSZ|Nowa Szansa|New Chance|#4aa3df|Mateusz Drewnowski|15 35 25 20|30|0|6||
RLU|Ruch Ludowy|Rural Movement|#2e8b57|Władysław Kłosek|-5 30 0 -30|32|7|5|G|LU:.3,SK:.4,MZ:.2,SL:-.6
CEN|Centrum 2030|Centre 2030|#ffcc00|Szymon Halicki|0 -10 -20 -55|31|7.4|2.5|G|
LEW|Wspólna Lewica|United Left|#c8102e|Robert Czarkowski|-55 -75 -30 -60|21|6|7|G|
RAZ|Równość|Equality|#8b1a6b|Adriana Zandecka|-85 -80 -40 -20|5|2.6|5|F|
WIN|Wolność i Naród|Liberty and Nation|#122b4a|Sławomir Mencwel|85 60 -10 65|18|7.2|13.5||
KOR|Straż Korony|Guard of the Crown|#6b4a1f|Grzegorz Brona|45 95 70 95|8|0|8.5|X|PK:.5,LU:.3
PRES|Karol Nawrotny|PSO|2030-05|60|.35|.6"""
D["DEU"] = """Parliamentary|Bundestag/Bundestag|630|P|.05|2029-02|48|.667
CDP|Partia Chrześcijańskich Demokratów|Christian Democrats|#202020|Friedhelm Marschall|40 25 10 -50|164|22.6|15.5|L|NW:.3,RP:.3,BE:-.4
BVU|Bawarska Unia Ludowa|Bavarian People's Union|#0a7ec2|Markus Sölder-Hain|35 40 15 -35|44|6|5.5|G,R|BY:3.2
DAF|Niemiecki Front Alternatywy|German Alternative Front|#009ee0|Alina Weidner|45 70 60 90|152|20.8|27|X,F|SN:.8,TH:.8,ST:.8,BB:.6,MV:.6,HH:-.8,NW:-.3
SPD|Partia Socjaldemokratyczna Pracy|Social Democratic Labour Party|#e3000f|Lars Klingmann|-35 -35 -15 -60|120|16.4|13|G|NI:.3,BY:-.4,SN:-.5
GRU|Zieloni Demokraci|Green Democrats|#46962b|Franziska Brandt|-20 -75 -30 -75|86|11.6|13|F|BE:.5,HH:.5,BW:.4,SN:-.6
LIN|Lewica Społeczna|Social Left|#be3075|Heidi Reichow|-85 -75 -30 -15|64|8.8|11|F|BE:.8,HB:.5,TH:.4
RSW|Sojusz Rozsądku|Alliance of Reason|#7d254f|Sahra Wagner-Lind|-65 35 25 65|0|5|3.5|F|TH:.7,SN:.6
FDL|Wolni Liberałowie|Free Liberals|#ffd500|Christian Durr|75 -35 -45 -50|0|4.3|4||"""
D["FRA"] = """SemiPresidential|Zgromadzenie Narodowe/National Assembly|577|M|.125|2029-06|60|.6
RAN|Ruch Narodowy|National Movement|#0d2b5c|Marianne Le Guen|-5 65 60 80|139|33|34|X,F|HDF:.5,PAC:.4,GES:.35,OCC:.2,COR:.3,IDF:-.7,BRE:-.4
REP|Odrodzenie Republiki|Republican Renewal|#ffb000|Gabriel Attard|35 -30 0 -75|92|14|9|L|IDF:.3,BRE:.3,PDL:.2
FRI|Francja Niepokorna|Unbowed France|#c9462c|Jean-Marc Mélandier|-85 -60 5 25|71|11|12||IDF:.5
SOC|Partia Socjalistyczna Francji|French Socialists|#ed4a8b|Olivier Faurel|-45 -45 -20 -45|69|10|11||OCC:.3,BRE:.2,NAQ:.2
DRO|Republikańska Prawica|Republican Right|#0066cc|Bruno Retaillac|50 50 35 5|48|8|11|G|ARA:.2
ECO|Ekolodzy|The Ecologists|#3aa655|Marine Tondel|-50 -70 -45 -45|38|6|5|F|
DCE|Demokraci Centrum|Centre Democrats|#ff8f3c|François Bayrol|20 0 -10 -65|36|6|4|G|NAQ:.3
HOR|Nowe Horyzonty|New Horizons|#22a6b3|Édouard Philbert|40 5 10 -60|34|5|11|G|NOR:.5
TER|Terytoria i Wolność|Territories and Freedom|#a0a0a0|Bertrand Pancourt|-10 5 -20 10|50|5|3||COR:1,OCC:.2
PRES|Emmanuel Marchand|REP|2027-04|60|.8|0"""
D["GBR"] = """ConstitutionalMonarchy|Izba Gmin/House of Commons|650|M|0|2029-05|60|.5
LAP|Partia Pracujących|Workers' Party|#d50000|Andrew Burnley|-35 -30 5 -35|404|33.7|27|L|NE:.6,NW:.4,WLS:.2,LND:.5,SE:-.4,NIR:-6
TOR|Partia Tradycji|Tradition Party|#0087dc|Kezia Bradnock|55 40 20 25|117|23.7|21|F|SE:.4,EE:.3,NE:-.5,LND:-.1,NIR:-6
NRB|Odnowa Brytanii|Renew Britain|#12b6cf|Nigel Farrow|40 65 45 85|10|14.3|22|X|EE:.4,EM:.3,NE:.3,YH:.3,LND:-.7,SCT:-.4,NIR:-6
LIB|Liberalni Demokraci Ludowi|People's Liberals|#faa61a|Edward Davidson|5 -45 -50 -65|72|12.2|12||SW:.7,SE:.4,NE:-.7,NIR:-6
GRN|Zieloni|The Greens|#02a95b|Zachary Polan|-75 -80 -45 -35|5|6.7|10||LND:.4,SW:.3,NIR:-5
SNP|Szkocka Partia Niepodległości|Scottish Independence Party|#fdf38e|John Swinton|-40 -45 -10 -50|9|2.5|2.9|R|SCT:3.4
CYM|Partia Walii|Party of Wales|#3f8428|Rhun ap Ieuan|-50 -40 -25 -45|4|.7|1|R|WLS:2.8
UNI|Unioniści Ulsteru|Ulster Unionists|#d46a4c|Gavin Robson|25 75 35 45|8|1.2|1.1|R|NIR:4.2
IRE|Nacjonaliści i niezależni|Nationalists and Independents|#326760|Michelle O'Nolan|-45 -25 -10 -20|21|3.5|2|R,F|NIR:4.2,LND:.3,WM:.3"""
D["USA"] = """Presidential|Izba Reprezentantów/House of Representatives|435|M|0|2028-11|24|.667
NDP|Partia Postępu|Progress Party|#2166c4|Hakeem Jefferson|-30 -55 -15 -45|245|52|49||CA:.6,MA:.9,NY:.4,WA:.4,MDD:.6,IL:.35,NNE:.3,HI:.7,OR:.3,VA:.15,OK:-.8,DAK:-.7,MTW:-.8,KYW:-.7,AR:-.7,AL:-.6,IDU:-.8,TN:-.6,LA:-.4,MS:-.4
AFP|Partia Wolnej Ameryki|Free America Party|#c62828|Michael Jonson|45 60 45 65|190|45|42|L|OK:.6,DAK:.6,MTW:.6,KYW:.6,AR:.6,AL:.5,IDU:.6,TN:.5,TX:.2,FL:.2,CA:-.5,MA:-.9,NY:-.3,MDD:-.6
LBT|Libertarianie|Libertarians|#e0b000|Chase Olivera|95 -40 -85 10|0|1.5|4||NNE:.4
GRE|Zieloni Ameryki|American Greens|#4caf50|Jillian Steen|-85 -85 -55 -20|0|1.5|5|F|
PRES|Donovan Trask|AFP|2028-11|48|.75|.667"""
D["CHN"] = """OneParty|Ogólnochińskie Zgromadzenie Ludowe/National People's Congress|2980|P|0|2027-10|60|.667
CTR|Centrum Partii|Party Centre|#c40000|Shen Jianguo|-35 45 90 55|1650|100|100|L|
REF|Gospodarczy reformatorzy|Economic Reformers|#e67e22|Li Weiming|25 10 55 -10|480|0|0|G|GD:.5,ZJ:.5,SH:.5,JS:.4
SEC|Frakcja bezpieczeństwa|Security Faction|#5b1010|Zhao Kunpeng|-30 60 100 80|330|0|0|G|XJ:.5,XZ:.5
PRV|Kadry prowincji|Provincial Cadres|#b8860b|Wang Deshan|-10 30 65 25|300|0|0|G|SC:.4,HA:.3,HN:.3
SAT|Partie sojusznicze|Allied Parties|#7f8c8d|Chen Yulan|-5 5 45 5|220|0|0|G,F|
RULER|Shen Jianguo|1953||0|.15"""
D["PRK"] = """OneParty|Najwyższe Zgromadzenie Ludowe/Supreme People's Assembly|687|M|0|2031-02|60|.667
CTR|Centrum Partii Pracy|Centre of the Workers' Party|#c8102e|Ryang Sung-hyok|-95 40 100 100|330|100|100|L|
MIL|Komisja Wojskowa|Military Commission|#5a6b2f|Paek Kwang-rim|-80 50 100 100|130|0|0|G|
SEC|Organy bezpieczeństwa|Security Organs|#3b1f2b|Tae Hyon-u|-90 50 100 95|70|0|0|G|
CAB|Kadry gospodarcze rządu|Economic Cadres of the Cabinet|#d9902f|Ok Chang-min|-45 25 80 60|77|0|0|G|
SAT|Partie sojusznicze|Allied Parties|#7f8c8d|Hwang Un-gyong|-70 25 75 75|80|0|0|G,F|
RULER|Ryang Sung-hyok|1984|||.4|Ryang So-rim 1987 f"""
D["RUS"] = """Autocracy|Duma Państwowa/State Duma|450|X|.05|2031-09|60|.667
JRO|Jedność Rosji|Unity of Russia|#2f6fb7|Dmitrij Medwin|10 65 85 80|349|57.8|55|L|CAU:.6,TA:.4,BA:.3,MOW:-.2,SPE:-.2,ARK:-.3,KHA:-.3,SA:-.4
KOM|Partia Komunistyczna Ludu|People's Communist Party|#b22222|Giennadij Ziubrow|-85 55 50 70|37|10|10||IRK:.4,ORE:.2,OMS:.2,SA:.3
NAC|Ruch Narodowo-Patriotyczny|National Patriotic Movement|#e8b500|Leonid Słuckow|5 75 80 95|23|8.5|10||KHA:.8,ZAB:.4,PRI:.3
LUD|Nowi Obywatele|New Citizens|#00b8a9|Aleksiej Nieczajow-Lis|50 -10 5 20|19|8|9||MOW:.3,SPE:.3
SPR|Sprawiedliwość dla Rosji|Justice for Russia|#f39c12|Siergiej Mironczuk|-60 50 55 75|22|5|5||
PRES|Władimir Pietrowski|JRO|2030-03|72|1|0
RULER|Władimir Pietrowski|1952||0|.2"""
D["UKR"] = """SemiPresidential|Rada Najwyższa/Verkhovna Rada|450|X|.05|2027-10|60|.667
SLU|Wspólna Sprawa|Common Cause|#2ecc40|Dawyd Arachow|5 -10 15 -65|252|43.2|20|L|DNI:.3,ODE:.2,LVI:-.4
SOL|Europejska Jedność|European Unity|#a01c30|Petro Poroszczuk|30 30 15 -75|27|8.1|13||LVI:.8,TER:.6,IVF:.5
BAT|Ojcowizna|Homeland|#d8232a|Julia Tymoszczuk|-50 25 10 0|24|8.2|6|F|
WOJ|Obrońcy|Defenders|#4b5320|Wałerij Zahorny|15 20 30 -60|0|0|33||
HOL|Głos Zmiany|Voice of Change|#f5a623|Kira Rudenko|45 -30 -25 -80|20|5.8|4|F|LVI:.4,KYI:.3
WSC|Platforma Wschodu|Eastern Platform|#3b6fb6|Jurij Bojczenko|-20 45 25 65|38|13|5|X|ODE:.5,KHA:.4,DON:.8,ZAP:.4
GRP|Grupy deputowanych|Deputies' Groups|#95a5a6|Antin Poliakow|20 15 10 -20|89|10|5||
PRES|Wołodymyr Zełenczuk|SLU|2027-10|60|.7|.667"""
D["TUR"] = """Presidential|Wielkie Zgromadzenie Narodowe/Grand National Assembly|600|P|.07|2028-05|60|.6
ADA|Partia Rozwoju i Wiary|Development and Faith Party|#f7941d|Numan Kurtoğlu|20 75 70 40|272|35.6|30|L|TR7:.5,TR9:.6,TR8:.3,TR3:-.5,TRC:.1
CUM|Republikańska Partia Świecka|Secular Republican Party|#d8232a|Özgür Özdemir|-30 -45 -10 -10|138|25.3|33||TR3:.6,TR2:.6,TR1:.2,TRC:-1.2,TRB:-.7
MIL|Partia Ruchu Tureckiego|Turkish Movement Party|#a00020|Devlet Bahçıvan|0 75 75 85|47|10.1|9|G|TR6:.4,TR7:.3
KUR|Partia Równości Ludów|Peoples' Equality Party|#7b2fa0|Tuncer Bakır|-55 -45 -35 -20|56|8.8|9|X|TRC:1.9,TRB:1.5
IYI|Dobra Partia Narodu|Good Nation Party|#2aa5dc|Müsavat Dervişoğlu-Kaya|15 25 20 50|30|9.7|6||
YRP|Nowy Dobrobyt|New Welfare|#2c7a4b|Fatih Erbakay|-10 95 50 70|25|4|6||
CEN|Demokracja i Przyszłość|Democracy and Future|#46a0a0|Ali Babaoğlu|30 25 -25 -30|32|4|3||
PRES|Recep Tayfun Erdem|ADA|2028-05|60|.95|.5"""
D["IND"] = """Parliamentary|Lok Sabha/Lok Sabha|543|M|0|2029-05|60|.667
BJS|Partia Ludu Bharatu|Bharat People's Party|#ff7a1a|Narendra Modani|25 70 55 45|240|36.6|38|L|GJ:.6,MP:.5,HIM:.4,UP:.2,DL:.4,RJ:.3,TN:-1.4,KL:-1.2,PB:-1,WB:.1,AP:-1
KON|Kongres Republikański|Republican Congress|#19a0e0|Rahul Gandhar|-35 -20 -10 -15|99|21.2|22||KL:.6,KA:.6,TG:.6,PB:.5,RJ:.4,UP:-.4,WB:-1
SAM|Partia Wspólnoty|Community Party|#d21f1f|Akhilesh Yadnesh|-45 15 10 5|37|4.6|4.7|R|UP:3
TRI|Kongres Bengalu|Bengal Congress|#2aa24a|Mamata Chatterji|-40 -5 20 5|29|4.4|4|R,F|WB:3.6
DRA|Front Drawidyjski|Dravidian Front|#b00000|M. K. Selvan|-50 -45 0 -20|22|1.8|2|R|TN:3.6
TEL|Partia Ziemi Telugu|Telugu Land Party|#f2d400|Chandra Naidoo|40 10 5 -20|16|2|2.1|G,R|AP:3.4
JDU|Zjednoczone Siły Ludowe|United People's Forces|#0a7d34|Nitish Kumaran|-15 25 15 5|29|4|4.2|G,R|BR:3
LEW|Front Lewicy|Left Front|#a00c0c|Sitaram Pillai|-85 -30 15 10|9|2.5|2||KL:2,WB:.8,TN:.4
REG|Partie regionalne|Regional Parties|#8d99ae|Naveen Panda|-10 20 10 10|62|15|14||OR:1,MH:.6,PB:.5,AS:.4,NES:1.2,JK:1"""
D["JPN"] = """ConstitutionalMonarchy|Izba Reprezentantów/House of Representatives|465|X|.03|2030-02|48|.667
JMT|Partia Zachowawczo-Liberalna|Liberal Conservative Party|#d7000f|Sanae Takamine|35 60 40 45|316|37|34|L,F|CGK:.3,SHI:.3,HOR:.3,OKI:-.4,HOK:-.2
ISN|Partia Odnowy|Restoration Party|#38b48b|Hirofumi Yoshimoto|60 30 20 20|36|8|7|G|KIN:1.4
CDR|Sojusz Reform Centrum|Centre Reform Alliance|#174a9c|Yoshihiko Nodera|-20 -30 -30 -25|49|18|14||HOK:.4
DLP|Demokraci dla Ludu|Democrats for the People|#f8bc00|Yuichiro Tamaki-Mori|0 5 -5 0|28|10|9||
SAN|Partia Udziału|Participation Party|#ea5520|Sohei Kamiyama|0 80 35 90|15|8|7||
KYO|Komuniści Japonii|Japanese Communists|#c7000b|Tomoko Tamuda|-90 -65 -25 -10|4|5|4|F|
REI|Nowa Era|New Era|#ed72aa|Taro Yamane|-85 -45 -30 20|17|9|7||"""
D["KOR"] = """Presidential|Zgromadzenie Narodowe/National Assembly|300|X|.03|2028-04|48|.667
DEM|Demokraci Korei|Korean Democrats|#1a55b5|Jung Chan-woo|-30 -20 -10 -10|168|50|43|L|JLB:1.3,SEO:.1,GSB:-1.1,BUS:-.3
PPK|Partia Siły Narodu|National Strength Party|#e61e2b|Jang Dong-min|45 50 35 20|107|37|28||GSB:1.1,BUS:.4,JLB:-1.6
ODB|Odnowa Ojczyzny|Homeland Renewal|#06275e|Cho Guk-hyun|-50 -40 -20 -5|12|6|4||JLB:.5
NRF|Nowe Reformy|New Reform|#ff7920|Lee Jun-hyuk|55 20 -25 10|3|3.5|4||
PRG|Postępowi|Progressives|#d6001c|Kim Jae-yeong|-80 -60 -30 30|10|3.5|3|F|
PRES|Lee Jae-hoon|DEM|2030-06|60|.75|.667"""
D["TWN"] = """Presidential|Yuan Ustawodawczy/Legislative Yuan|113|X|.05|2028-01|48|.75
ZIE|Demokraci Zielonej Wyspy|Green Island Democrats|#1b9431|Tseng Po-han|-20 -45 -10 -25|51|36.2|39|L|KHH:.4,TPE:-.05,HSQ:-.2,HUA:-.6,ISL:-1.1
NLU|Narodowa Liga Ludowa|National People's League|#1a3c9c|Liao Shu-chuan|25 30 10 15|54|34.6|24||KHH:-.35,HSQ:.2,HUA:.6,ISL:1.1,TPE:.1
SRO|Droga Środka|Middle Way|#28b8c8|Shen Kuo-liang|5 -10 -5 0|8|22.1|9||HSQ:.3,TPE:.05,ISL:-.3
NPO|Nowe Pokolenie Wyspy|New Island Generation|#e0a800|Yeh Pei-ling|-50 -75 -45 -30|0|2.6|3|F|
FOR|Wolna Formoza|Free Formosa|#a73f24|Fan Yao-ting|-30 -50 -10 45|0|1|2||KHH:.4
PRES|Tseng Po-han|ZIE|2028-01|48|.65|.5"""
D["CAN"] = """ConstitutionalMonarchy|Izba Gmin/House of Commons|343|M|0|2029-10|48|.5
LIB|Partia Liberalna Klonu|Maple Liberals|#d71920|Marcus Carnegie|10 -45 -15 -45|175|43.8|43|L|NS:.4,NL:.3,NB:.2,ON:.1,AB:-.7,SK:-.8
CON|Konserwatyści Kanady|Conservatives of Canada|#1a4782|Pierre Poirier|60 40 15 25|139|41.3|38||AB:.7,SK:.8,MB:.2,QC:-.6
BLO|Blok Quebecu|Quebec Bloc|#33b2cc|Yves Blanchette|-30 0 5 30|22|6.3|6.5|R|QC:3.6
NEW|Nowa Partia Demokratyczna Pracy|New Labour Democrats|#f37021|Avril Lewin|-65 -65 -25 -15|6|6.3|8|F|BC:.5,NOR:1,MB:.3
GRP|Zieloni Kanady|Canadian Greens|#3d9b35|Elise Mayfield|-40 -70 -40 -35|1|1.3|2.5|F|BC:.8"""
D["BRA"] = """Presidential|Izba Deputowanych/Chamber of Deputies|513|P|.02|2030-10|48|.6
PTB|Partia Ludzi Pracy|Working People's Party|#c4122d|Edinho Salvador|-55 -45 -5 15|80|15|22|L|BA:.7,PE:.6,CE:.6,MA:.7,SC:-.9,SP:-.2,PR:-.5
LIB|Partia Wolnego Narodu|Free Nation Party|#1f3f8f|Flavio Bolsarino|55 75 50 35|105|18|24||SC:.7,RJ:.4,RS:.2,MT:.5,GO:.3,MA:-.6,BA:-.5
UNP|Federacja Postępu|Progress Federation|#0091d5|Ciro Noguera|45 40 15 0|100|17|11||
PSD|Demokraci Społeczni Centrum|Social Centre Democrats|#f5a800|Gilberto Kassan|25 15 0 -15|50|9|9|G|PR:.4,MG:.2
MDB|Ruch Demokratyczny Brazylii|Brazilian Democratic Movement|#30914d|Baleia Rossetti|20 15 0 -10|46|9|8|G|PA:.6
REP|Republikanie|Republicans|#005faa|Marcos Pereiro|35 75 25 10|50|9|7||
ESQ|Socjalizm i Wolność|Socialism and Liberty|#ffcf00|Guilherme Boullos|-80 -80 -35 -5|44|8|9|G|RJ:.2
CEN|Małe partie centrum|Small Centre Parties|#9aa5b1|Renata Abreu-Lima|25 25 5 0|38|10|7|F|
PRES|Luiz Ignacio Dallas|PTB|2030-10|48|.7|.5"""
D["ISR"] = """Parliamentary|Kneset/Knesset|120|P|.0325|2030-10|48|.5
LIK|Zjednoczenie Narodowe|National Union|#1f5aa8|Benjamin Natan|40 50 45 55|27|22|22||JM:.2,D:.3,TA:-.3
YAS|Uczciwość|Integrity|#2f8f9d|Gadi Eisner|10 -10 15 5|21|17|18|L|TA:.3,M:.3
BEY|Razem|Together|#0d3b66|Naftali Benari|40 5 15 15|17|14|13|G|
DEM|Demokraci|The Democrats|#d6336c|Yair Golani|-45 -60 -45 -40|10|8|8|G|TA:.5,HA:.2
SHA|Strażnicy Tory|Guardians of the Torah|#111111|Aryeh Derian|-35 100 35 30|9|8|8||JM:.6
UTJ|Judaizm Zjednoczony|United Judaism|#444444|Moshe Gafner|-25 100 25 15|8|6|6|G|JM:1
REL|Syjonizm Wiary|Zionism of Faith|#5c8001|Itamar Ben-Gal|25 95 85 95|9|8|8|X|JM:.5
ARB|Wspólna Lista Arabska|Joint Arab List|#1f7a1f|Ayman Odar|-60 15 -40 -15|13|10|10|X|Z:1.2,HA:.6,TA:-1
RAA|Zjednoczona Lista|United List|#5cb85c|Mansour Abbasi|-25 70 -10 -25|6|5|5|S|D:.9,Z:.8"""
D["IRN"] = """Theocracy|Madżlis/Majlis|290|M|0|2028-03|48|.667
PRY|Pryncypaliści|Principlists|#1b5e20|Mohammad Bagheri|-10 85 80 75|130|45|30||KHO:.3
FRN|Front Wytrwałości|Steadfastness Front|#0b3d0b|Saeed Jalalian|-30 100 100 100|70|20|14||KHO:.4
UMI|Umiarkowani Rozwoju|Moderate Developers|#00897b|Ali Larizadeh|35 40 35 0|35|15|20|G|
REF|Reformatorzy|Reformists|#43a047|Masoud Pezeshk|0 0 -10 -30|30|10|28|L|TEH:.3,AZE:.4,KOR:.4,CAS:.2
NIE|Niezależni|Independents|#90a4ae|Reza Moradi|-10 45 30 25|25|10|8||
PRES|Masoud Pezeshk|REF|2028-06|48|.4|0
RULER|Mojtaba Hosseini-Rad|1969||0|.35"""
D["SAU"] = """AbsoluteMonarchy|Rada Konsultacyjna/Consultative Council|150|P|0||0|.667
DWR|Dwór następcy tronu|Crown Prince's Court|#1b7a3d|Fahd bin Sultan|35 30 90 25|70|100|100|L|RIY:.3
KSI|Starsi książęta|Senior Princes|#b8962e|Turki bin Nasser|20 60 65 15|25|0|0|G|
ULE|Uczeni religijni|Religious Scholars|#3b3b3b|Abdulrahman Al-Shaykhi|-15 100 80 55|25|0|0|G|RIY:.3
TEC|Technokraci|Technocrats|#2c7fb8|Khalid Al-Fahimi|50 0 45 -40|30|0|0|G|EST:.3,MAK:.2
RULER|Abdulaziz bin Faisal|1937|Fahd bin Sultan|1985|.9"""
D["ARE"] = """AbsoluteMonarchy|Federalna Rada Narodowa/Federal National Council|40|P|0||0|.667
ABZ|Dwór Abu Zabi|Abu Dhabi Court|#c8102e|Zayed bin Rashid|40 25 85 5|18|100|100|L|AZ:.5
DXB|Kupcy Dubaju|Dubai Merchants|#00843d|Hamdan bin Saeed|80 -10 55 -65|12|0|0|G|DU:.6
PLN|Północne emiraty|Northern Emirates|#5b5b5b|Saqr bin Majid|15 60 55 10|10|0|0|G|SHJ:.5,RKF:.6
RULER|Zayed bin Rashid|1961|Mansour bin Zayed|1982|.9"""
D["QAT"] = """AbsoluteMonarchy|Rada Szury/Shura Council|45|P|0||0|.667
DWR|Dwór emira|Emir's Court|#8a1538|Khalid bin Jassim|35 25 75 0|25|100|100|L|
ROD|Rody plemienne|Tribal Families|#c9a86a|Hamad Al-Marrani|5 75 60 25|12|0|0|G|
TEC|Zarządcy funduszu|Fund Managers|#1f618d|Noora Al-Sulaimi|65 -5 40 -50|8|0|0|G,F|
RULER|Khalid bin Jassim|1980|Jassim bin Khalid|2006|.8"""
D["KWT"] = """AbsoluteMonarchy|Zgromadzenie Narodowe (zawieszone)/National Assembly (suspended)|50|P|0|2028-05|48|.667
DWR|Dwór emira|Emir's Court|#007a3d|Ahmad Al-Jabri|25 35 75 5|25|100|40|L|
KUP|Rody kupieckie|Merchant Families|#3a6ea5|Marzouq Al-Ghanimi|70 5 25 -40|8|0|15|G|
ISL|Blok islamski|Islamic Bloc|#2e7d32|Musallam Al-Barraki|-25 90 25 25|9|0|22||
PLE|Blok plemienny|Tribal Bloc|#a67c52|Obaid Al-Wasmi|-45 70 10 20|8|0|23||
RULER|Mishari bin Ahmad|1940|Sabah bin Khalid|1953|.7"""
D["BHR"] = """AbsoluteMonarchy|Rada Reprezentantów/Council of Representatives|40|M|0|2030-11|48|.667
DWR|Lojaliści dworu|Court Loyalists|#ce1126|Khalifa bin Hamad|35 35 80 5|28|70|45|L|
SUN|Blok sunnicki|Sunni Bloc|#256d5a|Abdullatif Al-Mahmud|0 85 60 30|8|20|20|G|
OPO|Stowarzyszenie Zgoda|Accord Society|#4a4a4a|Ali Salmani|-35 45 -45 5|4|10|35|X|
RULER|Isa bin Hamad|1950|Hamad bin Isa|1973|.9"""
D["OMN"] = """AbsoluteMonarchy|Rada Szury/Shura Council|90|M|0|2027-10|48|.667
DWR|Dwór sułtana|Sultan's Court|#db161b|Haitham bin Asaad|25 35 70 -25|60|100|100|L|
KUP|Kupcy Maskatu|Muscat Merchants|#008000|Said Al-Zubairi|65 15 40 -45|15|0|0|G|MUS:.3
PLE|Starszyzna plemienna|Tribal Elders|#a67c52|Salim Al-Harthi|-20 80 50 10|15|0|0|G|DHO:.5
RULER|Haitham bin Asaad|1955|Thabit bin Haitham|1990|.85"""
D["ITA"] = """Parliamentary|Izba Deputowanych/Chamber of Deputies|400|X|.03|2027-09|60|.667
FRA|Bracia Italii Wolnej|Brothers of Free Italy|#0a3a6b|Giorgia Melandri|25 65 45 40|117|26|27.5|L,F|LAZ:.3,TAA:-.6,EMR:-.1
DEM|Demokraci Włoscy|Italian Democrats|#e4002b|Elena Schleiner|-35 -60 -20 -60|72|19|20.5|F|EMR:.5,TOS:.4,SIC:-.4
RUC|Ruch Obywateli|Citizens' Movement|#ffd400|Giuseppe Contino|-50 -20 0 20|50|15.4|14||CAM:.8,SIC:.5,PUG:.4,CAL:.4,VEN:-.7,LOM:-.6,TAA:-.9
LIG|Liga Północy i Południa|League|#0e7a3b|Matteo Salvetti|40 65 45 65|58|8.8|6.5|G|VEN:.6,LOM:.5,FVG:.4,CAM:-.5
FOR|Naprzód|Forward Italy|#0087dc|Antonio Taverna|55 25 5 -45|56|8.1|8.5|G|CAL:.6,SIC:.6,MOL:.4
ZIL|Zieloni i Lewica|Greens and Left|#50a045|Angela Bonetti|-75 -80 -40 -35|11|3.6|6.5|F|
AZC|Akcja Centrum|Centre Action|#003f87|Carlo Calandra|45 -30 -20 -75|20|7.8|6||
FUT|Narodowa Przyszłość|National Future|#3b2f2f|Roberto Vannetti|10 95 80 90|5|0|6.5|X|
AUT|Autonomie regionalne|Regional Autonomies|#c0392b|Philipp Achammer-Gruber|15 20 -20 -40|11|1|1.2|R|TAA:3.8,VDA:3.8"""
D["ESP"] = """ConstitutionalMonarchy|Kongres Deputowanych/Congress of Deputies|350|P|.03|2030-11|48|.6
POP|Partia Obywatelska|Civic People's Party|#1d84ce|Alberto Núñez-Feria|40 35 20 -30|132|32.5|33|L|GA:.6,CL:.4,MD:.3,MC:.2,CB:.3,CT:-1.1,PV:-1.2
SOC|Socjaliści Hiszpanii|Socialists of Spain|#e30613|Pedro Sanchís|-40 -60 -10 -50|116|28.9|27.5||EX:.3,AS:.2,AN:.1,MD:-.1
VOZ|Głos Hiszpanii|Voice of Spain|#63be21|Santiago Abasolo|45 80 60 75|52|16.1|17|S|MC:.5,CM:.2,AN:.2,VC:.2,PV:-1.3,CT:-.4,GA:-.7
SUM|Wspólna Przyszłość|Common Future|#e51c55|Yolanda Dieguez|-75 -80 -35 -25|16|7|7|F|MD:.2,AS:.2
ERC|Republikanie Katalonii|Republicans of Catalonia|#ffb232|Oriol Junyent|-50 -60 -30 -20|9|2.4|2.6|R|CT:3.8
JUN|Razem dla Katalonii|Together for Catalonia|#20c0c2|Carles Puigmartí|35 15 5 15|6|1.8|1.8|R|CT:3.6
BIL|Lewica Basków i Galicji|Basque and Galician Left|#b5cf18|Arnaldo Otxoa|-75 -65 -20 5|10|2.9|3|R|PV:3.6,NC:2.8,GA:2.6
PNB|Narodowcy Baskijscy|Basque Nationalists|#008000|Aitor Estebaranz|15 10 -5 -30|5|1.3|1.3|R|PV:3.6
REG|Listy regionalne|Regional Lists|#8e9aaf|Ana Orámas-León|25 25 0 -10|4|1.4|1.4|R,F,G|CN:2.6,NC:3"""
D["PRT"] = """SemiPresidential|Zgromadzenie Republiki/Assembly of the Republic|230|P|.02|2029-10|48|.667
ALD|Sojusz Demokratyczny|Democratic Alliance|#f58220|Luís Montenaro|40 20 5 -50|91|31.8|29|L|NO:.3,CE:.3,AL:-.4,LI:-.1
CHE|Dość|Enough Now|#202056|André Venturinha|20 70 65 60|60|22.8|24|X|AG:.5,AL:.4
SOC|Socjaliści Portugalii|Portuguese Socialists|#ff66aa|José Luís Carneirinho|-35 -35 -10 -55|58|22.8|24||AL:.2
INL|Inicjatywa Wolności|Freedom Initiative|#00adef|Mariana Leitoa|85 -30 -40 -40|9|5.4|7|F|LI:.3
LIV|Wolna Zieleń|Free Greens|#7fbf3f|Rui Tavarede|-60 -80 -45 -65|6|4.1|6||LI:.4
LEW|Lewica Portugalii|Left of Portugal|#c00000|Paulo Raimondo|-85 -40 -5 30|6|5.5|5||AL:1,LI:.2
PRES|António José Segurado|SOC|2031-01|60|.35|.5"""
D["NLD"] = """ConstitutionalMonarchy|Tweede Kamer/House of Representatives|150|P|.0067|2029-10|48|.667
D66|Demokraci Postępu|Democrats for Progress|#00b13c|Rob Jettink|0 -70 -40 -75|26|16.9|10|L|UT:.3,NH:.3,ZE:-.4
CDA|Chrześcijański Apel|Christian Appeal|#2bb673|Henri Bontekoe|15 25 5 -45|18|11.8|11|G|OV:.4,LI:.2
VVD|Ludowcy Wolności|People's Liberals|#f58220|Dilara Yesil|65 5 25 -10|22|14.2|10|G,F|
PVW|Partia Wolnych Holendrów|Party of Free Dutch|#0a2d6b|Geert Wildeman|-20 60 60 90|26|16.7|13|X|LI:.5,ZE:.2,UT:-.4
PRO|Zieloni i Praca|Greens and Labour|#e4003a|Jesse Klaasen|-55 -65 -25 -60|20|12.8|18||NH:.4,UT:.2,NN:.2
JAN|Słuszna Odpowiedź|Right Answer|#24235c|Joost Eerdman|55 50 45 65|9|6|13||
FVD|Forum Suwerenne|Sovereign Forum|#84171a|Lidewij de Vos-Haan|40 90 40 100|7|4.5|7|X,F|
ROL|Ruch Rolniczy|Farmers' Movement|#95c11f|Caroline van der Velde|15 45 5 25|4|2.7|3|F|OV:.7,NN:.6,GE:.4
MAL|Małe partie|Small Parties|#7f8c8d|Mirjam Bakker|-25 30 -10 0|18|13|13|F|ZE:.5"""
D["BEL"] = """ConstitutionalMonarchy|Izba Reprezentantów/Chamber of Representatives|150|P|.05|2029-06|60|.667
SOJ|Nowy Sojusz Flamandzki|New Flemish Alliance|#ffd100|Bart De Winter|50 25 25 10|24|16.7|15|L,R|VLG:3.4,BRU:.6
VLB|Interes Flandrii|Flemish Interest First|#ffcc33|Tom Van Gucht|20 75 65 85|20|13.8|15|X,R|VLG:3.4,BRU:.4
MRV|Ruch Reform|Reform Movement|#0047ab|Georges-Louis Bouvard|70 5 15 -30|20|10.3|9|G,R|WAL:3.4,BRU:3
PSW|Socjaliści Walonii|Walloon Socialists|#e2001a|Paul Magnin|-50 -45 -10 -40|16|8|9|R|WAL:3.4,BRU:2.6
ENG|Zaangażowani|The Committed|#00a3b4|Maxime Prévost|5 0 -10 -50|14|6.8|6|G,R|WAL:3.4,BRU:2.6
VOO|Naprzód Flandrio|Forward Flanders|#ff2e3d|Conner Roussel|-40 -35 0 -40|13|8.1|10|G,R|VLG:3.4,BRU:.4
CDV|Chrześcijańska Flandria|Christian Flanders|#f5822a|Sammy Mahieu|10 20 5 -45|11|8|8|G,R|VLG:3.4
PTB|Partia Robotnicza|Labour Workers|#a50f15|Raoul Hedouin|-90 -45 0 15|15|9.9|11||WAL:.6,BRU:.7
ZIE|Zieloni i Liberałowie|Greens and Liberals|#3fae49|Nadia Naji-Peeters|0 -60 -30 -65|17|11.5|10|F|BRU:.8"""
D["LUX"] = """ConstitutionalMonarchy|Izba Deputowanych/Chamber of Deputies|60|P|.03|2028-10|60|.667
CSV|Chrześcijańska Partia Ludu|Christian People's Party|#f28c00|Luc Friederich|30 20 5 -65|21|29.2|28|L|
DPL|Demokraci Liberalni|Liberal Democrats|#004a90|Xavier Betten|45 -35 -20 -75|14|18.7|18|G|
SOL|Socjaliści Luksemburga|Luxembourg Socialists|#e30613|Paulette Lenartz|-40 -45 -15 -65|11|18.9|20|F|
ADR|Partia Reform|Reform Alternative|#009fe3|Fred Keupper|30 60 25 40|5|9.3|11||
GRO|Zieloni Luksemburga|Luxembourg Greens|#65ac1e|Sam Tansen|-25 -65 -35 -70|4|8.6|8|F|
LEN|Lewica i Piraci|Left and Pirates|#5b2c83|Sven Clementz|-60 -65 -60 -25|5|10.7|11||"""
D["IRL"] = """Parliamentary|Dáil/Dáil|174|P|.02|2029-11|60|.5
FIF|Żołnierze Przeznaczenia|Soldiers of Fortune|#66bb66|Micheál Morrin|15 10 5 -45|48|21.9|18|L|S:.2,NW:.1
FIG|Rodzina Irlandzka|Irish Family|#6699ff|Simon Harrigan|40 0 10 -60|38|20.8|19|G|EM:.1
SIN|My Sami|We Ourselves|#326760|Mary Lou McDermott|-50 -30 5 10|39|19|23|F|NW:.3
SOD|Socjaldemokraci|Social Democrats|#752f8b|Holly Cairnes|-45 -65 -30 -50|11|4.8|8|F|EM:.3
PRA|Partia Pracy Irlandii|Irish Labour|#cc0000|Ivana Bacon|-45 -55 -25 -50|11|4.7|4|F|EM:.3
NIE|Niezależna Irlandia|Independent Ireland|#17a589|Michael Collinson|15 60 15 40|6|5.6|9||NW:.5,S:.4
NZL|Niezależni regionalni|Regional Independents|#95a5a6|Michael Lowrey|15 35 0 -10|21|23|19|G|NW:.3,S:.3"""
D["AUT"] = """Parliamentary|Rada Narodowa/National Council|183|P|.04|2029-09|60|.667
WOL|Wolnościowa Partia Austrii|Freedom Party of Austria|#0056a2|Herbert Kicklmair|30 70 60 85|57|28.9|36|X|KT:.5,ST:.3,OO:.2,W:-.5
LUD|Austriacka Partia Ludowa|Austrian People's Party|#63c3d0|Christian Stockinger|40 40 25 -15|51|26.3|20|L|NO:.4,TV:.4,W:-.7
SPO|Socjaldemokraci Austrii|Austrian Social Democrats|#ce000c|Andreas Babel|-45 -35 -5 -30|41|21.1|18|G|W:.5,TV:-.5
NEO|Nowa Austria|New Austria|#e84188|Beate Meinhardt|50 -45 -35 -75|18|9.1|9|G,F|W:.3
ZIE|Austriaccy Zieloni|Austrian Greens|#88b626|Leonore Gewessner|-30 -75 -35 -65|16|8.2|11|F|W:.5
KOM|Lewica Miejska|Urban Left|#8b0000|Tobias Schweigert|-85 -65 -20 0|0|2.4|4||SB:.5,ST:.4"""
D["CHE"] = """Parliamentary|Rada Narodowa/National Council|200|P|.01|2027-10|48|.5
SVP|Szwajcarska Partia Ludowa|Swiss People's Union|#2d8a43|Marcel Dettwiler|50 65 25 85|62|27.9|30|L|OS:.4,ZS:.3,LG:-.4
SPS|Socjaldemokraci Szwajcarii|Swiss Social Democrats|#e2001a|Mattea Meierhans|-55 -65 -30 -50|41|18.3|18.5|G,F|LG:.2,ZH:.1
FDP|Wolnomyślni|Free Thinkers|#0a5ba8|Benjamin Mühlebach|65 0 -10 -30|28|14.3|14|G|LG:.2,TI:.3
MIT|Centrum Szwajcarskie|Swiss Centre|#ff9b00|Matthias Bregenz|10 20 0 -30|30|14.1|14|G|ZS:.4,TI:.2
GRU|Zieloni Szwajcarii|Swiss Greens|#84b414|Lisa Mazzoni|-50 -80 -40 -55|23|9.8|9.5|F|LG:.3
GLP|Zieloni Liberałowie|Green Liberals|#c4c43d|Jürg Grossmann|30 -60 -35 -65|10|7.6|7||ZH:.4
EDU|Małe partie prawicy|Small Right Parties|#7a5c3e|Daniel Frischkopf|15 85 20 70|6|6|5||"""
D["LIE"] = None
D["AND"] = """Parliamentary|Rada Generalna/General Council|28|X|.07|2027-04|48|.667
DEM|Demokraci dla Doliny|Democrats for the Valleys|#f58220|Xavier Espolter|45 15 5 -40|16|32.7|33|L|
CON|Zgoda|Concord|#2e86c1|Cerni Escalona|-10 -10 -10 -25|5|21.4|24||
SOC|Socjaldemokraci Andory|Andorran Social Democrats|#e74c3c|Susanna Vela-Pons|-50 -50 -15 -40|3|21.1|18|F|
OBY|Andorska Inicjatywa|Andorra Forward|#1b4f72|Carine Montanyer|20 40 20 60|3|16|18|F|
WOL|Akcja dla Andory|Action for Andorra|#8e44ad|Judith Casals|30 0 0 -20|1|8.8|7|F|"""
D["DNK"] = """ConstitutionalMonarchy|Folketing/Folketing|179|P|.02|2030-03|48|.83
SOC|Socjaldemokraci Danii|Danish Social Democrats|#a82721|Mette Frederik|-30 0 20 -20|39|21.9|21|L,F|81:.3,83:.1,GL:-.2
SFP|Socjalistyczna Partia Ludowa|Socialist People's Party|#e07ea8|Pia Olsen-Dahl|-50 -50 -20 -40|21|11.6|12|G,F|84:.3
VEN|Lewica Rolnicza|Agrarian Liberals|#254264|Troels Lundqvist|45 10 5 -40|18|10.1|10||82:.4,83:.2,84:-.4
LIB|Sojusz Liberalny|Liberal Union|#12b2c0|Alex Vanopsla-Holm|85 5 -40 -10|16|9.4|10||
DFP|Duńska Partia Ludu|Danish People's Movement|#eac73e|Morten Messerskov|0 60 55 90|16|9.1|10||85:.3,83:.3
UMI|Umiarkowani|The Moderates|#b48cd2|Lars Løkkegaard|20 0 0 -55|14|7.7|7|G|
KON|Konserwatyści Danii|Danish Conservatives|#96b226|Mona Juulsen|55 30 20 -30|13|7.6|7|F|
JED|Lista Jedności|Unity List|#e6801a|Pelle Dragstrup|-85 -70 -35 0|16|8.9|9||84:.5
RAD|Radykalni Liberałowie|Radical Liberals|#733280|Martin Lidegård-Bech|5 -65 -40 -75|26|13.7|14|G|84:.4"""
D["SWE"] = """ConstitutionalMonarchy|Riksdag/Riksdag|349|P|.04|2030-09|48|.5
SOC|Socjaldemokracja Szwedzka|Swedish Social Democracy|#e8112d|Magdalena Andersdotter|-35 -30 5 -35|99|28|29|F|ON:.5,MN:.5,NM:.2,SM:-.3
MOD|Umiarkowani Szwecji|Swedish Moderates|#52bdec|Ulf Kristerling|55 10 20 -45|70|19.8|18.5|L|SM:.3,ON:-.6
SZD|Szwedzcy Narodowcy|Swedish Nationals|#ddbb00|Jimmie Åkerlund|10 65 55 75|62|17.6|19||SK:.5,SM:-.4
LEW|Partia Lewicy|Left Party|#af0000|Nooshi Dadgari|-85 -70 -30 -10|30|8.5|8.5|F|ON:.3,SM:.2
CEN|Partia Środka|Centre Party|#009933|Elisabeth Ringqvist-Dahl|40 -45 -30 -55|25|7|6|G,F|MN:.3
CHD|Chrześcijańscy Demokraci|Christian Democratic Union|#231977|Ebba Buskén|40 60 20 -10|22|6.3|6|G,F|SO:.5
ZIE|Szwedzcy Zieloni|Swedish Greens|#83cf39|Daniel Helldin|-35 -80 -45 -65|22|6.3|7||SM:.3
LIB|Liberałowie|The Liberals|#006ab3|Simona Mohammadi|45 -30 0 -65|19|5.4|4.5|G,F|SM:.2"""
D["NOR"] = """ConstitutionalMonarchy|Storting/Storting|169|P|.04|2029-09|48|.667
PRA|Partia Pracy Norwegii|Norwegian Labour|#e3000f|Jonas Støreng|-30 -20 5 -25|53|28|27|L|IN:.3,TR:.2
POS|Partia Postępu Norwegii|Norwegian Progress|#024c93|Sylvi Listhaugen|70 45 35 40|47|23.8|26|F|SO:.3,RO:.4,OS:-.1
PRW|Prawica|The Right|#0065f1|Ine Eriksen-Moe|60 5 5 -40|24|14.6|15|F|OS:.2,VE:.1
SPO|Partia Centrum Wsi|Rural Centre Party|#00843d|Trygve Vedumsen|-15 35 5 45|9|5.6|5|S|IN:.6,NN:.3
SVP|Socjalistyczna Lewica|Socialist Left|#eb2e2d|Kirsti Bergstøl|-60 -65 -25 -10|9|5.6|6|S,F|
CZE|Czerwoni|The Reds|#a00000|Marie Sneven|-90 -55 -20 30|9|5.3|5.5|S,F|
ZIE|Zieloni Norwegii|Norwegian Greens|#377e22|Arild Hermstadt|-25 -75 -35 -55|8|4.7|5|S|OS:.4
CHR|Chrześcijańska Partia Norwegii|Norwegian Christians|#fdb913|Dag Inge Ulsteen|15 80 15 -5|7|4.2|4.5||SO:.8,RO:.5
LIB|Liberalna Lewica|Liberal Left|#00807b|Guri Melbye-Lie|30 -55 -40 -65|3|3.7|4|F|OS:.4"""
D["FIN"] = """Parliamentary|Eduskunta/Parliament|200|P|.03|2027-04|48|.667
KOK|Koalicja Narodowa Finlandii|Finnish National Coalition|#0135a5|Petteri Orpana|60 10 15 -55|48|20.8|18.5|L|18:.4,E:-.4
PER|Prawdziwi Obywatele|True Citizens|#ffde55|Riikka Purranen|20 65 50 75|46|20.1|14|G,F|S:.2,W:.1
SDP|Socjaldemokraci Finlandii|Finnish Social Democrats|#e11931|Antti Lindtberg|-45 -40 0 -40|43|19.9|24|| S:.2
KES|Partia Centrum Finlandii|Finnish Centre|#01954b|Antti Kaikkola|10 35 5 -10|23|11.3|15||N:1,E:.6,18:-1
LEW|Sojusz Lewicy|Left Alliance|#aa0000|Minja Koskelainen|-80 -75 -35 -20|11|7.1|10|F|N:.2,18:.1
ZIE|Liga Zielonych|Green League|#61bf1a|Sofia Virtala|-15 -80 -45 -65|13|7|8|F|18:.4
RKP|Szwedzka Partia Ludowa|Swedish People's League|#ffcc99|Anders Adlercreutz-Holm|35 -40 -25 -70|10|4.3|4.5|G|W:.6,18:.2
CHR|Chrześcijanie Finlandii|Finnish Christians|#2b67c9|Sari Essaymaa|20 90 25 5|6|4.7|4|G,F|"""
D["ISL"] = """Parliamentary|Althing/Althing|63|P|.05|2028-11|48|.5
SOJ|Sojusz Socjaldemokratyczny|Social Democratic Alliance|#ea0138|Kristrún Frostadal|-35 -50 -15 -50|15|20.8|27|L,F|
NIE|Partia Niezależności Islandii|Icelandic Independence|#00adef|Guðrún Hafstein|60 30 10 15|14|19.4|17|F|
ODR|Odrodzenie Islandii|Icelandic Revival|#ff7d14|Þorgerður Katla|45 -45 -30 -75|11|15.8|13|G,F|SV:.2
LUD|Partia Ludzi|People's Voice|#ffca3e|Inga Sæmunds|-50 25 5 15|10|13.8|8|G,F|LB:.2
CEN|Partia Środka Islandii|Icelandic Middle Party|#0b2b5c|Sigmundur Davíðsson|25 60 25 65|8|12.1|20||LB:.2
POS|Postępowcy Wsi|Rural Progressives|#0b9444|Sigurður Ingason|10 25 0 0|5|7.8|7||LB:.5"""
D["EST"] = """Parliamentary|Riigikogu/Riigikogu|101|P|.05|2027-03|48|.6
REF|Reformy Estonii|Estonian Reform|#ffe200|Kristen Mihkelson|65 -20 0 -70|38|31.2|15|L|HA:.2,VI:-1
E20|Estonia Dwieście|Estonia Two Hundred|#0085a0|Kristina Kallaste|40 -55 -30 -80|13|13.3|2.5|G,F|
OJC|Ojczyzna|Fatherland Union|#009fe3|Urmas Reinmets|35 50 20 -30|11|8.2|26||TA:.2
KES|Partia Centrum Estonii|Estonian Centre Party|#007557|Mihhail Kõlvartson|-35 35 10 20|7|15.3|20||VI:1.8,HA:.4,TA:-.8
EKR|Konserwatywni Estończycy|Conservative Estonians|#0063af|Martin Helmsaar|15 85 55 85|11|16.1|15|X|LA:.4,VI:-.4
SOC|Socjaldemokraci Estonii|Estonian Social Democrats|#e10600|Lauri Läänemägi|-40 -50 -25 -65|14|9.3|13||TA:.2
PRP|Prawica Estonii|Estonian Right|#1c2b4a|Lavly Perlin|80 10 -10 -60|7|2.3|7|F|"""
D["LVA"] = """Parliamentary|Saeima/Saeima|100|P|.05|2030-10|48|.667
ZJE|Zjednoczona Lista Regionów|United Regional List|#00857c|Andris Kulmanis|30 35 15 -45|41|35.3|34|L|VI:.4,KU:.2,LA:-.7
LPV|Łotwa Przede Wszystkim|Latvia Above All|#9b1b30|Ainārs Šlesmanis|35 70 40 70|17|13.4|14|X|LA:.3
SUW|Suwerenna Siła|Sovereign Strength|#5b2c6f|Jūlija Stepanova|-45 55 30 70|15|11.7|11|X,F|LA:1.4,RI:.3,VI:-1.2,KU:-.8
NAR|Zjednoczenie Łotewskie|Latvian Union|#7b1e28|Raivis Dzintarsons|25 65 35 -10|10|9.2|10|G|VI:.3,LA:-1
POS|Postępowi Łotwy|Latvian Progressives|#e4003a|Andris Suvajev|-55 -75 -40 -65|10|9|9||RI:.4,LA:-.8
JED|Nowa Jedność|New Concord|#0a4d2a|Evika Siliņa-Berga|35 -15 0 -75|7|6.8|7|G,F|"""
D["LTU"] = """SemiPresidential|Seimas/Seimas|141|X|.05|2028-10|48|.6
SOC|Socjaldemokraci Litwy|Lithuanian Social Democrats|#d41f1f|Inga Rugytė|-35 -5 5 -30|52|19.3|18|L,F|KU:.1
OJC|Związek Ojczyzny Litwy|Lithuanian Homeland|#00a59b|Laurynas Kasparas|40 25 15 -70|28|18|19||VL:.2,KU:.2
SWI|Świt nad Niemnem|Dawn of Nemunas|#7d3f98|Remigijus Žemaitas|-10 60 55 70|20|15|12|G|KL:.2,SP:.3,VL:-.3
DEM|Demokraci dla Litwy|Democrats for Lithuania|#e07b00|Saulius Skvernas|-10 15 10 -30|14|9.2|11||
LIB|Ruch Liberałów Litwy|Lithuanian Liberals|#f4b400|Viktorija Čmilė|60 -40 -40 -70|12|7.7|10|F|KL:.3
WIE|Zieloni Rolnicy i Polacy|Greens, Farmers and Poles|#3d9b35|Aurelijus Veryvas|-25 55 15 20|11|10.8|9|G|VL:.4,SP:.2
MAL|Mniejsze listy|Smaller Lists|#9aa5b1|Artūras Zuokys|35 -10 -20 -20|4|8|8||
PRES|Gintautas Nausėnas|SOC|2029-05|60|.45|.5"""
D["CZE"] = """Parliamentary|Izba Poselska/Chamber of Deputies|200|P|.05|2029-10|48|.6
ANO|Akcja Obywateli|Citizens' Action|#25297e|Andrej Babiak|-10 25 25 45|80|34.5|32|L|MO:.4,SZ:.5,PR:-.6
SPO|Wspólnie|In Common|#1c4f9c|Martin Kubín|60 30 5 -45|52|23.4|21||PR:.4,JV:.1,SZ:-.4
STA|Burmistrzowie|The Mayors|#5a7f1e|Vít Rakušanský|20 -15 -10 -65|22|11.2|13||ST:.3,SV:.2,MO:-.4
PIR|Piraci i Zieloni|Pirates and Greens|#111111|Zdeněk Hřibal|-10 -75 -70 -55|18|9|12||PR:.4
SPD|Wolność i Demokracja Czech|Czech Freedom and Democracy|#c99700|Tomio Okada|5 70 55 90|15|7.8|6|G|MO:.3,PR:-.6
MOT|Kierowcy Razem|Motorists Together|#00a2e8|Petr Macínek|70 45 -20 70|13|6.8|6|G|
STC|Dość Lewicy|Enough Left|#a30000|Kateřina Konečníková|-80 50 30 80|0|4.3|4|F|SZ:.3
PRES|Petr Pavlík|STA|2028-01|60|.3|.5"""
D["SVK"] = """Parliamentary|Rada Narodowa/National Council|150|P|.05|2027-09|48|.6
SME|Kierunek Słowacja|Direction Slovakia|#d2232a|Robert Ficko|-40 50 45 60|42|22.9|17|L|ZA:.1,ST:.2,VY:.2,BL:-.5
POS|Postępowa Słowacja|Progressive Slovakia|#00a9e0|Michal Šimečák|0 -75 -40 -80|33|18|21||BL:.6,VY:-.3
HLA|Głos Słowacji|Voice of Slovakia|#0b2a6f|Matúš Šutaj|-30 30 20 10|27|14.7|9|G|
SLO|Ruch Słowacja|Movement Slovakia|#8bc53f|Igor Matovičan|-15 60 5 -15|16|8.9|9||ZA:.2
KDH|Ruch Chrześcijański|Christian Movement|#fdb913|Milan Majerčák|15 80 10 -45|12|6.8|8||VY:.4
SAS|Wolność i Gospodarka|Freedom and Economy|#a4c639|Branislav Gröhl|85 -25 -45 -50|11|6.3|7||BL:.4
SNS|Partia Narodowa Słowaków|Slovak National Union|#1c3f94|Andrej Dankovič|5 80 55 85|9|5.6|3|G|
REP|Republika|The Republic|#7b1113|Milan Uhríček|-15 85 70 95|0|4.8|12|X|ST:.2"""
D["HUN"] = """Parliamentary|Zgromadzenie Narodowe/National Assembly|199|X|.05|2030-04|48|.667
CIS|Szacunek i Odnowa|Respect and Renewal|#1b9aaa|Péter Magosi|20 15 0 -45|141|53.2|52|L|KM:.1
OBY|Obywatele Węgier|Citizens of Hungary|#ff6a00|Viktor Orbai|10 75 65 85|52|38.6|33||EA:.2,EM:.1,KM:-.2
NAS|Nasza Ojczyzna|Our Homeland|#6a4c2f|László Toroczka|5 90 70 95|6|5.6|6|X|DA:.3
DEK|Demokraci Węgierscy|Hungarian Democrats|#0067aa|Klára Dobrossy|-35 -55 -30 -80|0|1.2|3|F|KM:.4
PIE|Pies o Dwóch Głowach|Two-Headed Dog|#e0a800|Gergely Kovácsik|-20 -70 -70 -50|0|1|2|| KM:.4"""
D["ROU"] = """SemiPresidential|Izba Deputowanych/Chamber of Deputies|331|P|.05|2028-12|48|.667
PSD|Socjaldemokraci Rumunii|Romanian Social Democrats|#e4022d|Sorin Grindescu|-30 40 20 5|86|22|19|L|SV:.5,SM:.3,NE:.2,VE:-.3,NV:-.4
AUR|Złota Unia Rumunów|Golden Union of Romanians|#d4a017|George Simionescu|0 85 55 90|94|28|37|X|SE:.2,NE:.2,NV:-.1
PNL|Liberałowie Narodowi|National Liberals|#ffdd00|Ilie Bolovan|45 35 10 -45|49|14.3|17|S|NV:.3
USR|Uratujmy Rumunię|Save Romania|#00a6ff|Dominic Fritsche|45 -45 -35 -80|40|12.4|12||BI:.4,VE:.3,NV:.2
WEG|Unia Węgrów|Hungarian Union|#2e7d4f|Kelemen Hunyadi|10 50 -10 -45|22|6.3|5|S,R|CE:3,NV:2
MNI|Mniejszości i niezrzeszeni|Minorities and Independents|#95a5a6|Varujan Pambucian|5 10 0 -30|40|9|5|G|
PRES|Nicușor Danciu|USR|2030-05|60|.45|.5"""
D["BGR"] = """Parliamentary|Zgromadzenie Narodowe/National Assembly|240|P|.04|2030-04|48|.667
POS|Postępowa Bułgaria Razem|Progressive Bulgaria Together|#0b7a75|Rumen Radkow|-20 35 25 35|131|44.6|42|L|NW:.1
GER|Obywatele dla Rozwoju|Citizens for Development|#005bbb|Bojko Boriłow|35 30 25 -40|39|13.4|14||SW:.2,SC:.1
ZMI|Zmiana i Demokracja|Change and Democracy|#6a3fa0|Asen Wasilczew|35 -45 -35 -75|37|12.6|14||SW:.5,NW:-.4
PRA|Ruch Praw i Swobód|Rights and Liberties Movement|#0f9bd7|Delan Pejew|20 25 35 -10|20|7.1|8|X|SC:.5,NE:.6,NC:.5,SW:-1
ODR|Przebudzenie|Awakening|#c79a00|Kostadin Kostadinczew|-20 80 60 95|13|4.3|6|X|NE:.3"""
D["HRV"] = """Parliamentary|Sabor/Sabor|151|P|.05|2028-04|48|.667
WSP|Wspólnota Chorwacka|Croatian Community|#1b4f9c|Andrej Plenkić|25 55 20 -45|61|34.4|31|L|PA:.3,JA:.1,ZG:-.2
SOC|Socjaldemokraci Chorwacji|Croatian Social Democrats|#d7141a|Siniša Hajdašić|-35 -40 -10 -50|42|25.4|25||SJ:.2,PA:-.3
MOS|Most Obywateli|Citizens' Bridge|#f58020|Nikola Grmonja|30 80 5 30|11|8|7||JA:.3
MOZ|Damy Radę|We Can Do It|#c9e265|Sandra Benčićević|-55 -80 -45 -55|10|9.1|14|F|ZG:.8,PA:-.6
RUC|Ruch Ojczyźniany|Patriotic Movement|#0a2342|Ivan Penavić|15 90 50 60|14|9.6|4|G|PA:.6
MNI|Mniejszości i Istria|Minorities and Istria|#2e8b57|Dalija Oreškić-Pupo|-15 -30 -20 -50|13|8|7|S,F|
PRES|Zoran Milanić|SOC|2029-12|60|.2|0"""
D["SVN"] = """Parliamentary|Zgromadzenie Państwowe/National Assembly|90|P|.04|2030-03|48|.667
RUW|Ruch Wolnych|Movement of the Free|#0a6ebd|Robert Golobič|-10 -60 -25 -60|29|28.6|27||ZH:.3
DEM|Demokraci Słowenii|Slovene Democrats|#fcdb00|Janez Jančar|45 65 40 25|28|28|29|L|VZ:.2
NOW|Nowa Słowenia Chrześcijańska|New Christian Slovenia|#009fda|Matej Tonina|40 60 5 -40|15|14|13|G|
SOC|Socjaldemokraci Słowenii|Slovene Social Democrats|#e4002b|Matjaž Hanžič|-45 -45 -15 -45|6|6.5|7||
LEW|Lewica Słoweńska|Slovene Left|#8b0000|Luka Mesarič|-85 -75 -30 0|3|5.5|6||ZH:.3
LOG|Demokraci Dialogu|Dialogue Democrats|#4b7bab|Anže Logarič|25 15 0 -35|6|6.7|7|G|
PRA|Prawda|Truth|#6d4c41|Zoran Stevanič|-15 45 25 80|3|5.5|6|S|"""
D["SRB"] = """Parliamentary|Zgromadzenie Narodowe/National Assembly|250|P|.03|2030-10|48|.667
STU|Lista Studencka|Students' List|#d62828|Jugoslav Gavrić|-15 0 -25 -5|140|52|50|L|BG:.3,VO:.1,JI:-.2
POS|Postępowcy Serbii|Serbian Progressives|#0b3d91|Aleksandar Vukić|10 50 60 35|103|40|38||JI:.3,SZ:.1,BG:-.3
MNI|Listy mniejszości|Minority Lists|#7f8c8d|Bálint Pásztori|10 20 5 -30|7|3|3||VO:.8
NAR|Narodowcy|National Assembly Bloc|#5b1a18|Miloš Jovanić|5 90 50 90|0|3|5||SZ:.2
EUR|Europejska Serbia|European Serbia|#f1c40f|Dragana Ilić|20 -50 -35 -80|0|2|4|F|BG:.4,VO:.3
PRES|Ana Brnović|POS|2031-12|60|.4|.5"""
D["BIH"] = """Parliamentary|Izba Reprezentantów/House of Representatives|42|P|.03|2030-10|48|.667
SDA|Partia Akcji Bośniackiej|Bosnian Action Party|#1a9641|Bakir Izetović|0 65 25 -20|9|18|18|L,R|FBH:3
SNS|Niezależni Socjaldemokraci Serbscy|Serb Independents|#c0392b|Milorad Dodić|5 65 60 75|6|15|15|G,R|SRP:3
SDP|Socjaldemokraci Bośni|Bosnian Social Democrats|#e74c3c|Nermin Nikšin|-40 -30 -15 -50|5|10|11|R|FBH:2.6
HDZ|Wspólnota Chorwatów|Croat Community|#1f4e9e|Dragan Čovin|20 70 20 -35|4|9|9|G,R|FBH:2.6
ZBI|Partia dla Bośni|Party for Bosnia|#27ae60|Semir Efendin|5 45 20 -25|3|7|7|R|FBH:2.6
FRO|Front Obywatelski|Civic Front|#8e44ad|Željko Komšin|-45 -40 -20 -50|4|9|9|R|FBH:2.6
LUS|Naród i Sprawiedliwość|People and Justice|#2980b9|Elmedin Konakin|15 25 5 -50|5|10|10|R|FBH:2.6
OPS|Opozycja Republiki Serbskiej|Republika Srpska Opposition|#34495e|Branko Blanušin|0 60 30 50|6|14|14|R|SRP:2.9"""
D["MNE"] = """Parliamentary|Skupština/Parliament|81|P|.03|2027-06|48|.667
EUT|Europa Teraz|Europe Today|#f39c12|Milojko Spajin|15 10 0 -55|21|25.5|23|L|
SOC|Demokratyczni Socjaliści|Democratic Socialists|#1d3c8f|Danijel Živkov|0 -15 20 -65|21|23.3|26||PC:.2
SER|Nowa Demokracja Serbska|New Serb Democracy|#b22222|Andrija Mandin|0 70 35 65|13|14.7|15|G|NO:.6
DEM|Demokraci Czarnogóry|Montenegrin Democrats|#c0392b|Aleksa Bečin|10 20 10 -30|11|12.5|11|G|
MNI|Partie Boszniaków i Albańczyków|Bosniak and Albanian Parties|#2e7d32|Ervin Ibrahimović-Hot|0 30 -5 -60|10|12|12|G|NO:.4
MAL|Reformy Obywatelskie|Civic Reform|#5dade2|Dritan Abazin|-10 -45 -30 -60|5|7|8||
PRES|Jakov Milatin|EUT|2028-03|60|.2|.5"""
D["MKD"] = """Parliamentary|Sobranie/Assembly|120|P|0|2028-05|48|.667
ORG|Organizacja Narodowa|National Organisation|#c8102e|Hristijan Mickov|30 60 35 35|58|43.3|44|L|EA:.4,WE:-.7
SOC|Socjaldemokraci Macedonii|Macedonian Social Democrats|#1c54a3|Venko Filipče-Dimov|-25 -25 0 -60|18|15.4|16||
FRA|Front Albański|Albanian Front|#2d3e8f|Ali Ahmetaj|-5 20 10 -60|18|13.8|13||WE:1.4,EA:-3
WRE|Wartość Albańczyków|Albanian Worth|#d35400|Arben Taravarija|10 25 0 -65|14|10.8|11|G|WE:1.4,EA:-3
LEW|Lewica Macedońska|Macedonian Left|#7b0000|Dimitar Apasijev|-80 40 40 85|6|6.9|7||
ZNA|Ruch dla Ojczyzny|Movement for Homeland|#2471a3|Maksim Dimitrijew|0 45 15 20|6|5.7|5|G|"""
D["ALB"] = """Parliamentary|Zgromadzenie/Parliament|140|P|.01|2029-05|48|.667
SOC|Socjaliści Albanii|Albanian Socialists|#e4002b|Edi Ramaj|5 -30 25 -70|83|53.3|46|L|SO:.4,NO:-.3
DEM|Demokraci Albanii|Albanian Democrats|#1b4f9c|Sali Berishaj|45 35 25 -45|50|34.3|34||NO:.4
WOL|Partia Wolności Albanii|Freedom Party|#c0392b|Ilir Metani|-10 10 15 -40|3|4|4||
NOW|Możliwość|Opportunity|#f4d03f|Agron Shehaj|25 -25 -30 -60|4|8|14||TR:.3"""
D["KOS"] = """Parliamentary|Zgromadzenie/Assembly|120|P|.05|2030-06|48|.667
SAM|Samookreślenie|Self-Determination|#d6001c|Albin Kurtaj|-45 -10 15 25|53|46|46|L|PR:.1
PDK|Demokratyczna Partia Kosowa|Kosovo Democratic Union|#0b5394|Bedri Hamzaj|20 15 15 -55|22|19|20||MI:.1
LDK|Liga Demokratów|League of Democrats|#e67e22|Lumir Abdixhiku|35 5 0 -65|18|16|16||PR:.1
AAK|Sojusz Przyszłości|Alliance for the Future|#7b7d7d|Ardian Gjini-Haraj|15 35 20 -45|7|6|6||MI:.4
MNI|Serbowie i mniejszości|Serbs and Minorities|#2c3e80|Zlatan Elekov|-10 45 25 40|20|9|8|S|MI:.4"""
D["GRC"] = """Parliamentary|Parlament Hellenów/Hellenic Parliament|300|P|.03|2027-07|48|.6
NOW|Nowa Hellada|New Hellas|#1b5cc6|Kyriakos Mitsakis|50 30 25 -40|156|40.6|27|L|PWG:.1,CMA:.1,KRI:-.1
PAS|Ruch Panhelleński|Panhellenic Movement|#2d902d|Nikos Androulis|-30 -25 -5 -45|33|11.9|13||KRI:.5
ELA|Lewica Grecka Razem|Greek Left Together|#e67e80|Alexis Tsiprakis|-60 -50 -15 -15|28|17.8|16||
KKE|Komuniści Grecji|Greek Communists|#a00000|Dimitris Koutsoubas|-100 -25 15 60|21|7.7|8.5||AEG:.4
WOL|Kurs na Wolność|Course for Freedom|#7a1fa2|Zoe Konstantinou|-40 -30 -35 25|8|3.2|9|F|
ROZ|Greckie Rozwiązanie|Greek Solution Now|#3a6ea5|Kyriakos Velopoulakis|0 85 55 80|15|4.4|9.5||CMA:.6
SPO|Zwycięstwo Wiary|Victory of Faith|#8d6e63|Dimitris Natsiosis|-10 100 45 75|10|3.7|4||CMA:.4
NIE|Niezrzeszeni i nowe ruchy|Independents and New Movements|#95a5a6|Maria Karystou|-20 0 -10 10|29|4|8|F|"""
D["CYP"] = """Presidential|Izba Reprezentantów/House of Representatives|56|P|.036|2031-05|60|.667
DIS|Zgromadzenie Demokratyczne|Democratic Assembly|#1f6fd1|Annita Demetriadou|45 30 15 -45|17|27.2|27|F|
AKE|Partia Ludu Pracującego|Working People's Progress|#d32f2f|Stefanos Stefanidis|-65 -20 0 5|15|23.9|24||
ELA|Front Narodowy|National Popular Front|#0a0a50|Christos Christodoulos|10 85 65 85|8|10.9|12|X|
DIK|Demokraci Centrum Cypru|Cypriot Centre|#f28c28|Nikolas Papadakis|15 25 10 -10|8|10|9|L|
ALM|Skok|The Leap|#00897b|Odysseas Michailidis|5 -10 -20 -20|4|7|7||
DDC|Demokracja Bezpośrednia|Direct Democracy|#8e44ad|Phidias Panagiotis|10 -20 -40 10|4|6|7||
PRES|Nikos Christodoulidis-Lemos|DIK|2028-02|60|.75|.5"""
D["MLT"] = """Parliamentary|Izba Reprezentantów/House of Representatives|67|P|.16|2031-05|60|.667
PRA|Partia Pracy Malty|Maltese Labour|#d50000|Robert Abelard|-15 -35 10 -20|36|51.8|51|L|
NAR|Partia Narodowa Malty|Maltese Nationalists|#0072ce|Alex Borgia|35 35 10 -45|31|44.7|45||
ZIE|Nowa Zieleń|New Green|#2e8b57|Sandra Gauci-Vella|-35 -70 -40 -50|0|3.5|4|F|"""
D["MDA"] = """Parliamentary|Parlament/Parliament|101|P|.05|2029-09|48|.667
AKC|Akcja i Solidarność|Action and Unity|#ffcc00|Igor Grosan|20 -20 0 -85|55|50.2|46|L|CE:.3,NO:-.3,SO:-1
PAT|Blok Patriotów|Patriots' Bloc|#c8102e|Igor Dodonu|-45 60 35 65|26|24.2|26||NO:.4,SO:.8,CE:-.3
ALT|Alternatywa Mołdawii|Moldovan Alternative|#1f4e9e|Ion Cebanu|0 20 15 10|8|8|9||
NAS|Nasza Partia Północy|Our Northern Party|#8e1b3b|Renato Usatîi-Lungu|-25 30 20 20|6|6.2|7||NO:.7
DOM|Demokracja w Domu|Democracy at Home|#0b6e4f|Vasile Costiucenco|10 70 10 30|6|5.6|7||
PRES|Maia Sandulescu|AKC|2028-10|48|.35|.5"""
D["BLR"] = """Autocracy|Izba Reprezentantów/House of Representatives|110|M|0|2028-02|48|.667
BIA|Biała Ruś Razem|Belaya Rus Together|#c8313e|Aleh Ramanau|-45 60 95 65|51|60|50|L|
PRC|Partia Pracy i Sprawiedliwości|Labour and Justice|#a93226|Siarhiej Syrankou|-75 55 75 70|22|20|12|G|
LIB|Lojalni Demokraci|Loyal Democrats|#1f618d|Aleh Hajdukiewicz|15 45 80 60|14|10|8|G|
NIE|Bezpartyjni|Non-Partisans|#7f8c8d|Natalla Kaczanowicz|-20 40 75 45|23|5|5|G,F|
OPO|Siły Demokratyczne|Democratic Forces|#ffffff|Swiatłana Cichanowicz|15 -40 -75 -75|0|5|25|X,F|MI:.3,HR:.3
PRES|Alaksandr Łukaszuk|BIA|2030-01|60|1|0
RULER|Alaksandr Łukaszuk|1954||0|.2"""
del D["LIE"]

T = """
ALB .15 .20 .20 .05 .13 .23 .28 64 .50 0 .8 .3 .25 0 0 .15 .3 .3
AND .10 .045 .01 0 .05 .10 .22 65 .50 0 0 .75 .3 0 0 .35 .5 .55
AUT .23 .20 .10 .08 .22 .50 .39 65 .55 .45 .8 .9 .4 0 0 .3 .65 .35
BLR .20 .20 .10 .13 .13 .25 .35 61.5 .33 .8 .9 .05 .15 1 0 .25 .1 .2
BEL .25 .21 .06 .12 .30 .50 .38 66 .47 0 .8 1 .25 1 0 .15 .9 .4
BIH .10 .17 .17 .05 .10 .10 .41 65 .43 0 .85 .15 .35 0 0 .3 .9 .2
BGR .10 .20 .20 .10 .10 .10 .32 64.7 .47 0 .85 .1 .3 1 0 .25 .3 .25
HRV .18 .25 .05 .06 .18 .33 .33 65 .49 .3 .65 .55 .3 1 0 .4 .4 .35
CYP .15 .19 .05 0 .14 .35 .22 65 .46 .75 .75 .6 .3 0 0 .4 .25 .4
CZE .21 .21 .12 .06 .12 .23 .45 65 .42 0 .9 .65 .65 1 0 .1 .5 .35
DNK .22 .25 .25 .25 .37 .52 .05 67 .50 .45 .95 1 .2 0 0 .25 .8 .25
EST .24 .24 .24 .10 .20 .24 .37 65.3 .43 .7 .9 .9 .3 1 0 .1 .5 .3
FIN .20 .255 .135 .08 .28 .51 .24 65 .48 .85 .9 .95 .55 1 0 .3 .75 .35
FRA .25 .20 .055 .06 .20 .48 .42 62.8 .50 .05 1 1 .3 1 0 .05 .35 .4
DEU .30 .19 .07 .08 .22 .45 .41 66.3 .51 .15 .7 1 .3 0 1 .3 .9 .45
GRC .22 .24 .13 .09 .22 .44 .35 67 .50 .75 .8 .85 .25 0 0 .6 .25 .3
HUN .09 .27 .18 .15 .15 .15 .32 65 .42 0 .6 .3 .25 1 0 .5 .25 .15
ISL .20 .24 .11 .20 .33 .46 .10 67 .50 0 .9 1 .5 0 0 .3 .4 .45
IRL .15 .23 0 .05 .22 .48 .15 66 .48 0 .75 1 .15 0 0 .3 .25 .5
ITA .28 .22 .08 .10 .25 .43 .38 67 .47 0 .65 .7 .35 0 0 .45 .65 .25
KOS .10 .18 .08 .04 .08 .10 .10 65 .40 0 .8 .3 .35 0 0 .15 .4 .3
LVA .20 .21 .12 .12 .24 .33 .34 65 .43 .6 .85 .5 .3 1 0 .15 .35 .2
LTU .17 .21 .12 .10 .20 .32 .21 65 .47 .65 .85 .4 .35 1 0 .3 .4 .3
LUX .24 .17 .03 .05 .22 .45 .25 65 .47 0 .9 1 .2 0 1 .2 .4 .75
MLT .35 .18 0 .05 .18 .35 .20 64.5 .45 0 .15 1 .3 0 1 .55 .15 .5
MDA .12 .20 .08 .07 .12 .12 .24 63 .35 .4 .85 .15 .3 0 0 .3 .3 .3
MNE .13 .21 .15 .05 .10 .15 .15 66 .50 0 .85 .65 .4 0 0 .3 .3 .35
NLD .258 .21 .09 .09 .32 .495 .28 67 .50 0 .95 1 .15 1 1 .1 .6 .45
MKD .10 .18 .05 .10 .10 .10 .28 64 .52 0 .8 .1 .35 0 0 .25 .4 .2
NOR .22 .25 .15 .12 .27 .47 .21 67 .55 .55 .95 1 .5 0 0 .25 .6 .4
POL .19 .23 .05 .05 .13 .32 .33 63 .50 .05 .1 .15 .3 1 0 .5 .6 .3
PRT .20 .23 .06 .07 .22 .48 .34 66.6 .56 0 .8 1 .25 0 0 .3 .35 .45
ROU .16 .21 .11 .10 .10 .10 .37 65 .45 0 .8 .1 .25 1 0 .4 .4 .2
RUS .25 .22 .10 .13 .13 .20 .30 62.5 .27 .75 .7 0 .3 1 0 .45 .15 .4
SRB .15 .20 .10 .10 .10 .15 .35 65 .50 .3 .85 .3 .45 0 0 .35 .3 .3
SVK .24 .23 .05 .10 .19 .30 .45 64 .48 0 .75 .15 .4 1 0 .4 .5 .2
SVN .22 .22 .095 .10 .22 .45 .38 65.3 .52 0 .95 .95 .35 1 0 .15 .3 .35
ESP .25 .21 .04 .08 .20 .47 .37 66.8 .52 0 .8 1 .2 1 0 .3 .9 .5
SWE .206 .25 .12 .18 .30 .52 .31 66 .50 .35 .95 1 .4 1 0 .1 .7 .3
CHE .148 .081 .026 .05 .14 .38 .14 65 .45 .75 .85 .95 .7 1 0 .3 1 .45
UKR .18 .20 .20 .18 .23 .23 .22 61.5 .40 1 .85 .2 .35 1 0 .3 .55 .25
GBR .25 .20 0 .10 .20 .45 .23 66.3 .57 0 .85 1 .1 1 0 .25 .5 .4
USA .26 .066 .01 .10 .20 .37 .15 66.8 .25 .02 .5 .9 1 1 0 .35 .85 .3
PRK .25 .15 .15 0 0 0 .07 60 .1 1 .25 0 0 1 0 0 .05 0
CHN .25 .13 .09 .03 .12 .45 .35 62 .33 .25 .85 .1 .02 1 0 .02 .3 .08
IND .25 .14 .02 0 .12 .39 .22 60 .30 0 .75 .3 .15 1 0 .5 .55 .15
JPN .30 .10 .08 .10 .20 .50 .30 65 .45 0 .7 .4 .03 1 0 .1 .4 .15
KOR .25 .10 0 .06 .15 .45 .19 63 .49 .85 .7 .25 .03 1 0 .15 .35 .2
TWN .20 .05 .05 .05 .12 .40 .19 65 .44 .35 .75 .85 .05 0 0 .1 .4 .3
CAN .265 .12 0 .15 .28 .50 .13 65 .47 0 1 1 .45 1 1 .15 .9 .55
BRA .34 .18 .07 .05 .16 .275 .31 63.5 .42 .4 .15 .9 .4 1 0 .35 .7 .4
TUR .25 .20 .01 .15 .24 .40 .37 60 .47 .6 .55 .02 .3 1 0 .65 .2 .3
ISR .23 .18 .18 .10 .24 .50 .13 66 .48 .95 .75 .75 .45 0 0 .65 .3 .25
IRN .25 .10 .05 0 .12 .30 .30 60 .40 .8 .1 0 .1 1 0 1 .15 .2
SAU .10 .15 .15 0 0 0 .20 65 .35 0 .1 0 .15 0 0 .9 .1 .5
ARE .09 .05 .05 0 0 0 .05 60 .15 .35 .2 0 .1 1 0 .55 .55 .85
QAT .08 0 0 0 0 0 .05 60 .10 .4 .15 0 .1 0 0 .75 .1 .75
KWT .05 0 0 0 0 0 .10 55 .15 .45 .15 0 .1 0 0 .7 .1 .45
BHR .05 .10 .02 0 0 0 .15 60 .30 0 .3 .02 .1 0 0 .6 .1 .6
OMN .12 .05 0 0 0 .05 .15 65 .35 0 .1 0 .15 0 0 .7 .1 .5"""
COLS = "corporate_tax vat vat_food income_tax_low income_tax_mid income_tax_high social_contributions retirement_age minimum_wage conscription abortion_access same_sex_rights gun_rights nuclear_power cannabis_legal religion_state decentralization immigration".split()
X = """
POL child_benefit .1,bank_levy .0045,judicial_independence .5,state_media .45,sentencing .55
DEU carbon_tax .5,union_rights .7,labor_protection .65,cb_independence .95
FRA union_rights .65,labor_protection .75,working_week 35,wealth_tax .002,property_tax .012,executive_power .65,carbon_tax .4
GBR tuition_fees .9,property_tax .013,cb_independence .9,surveillance .4,private_healthcare .12,carbon_tax .4
USA tuition_fees .85,private_healthcare .65,labor_protection .15,union_rights .3,unemployment_benefit .2,child_benefit .02,gender_equality .35,capital_gains_tax .2,property_tax .011,party_funding_limits .1,sentencing .8,working_week 40,tariff_general .16,crypto_policy .85,surveillance .4,executive_power .65
CHN capital_controls .8,internet_control .95,surveillance .95,party_restrictions 1,election_fairness .02,state_media .95,propaganda .9,foreign_ownership .4,union_rights .1,sentencing .8,drug_policy .95,crypto_policy .02,engineering_focus .7,judicial_independence .1,cb_independence .2,working_week 46,subsidy_hightech .012,subsidy_industry .012,wealth_tax 0,property_tax .001,export_controls .5
PRK capital_controls 1,export_conversion 1,fx_intervention 1,foreign_ownership .02,export_controls .9,tariff_general .15,internet_control 1,surveillance 1,party_restrictions 1,election_fairness 0,press_freedom 0,assembly_rights 0,state_media 1,propaganda 1,union_rights 0,judicial_independence 0,cb_independence 0,executive_power 1,police_powers 1,sentencing 1,border_control 1,drug_policy .6,crypto_policy 0,private_healthcare 0,tuition_fees 0,education_compulsory 17,engineering_focus .6,business_regulation .95,open_tenders 0,merit_service .1,media_transparency 0,lobbying_transparency 0,digital_currency 0,deposit_guarantee 0,wealth_tax 0,property_tax 0,capital_gains_tax 0,income_tax_low 0,working_week 48,integration_programs 0,spend_police .015,spend_intelligence .0035
RUS election_fairness .1,party_restrictions .85,press_freedom .05,propaganda .9,state_media .95,internet_control .8,surveillance .8,capital_controls .4,resource_royalty .4,judicial_independence .1,executive_power .95,foreign_ownership .25,assembly_rights .05,crypto_policy .4
UKR executive_power .7,state_media .5,capital_controls .4,deposit_guarantee .9,anticorruption .5,propaganda .35,border_control .7
TUR election_fairness .5,press_freedom .15,judicial_independence .25,state_media .75,cb_independence .35,executive_power .85,propaganda .55,inflation_target .05,union_rights .25
IND tariff_general .11,press_freedom .4,working_week 48,capital_controls .35,labor_protection .4,alcohol_control .35,subsidy_farming .012,gender_equality .45
JPN gender_equality .4,sentencing .6,working_week 40,inflation_target .02,private_healthcare .15,drug_policy .85
TWN working_week 40,sentencing .65,drug_policy .85,tuition_fees .3,engineering_focus .5,cyber_defense .7,gender_equality .7,press_freedom .85,foreign_ownership .7,private_healthcare .1
KOR working_week 40,surveillance .35,drug_policy .85,tuition_fees .55,engineering_focus .5
CAN carbon_tax .3,tuition_fees .5,private_healthcare .3,integration_programs .7
BRA tariff_general .1,labor_protection .6,wealth_tax 0,inflation_target .03,sentencing .5,property_tax .006
ISR spend_intelligence .004,surveillance .5,police_powers .5,private_healthcare .35,minority_rights .4
IRN election_fairness .15,party_restrictions .85,press_freedom .05,internet_control .85,gender_equality .02,alcohol_control 1,drug_policy .95,sentencing .95,capital_controls .85,foreign_ownership .15,subsidy_energy .1,cb_independence .1,inflation_target .15,surveillance .8
SAU election_fairness 0,party_restrictions 1,press_freedom .05,alcohol_control .95,drug_policy .95,subsidy_energy .045,gender_equality .25,resource_royalty .8,union_rights 0,sentencing .9,judicial_independence .25,executive_power .95,foreign_ownership .55
ARE election_fairness 0,party_restrictions 1,press_freedom .1,alcohol_control .35,drug_policy .85,subsidy_energy .01,resource_royalty .7,union_rights 0,crypto_policy .95,foreign_ownership .9,working_week 44,executive_power .95,surveillance .8
QAT election_fairness 0,party_restrictions 1,alcohol_control .75,drug_policy .9,subsidy_energy .03,resource_royalty .8,union_rights .05,executive_power .95,foreign_ownership .7
KWT election_fairness .2,party_restrictions .9,alcohol_control 1,drug_policy .9,subsidy_energy .06,resource_royalty .85,public_wages 1.5,crypto_policy .02,executive_power .9
BHR election_fairness .2,party_restrictions .85,alcohol_control .4,subsidy_energy .04,resource_royalty .7,executive_power .9,crypto_policy .8
OMN election_fairness .25,party_restrictions .95,alcohol_control .6,subsidy_energy .03,resource_royalty .7,executive_power .9
BLR election_fairness .02,party_restrictions .95,press_freedom .03,propaganda .85,state_media .98,judicial_independence .05,executive_power 1,union_rights .1,subsidy_industry .025,foreign_ownership .2,cb_independence .15,crypto_policy .8,assembly_rights .02
HUN state_media .5,election_fairness .65,judicial_independence .5,child_benefit .1,bank_levy .004,windfall_tax .1,press_freedom .55
SRB election_fairness .6,press_freedom .5,state_media .45,judicial_independence .4,subsidy_industry .009
SVK press_freedom .65,state_media .45,bank_levy .004,judicial_independence .55
ITA capital_gains_tax .26,union_rights .65,labor_protection .65,wealth_tax .001
ESP wealth_tax .004,labor_protection .65,union_rights .65,minimum_wage .52
CHE wealth_tax .004,tariff_general .02,surveillance .2,assembly_rights .95,private_healthcare .6
NOR wealth_tax .011,resource_royalty .78,carbon_tax .9,union_rights .8,alcohol_control .7,tuition_fees .05
SWE carbon_tax 1.2,union_rights .8,alcohol_control .65,gender_equality .9,tuition_fees .02,child_benefit .08
DNK carbon_tax .8,union_rights .8,gender_equality .8,unemployment_benefit .6,tuition_fees .02,labor_protection .3
FIN alcohol_control .6,carbon_tax .75,union_rights .7,gender_equality .85,tuition_fees .05
ISL gender_equality .9,alcohol_control .6,union_rights .85
NLD drug_policy .3,cannabis_legal 1,labor_protection .55,working_week 36
PRT drug_policy .25,labor_protection .65
CZE alcohol_control .15,drug_policy .4,gun_rights .65
IRL foreign_ownership .97,tuition_fees .35
LUX foreign_ownership .97,capital_gains_tax .1
BEL labor_protection .65,union_rights .8,unemployment_benefit .5
AUT union_rights .8,unemployment_benefit .5
EST crypto_policy .75,cyber_defense .8,capital_gains_tax .22
GRC private_healthcare .4,working_week 41,shadow 0
MLT drug_policy .45,foreign_ownership .9
KOS minority_rights .5
BIH decentralization .9
CYP foreign_ownership .85"""
FOURTH_CLERGY = set("POL ITA GRC CYP MLT IRN SAU TUR ISR ARE QAT KWT BHR OMN GEO ROU SRB HRV UKR RUS IRL ESP PRT USA BRA IND SVK LTU".split())
PIL = """
RUS .7 .82 .66 .72;.7 .95 .55 .5
CHN .74 .78 .6 .72;.75 .85 .45 .95
PRK .8 .85 .6 .8;.75 .9 .1 .95
IRN .72 .74 .5 .66;.95 .85 .4 .9
SAU .78 .82 .62 .55;.6 .8 .6 .6
ARE .82 .86 .85 .65;.55 .8 .7 .3
QAT .82 .82 .85 .65;.45 .7 .7 .35
KWT .74 .74 .62 .52;.4 .6 .75 .45
BHR .8 .84 .7 .45;.55 .85 .6 .55
OMN .78 .78 .7 .62;.55 .7 .55 .4
BLR .72 .86 .55 .68;.6 .95 .3 .6
TUR .66 .72 .58 .74;.5 .7 .65 .55
ISR .62 .5 .6 .4;.6 .6 .6 .6
USA .68 .6 .62 .62;.45 .5 .85 .45
UKR .72 .66 .5 .62;.8 .7 .6 .3
SRB .56 .42 .5 .5;.4 .65 .55 .45
HUN .64 .55 .5 .5;.2 .4 .65 .35
POL .66 .6 .6 .42;.3 .35 .5 .55
IND .74 .72 .74 .68;.45 .5 .75 .5
BRA .52 .6 .5 .5;.5 .4 .75 .45
KOR .56 .56 .58 .6;.4 .5 .85 .4
TWN .62 .55 .66 .62;.35 .3 .85 .3
FRA .62 .6 .6 .55;.35 .4 .7 .5
GRC .66 .62 .66 .6;.35 .4 .6 .45"""

FACTBOOK, STUDY = "CIA World Factbook", "Library of Congress, North Korea: A Country Study (2009)"
MARKS = {"PRK": {
    "read": {
        "chamber.seats": f"{FACTBOOK}, legislative branch: 687 seats",
        "chamber.constitutional": f"{FACTBOOK}, constitution: more than two thirds of the assembly",
        "term_months": f"{FACTBOOK}, legislative branch: term of 5 years",
        "parties.4.seats": f"{FACTBOOK}, edition of January 2022: Social Democratic Party 50, Chondoist Chongu 22, Chongryon 5, religious associations 3",
        "parties.0.vote": f"{FACTBOOK}: the ruling party approves a list of candidates who are elected without opposition", "parties.1.vote": "as above", "parties.2.vote": "as above", "parties.3.vote": "as above", "parties.4.vote": "as above",
        "parties.0.polls": "as the vote", "parties.1.polls": "as the vote", "parties.2.polls": "as the vote", "parties.3.polls": "as the vote", "parties.4.polls": "as the vote",
        "policies.income_tax_low": f"{STUDY}, p. 152: taxes on persons abolished in 1974", "policies.income_tax_mid": "as above", "policies.income_tax_high": "as above", "policies.property_tax": "as above", "policies.wealth_tax": "as above", "policies.capital_gains_tax": "as above",
        "policies.conscription": f"{FACTBOOK}, military service: compulsory for men and women; {STUDY}, p. 264: universal since before 1993",
        "policies.retirement_age": f"{STUDY}, ch. 2: women work until retirement at 60",
        "policies.election_fairness": f"{FACTBOOK}: elected without opposition", "policies.party_restrictions": f"{FACTBOOK}: minor parties under the control of the ruling one",
        "policies.press_freedom": f"{FACTBOOK}, broadcast media: no independent media", "policies.state_media": "as above", "policies.internet_control": f"{FACTBOOK}: receivers fixed to state stations, foreign broadcasts forbidden and jammed",
        "policies.cb_independence": f"{STUDY}, p. 153: the central bank carries out the state plan"},
    "second_hand": {"ruler.born": "year given for the leader in reports on the state; the person here is invented", "ruler.kin": "year given for the sister who holds office; the person here is invented"},
    "fitted": {
        "policies.spend_police": f"{STUDY}, p. 276: about 130,000 employees of the ministry against 1,106,000 soldiers, at half the cost of a soldier in this state's own budget; by hand, no run",
        "policies.spend_intelligence": f"{STUDY}, p. 277: more than 30,000 agents, by the same reckoning"},
    "estimate": {"chamber.threshold": "", "parties": "views, and how the 607 seats of the ruling party fall to its centre, the army, the security organs and the cabinet", "ruler.clarity": "", "pillars": "", "pillar_power": f"the order follows {STUDY}, ch. 4: party and army above all, no business of its own", "policies": ""}}}

def pol():
    out = {}
    for l in T.strip().splitlines():
        a = l.split(); out[a[0]] = dict(zip(COLS, map(float, a[1:])))
        assert len(a) == 19, l
    for l in X.strip().splitlines():
        k, v = l.split(" ", 1); out[k].update({a.split()[0]: float(a.split()[1]) for a in v.split(",") if a.split()[0] != "shadow"})
    return out

def house(kin, person):
    rows = [x.rsplit(" ", 2) for x in kin.split(",")]
    return {"house": True, "kin": [{"name": person(n, sex == "f"), "born": int(born), "female": sex == "f"} for n, born, sex in rows]}

def main():
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../data")
    known = {p["id"]: p for p in json.load(open(root + "/policies.json"))}
    policies = pol(); pil = {}
    for l in PIL.strip().splitlines():
        k, v = l.split(" ", 1); a, b = v.split(";"); pil[k] = (list(map(float, a.split())), list(map(float, b.split())))
    for iso, txt in D.items():
        L = [x.split("|") for x in txt.strip().splitlines()]
        pool = [iter(NAMES[iso][0]), iter(NAMES[iso][1])]; seen = {}
        def person(old, female):
            if old not in seen: seen[old] = next(pool[female])
            return seen[old]
        h = L[0]; pl, en = h[1].split("/"); seats = int(h[2])
        o = {"iso3": iso, "regime": h[0], "chamber": {"name_pl": pl, "name_en": en, "seats": seats, "voting": {"P": "Proportional", "M": "Majoritarian", "X": "Mixed"}[h[3]], "threshold": float(h[4]), "constitutional": float(h[7])},
             "term_months": int(h[6]), "next_election": h[5] or None, "parties": []}
        for r in L[1:]:
            if r[0] == "PRES": o["president"] = {"name": person(r[1], iso == "SRB" or iso == "MDA"), "female": iso in ("SRB", "MDA"), "party": r[2], "next": r[3], "term_months": int(r[4]), "powers": float(r[5]), "veto_override": float(r[6])}; continue
            if r[0] == "RULER": o["ruler"] = {"name": person(r[1], False), "born": int(r[2]), "heir": {"name": person(r[3], False), "born": int(r[4])} if r[3] else None, "clarity": float(r[5])} | (house(r[6], person) if len(r) > 6 else {}); continue
            assert len(r) == 11, (iso, r)
            f = set(r[9].split(",")) - {""}
            assert f <= set("LGSXRF"), (iso, f)
            v = [int(x) / 100 for x in r[5].split()]; assert len(v) == 4 and all(-1 <= x <= 1 for x in v), (iso, r)
            pl, en = PARTIES.get(f"{iso}.{r[0]}", (r[1], r[2]))
            o["parties"].append({"short": r[0], "name_pl": pl, "name_en": en, "color": r[3], "leader": person(r[4], "F" in f), "female": "F" in f, "views": v, "seats": int(r[6]), "vote": round(float(r[7]) / 100, 4), "polls": round(float(r[8]) / 100, 4),
                "lead": "L" in f, "gov": bool(f & {"L", "G"}), "support": "S" in f, "outcast": "X" in f, "regional": "R" in f, "strongholds": {f"{iso}-{k.strip()}": float(x) for k, x in (y.split(":") for y in r[10].split(",") if y.strip())}})
        s = sum(p["seats"] for p in o["parties"]); assert s == seats, (iso, s, seats)
        assert 3 <= len(o["parties"]) <= 9 and sum(p["lead"] for p in o["parties"]) == 1, iso
        vs = sum(p["vote"] for p in o["parties"]); assert .80 <= vs <= 1.011, (iso, vs)
        ps = sum(p["polls"] for p in o["parties"])
        for p in o["parties"]: p["polls"] = round(p["polls"] / ps, 4)
        assert len({p["short"] for p in o["parties"]}) == len(o["parties"]), iso
        if "president" in o: assert o["president"]["party"] in {p["short"] for p in o["parties"]}, iso
        for k, v in policies[iso].items(): assert known[k]["min"] <= v <= known[k]["max"], (iso, k, v)
        o["fourth"] = "clergy" if iso in FOURTH_CLERGY else "apparatus"
        if iso in pil: o["pillars"], o["pillar_power"] = pil[iso]
        o["policies"] = {**policies[iso], "election_threshold": float(h[4])}
        if iso in MARKS: o["sources"] = MARKS[iso]
        json.dump(o, open(f"{root}/politics/{iso}.json", "w"), ensure_ascii=False, indent=1)
    miss = set(policies) ^ set(D); print(len(D), "countries", "missing:", miss, "parties:", sum(len(json.load(open(f"{root}/politics/{k}.json"))["parties"]) for k in D))

S = """
AFG Theocracy 0 0 -10 100 100 90 .7
AGO Presidential 2027-08 60 -10 30 50 10 .5
ARG Presidential 2027-10 48 90 35 15 -20 .41
ARM Parliamentary 2031-06 60 10 -10 0 -45 .42
ATG ConstitutionalMonarchy 2028-01 60 -20 10 0 -10 .47
AUS ConstitutionalMonarchy 2028-05 36 -25 -35 0 -30 .36
AZE Autocracy 2032-02 84 10 40 90 45 .85
BDI Autocracy 2027-05 84 -10 60 80 40 .75
BEN Presidential 2033-04 84 25 20 40 -10 .6
BFA Junta 0 60 -20 50 90 85 .55
BGD Parliamentary 2031-02 60 10 40 25 10 .48
BHS ConstitutionalMonarchy 2031-05 60 0 15 0 -10 .46
BLZ ConstitutionalMonarchy 2030-03 60 -15 15 0 -10 .5
BOL Presidential 2030-08 60 35 20 0 -20 .45
BRB Parliamentary 2031-02 60 -20 -10 0 -10 .6
BRN AbsoluteMonarchy 0 0 0 80 85 10 .8
BTN ConstitutionalMonarchy 2029-01 60 0 20 0 10 .5
BWA Parliamentary 2029-10 60 -15 10 -5 -10 .48
CAF Autocracy 2032-12 84 0 40 70 20 .65
CHL Presidential 2029-11 48 60 55 45 20 .4
CIV Presidential 2030-10 60 45 15 45 -35 .6
CMR Autocracy 2032-10 84 0 40 80 15 .55
COD Presidential 2028-12 60 0 30 45 0 .5
COG Autocracy 2031-03 60 0 30 80 10 .7
COL Presidential 2030-05 48 40 40 40 10 .4
COM Autocracy 2029-01 60 0 60 70 10 .6
CPV Parliamentary 2031-05 60 -20 -10 -20 -30 .47
CRI Presidential 2030-02 48 35 45 30 5 .46
CUB OneParty 2028-04 60 -90 0 90 60 .7
DJI Autocracy 2031-04 60 10 50 80 0 .75
DMA Parliamentary 2027-12 60 -30 10 10 0 .5
DOM Presidential 2028-05 48 20 30 10 -20 .45
DZA Autocracy 2029-09 60 -40 55 80 60 .65
ECU Presidential 2029-02 48 45 30 45 -10 .45
EGY Autocracy 2030-12 72 15 50 95 25 .7
ERI Autocracy 0 0 -60 30 100 90 .7
ETH Parliamentary 2031-06 60 5 25 55 20 .6
FJI Parliamentary 2030-12 48 0 30 10 0 .42
FSM Presidential 2027-03 48 0 20 0 0 .5
GAB Presidential 2032-04 84 0 30 55 10 .65
GEO Parliamentary 2028-10 48 10 60 60 35 .5
GHA Presidential 2028-12 48 -20 40 0 -10 .5
GIN Autocracy 2032-12 84 0 30 75 25 .65
GMB Presidential 2031-12 60 0 50 15 0 .5
GNB Junta 2027-12 60 0 20 70 15 .45
GNQ Autocracy 2030-11 84 10 30 95 20 .85
GRD ConstitutionalMonarchy 2027-06 60 -30 0 0 0 .5
GTM Presidential 2027-06 48 -15 10 0 -25 .28
GUY Presidential 2030-09 60 0 20 10 -20 .55
HND Presidential 2029-11 48 45 45 30 -10 .41
HTI Autocracy 2027-08 60 0 20 40 0 .25
IDN Presidential 2029-02 60 -5 45 45 30 .55
IRQ Parliamentary 2029-11 48 -10 70 40 15 .4
JAM ConstitutionalMonarchy 2030-09 60 30 25 20 -20 .5
JOR AbsoluteMonarchy 2028-09 48 25 45 65 -20 .6
KAZ Autocracy 2029-11 84 25 25 80 0 .7
KEN Presidential 2027-08 60 15 40 30 -20 .38
KGZ Autocracy 2027-01 72 0 45 70 30 .6
KHM OneParty 2028-07 60 10 35 85 25 .75
KIR Parliamentary 2028-08 48 -20 30 20 10 .5
KNA ConstitutionalMonarchy 2027-08 60 -30 0 0 0 .5
LAO OneParty 2031-02 60 -30 30 90 30 .75
LBN Parliamentary 2028-05 48 10 20 0 -20 .3
LBR Presidential 2029-10 72 0 30 0 -20 .42
LBY Junta 2027-12 48 0 60 60 20 .35
LCA ConstitutionalMonarchy 2030-12 60 -30 0 0 -10 .55
LIE ConstitutionalMonarchy 2029-02 48 40 30 0 -20 .38
LKA Presidential 2029-09 60 -50 0 10 5 .55
LSO ConstitutionalMonarchy 2027-10 60 10 30 15 0 .45
MAR AbsoluteMonarchy 2031-09 60 25 45 60 -15 .55
MCO ConstitutionalMonarchy 2028-02 60 55 35 25 -20 .8
MDG Junta 2027-10 60 -10 30 50 20 .4
MDV Presidential 2028-09 60 -15 80 40 20 .5
MEX Presidential 2030-06 72 -50 -20 25 15 .55
MHL Parliamentary 2027-11 48 0 20 0 0 .5
MLI Junta 0 60 -20 55 90 85 .5
MMR Junta 2030-12 60 0 50 100 60 .25
MNG SemiPresidential 2028-06 48 10 10 5 -10 .42
MOZ Presidential 2029-10 60 -15 10 60 0 .5
MRT Presidential 2029-06 60 5 80 50 5 .55
MUS Parliamentary 2029-11 60 -20 10 0 -10 .5
MWI Presidential 2030-09 60 0 35 10 -5 .5
MYS ConstitutionalMonarchy 2028-02 60 0 35 20 0 .42
NAM Presidential 2029-11 60 -30 15 5 10 .52
NER Junta 2030-03 60 -20 55 90 85 .5
NGA Presidential 2027-01 48 25 40 25 0 .4
NIC Autocracy 2027-11 72 -60 30 100 60 .7
NPL Parliamentary 2031-03 60 5 -20 -5 0 .45
NRU Parliamentary 2028-08 36 0 20 0 0 .6
NZL ConstitutionalMonarchy 2029-11 36 45 15 15 -25 .35
PAK Parliamentary 2029-02 60 15 65 60 25 .32
PAN Presidential 2029-05 60 55 25 25 -25 .35
PER Presidential 2031-04 60 40 45 40 5 .3
PHL Presidential 2028-05 72 20 35 25 -10 .35
PLW Presidential 2028-11 48 20 20 0 -40 .55
PNG ConstitutionalMonarchy 2027-06 60 10 50 10 0 .35
PRY Presidential 2028-04 60 40 70 35 0 .48
PSE Autocracy 2027-11 48 -10 35 60 20 .3
RWA Autocracy 2031-07 60 35 10 85 0 .85
SDN Junta 0 60 -10 70 95 55 .35
SEN Presidential 2029-02 60 -40 45 10 30 .5
SGP Parliamentary 2030-11 60 45 25 60 -45 .62
SLB ConstitutionalMonarchy 2028-04 48 0 40 10 10 .4
SLE Presidential 2028-06 60 -10 20 25 0 .5
SLV Autocracy 2027-02 60 40 50 85 30 .82
SMR Parliamentary 2029-06 60 20 5 0 -30 .4
SOM Parliamentary 2027-05 48 10 80 30 0 .35
SSD Autocracy 2028-12 60 0 40 80 15 .4
STP Parliamentary 2030-09 48 0 15 0 -10 .42
SUR Presidential 2030-05 60 -25 10 0 0 .4
SWZ AbsoluteMonarchy 2028-09 60 10 65 85 10 .55
SYC Presidential 2030-09 60 -25 0 0 -10 .5
SYR Autocracy 2030-10 60 15 85 75 15 .55
TCD Autocracy 2031-05 84 0 60 85 25 .6
TGO Autocracy 2031-02 72 15 30 80 0 .6
THA ConstitutionalMonarchy 2030-02 48 30 40 45 10 .38
TJK Autocracy 2027-11 84 0 35 95 25 .8
TKM Autocracy 2029-03 84 -20 40 100 50 .85
TLS Parliamentary 2028-05 60 -20 45 0 -20 .42
TON ConstitutionalMonarchy 2029-11 48 10 70 30 10 .5
TTO Parliamentary 2030-04 60 0 25 25 0 .5
TUN Autocracy 2029-10 60 -40 65 85 65 .55
TUV ConstitutionalMonarchy 2028-01 48 0 40 0 0 .5
TZA Autocracy 2030-10 60 -10 45 75 25 .7
UGA Autocracy 2031-01 60 10 70 80 15 .6
URY Presidential 2029-10 60 -40 -50 -20 -20 .44
UZB Autocracy 2030-07 84 30 25 80 -5 .75
VAT Theocracy 0 0 -20 95 60 -20 .9
VCT ConstitutionalMonarchy 2030-11 60 0 10 0 0 .55
VEN Autocracy 2028-12 72 -20 10 75 20 .35
VNM OneParty 2031-01 60 10 30 85 5 .8
VUT Parliamentary 2029-01 48 0 45 0 10 .3
WSM Parliamentary 2030-08 60 0 80 25 0 .55
YEM Autocracy 0 60 -10 85 75 40 .3
ZAF Parliamentary 2029-05 60 -25 -15 0 0 .4
ZMB Presidential 2031-08 60 25 45 15 -15 .55
ZWE Autocracy 2030-08 60 -10 50 85 40 .5"""
def simple(root):
    out = {}
    for l in S.strip().splitlines():
        a = l.split(); out[a[0]] = {"regime": a[1], "next_election": None if a[2] == "0" else a[2], "term_months": int(a[3]), "views": [int(x) / 100 for x in a[4:8]], "power": float(a[8])}
    json.dump(out, open(root + "/politics/defaults.json", "w"), ensure_ascii=False, indent=0)
    W = {c["iso3"] for c in json.load(open(root + "/world/countries.json")) if c["tier"] == "Simple"}
    print("Simple:", len(out), "missing:", sorted(W - set(out)), "excess:", sorted(set(out) - W))

main()
simple(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../data"))

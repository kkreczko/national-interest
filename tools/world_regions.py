ALIAS = dict(x.split(":") for x in """oil:oil_extraction gas:gas_extraction coal:coal_mining uran:uranium_mining iron:iron_mining nonf:nonferrous_mining baux:bauxite_mining
crit:critical_minerals gold:gold_mining salt:salts_quarrying grain:grain_farming rice:rice_farming hort:horticulture cash:cash_crops live:livestock_farming fore:forestry
fish:fishing pcoal:power_coal pgas:power_gas pnuc:power_nuclear pren:power_renewable refi:oil_refining nfuel:nuclear_fuel_ind steel:steelmaking alu:aluminium_smelting
metal:metal_refining bmat:battery_materials_ind cem:cement_works glass:glassworks saw:sawmills paper:paper_mills petro:petrochemicals fert:fertilizer_plants
text:textile_mills advm:advanced_materials food:food_processing meat:meat_dairy_ind bev:beverage_ind tob:tobacco_ind clo:clothing_ind furn:furniture_ind
appl:appliance_ind elec:electronics_ind chip:chip_ind hchem:household_chem_ind pharma:pharma_ind med:medical_ind mach:machinery_ind eleq:electrical_ind bat:battery_ind
car:car_ind parts:parts_ind tre:transport_equipment aero:aerospace renew:renewables_ind arms:arms_ind adva:advanced_arms constr:construction_ind retail:retail_ind
freight:freight_ind pass:passenger_ind tele:telecom_ind soft:software_ind fin:finance_ind re:real_estate biz:business_ind media:media_ind hosp:hospitality_ind
edu:education_ind health:healthcare_ind pub:public_ind water:water_ind res:research_ind dcrop:drug_crops dlab:drug_labs smug:smuggling cfeit:counterfeiting""".split())
GALIAS = dict(x.split(":") for x in """oil:crude_oil gas:natural_gas coal:coal uran:uranium iron:iron_ore cu:copper_ore baux:bauxite ni:nickel_zinc_ore li:lithium co:cobalt ree:rare_earths
gold:precious_metals ti:titanium salt:mineral_salts agg:aggregates""".split())
R = {}
R["ALB"] = """
NO|Albania Północna|Northern Albania|02,07,08,09,10|Durrës:175|N:AL01|nonf 2,clo 1.5,freight 1.5,dcrop 1.5|cu .7,ni .7
TR|Tirana i środek|Tirana and Centre|03,11|Tirana:600|N:AL02|biz 1.3,fin 1.4,soft 1.5,steel 2|ni .3
SO|Albania Południowa|Southern Albania|01,04,05,06,12|Wlora/Vlorë:105|N:AL03|oil 3,hort 1.6,hosp 1.5,cem 1.3|oil 1,gas 1,cu .3
"""
R["AND"] = """
AN|Andora|Andorra|02,03,04,05,06,07,08|Andora/Andorra:24|90,100||
"""
R["AUT"] = """
W|Wiedeń|Vienna|9|Wiedeń/Vienna:2030|N:AT13|fin 1.7,biz 1.5,soft 1.7,pharma 1.8,media 1.8,pub 1.4|
NO|Dolna Austria i Burgenland|Lower Austria and Burgenland|3,1|St. Pölten/Saint Polten:57@48.204,15.627|N:AT12,AT11|grain 2.4,refi 4,petro 2,oil 3.5,gas 2.5,pren 1.5,bev 1.5|oil .9,gas .7
OO|Górna Austria|Upper Austria|4|Linz:213|N:AT31|steel 3.2,mach 1.8,parts 2,tre 1.4,petro 1.6,fert 3|oil .1,gas .3
ST|Styria|Styria|6|Graz:305|N:AT22|car 3,steel 2,iron 5,paper 2,chip 1.8,mach 1.3,fore 2|iron 1,salt .5
KT|Karyntia|Carinthia|2|Klagenfurt:105|N:AT21|chip 4.5,saw 2,fore 2,hosp 1.3|
SB|Salzburg|Salzburg|5|Salzburg:158|N:AT32|hosp 1.8,retail 1.4,bev 1.8|salt .5
TV|Tyrol i Vorarlberg|Tyrol and Vorarlberg|7,8|Innsbruck:133|N:AT33,AT34|hosp 2.4,pharma 1.8,pren 1.8,text 2.5,saw 1.5|ti .1
"""
R["BLR"] = """
MI|Mińsk i obwód|Minsk Region|MI,HM|Mińsk/Minsk:2000|3480,135|soft 1.7,fin 1.5,mach 1.4,car 1.6,salt 1.6,appl 1.4|salt .9
BR|Brześć|Brest Region|BR|Brześć/Brest:340|1310,72|live 1.5,meat 1.6,furn 1.5,text 1.5|
HO|Homel|Gomel Region|HO|Homel/Gomel:500@52.43,30.98|1350,88|oil 4.5,refi 2.5,steel 4,saw 1.4,glass 1.6|oil 1,gas 1
HR|Grodno|Grodno Region|HR|Grodno:360@53.68,23.83|990,85|fert 3.5,tob 5,pnuc 6,meat 1.5,cem 1.6|
MA|Mohylew|Mogilev Region|MA|Mohylew/Mogilev:355@53.9,30.33|980,72|cem 2,text 1.8,parts 1.6|
VI|Witebsk|Vitebsk Region|VI|Witebsk/Vitebsk:360@55.19,30.2|1090,75|refi 4,petro 3.5,text 1.8,pgas 1.6|
"""
R["BEL"] = """
BRU|Bruksela|Brussels|BRU|Bruksela/Brussels:1260|N:BE1|pub 2,fin 2,biz 1.5,media 1.7|
VLG|Flandria|Flanders|VAN,VBR,VLI,VOV,VWV|Antwerpia/Antwerp:545|N:BE2|petro 1.4,refi 1.6,car 1.4,freight 1.3,food 1.3,text 1.4,steel 1.1,chip 1.2|agg .5
WAL|Walonia|Wallonia|WBR,WHT,WLG,WLX,WNA|Charleroi:204|N:BE3|pharma 1.7,arms 2,aero 1.6,glass 1.7,cem 2,iron 1,steel 1.1|agg .5
"""
R["BIH"] = """
FBH|Federacja Bośni i Hercegowiny|Federation of Bosnia and Herzegovina|r:Federacija Bosna i Hercegovina|Sarajewo/Sarajevo:420|2080,104|steel 1.5,alu 1.6,coal 1.2,arms 1.4,parts 1.2|coal .62,iron .4,baux .3
SRP|Republika Serbska i Brczko|Republika Srpska and Brčko|r:Repuplika Srpska,BRC|Banja Luka:185|1070,93|refi 1.6,saw 1.3,grain 1.3,baux 1.6,iron 1.4|coal .38,iron .6,baux .7,ni 1
"""
R["BGR"] = """
NW|Bułgaria Północno-Zachodnia|North-Western Bulgaria|05,06,11,12,15|Plewen/Pleven:90|N:BG31|pnuc 8,grain 2.2,oil 1.5,refi .1|oil .9,gas .7
NC|Bułgaria Północno-Środkowa|North-Central Bulgaria|04,07,17,18,19|Ruse:120|N:BG32|mach 1.8,grain 1.8,arms 1.6,furn 1.4|
NE|Bułgaria Północno-Wschodnia|North-Eastern Bulgaria|03,08,25,27|Warna/Varna:310|N:BG33|fert 2.5,hosp 1.8,freight 1.5,tre 2,grain 2,glass 2|gas .3,oil .1,salt .8
SE|Bułgaria Południowo-Wschodnia|South-Eastern Bulgaria|02,20,24,28|Burgas:190|N:BG34|refi 6,coal 3.5,pcoal 3.5,arms 2.5,hosp 1.6|coal .9,cu .1
SW|Sofia i południowy zachód|Sofia and South-West|01,10,14,22,23|Sofia:1290|N:BG41|soft 1.9,fin 1.7,biz 1.5,metal 1.5,nonf 1.5,pharma 1.3|coal .1,cu .55,gold .5
SC|Bułgaria Południowo-Środkowa|South-Central Bulgaria|09,13,16,21,26|Płowdiw/Plovdiv:330|N:BG42|metal 2,nonf 2,hort 2,food 1.6,tob 2.5,parts 1.7,elec 1.4|cu .35,ni 1,gold .5
"""
R["HRV"] = """
ZG|Zagrzeb|Zagreb|21|Zagrzeb/Zagreb:770|N:HR05|fin 1.6,soft 1.7,pharma 1.7,biz 1.5,eleq 1.5|
SJ|Chorwacja Północna|Northern Croatia|01,02,05,06,20|Varaždin:43@46.305,16.338|N:HR06|food 1.7,text 1.7,mach 1.5,pharma 1.5,parts 1.5|oil .5,gas .4
PA|Slawonia i Panonia|Pannonian Croatia|03,04,07,10,12,14,16|Osijek:96|N:HR02|grain 3,live 2,saw 2,refi 1.5,arms 1.5,fert 3|oil .5,gas .4
JA|Chorwacja Adriatycka|Adriatic Croatia|08,09,13,15,17,18,19|Split:160|N:HR03|hosp 1.8,tre 2.5,fish 3,refi 1.4,cem 1.6,freight 1.3|gas .2
"""
R["CYP"] = """
S|Cypr (obszar rządowy)|Cyprus (government-controlled area)|01,02,03,04,05,ESB.*,WSB.*,CNM.*|Nikozja/Nicosia:260|970,118||cu 1
N|Cypr Północny|Northern Cyprus|CYN.*|Kyrenia:45@35.336,33.319|390,27|hosp 1.4,edu 1.8,hort 1.5,smug 2|
"""
R["CZE"] = """
PR|Praga|Prague|PR|Praga/Prague:1400|N:CZ01|soft 1.8,fin 2,biz 1.7,media 2,pub 1.4|
ST|Kraj środkowoczeski|Central Bohemia|ST|Kladno:69@50.147,14.103|N:CZ02|car 3.8,parts 1.7,refi 1.8,petro 1.4,uran 1|coal .02
JZ|Czechy Południowo-Zachodnie|South-West Bohemia|JC,PL|Pilzno/Plzeň:185|N:CZ03|pnuc 3.5,tre 2.5,bev 2.2,mach 1.4,fore 1.8,eleq 1.4|coal .02
SZ|Czechy Północno-Zachodnie|North-West Bohemia|KA,US|Uście nad Łabą/Ústí nad Labem:92|N:CZ04|coal 5,pcoal 4,petro 3,refi 3,glass 2.2,fert 3|coal .9
SV|Czechy Północno-Wschodnie|North-East Bohemia|LI,KR,PA|Hradec Králové:93|N:CZ05|car 1.4,elec 2,text 2.2,glass 2,parts 1.6,arms 1.5|
JV|Kraj południowomorawski i Wysoczyna|South Moravia and Vysočina|VY,JM|Brno:400|N:CZ06|pnuc 2.2,mach 1.4,elec 1.4,med 1.6,soft 1.2,oil 4,arms 1.2|oil 1,gas .8
SM|Morawy Środkowe|Central Moravia|OL,ZL|Ołomuniec/Olomouc:102|N:CZ07|mach 1.7,med 1.5,arms 2.2,parts 1.5|
MO|Kraj morawsko-śląski|Moravia-Silesia|MO|Ostrawa/Ostrava:284|N:CZ08|steel 6,car 2,parts 1.8,coal 1.2,tre 1.6,pharma 1.6|coal .06,gas .2
"""
R["DNK"] = """
84|Kopenhaga i region stołeczny|Capital Region of Denmark|84|Kopenhaga/Copenhagen:1390@55.676,12.568|N:DK01|pharma 2,fin 1.5,soft 1.6,biz 1.3,media 1.7,res 1.6|
85|Zelandia|Zealand|85|Roskilde:53@55.642,12.080|N:DK02|pharma 1.8,refi 2.5,grain 1.5,cem .5|
83|Dania Południowa|Southern Denmark|83|Odense:185|N:DK03|mach 1.7,refi 2,food 1.6,live 1.5,oil 2,gas 2,freight 1.3|oil 1,gas 1
82|Jutlandia Środkowa|Central Jutland|82|Aarhus:300|N:DK04|renew 3,meat 1.8,live 1.6,furn 1.8,mach 1.3,text 1.6|
81|Jutlandia Północna|North Jutland|81|Aalborg:122|N:DK05|cem 6,renew 2.5,fish 3,meat 1.6,tre 1.6|salt 1
GL|Grenlandia i Wyspy Owcze|Greenland and Faroe Islands|GRL.*,FRO.*|Nuuk:20|112,82|fish 8,pub 1.8,crit 1|gold 1
"""
R["EST"] = """
HA|Tallinn i Harju|Tallinn and Harju|37|Tallinn:457|N:EE001|soft 1.3,fin 1.4,freight 1.2,elec 1.4|
VI|Estonia Północno-Wschodnia|North-East Estonia|44,51,59,70|Narwa/Narva:53|N:EE009,EE00A|coal 6,pcoal 7,petro 2,cem 2.5|coal 1
TA|Estonia Południowa|Southern Estonia|49,65,78,82,84,86|Tartu:97|N:EE008|saw 2,fore 2,edu 1.5,live 1.6,furn 1.5|
LA|Estonia Zachodnia|Western Estonia|39,57,67,74|Parnawa/Pärnu:41|N:EE004|saw 1.8,fish 3,hosp 1.6,eleq 1.4|
"""
R["FIN"] = """
18|Uusimaa (Helsinki)|Uusimaa (Helsinki)|18|Helsinki:1360|N:FI1B|soft 1.6,fin 1.6,refi 3,biz 1.3,elec 1.3,petro 2.5|
S|Finlandia Południowa|Southern Finland|02,06,09,16,19,ALD.*|Turku:200|N:FI1C|tre 3,paper 1.7,pharma 2.5,steel 1.3,car 3,furn 1.5,freight 1.3|gold .05
W|Finlandia Zachodnia|Western Finland|03,08,11,12,17|Tampere:255|N:FI19|mach 1.9,eleq 2,paper 1.3,metal 3,food 1.5,pnuc 3.5,live 1.6|cu .05,ni .05
E|Finlandia Wschodnia|Eastern Finland|04,13,15|Kuopio:125|N:FI1DA,FI1DB,FI1DC|fore 3,saw 2.5,paper 1.6,salt 2|salt .9,ni .2,cu .3
N|Finlandia Północna|Northern Finland|05,07,10,14|Oulu:216|N:FI1D5,FI1D7,FI1D8,FI1D9|steel 4,nonf 5,gold 5,bmat 3,elec 1.5,fore 2,hosp 1.3,crit 3|ni .75,cu .65,co .9,gold .95,li 1,iron 1,salt .1
"""
R["FRA"] = """
IDF|Île-de-France|Île-de-France|r:Île-de-France|Paryż/Paris:11200|N:FR1|fin 1.9,biz 1.6,soft 1.8,media 2,car 1,adva 1.3,res 1.4|oil .6
OM|Francja zamorska|Overseas France|GUF.*,REU.*,GLP.*,MTQ.*,MYT.*,NCL.*,PYF.*,WLF.*,SPM.*,BLM.*,MAF.*,r:Guadeloupe,r:Guyane française,r:Martinique,r:Mayotte,r:Réunion|Saint-Denis:155@-20.88,55.45|N:FRY|tour 1.5,fish 2,pub 1.6|ni 1,gold .6
CVL|Centralna-Dolina Loary|Centre-Val de Loire|r:Centre-Val de Loire|Orlean/Orléans:290|N:FRB|pharma 2.5,hchem 3,pnuc 3.5,grain 2.5,arms 2,parts 1.4|
BFC|Burgundia-Franche-Comté|Burgundy-Franche-Comté|r:Bourgogne-Franche-Comté|Dijon:240|N:FRC|car 3.5,parts 2,med 1.7,bev 2.5,steel 2,live 1.5|
NOR|Normandia|Normandy|r:Normandie|Rouen:470|N:FRD|refi 4,petro 3,pnuc 3.2,car 2,meat 2,nfuel 2.5,fish 2,live 1.6|
HDF|Hauts-de-France|Hauts-de-France|r:Hauts-de-France|Lille:1050|N:FRE|steel 4,car 2.8,alu 6,pnuc 1.3,glass 2.5,food 1.7,grain 2,bat 6,tre 2,text 2.5,freight 1.3|
GES|Grand Est|Grand Est|r:Grand Est|Strasburg/Strasbourg:480|N:FRF|bev 2.8,car 1.7,parts 1.8,paper 2,pnuc 2.4,grain 2.4,steel 1.7,mach 1.3|salt 1,oil .25
PDL|Kraj Loary|Pays de la Loire|r:Pays de la Loire|Nantes:680|N:FRG|tre 4,aero 2,refi 2.5,meat 2.2,live 2,furn 2,mach 1.3|gold .1
BRE|Bretania|Brittany|r:Bretagne|Rennes:360|N:FRH|meat 3.5,live 3.2,fish 5,food 1.9,tele 1.4,tre 1.5|
NAQ|Nowa Akwitania|Nouvelle-Aquitaine|r:Nouvelle-Aquitaine|Bordeaux:980|N:FRI|bev 3,aero 2.2,adva 2.5,fore 3,paper 2,saw 2,hosp 1.3,live 1.5|oil .15,gas 1
OCC|Oksytania|Occitanie|r:Occitanie|Tuluza/Toulouse:1080|N:FRJ|aero 7,bev 1.7,soft 1.2,hosp 1.4,hort 1.7,res 1.4,adva 1.3|
ARA|Owernia-Rodan-Alpy|Auvergne-Rhône-Alpes|r:Auvergne-Rhône-Alpes|Lyon:1700|N:FRK|chip 4.5,petro 2.2,mach 1.6,pnuc 2.4,med 1.7,pharma 1.7,eleq 1.5,alu 3,hosp 1.3,parts 1.4,refi 1.5|
PAC|Prowansja-Alpy-Lazurowe Wybrzeże|Provence-Alpes-Côte d'Azur|r:Provence-Alpes-Côte-d'Azur|Marsylia/Marseille:1620|N:FRL|refi 4,petro 2.5,steel 3,hosp 1.7,hort 2.4,chip 2,tre 2,freight 1.4,aero 1.7|baux 1
COR|Korsyka|Corsica|r:Corse|Ajaccio:72|N:FRM|hosp 2.4,constr 1.5,mach .1,car .05|
"""
R["DEU"] = """
BW|Badenia-Wirtembergia|Baden-Württemberg|BW|Stuttgart:635|N:DE1|car 1.9,parts 2.2,mach 1.9,med 2.2,eleq 1.5,soft 1.4,pharma 1.4|salt .1
BY|Bawaria|Bavaria|BY|Monachium/Munich:1510|N:DE2|car 2.2,parts 1.5,chip 1.4,aero 1.9,elec 1.6,mach 1.3,fin 1.1,bev 1.6,adva 2.2,live 1.4,soft 1.3,hosp 1.2,media 1.3|agg .2
BE|Berlin|Berlin|BE|Berlin:3700|N:DE3|soft 2.2,media 2.2,pub 1.6,pharma 1.8,hosp 1.4,res 1.6,biz 1.3|
BB|Brandenburgia|Brandenburg|BB|Poczdam/Potsdam:187|N:DE4|car 2,bat 3,coal 5,pcoal 2.5,refi 4,pren 3,steel 2,grain 2,paper 1.8|coal .2,oil .02
HB|Brema|Bremen|HB|Brema/Bremen:580|N:DE5|steel 5,aero 4.5,car 2.6,freight 2.6,fish 3,food 1.6,tre 1.7|
HH|Hamburg|Hamburg|HH|Hamburg:1860|N:DE6|freight 2.6,aero 5,refi 3,metal 6,alu 5,media 1.9,fin 1.3,tre 1.6,retail 1.4|oil .01
HE|Hesja|Hesse|HE|Frankfurt nad Menem/Frankfurt:775|N:DE7|fin 2.7,pharma 2.6,pass 2.4,petro 1.4,biz 1.3,parts 1.1,med 1.2|salt .4
MV|Meklemburgia-Pomorze Przednie|Mecklenburg-Western Pomerania|MV|Rostock:206|N:DE8|hosp 1.9,tre 5,grain 3,pren 3,fish 5,food 1.5,renew 2.5|oil .01
NI|Dolna Saksonia|Lower Saxony|NI|Hanower/Hanover:520|N:DE9|car 2.8,meat 2,live 2.4,oil 4,gas 9,steel 1.6,pren 2,tre 2,food 1.6,renew 2|gas .95,oil .35,salt .1
NW|Nadrenia Północna-Westfalia|North Rhine-Westphalia|NW|Kolonia/Cologne:1020|N:DEA|steel 2.2,coal 2.3,pcoal 2.2,petro 1.9,alu 2.5,metal 1.6,refi 1.5,mach 1.1,fin 1.1,retail 1.2,hchem 1.6,eleq 1.1|coal .5,salt .05
RP|Nadrenia-Palatynat|Rhineland-Palatinate|RP|Moguncja/Mainz:222|N:DEB|petro 4.5,pharma 2.4,bev 3,fert 4,glass 1.8,hchem 1.6|oil .12
SL|Saara|Saarland|SL|Saarbrücken:183|N:DEC|steel 6,parts 2.8,car 1,mach 1.2|
SN|Saksonia|Saxony|SN|Lipsk/Leipzig:620|N:DED|chip 6,car 1.6,coal 3,pcoal 2.3,elec 2,parts 1.3,tre 1.6,freight 1.3|coal .18
ST|Saksonia-Anhalt|Saxony-Anhalt|ST|Halle:242@51.482,11.97|N:DEE|petro 2.8,refi 4,fert 6,coal 1.8,grain 2.4,food 1.7,pren 2,glass 1.6|coal .12,salt .35
SH|Szlezwik-Holsztyn|Schleswig-Holstein|SH|Kilonia/Kiel:247|N:DEF|pren 3.5,tre 4,adva 2,oil 6,hosp 1.4,live 1.6,refi 1.6,med 1.4|oil .49,gas .05
TH|Turyngia|Thuringia|TH|Erfurt:214|N:DEG|med 2.3,parts 1.8,glass 2.2,chip 1.3,appl 1.5|
"""
R["GRC"] = """
ATT|Attyka|Attica|A1|Ateny/Athens:3150|N:EL3|fin 1.6,refi 2,freight 1.5,biz 1.4,media 1.6,tre 1.7,pharma 1.5|
AMT|Macedonia Wschodnia i Tracja|Eastern Macedonia and Thrace|A|Kawala/Kavala:56|N:EL51|oil 6,tob 2,cash 1.8,glass 1.5,text 1.8|oil 1,agg .2
CMA|Macedonia Środkowa|Central Macedonia|B,69|Saloniki/Thessaloniki:810|N:EL52|refi 1.5,hort 2,food 1.5,text 1.7,nonf 1.5,cash 1.5,rice 3|gold .95,cu 1,ni .5
EPW|Epir i Macedonia Zachodnia|Epirus and Western Macedonia|C,D|Janina/Ioannina:66|N:EL53,EL54|coal 7,pcoal 6,pren 1.5,live 2,clo 1.7|coal .95
THE|Tesalia i Grecja Środkowa|Thessaly and Central Greece|E,H|Larisa/Larissa:150|N:EL61,EL64|baux 6,alu 7,grain 2,cash 2.2,mach 1.5,metal 3,cem 1.5|baux 1,ni .5
PWG|Peloponez i Grecja Zachodnia|Peloponnese and Western Greece|F,G,J|Patras:170|N:EL62,EL63,EL65|hort 2.2,refi 1.5,hosp 1.3,fish 1.8|coal .05
AEG|Wyspy Egejskie|Aegean Islands|K,L|Rodos/Rhodes:56@36.434,28.217|N:EL41,EL42|hosp 3.2,fish 2,refi .05|gold .05
KRI|Kreta|Crete|M|Heraklion/Iraklio:180@35.339,25.144|N:EL43|hosp 2.6,hort 2,refi .05|
"""
R["HUN"] = """
KM|Budapeszt i Węgry Środkowe|Budapest and Central Hungary|r:Central Hungary|Budapeszt/Budapest:1690|N:HU1|fin 1.7,soft 1.8,pharma 1.6,biz 1.6,media 1.7,refi 1.5,bat 1.4|
KD|Zadunaje Środkowe|Central Transdanubia|r:Central Transdanubia|Székesfehérvár:96|N:HU21|car 2,parts 1.9,bat 4,refi 3,alu 5,steel 3,elec 2|baux 1
ND|Zadunaje Zachodnie|Western Transdanubia|r:Western Transdanubia|Győr:130|N:HU22|car 4.5,parts 2.2,furn 1.6,oil 2|oil .3,gas .05
DD|Zadunaje Południowe|Southern Transdanubia|r:Southern Transdanubia|Pecz/Pécs:138|N:HU23|pnuc 8,grain 2.2,elec 1.6,live 1.6|uran 1
EM|Węgry Północne|Northern Hungary|r:Northern Hungary|Miszkolc/Miskolc:145|N:HU31|petro 4,parts 1.9,pcoal 5,coal 6,cem 1.6|coal 1
EA|Wielka Nizina Północna|Northern Great Plain|r:Northern Great Plain|Debreczyn/Debrecen:200|N:HU32|bat 3,car 1.4,pharma 1.8,live 1.8,grain 1.8,med 1.4|gas .25,oil .1
DA|Wielka Nizina Południowa|Southern Great Plain|r:Great Southern Plain|Segedyn/Szeged:158|N:HU33|car 1.8,grain 2.2,hort 2.2,food 1.7,oil 4,gas 5|oil .6,gas .7
"""
R["ISL"] = """
SV|Reykjavík i południowy zachód|Reykjavík and the South-West|0,1,2|Reykjavik/Reykjavík:235|272,108|soft 1.4,fin 1.4,pass 1.3,alu .8|
LB|Islandia poza stolicą|Rest of Iceland|3,4,5,6,7,8|Akureyri:20|126,83|fish 2,alu 1.6,live 2.2,pren 2.2|
"""
R["IRL"] = """
EM|Dublin i wschód|Dublin and the East|r:Dublin,r:Mid-East,r:Midlands,LH|Dublin:1290|N:IE06|soft 1.4,fin 1.5,chip 2,biz 1.2,media 1.4|ni 1
S|Munster i południe|Southern Ireland|r:South-West,r:South-East,r:Mid-West,TA|Cork:225|N:IE05|pharma 1.7,refi 3.5,meat 1.4,alu 1.5,elec 1.3|gas .1
NW|Irlandia Północno-Zachodnia|Northern and Western Ireland|r:Border,r:West|Galway:86|N:IE04|med 2.8,live 2,fish 2,meat 1.5|gas .9
"""
R["ITA"] = """
PIE|Piemont|Piedmont|r:Piemonte|Turyn/Turin:1700|N:ITC1|car 3,parts 2.2,mach 1.4,aero 1.8,bev 1.8,text 2,rice 5|
VDA|Dolina Aosty|Aosta Valley|r:Valle d'Aosta|Aosta:33|N:ITC2|hosp 2.6,steel 2,pren 3|
LIG|Liguria|Liguria|r:Liguria|Genua/Genoa:565|N:ITC3|tre 5,freight 2,refi 1.6,hosp 1.4,adva 1.8,pass 1.4|
LOM|Lombardia|Lombardy|r:Lombardia|Mediolan/Milan:3150|N:ITC4|fin 1.8,biz 1.5,pharma 1.7,steel 2,mach 1.5,text 1.6,furn 1.4,petro 1.5,media 1.6,soft 1.5,live 1.5,rice 5,hchem 1.8|
TAA|Trydent-Górna Adyga|Trentino-South Tyrol|r:Trentino-Alto Adige|Trydent/Trento:118|N:ITH1,ITH2|hosp 2.6,hort 2.6,pren 2.2,fore 3,saw 2|
VEN|Wenecja Euganejska|Veneto|r:Veneto|Wenecja/Venice:255|N:ITH3|appl 1.8,furn 2,clo 1.8,med 1.8,bev 2.2,mach 1.4,hosp 1.4,glass 1.4,refi 1.2|
FVG|Friuli-Wenecja Julijska|Friuli-Venezia Giulia|r:Friuli-Venezia Giulia|Triest/Trieste:200|N:ITH4|tre 5,furn 2.6,appl 2,steel 2.2,freight 1.5,fin 1.2|
EMR|Emilia-Romania|Emilia-Romagna|r:Emilia-Romagna|Bolonia/Bologna:392|N:ITH5|mach 2.2,food 1.9,meat 2.2,glass 3.5,car 1.4,med 1.6,live 1.7,hort 1.6,gas 2,fert 4|gas .25
TOS|Toskania|Tuscany|r:Toscana|Florencja/Florence:365|N:ITI1|clo 3.5,text 2.2,pharma 1.8,bev 1.8,hosp 1.4,tre 1.5,refi 1.3,paper 2|salt .3
UMB|Umbria|Umbria|r:Umbria|Perugia:162|N:ITI2|steel 3.5,food 1.6,clo 1.6,paper 1.4|
MAR|Marche|Marche|r:Marche|Ankona/Ancona:99|N:ITI3|clo 2.6,appl 3,furn 2.4,refi 1.6,mach 1.2|gas .15
LAZ|Lacjum (Rzym)|Lazio (Rome)|r:Lazio|Rzym/Rome:2750|N:ITI4|pub 1.8,media 1.9,pharma 1.8,soft 1.6,pass 1.5,adva 1.7,tele 1.7,hosp 1.2|
ABR|Abruzja|Abruzzo|r:Abruzzo|Pescara:119|N:ITF1|car 3,pharma 1.4,glass 1.9,parts 1.5|gas .1
MOL|Molise|Molise|r:Molise|Campobasso:47|N:ITF2|car 1.6,live 2,food 1.6,parts 2|gas .05
CAM|Kampania|Campania|r:Campania|Neapol/Naples:2180|N:ITF3|aero 2.6,food 1.7,car 1.2,hosp 1.2,hort 1.5,clo 1.2,smug 2,cfeit 2.5,tre 1.5|
PUG|Apulia|Apulia|r:Apulia|Bari:316|N:ITF4|steel 3.2,hort 2.2,pcoal 3,pren 1.8,grain 1.8,bev 1.4,aero 1.4,refi 1.4|gas .05
BAS|Basilicata|Basilicata|r:Basilicata|Potenza:64|N:ITF5|oil 12,gas 4,car 5,parts 2,grain 2|oil .85,gas .3
CAL|Kalabria|Calabria|r:Calabria|Reggio di Calabria/Reggio Calabria:171@38.111,15.647|N:ITF6|hort 2.5,freight 1.3,pub 1.6,smug 3,pgas 2|
SIC|Sycylia|Sicily|r:Sicily|Palermo:630|N:ITG1|refi 6,petro 2,hort 2.2,chip 3,hosp 1.2,pub 1.5,fish 2,smug 1.5|oil .15,gas .1,salt .7
SAR|Sardynia|Sardinia|r:Sardegna|Cagliari:148|N:ITG2|refi 6,live 2.4,hosp 1.6,pcoal 3,metal 3,pub 1.4|baux 1
"""
R["KOS"] = """
PR|Prisztina i wschód|Pristina and the East|r:Pristina,r:Gnjilane,r:Uroševac,r:Prizren|Prisztina/Pristina:220|970,113|coal 1.3,pcoal 1.6,metal 1.5|coal 1,ni .6
MI|Mitrowica i zachód|Mitrovica and the West|r:Kosovska Mitrovica,r:Peć,r:Đakovica|Mitrowica/Mitrovica:65@42.891,20.866|620,80|nonf 2.5,live 1.4,smug 2|ni .4
"""
R["LVA"] = """
RI|Ryga i okolice|Riga Region|r:Riga|Ryga/Riga:600|N:LV00A|fin 1.4,soft 1.5,biz 1.3,pharma 1.5,freight 1.2|
KU|Kurlandia|Kurzeme|r:Kurzeme|Lipawa/Liepāja:67|N:LV00B|freight 1.7,saw 1.7,fish 4,steel 2|
VI|Liwonia|Vidzeme|r:Vidzeme|Valmiera:23@57.541,25.427|N:LV00C|saw 2.5,fore 2.5,glass 3,live 1.6|
ZE|Semigalia|Zemgale|r:Zemgale|Jełgawa/Jelgava:55|N:LV009|grain 3,tre 2,live 1.6,saw 1.5|
LA|Łatgalia|Latgale|r:Latgale|Dyneburg/Daugavpils:78|N:LV005|live 1.6,fore 1.8,tre 2.5,smug 2|
"""
R["LTU"] = """
VL|Wilno|Vilnius Region|VL|Wilno/Vilnius:600|N:LT011|soft 1.7,fin 1.8,biz 1.4,pharma 2,med 1.8|
KU|Kowno i południe|Kaunas and the South|AL,KU,MR|Kowno/Kaunas:305|N:LT021,LT022,LT024|furn 1.3,food 1.5,parts 1.7,fert 3.5,text 1.5,eleq 1.4|
KL|Kłajpeda i Żmudź|Klaipėda and Samogitia|KL,TA,TE|Kłajpeda/Klaipėda:155|N:LT023,LT027,LT028|refi 5,freight 1.7,furn 1.6,fish 4,tre 3,petro 2|oil 1
SP|Szawle, Poniewież i Uciana|Šiauliai, Panevėžys and Utena|PN,SA,UT|Szawle/Šiauliai:104|N:LT025,LT026,LT029|grain 2.4,cem 3.5,furn 1.4,bev 1.8,live 1.6|agg .6
"""
R["LUX"] = "\nLU|Luksemburg|Luxembourg|D,G,L|Luksemburg/Luxembourg:135|680,100||"
R["MLT"] = "\nMT|Malta|Malta|r:Gozo,r:Malta Majjistral,r:Malta Xlokk|Valletta:215|570,100||"
R["MDA"] = """
CE|Kiszyniów i środek|Chișinău and Centre|AN,CL,CR,CU,HI,IA,NI,OR,n:Rezina,SD,ST,TE,UN|Kiszyniów/Chișinău:620|1270,135|soft 1.5,fin 1.5,clo 1.2,bev 1.2|
NO|Mołdawia Północna|Northern Moldova|BA,BR,DO,DR,ED,FA,FL,GL,OC,RI,SI,SO|Bielce/Bălți:92|760,75|grain 1.7,food 1.7,parts 2.4,hort 1.5|
SO|Mołdawia Południowa i Gagauzja|Southern Moldova and Gagauzia|BS,CA,CM,CS,CT,GA,LE,SV,TA|Kaguł/Cahul:30|480,65|bev 2,grain 1.8,hort 1.6,clo 1.3|oil 1
TR|Naddniestrze|Transnistria|SN,GRI,CAM,BD|Tyraspol/Tiraspol:125|360,45|pgas 6,steel 8,cem 3,text 2,smug 3|
"""
R["MNE"] = """
PC|Podgorica i wybrzeże|Podgorica and the Coast|02,05,06,07,08,10,12,16,19,20|Podgorica:180|470,118|alu 1.3,hosp 1.2,fin 1.2|baux 1
NO|Czarnogóra Północna|Northern Montenegro|01,03,04,09,11,13,14,15,17,18,21|Bijelo Polje:14@43.038,19.747|155,46|coal 4,pcoal 4,fore 2.5,saw 2.5,live 1.8|coal 1,ni 1
"""
R["NLD"] = """
NN|Holandia Północno-Wschodnia (Groningen, Fryzja, Drenthe)|Northern Netherlands|GR,FR,DR|Groningen:240|N:NL11,NL12,NL13|gas 5,live 2,meat 1.8,petro 1.4,paper 1.6,pgas 2|gas .9,oil .5,salt 1
OV|Overijssel i Flevoland|Overijssel and Flevoland|OV,FL|Zwolle:133|N:NL21,NL23|live 1.7,mach 1.4,grain 1.8,hort 1.2,arms 1.5|
GE|Geldria|Gelderland|GE|Arnhem:167|N:NL22|live 1.6,paper 2,chip 1.4,food 1.2,health 1.2|
UT|Utrecht|Utrecht|UT|Utrecht:375|N:NL35|soft 1.7,fin 1.4,biz 1.3,health 1.2|
NH|Holandia Północna (Amsterdam)|North Holland (Amsterdam)|NH|Amsterdam:940|N:NL32|fin 1.9,pass 2.2,steel 6,media 2,soft 1.4,biz 1.3,food 1.3,hosp 1.4|gas .1
ZH|Holandia Południowa (Rotterdam, Haga)|South Holland (Rotterdam, The Hague)|ZH,BQ1,BQ2,BQ3,ABW.*,CUW.*,SXM.*|Rotterdam:670|N:NL36|refi 3.6,petro 2.6,freight 1.7,hort 2.6,pub 1.5,tre 2.2,pcoal 2|oil .5
ZE|Zelandia|Zeeland|ZE|Middelburg:50|N:NL34|petro 4,pnuc 9,refi 4,fert 6,fish 4,grain 2.5,hosp 1.3|
NB|Brabancja Północna|North Brabant|NB|Eindhoven:246|N:NL41|mach 2.7,med 1.8,chip 4,elec 2,car .6,live 1.7,food 1.4,tob 2,parts 1.8|
LI|Limburgia|Limburg|LI|Maastricht:122|N:NL42|petro 2.6,fert 4,car 4,med 1.6,hort 1.4,glass 1.8|
"""
R["MKD"] = """
SK|Skopje|Skopje|r:Skopje,r:Greater Skopje|Skopje:530|N:MK008|steel 1.8,fin 1.5,soft 1.5,parts 1.2,refi 1.5|
WE|Macedonia Zachodnia|Western North Macedonia|r:Polog,r:Southwestern,r:Pelagonia,35,75,76|Bitola:70|N:MK003,MK005,MK006|coal 2.5,pcoal 2.6,tob 2,metal 1.5,cash 1.6,hosp 1.3|coal 1
EA|Macedonia Wschodnia|Eastern North Macedonia|r:Eastern,r:Northeastern,r:Southeastern,r:Vardar|Kumanowo/Kumanovo:75@42.132,21.714|N:MK001,MK002,MK004,MK007|nonf 2.8,clo 2,hort 2,parts 1.3,metal 2|cu 1,ni 1
"""
R["NOR"] = """
OS|Oslo i Viken|Oslo and Viken|01,02,03,06|Oslo:1090|N:NO08|fin 1.7,soft 1.7,biz 1.4,media 1.7,pharma 2,med 1.6|
IN|Innlandet|Innlandet|04,05|Hamar:33|N:NO02|fore 5,saw 3.5,grain 3,live 2,pren 1.5|
SO|Norwegia Południowa|Southern Norway|07,08,09,10|Kristiansand:117|N:NO09|refi .5,petro 3.5,metal 3,alu 1,fert 4,mach 1.6,tre 1.6,hosp 1.1|ti .2
RO|Rogaland (Stavanger)|Rogaland (Stavanger)|11|Stavanger:149|N:NO0A1|oil 3,gas 2.6,mach 1.5,alu 1.6,ti 1,nonf 3,live 2|oil .55,gas .4,ti .8,agg .3
VE|Norwegia Zachodnia|Western Norway|12,14,15|Bergen:294|N:NO0A2,NO0A3|alu 3,refi 5,fish 2.2,tre 2.6,gas 1.5,oil 1,pren 1.7,furn 2|oil .25,gas .4
TR|Trøndelag|Trøndelag|16,17|Trondheim:216|N:NO06|res 1.7,fish 1.8,soft 1.2,saw 1.6,paper 2|oil .12,gas .12
NN|Norwegia Północna|Northern Norway|18,19,20,21|Tromsø:78|N:NO07|fish 3.4,iron 7,alu 2,pren 1.6,gas 1,hosp 1.2,pub 1.4,metal 1.5|oil .08,gas .08,iron 1,cu 1,ni 1,coal 1
"""
R["POL"] = """
DS|Dolnośląskie|Lower Silesia|DS|Wrocław:674|N:PL51|nonf 6,metal 4,car 1.4,appl 1.9,bat 5,parts 1.7,soft 1.4,coal .5,pcoal 1,salt 2|cu .8,gold .8,coal .06,co 1,agg .2
KP|Kujawsko-Pomorskie|Kuyavian-Pomeranian|KP|Bydgoszcz:330|N:PL61|petro 1.8,paper 2.6,food 1.4,salt 2.5,grain 1.5,furn 1.2,tre 1.4|salt .7
LU|Lubelskie|Lublin|LU|Lublin:330|N:PL81|grain 1.9,hort 2.2,coal 1.2,fert 4,aero 1.6,food 1.2,live 1.2,tob 1.4|coal .1
LB|Lubuskie|Lubusz|LB|Zielona Góra:139|N:PL43|saw 2,furn 1.5,parts 1.7,elec 2.2,fore 2,oil 3,gas 1.5|oil .55,gas .25,cu .2,gold .2
LD|Łódzkie|Łódź|LD|Łódź:645|N:PL71|pcoal 2.8,coal 1.5,text 2.8,clo 2.4,appl 2.6,pharma 1.5,glass 1.7,freight 1.2|coal .27
MA|Małopolskie|Lesser Poland|MA|Kraków/Krakow:807|N:PL21|soft 1.7,steel 1.6,biz 1.4,hosp 1.5,coal .6,nonf 1.4,metal 1.2,tob 2.4,refi .4|coal .04,ni .9
MZ|Mazowieckie|Masovia|MZ|Warszawa/Warsaw:1863|N:PL9|fin 1.9,biz 1.6,soft 1.7,media 2,refi 2.2,petro 1.6,pharma 1.6,hort 1.9,pub 1.4,retail 1.2,pcoal 1.1|
OP|Opolskie|Opole|OP|Opole:127|N:PL52|cem 5,pcoal 2.6,grain 1.4,parts 1.6,petro 1.6,furn 1.3,food 1.2|agg .1
PK|Podkarpackie|Subcarpathia|PK|Rzeszów:198|N:PL82|aero 8,arms 1.8,parts 1.5,gas 3,oil 1.2,steel 1.4,tre 1.2,saw 1.4|gas .4,oil .2
PD|Podlaskie|Podlaskie|PD|Białystok:292|N:PL84|live 2.6,meat 3,tob 1.6,saw 1.8,mach 1.1|agg .1
PM|Pomorskie|Pomerania|PM|Gdańsk:488|N:PL63|refi 4,tre 4,freight 1.5,soft 1.4,fish 3,elec 1.7,hosp 1.3,furn 1.2|oil .15,gas .1
SL|Śląskie|Silesia|SL|Katowice:278|N:PL22|coal 5,steel 4,car 2.6,parts 1.9,pcoal 1.7,mach 1.3,metal 1.2,fin 1.1,arms 2|coal .53,ni .1
SK|Świętokrzyskie|Holy Cross|SK|Kielce:182|N:PL72|cem 5,salt 3.5,steel 1.6,pcoal 1.8,arms 2.4,glass 1.8,hort 1.6|agg .3,salt .3
WN|Warmińsko-Mazurskie|Warmia-Masuria|WN|Olsztyn:166|N:PL62|furn 2.4,meat 2,live 1.8,saw 2,parts 1.2,hosp 1.3,fore 2|
WP|Wielkopolskie|Greater Poland|WP|Poznań:537|N:PL41|car 2.3,furn 1.7,meat 1.7,live 1.6,pharma 1.5,parts 1.3,food 1.4,retail 1.2,gas 1.5,tre 1.2,appl 1.1|gas .25,oil .1
ZP|Zachodniopomorskie|West Pomerania|ZP|Szczecin:387|N:PL42|fert 5,pren 3,tre 1.8,fish 2.5,hosp 1.5,saw 1.7,freight 1.3,furn 1.2|
"""
R["PRT"] = """
NO|Portugalia Północna|Northern Portugal|03,04,13,16,17|Porto:1320|N:PT11|clo 2.2,text 2.2,furn 1.8,bev 1.5,parts 1.3,saw 1.4,soft 1.1|li 1,gold 1
CE|Portugalia Środkowa|Central Portugal|01,05,06,09,10,18|Coimbra:106|N:PT19|paper 2,glass 2.4,saw 1.8,parts 1.6,cem 1.7,car 1.4,fore 1.8|agg .4
LI|Lizbona i dolina Tagu|Lisbon and Tagus Valley|11,14,15,20,30|Lizbona/Lisbon:2950|N:PT1A,PT1B,PT1D,PT2,PT3|fin 1.6,soft 1.5,biz 1.4,car 1.7,media 1.6,pharma 1.3,pass 1.4,hosp 1.1|salt 1
AL|Alentejo|Alentejo|02,07,12|Évora:53|N:PT1C|refi 9,petro 4,nonf 7,hort 1.6,live 2,pren 1.7,aero 2.5|cu 1,ni 1
AG|Algarve|Algarve|08|Faro:65|N:PT15|hosp 3,fish 1.8,constr 1.3,car .1|
"""
R["ROU"] = """
NV|Północny Zachód (Kluż)|North-West (Cluj)|BH,BN,CJ,MM,SM,SJ|Kluż-Napoka/Cluj-Napoca:286|N:RO11|soft 1.7,furn 1.9,parts 1.4,elec 1.8,appl 1.4,pharma 1.4|
CE|Środek (Braszów, Sybin)|Centre (Brașov, Sibiu)|AB,BV,CV,HR,MS,SB|Braszów/Brașov:237|N:RO12|parts 2,gas 3,saw 2,fert 2.5,mach 1.4,aero 2,hosp 1.3,alu .5|gas .5
NE|Mołdawia rumuńska|North-East (Moldavia)|BC,BT,IS,NT,SV,VS|Jassy/Iași:272|N:RO21|clo 1.6,live 1.5,saw 1.6,fert 1.8,refi .5,grain 1.2,steel .5|oil .05,uran 1
SE|Południowy Wschód (Konstanca)|South-East (Constanța)|BR,BZ,CT,GL,TL,VN|Konstanca/Constanța:264|N:RO22|steel 5,refi 4,pnuc 7,freight 1.5,tre 3.5,grain 2,hosp 1.4,pren 2.5,gas 1.5|gas .25,oil .2
SM|Muntenia|South Muntenia|AG,CL,DB,GR,IL,PH,TR|Ploeszti/Ploiești:180|N:RO31|car 4.5,oil 2,refi 3.5,parts 1.5,grain 2,appl 2|oil .4,gas .05,salt 1
BI|Bukareszt i Ilfov|Bucharest and Ilfov|B,IF|Bukareszt/Bucharest:1720|N:RO32|fin 2.2,soft 2,biz 1.8,media 2,tele 1.5,pharma 1.5,pub 1.4|
SV|Oltenia|South-West Oltenia|DJ,GJ,MH,OT,VL|Krajowa/Craiova:234|N:RO41|coal 5,pcoal 5,alu 8,car 2.6,pren 1.6,petro 1.4,oil 1.4|coal .95,oil .3,gas .15
VE|Zachód (Timișoara)|West (Timișoara)|AR,CS,HD,TM|Timișoara:251|N:RO42|parts 2.4,elec 2.6,soft 1.2,tre 1.6,steel 1.4,clo 1.2|coal .05,cu 1,ni 1,gold 1,gas .05,oil .05
"""
R["RUS"] = """
MOW|Moskwa i obwód moskiewski|Moscow and Moscow Oblast|MOW,MOS|Moskwa/Moscow:13250|21900,170|fin 2.2,biz 1.8,soft 2,media 2.4,pharma 2,adva 1.7,pub 1.4,food 1.2,aero 1.3,retail 1.4,oil .05,coal .05|
SPE|Petersburg i obwód leningradzki|Saint Petersburg and Leningrad Oblast|SPE,LEN|Petersburg/Saint Petersburg:5650|7680,125|tre 5,car 1.4,freight 1.6,refi 1.8,pnuc 2.4,soft 1.6,mach 1.5,tob 5,fert 1.6,alu .8,adva 1.6,bev 1.6|baux .15,salt .1
KGD|Obwód królewiecki|Kaliningrad Oblast|KGD|Królewiec/Kaliningrad:490|1030,65|fish 3,furn 2.5,car 2,elec 2,tre 1.8,food 1.4|oil .001
KAR|Karelia i Murmańsk|Karelia and Murmansk|KR,MUR|Murmańsk/Murmansk:265|1170,110|fish 6,iron 3.5,nonf 3.5,fert 2,pnuc 4.5,saw 1.8,paper 3.5,salt 5,metal 2.5|ni .2,cu .1,iron .2,salt .45,ree 1,co .3,ti .5
ARK|Rosja Północna (Archangielsk, Wołogda)|Northern Russia (Arkhangelsk, Vologda)|ARK,NEN,VLG|Archangielsk/Arkhangelsk:297@64.54,40.537|2130,115|steel 5,fert 5,paper 5,saw 3.5,fore 4,tre 3,oil 1.5,adva 1.5|oil .03,baux .15,ni .02
KO|Komi|Komi Republic|KO|Syktywkar/Syktyvkar:220|715,140|oil 2.6,coal 3,fore 4,paper 6,refi 1.5|oil .025,gas .003,coal .02,baux .5,ti .1
NGP|Nowogród, Psków i Twer|Novgorod, Pskov and Tver|NGR,PSK,TVE|Twer/Tver:415|2320,62|fert 5,saw 2,pnuc 3.5,tre 3,live 1.6,meat 1.5,glass 1.6|
SMO|Smoleńsk, Briańsk, Kaługa, Orzeł|Smolensk, Bryansk, Kaluga and Oryol|SMO,BRY,KLU,ORL|Kaługa/Kaluga:335|3740,68|car 3,parts 2,tre 2.6,pnuc 2.4,grain 1.6,live 1.8,appl 1.5,meat 1.7|
TUL|Tuła, Riazań, Lipieck, Tambow|Tula, Ryazan, Lipetsk and Tambov|TUL,RYA,LIP,TAM|Tuła/Tula:470|4600,75|steel 4,arms 6,fert 3,refi 1.6,grain 2,appl 4,adva 2.4,petro 1.5,food 1.4|
BEL|Woroneż, Biełgorod, Kursk|Voronezh, Belgorod and Kursk|VOR,BEL,KRS|Woroneż/Voronezh:1050|4780,78|iron 6,grain 2.6,food 2,live 2.2,pnuc 3.2,meat 2,steel 2,aero 1.2|iron .62
YAR|Jarosław, Kostroma, Iwanowo, Włodzimierz|Yaroslavl, Kostroma, Ivanovo and Vladimir|YAR,KOS,IVA,VLA|Jarosław/Yaroslavl:570|3930,63|text 7,clo 5,refi 2,arms 2.4,pharma 1.5,glass 2,saw 1.6,mach 1.4,parts 1.6|
NIZ|Niżny Nowogród i środkowa Wołga|Nizhny Novgorod and Middle Volga|NIZ,ME,CU,MO|Niżny Nowogród/Nizhny Novgorod:1205|5650,68|car 3.5,arms 3,parts 2.6,refi 2,petro 2,adva 2.2,eleq 2,steel 1.6,paper 1.6|
TA|Tatarstan|Tatarstan|TA|Kazań/Kazan:1320|4010,118|oil 1.8,petro 4.5,refi 2.6,car 2.6,aero 2.5,parts 2,arms 1.6,soft 1.1|oil .075
BA|Baszkortostan|Bashkortostan|BA|Ufa:1160|4060,68|refi 3.5,petro 4,oil 1.4,nonf 1.8,mach 1.3,salt 2|oil .03,cu .12,ni .3,gold .02
SAM|Samara, Uljanowsk, Penza|Samara, Ulyanovsk and Penza|SAM,ULY,PNZ|Samara:1160|5500,78|car 6,parts 4,refi 3,aero 3.5,petro 2.2,oil 1,fert 2.4,adva 1.3|oil .035
SAR|Saratów, Wołgograd, Astrachań|Saratov, Volgograd and Astrakhan|SAR,VGG,AST|Wołgograd/Volgograd:1020|5760,72|gas 1,refi 1.7,grain 2.4,pnuc 2.6,steel 1.4,hort 2.6,arms 1.6,alu 1|gas .02,oil .02,salt .02
PER|Perm, Udmurcja, Kirow|Perm, Udmurtia and Kirov|PER,UD,KIR|Perm:1030|5040,90|fert 6,arms 5,oil 1.6,salt 8,refi 1.6,adva 2.4,aero 2.4,petro 2,fore 1.8,paper 1.8|oil .06,salt .4,ti .1
ORE|Orenburg|Orenburg Oblast|ORE|Orenburg:540|1830,105|gas 1.6,oil 2.2,grain 2.4,steel 1.8,refi 1.5|gas .025,oil .035,cu .06
ROS|Rostów i Kałmucja|Rostov and Kalmykia|ROS,KL|Rostów nad Donem/Rostov-on-Don:1140|4380,68|grain 3,mach 2.4,pnuc 3,coal .5,adva 2,food 1.6,freight 1.4,refi .8|coal .012
KDA|Kraj Krasnodarski i Adygeja|Krasnodar Krai and Adygea|KDA,AD|Krasnodar:1140|6340,80|grain 3,hort 3.5,hosp 2.8,freight 2.2,food 2,rice 9,refi 2.5,bev 2.2,cem 2.4|oil .001,gas .003,agg .1
STA|Stawropol i Karaczajo-Czerkiesja|Stavropol and Karachay-Cherkessia|STA,KC|Stawropol/Stavropol:550|3350,48|grain 4,fert 4,live 2,hosp 1.8,hort 2,bev 2|oil .001
CAU|Kaukaz Północny|North Caucasus Republics|DA,CE,IN,SE,KB|Machaczkała/Makhachkala:625|6900,30|live 2.6,hort 3,pub 1.8,constr 1.6,smug 2.5,clo 1.4,bev 1.6|oil .001
SVE|Swierdłowsk i Kurgan|Sverdlovsk and Kurgan|SVE,KGN|Jekaterynburg/Yekaterinburg:1540|4960,95|steel 3,metal 5,arms 4,tre 5,alu 1.6,ti 1,advm 4,nonf 1.8,mach 1.7,nfuel 4,iron 1.4|cu .1,iron .1,baux .2,gold .02,ni .1
CHE|Czelabińsk|Chelyabinsk Oblast|CHE|Czelabińsk/Chelyabinsk:1180|3390,80|steel 8,metal 4,nonf 2,arms 2.4,mach 1.4,nfuel 2,cem 1.8|cu .25,iron .04,gold .05,ni .1
KHM|Chanty-Mansyjski OA (Jugra)|Khanty-Mansi (Yugra)|KHM|Surgut:405|1780,480|oil 5,gas 1.2,pgas 3,refi .8,car .05,food .3,mach .4|oil .4,gas .05
YAN|Jamalsko-Nieniecki OA|Yamal-Nenets|YAN|Nowy Urengoj/Novy Urengoy:107|520,1100|gas 8,oil 2.4,petro .6,car .05,food .1,mach .2,grain .05|gas .79,oil .115
TYU|Tiumeń|Tyumen Oblast|TYU|Tiumeń/Tyumen:865|1620,130|refi 3.5,petro 6,oil 1.4,mach 1.4,fin 1.1|oil .02
OMS|Omsk i Tomsk|Omsk and Tomsk|OMS,TOM|Omsk:1100|2860,82|refi 4.5,petro 3,oil 1,arms 2,grain 1.7,nfuel 3.5,res 1.7,aero 1|oil .014,gas .005
NVS|Nowosybirsk i Kraj Ałtajski|Novosibirsk and Altai|NVS,ALT,AL|Nowosybirsk/Novosibirsk:1640|5100,72|grain 2.4,res 2.2,soft 1.6,freight 1.6,live 1.8,nfuel 3,aero 2,food 1.5,gold 1|coal .035,gold .02,ni .05
KEM|Kuzbas i Chakasja|Kuzbass and Khakassia|KEM,KK|Kemerowo/Kemerovo:545|3060,80|coal 9,steel 4,alu 6,pcoal 2.6,petro 1.2,iron 1|coal .55,iron .02,gold .03
KYA|Kraj Krasnojarski i Tuwa|Krasnoyarsk Krai and Tuva|KYA,TY|Krasnojarsk/Krasnoyarsk:1200|3170,145|nonf 9,metal 8,alu 7,gold 6,oil 1.3,pren 3,fore 2.5,coal 1.4|ni .35,cu .32,gold .27,co .65,oil .04,coal .1,gas .01,ti .1
IRK|Irkuck i Buriacja|Irkutsk and Buryatia|IRK,BU|Irkuck/Irkutsk:610|3290,110|alu 8,oil 1.7,saw 5,fore 6,paper 4,gold 3,aero 4,pren 3,petro 1.6,refi 1.4,crit 3|oil .035,gas .012,gold .1,coal .045,li .5
SA|Jakucja|Sakha (Yakutia)|SA|Jakuck/Yakutsk:365|1005,250|gold 8,coal 5,gas .8,oil 1.6,uran 3,live 1.4,crit 2|coal .1,gold .13,oil .03,gas .02,uran .1,ree 0
ZAB|Zabajkale i Amur|Transbaikal and Amur|ZAB,AMU,YEV|Czyta/Chita:335|1870,95|gold 5,uran 8,nonf 4,coal 2.4,pren 2.6,freight 1.8,petro 1.4,constr 1.5|gold .12,uran .85,cu .05,coal .06,li .5,ti .2,iron .02
PRI|Kraj Nadmorski|Primorsky Krai|PRI|Władywostok/Vladivostok:595|1800,95|fish 9,freight 2.8,tre 4,retail 1.4,hort 1.4,car 1.4,smug 2|coal .02
KHA|Kraj Chabarowski|Khabarovsk Krai|KHA|Chabarowsk/Khabarovsk:615|1270,110|gold 3,refi 3,aero 6,fish 4,fore 5,saw 3,tre 3,steel 1.4,freight 1.6|gold .08,coal .02,cu .02
SAK|Sachalin, Kamczatka, Magadan, Czukotka|Sakhalin, Kamchatka, Magadan and Chukotka|SAK,KAM,MAG,CHU|Jużnosachalińsk/Yuzhno-Sakhalinsk:180|920,330|oil 2.6,gas 2,fish 9,gold 8,coal 2,car .05,grain .1|oil .03,gas .05,gold .22,coal .035
"""
R["SRB"] = """
BG|Belgrad|Belgrade|00|Belgrad/Belgrade:1380|N:RS11|soft 1.8,fin 1.8,biz 1.6,media 1.8,pub 1.3,pharma 1.2|
VO|Wojwodina|Vojvodina|01,02,03,04,05,06,07|Nowy Sad/Novi Sad:290|N:RS12|oil 3.5,gas 3.5,refi 3.5,petro 3,grain 2.2,food 1.6,parts 1.5|oil 1,gas 1
SZ|Szumadia i Serbia Zachodnia|Šumadija and Western Serbia|08,09,12,13,16,17,18,19|Kragujevac:147|N:RS21|car 3.5,arms 3,metal 1.5,hort 2,coal 2,pcoal 1.5,furn 1.4,clo 1.4|coal .55,li 1,ni .5
JI|Serbia Południowa i Wschodnia|Southern and Eastern Serbia|10,11,14,15,20,21,22,23,24|Nisz/Niš:182|N:RS22|nonf 7,metal 6,gold 6,steel 4,tob 5,coal 2,pcoal 2,pren 1.8,parts 1.4|cu 1,gold 1,coal .45,ni .5
"""
R["SVK"] = """
BL|Bratysława|Bratislava|BL|Bratysława/Bratislava:480|N:SK01|car 3,refi 7,fin 2.2,soft 2,biz 1.6,media 1.8,petro 2|
ZA|Słowacja Zachodnia|Western Slovakia|TA,TC,NI|Nitra:78@48.309,18.087|N:SK02|car 2,parts 1.7,elec 2,pnuc 3,fert 2.6,grain 1.8,appl 1.5,bat 1.7|coal 1,oil .8,gas .5
ST|Słowacja Środkowa|Central Slovakia|ZI,BC|Żylina/Žilina:82|N:SK03|car 1.6,parts 1.5,alu 5,paper 3,fore 2.4,saw 2,arms 2,mach 1.4|gold 1
VY|Słowacja Wschodnia|Eastern Slovakia|PV,KI|Koszyce/Košice:228|N:SK04|steel 6,soft 1.1,clo 1.7,petro 1.4,food 1.2,saw 1.2|gas .5,oil .2,iron 1
"""
R["SVN"] = """
VZ|Słowenia Wschodnia|Eastern Slovenia|r:Pomurska,r:Podravska,r:Koroška,r:Savinjska,r:Zasavska,r:Spodnjeposavska,r:Jugovzhodna Slovenija,r:Notranjsko-kraška|Maribor:97|N:SI03|car 2,pharma 1.2,alu 1.9,appl 1.9,pnuc 1.9,coal 1.9,pcoal 1.9,steel 1.3,saw 1.3|coal 1,gas 1,oil 1
ZH|Słowenia Zachodnia|Western Slovenia|r:Osrednjeslovenska,r:Gorenjska,r:Goriška,r:Obalno-kraška|Lublana/Ljubljana:287|N:SI04|pharma 1.2,fin 1.5,soft 1.6,biz 1.4,freight 1.3,media 1.5,eleq 1.2|agg .5
"""
R["ESP"] = """
AN|Andaluzja|Andalusia|r:Andalucía,r:Ceuta,r:Melilla|Sewilla/Seville:1300|N:ES61,ES63,ES64|hort 2.8,refi 2,food 1.4,hosp 1.3,nonf 4,aero 2,metal 2.5,rice 2,smug 2.5,fish 1.6,pren 1.3|cu .9,ni .7,agg .15,gold .3
AR|Aragonia|Aragon|r:Aragón|Saragossa/Zaragoza:680|N:ES24|car 3,live 2.6,meat 2,paper 2.6,pren 2.2,freight 1.5,appl 1.8|coal .3
AS|Asturia|Asturias|r:Asturias|Oviedo:215|N:ES12|steel 9,metal 5,alu 4,coal 6,pcoal 5,meat 1.5|coal .5,gold .6
CB|Kantabria|Cantabria|r:Cantabria|Santander:172|N:ES13|steel 3.5,parts 1.7,petro 1.8,live 1.6,food 1.4|salt .1
CL|Kastylia i León|Castile and León|r:Castilla y León|Valladolid:300|N:ES41|car 2.8,grain 3.5,live 2.2,pren 2.3,meat 2,food 1.4,pharma 1.2|ni .1,coal .1
CM|Kastylia-La Mancha|Castilla-La Mancha|r:Castilla-La Mancha|Toledo:86|N:ES42|refi 2.6,bev 2.4,grain 2.4,pnuc 2.6,pren 2,aero 1.6,petro 1.6|coal .1
CN|Wyspy Kanaryjskie|Canary Islands|r:Canary Is.|Las Palmas:380|N:ES7|hosp 2.8,hort 1.5,pgas .3,car .05,mach .1,fish 1.5|
CT|Katalonia|Catalonia|r:Cataluña|Barcelona:5250|N:ES51|petro 2.2,pharma 2.3,car 1.6,text 2,food 1.4,meat 1.6,refi 1.5,pnuc 2,hchem 2.2,mach 1.3,soft 1.2,hosp 1.1,media 1.3|salt .75
EX|Estremadura|Extremadura|r:Extremadura|Badajoz:151|N:ES43|pnuc 6,live 3,hort 2.4,pren 2.2,rice 5,tob 5,steel 1.2|ni .1
GA|Galicja|Galicia|r:Galicia|Vigo:300|N:ES11|car 2,fish 5,clo 3.5,tre 3.5,pren 2,saw 2.2,fore 3,refi 1.4,live 2|gold .1
IB|Baleary|Balearic Islands|r:Islas Baleares|Palma:430|N:ES53|hosp 3.6,car .05,mach .1,constr 1.3|
MD|Madryt|Madrid|r:Madrid|Madryt/Madrid:6700|N:ES30|fin 2,biz 1.7,soft 1.9,media 2,pass 1.7,tele 1.9,aero 2,pub 1.3,pharma 1.4,adva 1.5|
MC|Murcja|Murcia|r:Murcia|Murcja/Murcia:470|N:ES62|hort 3.6,refi 5,food 2,petro 1.7,tre 1.6,meat 1.4|
NC|Nawarra|Navarre|r:Foral de Navarra|Pampeluna/Pamplona:205|N:ES22|car 4,renew 6,food 1.7,pren 1.8,mach 1.5,parts 1.8|salt .15
PV|Kraj Basków|Basque Country|r:País Vasco|Bilbao:990|N:ES21|steel 4.5,mach 2.8,parts 2,refi 2.4,tre 2,car 1.6,aero 1.6,renew 2,eleq 1.7,appl 1.6|gas 1
RI|La Rioja|La Rioja|r:La Rioja|Logroño:150|N:ES23|bev 8,food 1.7,furn 1.8,clo 2|
VC|Walencja|Valencian Community|r:Valenciana|Walencja/Valencia:1580|N:ES52|glass 5,hort 2,car 1.5,clo 1.7,furn 1.8,refi 1.6,hosp 1.3,text 2,rice 4,bat 3|
"""
R["SWE"] = """
SM|Sztokholm|Stockholm|AB|Sztokholm/Stockholm:1660|N:SE11|soft 1.9,fin 1.9,biz 1.4,media 1.8,elec 1.6,pharma 1.5,tele 1.6|
OM|Szwecja Wschodnio-Środkowa|East-Central Sweden|C,D,E,T,U|Uppsala:180|N:SE12|adva 2.6,aero 2.6,eleq 2.2,steel 1.4,mach 1.5,med 1.6,pnuc 3.5,nonf 1.2|ni .2
SO|Smalandia i wyspy|Småland and the Islands|F,G,H,I|Jönköping:145|N:SE21|furn 3,saw 1.8,pnuc 4,glass 2.4,paper 1.5,cem 5,mach 1.4|agg .3
SK|Szwecja Południowa|South Sweden|K,M|Malmö:362|N:SE22|food 1.8,grain 2.6,hort 2,med 1.5,tre 1.5,pharma 1.2,freight 1.2|
VS|Szwecja Zachodnia|West Sweden|N,O|Göteborg/Gothenburg:675|N:SE23|car 3.6,parts 2.3,refi 5,petro 3.5,pnuc 3.5,freight 1.4,text 1.5,pharma 1.4|
NM|Szwecja Północno-Środkowa|North-Central Sweden|S,W,X|Gävle:80|N:SE31|steel 5,paper 3.6,fore 2.5,saw 2.2,nonf 1.8,mach 1.2|ni .5,cu .05,iron .02
MN|Norrland Środkowy|Central Norrland|Y,Z|Sundsvall:58|N:SE32|paper 4,alu 9,fore 3,pren 3,saw 2|
ON|Norrland Górny|Upper Norrland|AC,BD|Umeå:93|N:SE33|iron 9,nonf 8,metal 7,steel 2.6,pren 4,fore 2.6,bat 3,saw 1.8,gold 7|iron .98,cu .95,ni .3,gold 1
"""
R["CHE"] = """
LG|Region Jeziora Genewskiego|Lake Geneva Region|GE,VD,VS|Genewa/Geneva:205|N:CH01|fin 1.3,med 1.4,pharma 1,hosp 1.5,pub 1.2,pren 1.8,alu 3,bev 2|salt .3
MI|Mittelland (Berno)|Mittelland (Bern)|BE,FR,JU,NE,SO|Berno/Bern:137|N:CH02|med 2.2,pub 1.6,food 1.8,tob 3,live 1.6,pnuc 1.5,mach 1.3,pass 1.4|agg .4
NW|Bazylea i Argowia|Basel and Aargau|AG,BL,BS|Bazylea/Basel:178@47.56,7.59|N:CH03|pharma 4.2,petro 3,eleq 1.8,pnuc 3.5,freight 1.3,salt 1.6|salt .7
ZH|Zurych|Zurich|ZH|Zurych/Zurich:440|N:CH04|fin 2.2,soft 1.8,biz 1.4,media 1.8,pass 1.5,mach .8|
OS|Szwajcaria Wschodnia|Eastern Switzerland|GL,SH,AR,AI,SG,GR,TG|Sankt Gallen/St. Gallen:78|N:CH05|mach 2,text 2.6,hosp 1.5,pren 1.8,live 1.6,furn 1.6,glass 1.5|
ZS|Szwajcaria Środkowa|Central Switzerland|LU,UR,SZ,OW,NW,ZG|Lucerna/Lucerne:84@47.05,8.31|N:CH06|retail 1.6,aero 2.4,arms 2,pharma .8,live 1.6,hosp 1.3,steel 2|
TI|Ticino|Ticino|TI|Lugano:63|N:CH07|fin 1.2,clo 2.6,metal 3,pharma .8,hosp 1.3,pren 1.5|gold 1
"""
R["UKR"] = """
KYI|Kijów i obwód kijowski|Kyiv and Kyiv Oblast|30,32|Kijów/Kyiv:2950|4950,215|soft 1.9,fin 2,biz 1.7,media 2.2,retail 1.5,aero 2,pharma 2,pub 1.4,arms 1.3|
VIN|Winnica|Vinnytsia Oblast|05|Winnica/Vinnytsia:370|1480,88|food 2,grain 1.9,meat 2.4,live 1.7,hort 1.5|
VOL|Wołyń|Volyn Oblast|07|Łuck/Lutsk:215|1030,80|saw 2,furn 2,parts 2,live 1.5,coal .2|coal .01
ZHY|Żytomierz|Zhytomyr Oblast|18|Żytomierz/Zhytomyr:260|1160,78|salt 3,ti 1,nonf 3,paper 2,glass 1.7,saw 1.6|ti .7,agg .25
ZAK|Zakarpacie|Zakarpattia Oblast|21|Użhorod/Uzhhorod:115|1250,65|saw 2,furn 2.2,parts 2.4,clo 2,elec 3,hosp 1.8,smug 3|
IVF|Iwano-Frankiwsk|Ivano-Frankivsk Oblast|26|Iwano-Frankiwsk/Ivano-Frankivsk:238|1370,75|petro 3,hosp 1.6,saw 2,cem 3,oil 2,gas .6,pcoal 1.8|oil .2,gas .02
KIR|Kropywnycki|Kirovohrad Oblast|35|Kropywnycki/Kropyvnytskyi:219@48.508,32.262|870,90|grain 3,uran 8,food 1.6,mach 1.5|uran .7,coal .0
LVI|Lwów|Lviv Oblast|46|Lwów/Lviv:720|2600,105|soft 1.8,furn 1.7,clo 1.5,hosp 1.6,coal 1,freight 1.4,gas .8,parts 1.6,meat 1.3|coal .08,gas .04,oil .1
MYK|Mikołajów|Mykolaiv Oblast|48|Mikołajów/Mykolaiv:410|950,85|grain 2.4,pnuc 6,tre 5,freight 1.3,alu 3,mach 1.3|
ODE|Odessa|Odesa Oblast|51|Odessa/Odesa:1000|2250,95|freight 3,grain 1.6,refi 1.5,hosp 1.4,hort 1.4,smug 1.8,retail 1.3,fish 4|
POL|Połtawa|Poltava Oblast|53|Połtawa/Poltava:275|1330,145|gas 6,oil 5,iron 5,grain 2,refi 2,car 3,food 1.4,tre 2.4|gas .5,oil .5,iron .25
RIV|Równe|Rivne Oblast|56|Równe/Rivne:240|1130,75|pnuc 7,fert 4,saw 2.6,fore 3,cem 2,furn 1.5,glass 1.6|
SUM|Sumy|Sumy Oblast|59|Sumy:250|980,70|grain 2.4,oil 3,gas 1,mach 2,fert 2,meat 1.4|oil .15,gas .02
TER|Tarnopol|Ternopil Oblast|61|Tarnopol/Ternopil:225|1030,72|grain 2.2,food 1.7,parts 1.5,hort 1.4|
KHA|Charków|Kharkiv Oblast|63|Charków/Kharkiv:1250|2250,92|gas 6,mach 2.4,eleq 2.4,soft 1.3,arms 2,pharma 2,grain 1.3,pgas 1.6,tob 2|gas .4,oil .05
KHE|Chersoń|Kherson Oblast|65|Chersoń/Kherson:70|650,35|hort 4,grain 2.6,rice 8,food 1.5|
KHM|Chmielnicki|Khmelnytskyi Oblast|68|Chmielnicki/Khmelnytskyi:275|1230,85|pnuc 5,grain 2,cem 2.6,clo 1.6,food 1.4,live 1.5|
CHK|Czerkasy|Cherkasy Oblast|71|Czerkasy/Cherkasy:270|1160,90|fert 7,live 2.4,meat 2.6,grain 2,food 1.6|
CHN|Czernihów|Chernihiv Oblast|74|Czernihów/Chernihiv:280|930,75|grain 2.6,oil 3,tob 3,bev 2,saw 1.6,paper 1.6|gas .01
CHV|Czerniowce|Chernivtsi Oblast|77|Czerniowce/Chernivtsi:265|900,65|hort 1.8,clo 2,saw 1.8,retail 1.3,smug 2|
DNI|Dniepr (Dniepropietrowsk)|Dnipropetrovsk Oblast|12|Dniepr/Dnipro:970|3000,120|iron 6,steel 5,coal 4,adva 3,mach 1.5,nonf 3,petro 1.5,fin 1.2,nfuel 5,ti 1|iron .75,coal .75,ti .3,uran .3,agg .1
ZAP|Zaporoże|Zaporizhzhia Oblast|23|Zaporoże/Zaporizhzhia:700|1300,72|steel 4,aero 5,ti 1,alu 4,eleq 3,mach 1.7,grain 1.7,car 2|
DON|Obwód doniecki|Donetsk Oblast|14|Donieck/Donetsk:900|2400,18|coal 4,steel 2,pcoal 2,mach 1.4|coal .16,salt 1
LUH|Obwód ługański|Luhansk Oblast|09|Ługańsk/Luhansk:400|1500,5|coal 3,steel 1.5,tre 2,fert 1.5|
CRI|Krym|Crimea|RUS.43,RUS.40|Symferopol/Simferopol:340|2350,6|hosp 3,hort 2,tre 2,bev 2|
"""
R["GBR"] = """
NE|Anglia Północno-Wschodnia|North East England|r:North East|Newcastle upon Tyne/Newcastle:310|2740,73|car 3.5,petro 2.2,parts 2,pnuc 2,pharma 1.4,renew 2.6,tre 1.3|oil .04
NW|Anglia Północno-Zachodnia|North West England|r:North West,IMN.*|Manchester:2850|7650,87|aero 2.2,adva 2.4,petro 2,refi 2.4,pharma 1.6,pnuc 2,car 1.4,nfuel 6,soft 1.1,paper 1.6|gas .04,salt .8
YH|Yorkshire i Humber|Yorkshire and the Humber|r:Yorkshire and the Humber|Leeds:830|5600,79|steel 4,refi 4.2,food 1.6,furn 1.6,glass 2,text 1.8,mach 1.3,renew 2.4,freight 1.2|gas .15,salt .2
EM|Midlandy Wschodnie|East Midlands|r:East Midlands|Nottingham:330|4980,79|aero 2.4,mach 1.5,food 1.7,car 1.2,clo 2,freight 1.6,grain 1.8,tre 1.6|agg .3
WM|Midlandy Zachodnie|West Midlands|r:West Midlands|Birmingham:2650|6100,83|car 4.2,parts 2.8,mach 1.4,metal 1.4,food 1.2,glass 1.4|
EE|Anglia Wschodnia|East of England|r:East|Cambridge:148|6480,94|pharma 1.8,res 2.2,grain 2.4,med 1.5,soft 1.3,freight 1.3,car .8|gas .12,oil .02
LND|Londyn|London|r:Greater London|Londyn/London:9050|9050,178|fin 2.6,biz 1.6,soft 1.7,media 2.2,re 1.3,car .2,steel .1,mach .3,pharma .4,hosp 1.2|
SE|Anglia Południowo-Wschodnia|South East England|r:South East,JEY.*,GGY.*,GIB.*,BMU.*,CYM.*,VGB.*,AIA.*,MSR.*,TCA.*,SHN.*,FLK.*,PCN.*|Southampton:255|9500,107|soft 1.7,refi 3,pharma 1.6,med 1.5,car 1.5,freight 1.1,hort 1.5,adva 1.2,tre 1.3|oil .02
SW|Anglia Południowo-Zachodnia|South West England|r:South West|Bristol:480|5860,90|aero 3.2,adva 2.2,live 2,hosp 1.4,meat 1.5,tre 1.6,arms 1.6,med 1.2|agg .3,li 1,ti .5
WLS|Walia|Wales|r:East Wales,r:West Wales and the Valleys|Cardiff:375|3190,73|steel 4,live 2.4,refi 3,aero 2.2,chip 2.4,parts 1.6,pub 1.3|coal .4
SCT|Szkocja|Scotland|r:Eastern,r:Highlands and Islands,r:North Eastern,r:South Western|Glasgow:640|5540,95|oil 9,gas 5,bev 5,fish 6,pren 3,fin 1.1,tre 2,fore 5,pnuc 1.6,live 1.6,refi .6|oil .92,gas .69,coal .6,gold .2
NIR|Irlandia Północna|Northern Ireland|r:Northern Ireland|Belfast:350|1930,81|live 2.8,meat 2.8,aero 2.4,bev 1.2,pub 1.4,mach 1.3|gold .8
"""
R["USA"] = """
NNE|Nowa Anglia Północna|Northern New England|ME,NH,VT|Manchester (New Hampshire)/Manchester:117@42.990,-71.463|3463,84|fore 3,paper 3,saw 1.8,hosp 1.4,fish 4,arms 2,chip 1.5,tre 2|
MA|Massachusetts|Massachusetts|MA|Boston:4900|7150,121|pharma 2.2,res 3,edu 1.7,soft 1.5,med 2,adva 1.6,fin 1.4,fish 2.5|
SNE|Connecticut i Rhode Island|Connecticut and Rhode Island|CT,RI|Hartford:1210|4800,105|aero 4,adva 3,fin 1.9,tre 4,med 1.4|
NY|Nowy Jork|New York|NY|Nowy Jork/New York:19500|19900,132|fin 3,media 2.2,biz 1.4,re 1.2,soft 1.2,chip 1.2,clo 1.7,live .6,steel .4|salt .05,ti .2
NJ|New Jersey|New Jersey|NJ|Newark:305|9550,97|pharma 2.8,freight 1.6,refi 1.4,petro 1.4,hchem 2.2,biz 1.3|
PA|Pensylwania|Pennsylvania|PA|Filadelfia/Philadelphia:6250|13100,87|gas 3,coal 3,steel 2.2,pharma 1.6,health 1.2,edu 1.3,food 1.2,pnuc 1.7,tre 1.6|gas .19,coal .08
MDD|Maryland, Delaware i Waszyngton|Maryland, Delaware and Washington DC|MD,DE,DC|Waszyngton/Washington:6400|8040,113|pub 2.4,biz 1.4,res 2,pharma 1.5,soft 1.3,edu 1.3,adva 1.2|
VA|Wirginia|Virginia|VA|Richmond:1350|8870,94|soft 2,pub 1.8,adva 1.7,tre 3,tele 1.8,coal 1.4,tob 4,biz 1.4|coal .02,ti .6
KYW|Kentucky i Wirginia Zachodnia|Kentucky and West Virginia|KY,WV|Louisville:1370|6378,71|coal 9,car 2.6,parts 2.4,bev 3,alu 4,gas 2.2,appl 3,freight 1.6,pcoal 2.6,steel 1.7|coal .22,gas .08
NC|Karolina Północna|North Carolina|NC|Charlotte:2830|11200,84|fin 1.4,text 3,furn 3,pharma 1.8,tob 6,live 1.7,meat 1.5,bat 1.5,pnuc 1.7|salt .1,li .5
SC|Karolina Południowa|South Carolina|SC|Greenville:975|5570,70|car 3,parts 2.4,pnuc 3.5,text 3.5,aero 2.2,bat 2.6,paper 1.8,steel 1.4|
GA|Georgia|Georgia|GA|Atlanta:6350|11300,89|pass 2,freight 1.4,text 3,paper 2,fore 2,live 1.6,meat 1.6,soft 1.2,bat 3,car 1.3,adva 1.4,pnuc 1.7|ti .2
FL|Floryda|Florida|FL|Miami:6300|23800,82|hosp 1.6,re 1.3,hort 1.7,salt 3,fert 3.5,aero 1.4,adva 1.4,health 1.1,car .1,smug 1.6,steel .4|salt .6
AL|Alabama|Alabama|AL|Birmingham:1190|5190,68|car 3.4,aero 2.6,adva 2.6,steel 3,tre 2.4,paper 2,coal 1.8,parts 2,meat 1.5,pnuc 1.8|coal .02
MS|Missisipi|Mississippi|MS|Jackson:615|2945,59|car 2.6,tre 3.4,meat 2,furn 2.6,refi 2.2,cash 2.6,fore 2.4,adva 1.4|oil .003
TN|Tennessee|Tennessee|TN|Nashville:2150|7300,86|car 3,parts 2.6,freight 1.7,health 1.3,pnuc 2,hosp 1.2,media 1.3,nfuel 3,appl 2|ni .25
OH|Ohio|Ohio|OH|Columbus:2230|11900,85|steel 2.8,car 2,parts 2.6,aero 1.9,appl 2.6,gas 1.7,hchem 1.8,mach 1.5,arms 1.8,alu 1.4,refi 1.2|gas .055,coal .01,salt .08
MI|Michigan|Michigan|MI|Detroit:4400|10150,79|car 6,parts 5,mach 1.7,furn 2,arms 1.3,bat 3,food 1.2|iron .2,ni .15,salt .05
IN|Indiana|Indiana|IN|Indianapolis:2170|6960,86|steel 5,car 3.2,parts 3.2,pharma 3.2,med 2.4,alu 2.4,grain 1.6,mach 1.5,refi 1.3|coal .04
IL|Illinois|Illinois|IL|Chicago:9400|12720,100|fin 1.5,mach 1.8,grain 2,food 1.5,pnuc 3,refi 1.7,freight 1.5,coal 1.6,biz 1.3,hchem 1.4|coal .07
WI|Wisconsin|Wisconsin|WI|Milwaukee:1570|5980,86|live 2.4,meat 3,paper 3.6,mach 2.6,bev 1.4,food 1.7,eleq 2,med 1.5|agg .1
MN|Minnesota|Minnesota|MN|Minneapolis:3750|5830,98|iron 9,med 3.4,meat 1.8,live 1.8,grain 2.4,health 1.3,food 1.6,retail 1.3|iron .78
IA|Iowa|Iowa|IA|Des Moines:760|3250,93|grain 7,live 4.6,meat 3.6,mach 2,food 2.6,pren 2.4,fert 3,fin 1.3|
MO|Missouri|Missouri|MO|Saint Louis/St. Louis:2800|6270,82|car 1.7,adva 2.4,nonf 2,live 1.6,grain 1.7,bev 1.7,pcoal 2.4,food 1.4,metal 1.6|ni .1,co .3
DAK|Dakota Północna i Południowa|North and South Dakota|ND,SD|Fargo:270|1730,102|oil 6,grain 8,live 3.6,coal 3,gas 2.4,pren 3,pcoal 3|oil .09,gas .03,coal .05,gold .04
NEK|Nebraska i Kansas|Nebraska and Kansas|NE,KS|Omaha:1000|4990,94|aero 3.6,grain 5,live 5,meat 5,food 1.7,fin 1.2,pren 1.8,refi 1.4,fert 2|oil .006
OK|Oklahoma|Oklahoma|OK|Oklahoma City:1500|4110,72|oil 4,gas 5,refi 1.8,live 2.4,pren 2.4,aero 1.3,pgas 1.6,fert 3|oil .03,gas .065
AR|Arkansas|Arkansas|AR|Little Rock:765|3100,68|rice 9,meat 3.4,live 2.4,retail 1.6,steel 3,paper 2,fore 2.4,cash 2|gas .008,baux 1
LA|Luizjana|Louisiana|LA|Nowy Orlean/New Orleans:965|4600,81|refi 7,petro 8,gas 3.4,oil 2,freight 1.6,fish 3,fert 6,tre 2.4,cash 2|gas .1,oil .06,salt .05
TX|Teksas|Texas|TX|Houston:7800|31800,100|oil 4.6,gas 2.8,refi 4,petro 4,chip 1.8,soft 1.2,elec 2,pren 1.8,aero 1.4,car 1.1,live 1.6,cash 3,freight 1.3,constr 1.3,steel 1.2,adva 1.4,fert 1.4|oil .43,gas .28,coal .03,uran .2
CO|Kolorado|Colorado|CO|Denver:3050|6000,104|oil 2,gas 1.8,aero 1.6,soft 1.4,adva 1.6,bev 1.6,hosp 1.3,nonf 1.4,gold 2|oil .035,gas .045,coal .02,gold .07
MTW|Montana i Wyoming|Montana and Wyoming|MT,WY|Billings:190|1732,81|coal 9,oil 3,gas 3,live 4,uran 8,salt 6,pcoal 4,grain 2.6,hosp 1.4|coal .43,oil .03,gas .03,uran .6,cu .02,gold .1,salt .03
IDU|Idaho i Utah|Idaho and Utah|ID,UT|Salt Lake City:1300|5580,86|soft 1.4,nonf 5,metal 5,chip 3,fert 3.4,adva 1.7,med 1.6,fin 1.3,live 1.8,gold 2|cu .09,gold .05,salt .04,coal .015,gas .006,oil .012,ni .05,co .5
NM|Nowy Meksyk|New Mexico|NM|Albuquerque:925|2130,74|oil 7,gas 4,nfuel 6,res 2.4,nonf 2,live 2|oil .155,gas .09,cu .06,coal .02
AZ|Arizona|Arizona|AZ|Phoenix:5200|7650,85|nonf 8,chip 7,adva 3,aero 2,metal 5,pnuc 1.8,constr 1.4,re 1.1,hosp 1.2,smug 2|cu .7,agg .1
NV|Nevada|Nevada|NV|Las Vegas:2400|3300,92|hosp 4,gold 9,bat 6,bmat 5,crit 7,pren 1.4|gold .68,li .5,cu .05
CA|Kalifornia|California|CA|Los Angeles:12700|39400,120|soft 2.4,chip 2.6,elec 2.6,media 2.4,hort 3.6,refi 1.4,med 1.4,adva 1.4,aero 1.2,res 1.7,pharma 1.3,bev 1.6,rice 4,pren 1.4,clo 1.8,oil .5|oil .024,gas .003,ree 1,gold .02,agg .15
OR|Oregon|Oregon|OR|Portland:2560|4270,88|chip 7,saw 5,fore 5,hort 1.6,elec 1.8,pren 1.8,clo 1.7,paper 1.6|
WA|Waszyngton (stan)|Washington State|WA|Seattle:4100|8000,122|aero 6,soft 2.6,hort 2,pren 2.4,fish 3,saw 2,refi 1.8,tre 1.8,retail 1.5,adva 1.2,alu 1.6|gold .02
AK|Alaska|Alaska|AK|Anchorage:400|742,110|oil 6,fish 9,gold 6,nonf 7,pub 1.6,car .05,freight 1.6|oil .032,gas .01,ni .45,gold .12
HI|Hawaje i Pacyfik|Hawaii and Pacific Islands|HI,GUM.*,MNP.*,ASM.*|Honolulu:1000|1660,88|hosp 2.8,pub 1.7,car .05,mach .05,fish 3,steel .05|
PR|Portoryko i Wyspy Dziewicze|Puerto Rico and Virgin Islands|PRI.*,VIR.*|San Juan:2050|3300,42|pharma 6,med 4,hosp 1.4,bev 2,car .05|
"""
R["CHN"] = """
BJ|Pekin|Beijing|BJ|Pekin/Beijing:21830|21830,238|soft 3,fin 1.9,res 3.4,media 3,pub 1.6,chip 2.4,biz 1.9,elec 1.1,car 1,pharma 1.4,grain .1|
TJ|Tiencin|Tianjin|TJ|Tiencin/Tianjin:13640|13640,138|oil 3,petro 2,freight 1.8,car 1.7,steel 1.8,aero 3,elec 1.1,refi 1.4|oil .16,gas .015
HE|Hebei|Hebei|HE|Shijiazhuang:11200|73780,67|steel 4,iron 5,car 1.1,hort 1.5,glass 1.7,parts 1.2,meat 1.4,oil .8|iron .42,coal .01,oil .025,gas .003,gold .03
SX|Shanxi|Shanxi|SX|Taiyuan:5400|34460,77|coal 6,steel 1.8,alu 2,pcoal 1.8,gas 2,baux 5,metal 1|coal .275,gas .065,baux .2,iron .05,cu .03
NM|Mongolia Wewnętrzna|Inner Mongolia|NM|Hohhot:3600|23880,115|coal 6,crit 6,alu 4,pcoal 3,pren 2.4,live 3,meat 2.6,gas 2,metal 1.6,steel 1.1|coal .265,ree .68,gas .13,cu .09,iron .05,ni .2,gold .06,li .05
LN|Liaoning|Liaoning|LN|Shenyang:9200|41550,81|steel 2.6,refi 2.8,tre 3.6,mach 1.6,car 1.4,aero 1.8,petro 1.8,fish 2,iron 3|iron .22,oil .05,coal .006,gold .02
JL|Jilin|Jilin|JL|Changchun:9100|23170,64|car 4,grain 2.6,tre 3,pharma 1.5,rice 1.5,fore 2|oil .02,gas .01,coal .002,gold .02
HL|Heilongjiang|Heilongjiang|HL|Harbin:9800|30290,57|grain 4,rice 4,oil 4,mach 1.2,coal 1.2,live 1.7,fore 2.6,aero 1.8|oil .14,gas .025,coal .014,cu .03
SH|Szanghaj|Shanghai|SH|Szanghaj/Shanghai:24800|24800,227|fin 2.6,chip 3.4,car 1.6,freight 2,biz 2,tre 2,pharma 1.8,aero 3,soft 1.6,steel 1.1,res 1.6,grain .05|
JS|Jiangsu|Jiangsu|JS|Nankin/Nanjing:9550|85260,168|chip 1.8,elec 1.7,petro 1.3,renew 2,text 1.7,mach 1.7,eleq 1.6,med 1.8,steel 1.2,tre 1.7,rice 1.3,bat 1.6,pharma 1.4|oil .007,salt .0
ZJ|Zhejiang|Zhejiang|ZJ|Hangzhou:12600|66700,141|soft 1.4,text 2.2,clo 2,retail 1.4,eleq 1.5,renew 1.5,refi 1.6,petro 1.6,mach 1.3,car 1.2,appl 1.5,fish 1.8,cfeit 1.5|
AH|Anhui|Anhui|AH|Hefei:10000|61230,86|car 1.8,appl 2.4,renew 1.8,chip 1.2,coal .7,metal 2,cem 1.8,rice 1.8,grain 1.4|coal .024,cu .06,iron .03
FJ|Fujian|Fujian|FJ|Fuzhou:8500|41930,144|clo 2.6,text 1.8,bat 3.6,fish 3,glass 1.5,elec 1.1,metal 1.7,fore 1.6,pnuc 2,hort 1.2|gold .05,coal .001
JX|Jiangxi|Jiangxi|JX|Nanchang:6700|45020,79|metal 3,nonf 2.4,rice 2.2,crit 3.6,bmat 2.6,elec 1.2,renew 1.4|cu .11,li .35,ree .1,ti .03
SD|Szantung|Shandong|SD|Qingdao:10400|100800,102|refi 3.6,petro 2.2,hort 1.7,alu 2.6,gold 2,fish 1.8,food 1.5,grain 1.4,paper 1.8,text 1.4,appl 1.7,tre 1.3,oil 1.4,mach 1.2|gold .16,oil .105,coal .018,iron .06,gas .002,ree .02
HA|Henan|Henan|HA|Zhengzhou:13100|97850,68|grain 2.2,elec 1.4,food 1.8,meat 1.8,alu 1.4,live 1.5,car .9,cem 1.2,gold 1.4|coal .022,gold .12,baux .16,oil .01,ti .02
HB|Hubei|Hubei|HB|Wuhan:13800|58340,107|car 1.7,chip 1.8,tele 1.2,fert 2.4,pren 2,steel 1.1,rice 1.7,salt 3,med 1.2,tre 1.3|salt .45,oil .003,cu .05,iron .04
HN|Hunan|Hunan|HN|Changsha:10600|65390,85|mach 1.7,tre 2.4,rice 2.4,metal 1.7,tob 2,nonf 1.4,live 1.5,media 1.3|ni .1,gold .05,coal .002,li .05
GD|Guangdong|Guangdong|GD|Kanton/Guangzhou:18800|127800,116|elec 3.2,appl 2.6,soft 1.5,bat 1.8,car 1.5,refi 1.2,furn 1.8,med 1.5,clo 1.4,chip 1.2,oil .6,cfeit 2.4,petro 1.1|oil .1,gas .055,ti .1,ree .05
GX|Kuangsi|Guangxi|GX|Nanning:8900|50130,60|cash 6,alu 2.6,baux 6,metal 1.8,car 1,hort 2,fore 2,smug 1.7|baux .4,ni .08,ree .05,coal .001,ti .02
HI|Hajnan|Hainan|HI|Haikou:3000|10480,80|hosp 2.6,cash 4,refi 1.4,hort 2.4,fish 3,retail 1.4,car .1|ti .1
CQ|Chongqing|Chongqing|CQ|Chongqing:22000|31900,105|car 2.6,elec 2,parts 1.8,tre 1.4,appl 1.3,gas .7|gas .055
SC|Syczuan|Sichuan|SC|Chengdu:21400|83640,81|gas 2.6,elec 1.4,pren 2.8,bev 2.6,chip 1.1,crit 2,aero 1.8,adva 2,live 1.6,rice 1.5,nonf 1,bmat 2|gas .28,li .25,ti .5,ree .08,cu .02,iron .04,coal .005,salt .1
GZ|Kuejczou|Guizhou|GZ|Guiyang:6400|38600,61|bev 5,coal 1,baux 5,alu 1.6,fert 2,tob 3,salt 3,tele 1.6|coal .035,baux .15,salt .25,gold .03,gas .003
YN|Junnan|Yunnan|YN|Kunming:8600|46550,71|tob 6,metal 2.6,nonf 3,pren 2.8,alu 2.8,cash 4,hort 1.4,smug 2.4,dlab 2,hosp 1.3|cu .1,ni .2,coal .014,salt .15,ti .07,baux .03,gold .05
XZ|Tybet|Tibet|XZ|Lhasa:900|3700,78|nonf 4,live 3,pub 2.6,constr 2.6,crit 3,hosp 1.6,mach .05,car .05|cu .25,li .1
SN|Shaanxi|Shaanxi|SN|Xi'an:13100@34.27,108.94|39530,94|coal 4,oil 3.2,gas 3,chip 2.4,aero 4,refi 1.2,adva 3,hort 1.4,res 1.5|coal .165,oil .12,gas .145,gold .05,ti .05,ni .1
GS|Gansu|Gansu|GS|Lanzhou:4400|24580,55|metal 4,nonf 3,refi 1.7,pren 2.2,alu 1.6,hort 1.4,oil 1.3|cu .04,ni .15,co 1,coal .014,oil .055,gas .003,gold .05
QH|Qinghai|Qinghai|QH|Xining:2500|5930,70|salt 8,pren 3.6,crit 5,alu 3.6,fert 5,live 2.4,gas 1.7|gas .025,li .15,salt .05,ni .1,coal .002,oil .011,cu .02
NX|Ningxia|Ningxia|NX|Yinchuan:2900|7290,79|coal 3,petro 2,pcoal 2.4,alu 2.4,pren 2.4,live 2.4,meat 1.8|coal .021,gas .001
XJ|Sinciang|Xinjiang|XJ|Urumczi/Urumqi:4100|26230,82|cash 9,oil 6,gas 4,coal 3.4,alu 3,text 1.6,pcoal 2,pren 1.8,live 2,hort 1.6,refi 1.4|oil .155,gas .16,coal .115,cu .07,li .05,gold .04,ni .05,uran .6
HK|Hongkong i Makau|Hong Kong and Macau|HKG.*,MAC.*|Hongkong/Hong Kong:7500|8210,390|fin 4,hosp 3,freight 2.4,retail 1.6,biz 1.9,re 1.8,steel .05,car .05,grain .05,mach .1,coal .05|
"""
R["IND"] = """
JK|Dżammu i Kaszmir z Ladakhiem|Jammu, Kashmir and Ladakh|JK,LA,KAS.*|Śrinagar/Srinagar:1700|14000,72|hort 2.4,hosp 1.8,pub 1.7,text 1.2,pren 3|
HIM|Himaćal Pradeś i Uttarakhand|Himachal Pradesh and Uttarakhand|HP,UT|Dehradun:950|19550,128|pharma 5,pren 4,hosp 1.7,hort 1.8,car 1.2,fore 2|
PB|Pendżab|Punjab|PB,CH|Ludhiana:2000|32600,103|grain 3,rice 3,live 1.7,text 2,mach 1.4,meat 1.7,dlab 1.5|
HR|Hariana|Haryana|HR|Faridabad:1900|31300,165|car 4.5,parts 3.5,soft 1.6,grain 2,live 1.8,refi 1.6,rice 1.5,appl 1.6|
DL|Delhi|Delhi|DL|Delhi:33000|22500,235|fin 1.9,biz 1.8,retail 1.7,media 2.2,pub 1.8,soft 1.5,clo 1.3,edu 1.4,grain .05|
UP|Uttar Pradeś|Uttar Pradesh|UP|Lucknow:3900|240000,50|cash 2.8,elec 2.4,grain 1.7,live 1.6,meat 1.8,clo 1.2,glass 1.6,food 1.4,pcoal 1.6,arms 2|coal .02
RJ|Radżasthan|Rajasthan|RJ|Dżajpur/Jaipur:4200|83500,82|nonf 5,metal 3,oil 5,pren 2.4,cem 2.4,live 1.8,grain 1.4,salt 3,text 1.4,hosp 1.3|ni .9,cu .5,oil .2,gas .06,salt .8,agg .15,coal .01
GJ|Gudżarat|Gujarat|GJ,DH|Ahmadabad/Ahmedabad:8700|74000,160|refi 4,petro 3.6,pharma 2.2,text 2.2,tre 2,freight 1.8,cash 2,salt 3,fert 2.4,chip 6,car 1.5,glass 2.4,steel 1.2|oil .17,gas .05,coal .012,baux .08
MP|Madhja Pradeś|Madhya Pradesh|MP|Indore:3400|89000,70|grain 2,cash 1.4,nonf 2,coal 1.8,cem 1.8,pcoal 1.8,hort 1.2|coal .15,cu .45,salt .15
CT|Chhattisgarh|Chhattisgarh|CT|Raipur:1700|31000,76|coal 5,steel 4,iron 5,alu 4,pcoal 4,rice 2.4,baux 2,cem 1.8|coal .2,iron .17,baux .05
BR|Bihar|Bihar|BR|Patna:2600|130700,33|rice 1.6,hort 1.4,grain 1.3,retail 1.3,tob 1.4,refi 1.2,constr 1.4,car .1|gold .1
JH|Dżharkhand|Jharkhand|JH|Ranchi:1550|40500,55|coal 6,steel 5,iron 5,parts 1.4,mach 1.6,uran 9,pcoal 1.8,nonf 1.6|coal .2,iron .1,uran .7,cu .05,baux .08
WB|Bengal Zachodni i Sikkim|West Bengal and Sikkim|WB,SK|Kalkuta/Kolkata:15600|100300,78|rice 1.8,text 1.6,steel 1.7,cash 2,fish 2,coal 1,clo 1.3,tre 1.6,petro 1.4,refi 1.2,pharma 1.2|coal .04
AS|Asam|Assam|AS|Guwahati:1250|36200,68|cash 4,oil 5,refi 1.8,gas 2.4,rice 1.8,fish 1.6|oil .15,gas .1
NES|Północny Wschód Indii|North-East India|AR,ML,MN,MZ,NL,TR|Imphal:550|16000,72|pub 1.9,cash 2,gas 3,smug 3,fore 2.4,pren 2,dcrop 2.4|gas .06,oil .005
OR|Orisa|Odisha|OR|Bhubaneswar:1300|46800,82|alu 7,steel 5,iron 9,coal 4,baux 9,rice 1.8,pcoal 1.8,fish 1.4,metal 1.6|coal .23,iron .54,baux .74,ti .3,ree .3
MH|Maharasztra i Goa|Maharashtra and Goa|MH,GA|Mumbaj/Mumbai:21700|130100,145|fin 2.4,car 2,media 2.6,pharma 1.9,cash 2,refi 1.6,petro 1.6,biz 1.6,soft 1.3,elec 1.2,oil 2.4,gas 3|oil .4,gas .5,coal .065,baux .03
TG|Telangana|Telangana|TG|Hajdarabad/Hyderabad:11100|38500,178|soft 3,pharma 4,biz 1.6,adva 3,coal 1.6,cash 1.8,rice 1.8|coal .07
AP|Andhra Pradeś|Andhra Pradesh|AP|Visakhapatnam:2400|53600,122|fish 6,rice 2,pharma 1.8,car 1.4,refi 1,steel 1.2,hort 2.2,tob 2,fert 1.6|oil .015,gas .06,ti .1,uran .3,baux .02,ree .4
KA|Karnataka|Karnataka|KA|Bengaluru/Bangalore:14000|69000,168|soft 3.6,aero 6,elec 1.6,biz 1.5,steel 1.6,gold 8,cash 2,res 1.8,clo 1.3,mach 1.3,adva 2|iron .19,gold .9
TN|Tamilnadu|Tamil Nadu|TN,PY,AN|Ćennaj/Chennai:12000|79300,165|car 3.4,parts 2.6,elec 3,text 3,clo 2.4,mach 1.6,pren 1.9,pnuc 3,soft 1.4,refi .9,fish 1.5|oil .008,gas .05,ti .3,coal .003
KL|Kerala|Kerala|KL,LD|Koczin/Kochi:3500|36100,138|hosp 2,cash 3,fish 3,refi 1.3,health 1.5,tre 2,gold .1,coal .05|ti .3,ree .3
"""
R["JPN"] = """
HOK|Hokkaido|Hokkaido|01|Sapporo:1970|5020,87|live 4,meat 2.6,fish 4,grain 5,fore 3,paper 2.4,hosp 1.4,food 1.8,chip 1.2|gas .15,coal 1,gold .05
TOH|Tohoku|Tohoku|02,03,04,05,06,07|Sendai:1095|8200,90|rice 3,elec 1.7,chip 1.6,fish 2.4,med 1.5,pren 1.6,pcoal 1.6,hort 1.8|oil .3,gas .15,agg .2
KIT|Kita-Kanto i Koshin|Northern Kanto and Koshin|08,09,10,19,20|Utsunomiya:515|9340,97|car 1.8,mach 1.7,elec 1.9,med 1.8,hort 2.4,pharma 1.4,appl 1.8,nfuel 3|
TOK|Wielkie Tokio|Greater Tokyo|11,12,13,14|Tokio/Tokyo:37000|37000,113|fin 1.9,soft 2.1,biz 1.6,media 2.3,refi 1.7,petro 1.4,steel 1,res 1.5,chip .6,car .6|gas .2,salt .4
HOR|Hokuriku i Niigata|Hokuriku and Niigata|15,16,17,18|Niigata:775|4890,94|rice 3.4,pharma 1.8,text 3,alu 3,mach 1.6,chip 1.4,pnuc 3|oil .6,gas .45
TKA|Tokai (Nagoja)|Tokai (Nagoya)|21,22,23,24|Nagoja/Nagoya:9500|14580,113|car 3.6,parts 3.2,aero 3,mach 1.6,glass 2,steel 1.3,chip 1.7,paper 1.5,eleq 1.5|
KIN|Kansai|Kansai|25,26,27,28,29,30|Osaka:18900|20100,93|pharma 1.6,bat 2.6,elec 1.4,mach 1.3,steel 1.4,petro 1.1,appl 1.5,hosp 1.2,pnuc 1.6,tre 1.3|
CGK|Chugoku|Chugoku|31,32,33,34,35|Hiroszima/Hiroshima:1180|7000,93|car 2.2,steel 2.6,petro 2.6,tre 2.8,refi 2,chip 1.3,cem 2,pnuc 1.2|agg .2
SHI|Sikoku|Shikoku|36,37,38,39|Matsuyama:500|3510,86|tre 4,paper 3.4,metal 4,hort 2.2,refi 1.3,pharma 1.4,pnuc 2,text 1.6|
KYU|Kiusiu|Kyushu|40,41,42,43,44,45,46|Fukuoka:2600|12450,83|chip 2.8,car 1.7,steel 1.6,live 3,hort 1.8,tre 1.8,pnuc 3.6,cem 2,refi .8,adva 1.4|gold .95,agg .2
OKI|Okinawa|Okinawa|47|Naha:315|1465,68|hosp 2.4,pub 1.6,cash 9,constr 1.5,car .05,steel .05|gas .05
"""
R["KOR"] = """
SEO|Seul i region stołeczny|Seoul Capital Area|11,28,41|Seul/Seoul:26000|26300,103|soft 1.7,fin 1.5,chip 1.6,media 1.7,biz 1.4,res 1.3,pass 1.4,pharma 1.4,refi .3,steel .5|
GAN|Gangwon|Gangwon|42|Wonju:365|1510,87|cem 7,hosp 1.8,fore 3,coal 4,med 2,pcoal 1.6|coal 1,agg .3,gold .5
CHC|Chungcheong|Chungcheong|30,43,44,50|Tedzon/Daejeon:1440|5650,113|chip 1.8,elec 1.6,res 2.6,refi 2,petro 2.4,steel 1.6,bat 2.6,car 1.2,pcoal 2.6,pharma 1.5,pub 1.4|
JLB|Jeolla|Jeolla|29,45,46|Gwangju:1420|4900,88|petro 3,refi 3.4,steel 2,rice 3,fish 2.4,car 1.4,pren 2.4,pnuc 2.6,appl 1.8,tre 1.4|gold .5,agg .3
GSB|Tegu i Gyeongsang Północny|Daegu and North Gyeongsang|27,47|Tegu/Daegu:2360|4860,84|steel 3.6,elec 1.4,text 3.4,parts 1.9,pnuc 3.6,bmat 4,hort 1.7,mach 1.3|
BUS|Pusan, Ulsan i Gyeongsang Południowy|Busan, Ulsan and South Gyeongsang|26,31,48|Pusan/Busan:3250|7500,94|tre 5,car 2.6,parts 2,refi 2.6,petro 2.4,aero 5,adva 2.6,mach 1.9,freight 1.7,fish 2,metal 2.6|
JEJ|Czedżu|Jeju|49|Jeju:490|668,74|hosp 3.2,hort 4.6,fish 3,car .05,steel .05|
"""
R["PRK"] = """
PYO|Pjongjang|Pyongyang|01|Pjongjang/Pyongyang:3100|3458,172|steel .05,cem .05,fert .05,metal .05|coal .128
SPY|Pjongan Południowy i Nampo|South Pyongan and Nampo|02|Nampo:407|4646,93|steel .75,cem 2.25,fert 2.8,metal .05|coal .523,ni .061
NPY|Pjongan Północny i Czagang|North Pyongan and Chagang|03,04|Sinujdżu/Sinuiju:399|4633,88|steel .75,cem .05,fert .05,metal .05|coal .085,iron .116,gold .7
HWA|Hwanghe i Kesong|Hwanghae and Kaesong|05,06|Kesong/Kaesong:342|5249,89|steel 1.4,cem 1.4,fert .05,metal .05|iron .186,ni .133
HAM|Hamgjong Południowy i Kangwon|South Hamgyong and Kangwon|07,08|Hamhung:853|5210,89|steel .05,cem .84,fert 3.1,metal 5.7|coal .106,ni .806
NHA|Hamgjong Północny i Rjanggang|North Hamgyong and Ryanggang|09,10,13|Czongdzin/Chongjin:741|3493,86|steel 4.6,cem 2.16,fert .05,metal .05|coal .158,iron .698,cu 1,gold .3
"""
R["TWN"] = """
TPE|Tajpej i północ|Taipei and the North|TPE,TPQ,KEE|Tajpej/Taipei:6820|6820,125|fin 2,soft 2,media 2,biz 1.7,re 1.15,retail 1.4,tele 1.6,freight 1.4,pass 1.6,pub 1.2,hosp 1,elec .95,chip .15,edu 1.1,pharma 1.2,refi .05,steel .3,petro .1,mach .6|agg .1,gold 1
HSQ|Hsinchu, Taoyuan i Miaoli|Hsinchu, Taoyuan and Miaoli|TAO,HSQ,HSZ,MIA|Hsinchu:1050|3941,121|chip 2,elec 2,advm 2.2,res 2,eleq 1.5,bat 1.6,refi 1.4,petro .8,parts 1.6,car 1.6,text 1.8,glass 1.6,arms 2.4,mach 1,pass 1.4,freight 1.2,pharma 1.4,steel .6,pgas 1.6|agg .15,oil .7,gas .9
TXG|Środek (Taizhong)|The Centre (Taichung)|TXG,CHA,NAN,YUN|Taizhong/Taichung:2867|5184,85|mach 2.6,petro 2.2,refi 2.4,chip .85,elec .4,aero 3.4,adva 2,parts 1.8,text 1.6,clo 1.4,furn 1.8,med 1.4,pcoal 2.4,rice 2.2,hort 2.2,live 2,metal 1.2,steel 1,appl 1.6|agg .25
KHH|Południe (Tainan i Kaohsiung)|The South (Tainan and Kaohsiung)|TNN,KHH,CYQ,CYI,PIF|Kaohsiung:2708|6066,83|chip 1.65,steel 3.2,petro 2,refi 1.8,tre 3.4,metal 2.4,elec .5,cem 1.2,mach 1.2,freight 1.2,pnuc 4,pcoal 1.4,rice 1.6,hort 1.9,cash 2,fish 2,live 1.8,food 1.6,text 1.2,bmat 1.8,glass 1.2|agg .25,salt 1,oil .3,gas .1
HUA|Wschód|The East|ILA,HUA,TTT|Hualian/Hualien:350|967,48|cem 7,hosp 2.6,hort 3,rice 2.6,fish 2.4,pcoal 2.6,fore 4,pub 1.6,chip .05,elec .05,steel .1,petro .05,refi .05,mach .1|agg .24
ISL|Penghu i Kinmen|Penghu and Kinmen|PEN,KIN|Magong:56|258,33|hosp 2.8,fish 5,pub 2.6,bev 5,chip .05,elec .05,steel .05,petro .05,refi .05,mach .05,car .05|agg .01
"""
R["CAN"] = """
BC|Kolumbia Brytyjska|British Columbia|BC|Vancouver:3000|5700,95|fore 3.4,saw 3.4,nonf 3,coal 5,gas 3,freight 1.4,re 1.3,media 1.6,pren 1.6,paper 2|gas .4,coal .45,cu .55,gold .13,ni .15,oil .015
AB|Alberta|Alberta|AB|Calgary:1700|5000,128|oil 7,gas 4,refi 2.4,petro 3.4,live 2.6,grain 2,pgas 2.6,fert 3,constr 1.3|oil .84,gas .57,coal .3
SK|Saskatchewan|Saskatchewan|SK|Saskatoon:360|1250,115|salt 9,uran 9,grain 7,oil 3,live 2,fert 3,pcoal 5|oil .09,gas .015,coal .22,uran 1,salt .97
MB|Manitoba|Manitoba|MB|Winnipeg:900|1500,83|grain 3,aero 1.7,live 2.4,food 1.4,pren 1.8,mach 1.3,nonf 1.4|oil .01,ni .15,cu .02,gold .04,co .15
ON|Ontario|Ontario|ON|Toronto:6900|16200,97|car 2.4,parts 2.2,fin 1.5,soft 1.4,pnuc 2.6,steel 2.2,pharma 1.5,gold 1.6,nfuel 2.4,elec 1.5,bat 2,food 1.2,nonf 1.4|gold .42,ni .35,cu .23,co .4
QC|Quebec|Quebec|QC|Montreal:4550|9100,87|alu 4,aero 3,pren 2,paper 2.6,iron 2.4,live 1.6,soft 1.2,media 1.3,gold 1.8,refi 1.1,meat 1.4,crit 3,bmat 3|iron .6,gold .3,ni .2,cu .1,ti .9,li 1,co .3
NB|Nowy Brunszwik|New Brunswick|NB|Moncton:180|860,74|refi 9,fore 3,fish 3,saw 2.6,paper 2.6,pnuc 1.7|salt .03,ti .1
NS|Nowa Szkocja i Wyspa Księcia Edwarda|Nova Scotia and Prince Edward Island|NS,PE|Halifax:490|1260,75|fish 6,tre 4,pub 1.5,hort 1.4,pcoal 3,parts 1.2|gold .01,coal .03
NL|Nowa Fundlandia i Labrador|Newfoundland and Labrador|NL|Saint John's/St. John's:225|548,100|oil 4,iron 9,fish 7,pren 2.4,nonf 3|oil .045,iron .4,ni .15,cu .1,co .15
NOR|Terytoria Północne|Northern Territories|YT,NT,NU|Whitehorse:33|134,150|gold 9,pub 2.6,nonf 4,car .05,mach .05,crit 3|gold .1,ree 1
"""
R["BRA"] = """
SP|São Paulo|São Paulo|SP|São Paulo:22800|46100,139|fin 1.8,car 1.7,aero 2.6,petro 1.7,mach 1.7,pharma 1.8,cash 2.4,soft 1.7,biz 1.4,hort 1.4,elec 1.3,refi 1.4,food 1.2,parts 1.7|gas .1,oil .07
RJ|Rio de Janeiro|Rio de Janeiro|RJ|Rio de Janeiro:13800|17200,126|oil 6.5,gas 6,refi 1.4,steel 2,tre 3,pnuc 9,media 1.7,hosp 1.4,pharma 1.2,smug 1.4|oil .87,gas .76
ES|Espírito Santo|Espírito Santo|ES|Vitória:2000|4130,93|steel 3.4,oil 2,cash 2.6,salt 1.8,paper 2,freight 1.5,iron 1.4|oil .04,gas .03
MG|Minas Gerais|Minas Gerais|MG|Belo Horizonte:6250|21400,85|iron 5,steel 3.4,cash 2.4,car 1.4,live 1.4,meat 1.3,gold 4,crit 6,cem 1.7,nonf 1.6,alu 1.6,fert 1.4|iron .44,gold .4,li 1,ni .4,salt .4,agg .2
PR|Parana|Paraná|PR|Kurytyba/Curitiba:3750|11900,105|car 2,grain 2,meat 2,live 1.7,paper 2,saw 2.4,refi 1.2,appl 1.8,mach 1.3|agg .1
SC|Santa Catarina|Santa Catarina|SC|Joinville:650|8200,117|text 4,clo 3,meat 3,appl 3.4,furn 2.4,mach 2,glass 2.4,live 1.6,eleq 2|coal .4
RS|Rio Grande do Sul|Rio Grande do Sul|RS|Porto Alegre:4150|11230,108|rice 8,mach 2,clo 2,grain 1.8,car 1.2,petro 1.6,tob 5,meat 1.7,live 1.5,arms 4,furn 1.8,refi 1.1|coal .6
MS|Mato Grosso do Sul|Mato Grosso do Sul|MS|Campo Grande:940|2920,115|grain 3,live 2.6,paper 6,meat 2.4,cash 1.8,iron .4|iron .015
MT|Mato Grosso|Mato Grosso|MT|Cuiabá:920|3880,145|grain 6,cash 4,live 3,meat 2.2,car .1,mach .3,fore 1.4|gold .12
GO|Goiás i Dystrykt Federalny|Goiás and Federal District|GO,DF|Brasília:4850|10400,148|pub 2.4,grain 1.6,meat 1.6,live 1.4,pharma 2,fin 1.3,cash 1.2,nonf 2,crit 4|ni .5,ree 1,gold .1,salt .25,ti .3,cu .1
BA|Bahia i Sergipe|Bahia and Sergipe|BA,SE|Salvador:3900|17150,55|petro 2.6,refi 1.9,cash 1.6,hosp 1.3,pren 1.7,paper 1.3,gold 1.6,car 1,uran 9|oil .008,gas .02,uran 1,gold .1,cu .05,ti .3,ni .1,salt .1
PE|Pernambuco i Alagoas|Pernambuco and Alagoas|PE,AL|Recife:4200|12780,50|cash 2.4,car 1.6,refi 1.3,tre 2,food 1.4,hosp 1.3,bev 1.6|oil .001
CE|Ceará, Rio Grande do Norte i Paraíba|Ceará, Rio Grande do Norte and Paraíba|CE,RN,PB|Fortaleza:4150|16860,45|pren 3.4,clo 2.4,text 2,hosp 1.4,steel 1.4,fish 2,hort 1.4|oil .007,gas .006,ti .1
MA|Maranhão i Piauí|Maranhão and Piauí|MA,PI|São Luís:1500|10400,42|alu 5,grain 1.6,pren 1.8,freight 1.4,live 1.4,rice 1.6|gas .03
PA|Pará, Amapá i Tocantins|Pará, Amapá and Tocantins|PA,AP,TO|Belém:2400|11100,60|iron 9,baux 9,nonf 7,alu 4,gold 3,live 2.6,fore 3,saw 2.6,pren 3,fish 1.8,cash 1.4|iron .54,baux .95,cu .85,gold .2
AM|Amazonia Zachodnia|Western Amazonia|AM,RR,AC,RO|Manaus:2350|7670,68|elec 9,tre 3,gas 1.4,live 2.2,pub 1.7,fore 2,smug 2|gas .08,oil .004,gold .08
"""
R["TUR"] = """
TR1|Stambuł|Istanbul|34|Stambuł/Istanbul:15750|N:TR1|fin 2.2,biz 1.7,clo 1.6,media 2.2,retail 1.4,pass 1.7,pharma 1.8,soft 1.8,tre 1.2,cfeit 1.6|
TR2|Marmara Zachodnia|West Marmara|59,22,39,10,17|Tekirdağ:210|N:TR2|text 3,grain 1.8,gas 4,appl 2,live 1.7,clo 1.3,pren 2,pharma 1.4|gas .1,salt .9,gold .1,coal .02
TR3|Region Egejski|Aegean|35,09,20,48,45,03,43,64|Izmir/İzmir:4500|N:TR3|refi 2,petro 2,text 1.8,hort 1.7,appl 2,hosp 1.3,tob 2,pcoal 1.7,coal 2,glass 1.4,pren 1.6|coal .4,gold .45,cu .02,salt .1,agg .2,co 1
TR4|Marmara Wschodnia|East Marmara|16,26,11,41,54,81,14,77|Bursa:2200|N:TR4|car 5.5,parts 3.4,refi 3.4,petro 2.2,steel 1.7,mach 1.6,aero 2,appl 1.8,glass 2,tre 1.8|coal .02
TR5|Anatolia Zachodnia (Ankara)|West Anatolia (Ankara)|06,42,70|Ankara:5300|N:TR5|pub 2.2,adva 4,arms 3,aero 3,grain 2,mach 1.4,soft 1.6,edu 1.3,parts 1.2|gold .05,coal .04
TR6|Region Śródziemnomorski|Mediterranean|07,32,15,01,33,31,46,80|Antalya:1350|N:TR6|hosp 2.2,hort 2.6,steel 2.8,refi .5,cash 2.6,petro 1.6,freight 1.4,pcoal 2,text 1.4,cem 1.5|coal .42,baux 1,ti 0
TR7|Anatolia Środkowa|Central Anatolia|71,68,51,50,40,38,58,66|Kayseri:1200|N:TR7|furn 3.4,grain 2,live 1.8,refi 1.6,text 1.4,arms 2.6,gold 1.6|iron .8,gold .2,ni .2,li 1
TR8|Region Czarnomorski Zachodni|West Black Sea|67,78,74,37,18,57,55,60,19,05|Samsun:740|N:TR8|coal 2.4,steel 4.4,rice 4,fore 2.6,saw 2,pcoal 2,grain 1.4|coal .09,gas .85,cu .35
TR9|Region Czarnomorski Wschodni|East Black Sea|61,52,28,53,08,29|Trabzon:330|N:TR9|cash 5,hort 1.7,fish 5,nonf 4,pren 2.6|cu .45,ni .4,gold .1
TRA|Anatolia Północno-Wschodnia|North-East Anatolia|25,24,69,04,36,76,75|Erzurum:410|N:TRA|live 4,gold 4,pub 1.8,pren 1.6,smug 2|gold .1,cu .05
TRB|Anatolia Środkowo-Wschodnia|Central East Anatolia|44,23,12,62,65,49,13,30|Malatya:485|N:TRB|hort 2,live 2.6,pren 4,nonf 2,pub 1.6,smug 3,iron 3|iron .2,cu .03,ni .4,coal .01
TRC|Anatolia Południowo-Wschodnia|South-East Anatolia|27,02,79,63,21,47,72,73,56|Gaziantep:1800|N:TRC|oil 9,text 3.4,cash 4,grain 2,refi .4,food 1.7,pren 3,smug 2,fert 1.4|oil .98,gas .05,cu .1,salt 0
"""
R["ISR"] = """
D|Okręg Południowy|Southern District|D|Beer Szewa/Beersheba:215|1480,72|salt 8,chip 4,petro 2,fert 5,hort 2.2,refi 1.6,pren 2.4,arms 1.4|gas .1,oil 1,salt 1,agg .5
HA|Hajfa|Haifa District|HA|Hajfa/Haifa:1150|1120,95|refi 4.5,petro 3.4,adva 2.2,soft 1.2,freight 1.9,chip 1.4,res 1.4|gas .9
JM|Jerozolima|Jerusalem District|JM|Jerozolima/Jerusalem:1030|1330,72|pub 2.4,pharma 2,hosp 1.8,edu 1.6,health 1.4|
M|Okręg Centralny|Central District|M|Rishon LeZion:265@31.964,34.804|2560,108|pharma 1.7,soft 1.2,adva 1.6,food 1.4,med 1.5,aero 2.6,elec 1.4,retail 1.2|
TA|Tel Awiw|Tel Aviv District|TA|Tel Awiw/Tel Aviv-Yafo:4400|1500,170|soft 2,fin 2.6,biz 1.8,media 2.4,re 1.3,steel .1|
Z|Okręg Północny|Northern District|Z|Nazaret/Nazareth:80|1520,64|hort 2.4,med 2,arms 2,food 1.6,live 2.2,hosp 1.2,mach 1.5|
"""
R["IRN"] = """
TEH|Teheran, Karadż i Kom|Tehran, Karaj and Qom|07,26|Teheran/Tehran:9600|18600,150|fin 2,biz 1.7,car 2.4,media 2,pharma 2.2,soft 2.2,refi 1.1,pub 1.5,appl 1.6,parts 1.8,adva 1.4|
ESF|Isfahan|Isfahan and Chaharmahal|04,08|Isfahan:2300|6400,105|steel 4,refi 1.6,text 2.4,nfuel 6,adva 2.4,petro 1.2,arms 2,glass 2,cem 1.6|iron .02,ni .05
AZE|Azerbejdżan Irański|Iranian Azerbaijan|01,02,03|Tebriz/Tabriz:1650|8750,72|mach 2.6,hort 2,text 1.7,nonf 2,smug 2,live 1.7,refi .8|cu .1,gold .6
KOR|Kurdystan Irański i zachód|Kurdistan and the West|05,16,17,24|Kermanszah/Kermanshah:1000|6150,58|smug 3,live 2,grain 2,petro 1.2,gas .4|oil .02,gas .02,iron .03,gold .2
KHZ|Chuzestan, Lorestan i Kohgiluje|Khuzestan, Lorestan and Kohgiluyeh|10,18,20|Ahwaz/Ahvaz:1300|7710,150|oil 5,refi 3,petro 2,steel 2,cash 6,grain 1.6,gas .6|oil .86,gas .08
FAR|Fars|Fars|14|Sziraz/Shiraz:1650|5200,88|hort 2,refi .6,petro 1.6,elec 2,gas .7,health 1.3,grain 1.7,fert 2.4|gas .06,oil .02
BUS|Buszehr|Bushehr|06|Buszehr/Bushehr:225|1260,330|gas 6,petro 4,pnuc 9,refi 1.4,fish 4,car .05|gas .78,oil .06
HOR|Hormozgan|Hormozgan|23|Bandar Abbas:550|1950,115|freight 4,refi 4,alu 5,steel 2,fish 5,smug 3.4,tre 4|gas .06,oil .04,ti .5
KER|Kerman i Jazd|Kerman and Yazd|15,25|Kerman:600|4600,105|nonf 7,metal 7,iron 6,steel 2.4,car 1.4,hort 2.4,gold 1.4|cu .85,iron .7,ni .6,uran 1,ti .5,coal .4,gold .1
SIB|Sistan i Beludżystan|Sistan and Baluchestan|13|Zahedan:640|3200,38|smug 6,live 2,fish 4,freight 1.4,dlab 2|cu .03
KHO|Chorasan|Khorasan|29,30,31|Meszhed/Mashhad:3300|8720,72|hosp 1.6,iron 2,food 1.8,hort 1.8,live 1.6,gas .5,cem 1.6,smug 1.6,alu 2|iron .2,salt 1,coal .4
CAS|Prowincje Kaspijskie|Caspian Provinces|19,21,27|Raszt/Rasht:720|8050,80|rice 7,cash 2,hosp 1.5,fish 2.4,hort 1.7,fore 4,meat 1.5|coal .1
CEN|Markazi, Kazwin, Zandżan i Semnan|Markazi, Qazvin, Zanjan and Semnan|11,12,22,28|Arak:550|4800,95|alu 3,mach 3,refi 2.6,petro 2.4,nonf 2.4,appl 2,glass 2,metal 2,parts 1.8|ni .3,iron .05,coal .1,gold .1,cu .02,baux 1
"""
R["SAU"] = """
RIY|Rijad i Al-Kasim|Riyadh and Qassim|01,05|Rijad/Riyadh:7950|9930,115|fin 2.2,pub 1.7,biz 1.7,refi .3,constr 1.4,food 1.6,live 2.4,pharma 1.7,soft 2|oil .06,gas .02,gold .3,baux .6,ni .2
EST|Prowincja Wschodnia|Eastern Province|04|Dammam:1500|5130,190|oil 3.4,gas 3.4,petro 3.4,refi 2,steel 2.6,alu 4,freight 1.4,tre 3|oil .92,gas .94,salt .3
MAK|Mekka i Dżudda|Makkah and Jeddah|02,11|Dżudda/Jeddah:4000|8360,80|hosp 2.6,retail 1.7,freight 1.7,refi 1,food 1.6,re 1.4|gold .5
MED|Medyna|Medina|03|Medyna/Medina:1480|2140,60|hosp 2.2,refi 4,petro 4,cem 1.6|gold .2,cu 1,ni .8
NTH|Północ|Northern Provinces|06,07,08,12|Tabuk:620|2610,50|hort 3.4,salt 8,fert 6,constr 1.8,pub 1.6,grain 3|salt .7,baux .4,gas .02
STH|Południe|Southern Provinces|09,10,14|Abha:1100@18.216,42.505|4010,45|pub 1.8,live 1.8,refi 1.8,hort 1.8,hosp 1.3,smug 2|gas .02,oil .02
"""
R["ARE"] = """
AZ|Abu Zabi|Abu Dhabi|AZ|Abu Zabi/Abu Dhabi:1800|4100,150|oil 1.8,gas 1.6,refi 1.8,petro 1.8,pnuc 2,pub 1.4,alu 1,arms 1.8|oil .96,gas .92
DU|Dubaj|Dubai|DU|Dubaj/Dubai:3900|3900,82|fin 1.6,hosp 1.8,retail 1.6,pass 2,freight 1.7,re 1.6,alu 1.6,soft 1.6,biz 1.6,oil .05,smug 1.4|oil .03
SHJ|Szardża, Adżman i Umm al-Kajwajn|Sharjah, Ajman and Umm Al Quwain|SH,AJ,UQ,X01~,X02~|Szardża/Sharjah:1800|2400,45|clo 2.4,food 2,furn 2.4,constr 1.5,oil .05,gas .3,retail 1.3|oil .005,gas .06
RKF|Ras al-Chajma i Fudżajra|Ras Al Khaimah and Fujairah|RK,FU|Ras al-Chajma/Ras Al Khaimah:350@25.789,55.943|700,45|cem 5,glass 6,salt 5,refi 1.2,freight 1.4,oil .1|oil .005,gas .02,agg .8
"""
R["QAT"] = "\nQA|Katar|Qatar|DA,KH,MS,RA,US,WA,ZA|Doha:2400|3100,100||"
R["KWT"] = "\nKW|Kuwejt|Kuwait|AH,FA,HA,JA,KU,MU|Kuwejt/Kuwait City:3300|5000,100||"
R["BHR"] = "\nBH|Bahrajn|Bahrain|13,14,15,16,17|Manama:700|1650,100||"
R["OMN"] = """
MUS|Maskat i Oman Północny|Muscat and Northern Oman|BA,BJ,BU,DA,MA,SH,SS,ZA|Maskat/Muscat:1700|4700,90|fin 1.2,refi 1.1,alu 1.2,gas 1.1,steel 1.1,freight 1.1,oil .9|oil .55,gas .8,cu 1,salt .3
MUN|Musandam|Musandam|MU|Chasab/Khasab:25@26.18,56.248|55,60|fish 5,smug 6,hosp 1.6|gas .02
DHO|Zufar i Al-Wusta|Dhofar and Al Wusta|WU,ZU|Salala/Salalah:350|580,180|oil 2.4,freight 1.8,refi 2.4,fish 3,petro 1.4,live 2|oil .45,gas .18,salt .7
"""
def parse():
    out = []
    for iso, t in R.items():
        for l in t.strip().splitlines():
            c, pl, en, units, city, data, sp, mi = l.split("|")
            cn, rest = city.split(":"); pop, _, ll = rest.partition("@"); cpl, _, cen = cn.partition("/")
            spec = {ALIAS[a]: float(v) for a, v in (x.split() for x in sp.split(",") if x) if a in ALIAS}
            mins = {GALIAS[a]: float(v) for a, v in (x.split() for x in mi.split(",") if x) if float(v) > 0}
            out.append(dict(iso3=iso, id=f"{iso}-{c}", name_pl=pl, name_en=en, units=units.split(","), city_pl=cpl, city_en=cen or cpl, city_pop=float(pop) * 1000,
                            city_ll=tuple(map(float, ll.split(","))) if ll else None, data=data, spec=spec, minerals=mins))
    return out
BAD = {a for t in R.values() for l in t.strip().splitlines() for a in (x.split()[0] for x in l.split("|")[6].split(",") if x) if a not in ALIAS}
if __name__ == "__main__":
    import collections
    p = parse(); print(len(p), collections.Counter(r["iso3"] for r in p)); print("unknown abbreviations:", BAD); assert len({r["id"] for r in p}) == len(p)
    for iso in R:
        s = collections.Counter()
        for r in p:
            if r["iso3"] == iso:
                for g, v in r["minerals"].items(): s[g] += v
        o = {g: round(v, 3) for g, v in s.items() if v > 1.02 or v < .9}
        if o: print(iso, o)

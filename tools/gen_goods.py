import json, pathlib
D = pathlib.Path(__file__).resolve().parent.parent / "data"
G = """
crude_oil|ropa naftowa|crude oil|energy_raw|1850|1|1
natural_gas|gaz ziemny|natural gas|energy_raw|2600|1|1
coal|węgiel|coal|energy_raw|9000|1|1
uranium|uran|uranium|energy_raw|7|1|1
iron_ore|ruda żelaza|iron ore|ore|9500|1|1
copper_ore|ruda miedzi|copper ore|ore|420|1|1
bauxite|boksyt|bauxite|ore|18000|1|1
nickel_zinc_ore|rudy niklu, cynku i ołowiu|nickel, zinc and lead ores|ore|700|1|1
lithium|lit|lithium|ore|90|1|1
cobalt|kobalt|cobalt|ore|35|1|1
rare_earths|metale ziem rzadkich|rare earths|ore|60|1|1
precious_metals|złoto i metale szlachetne|gold and precious metals|ore|0.02|1|1
titanium|tytan|titanium|ore|150|1|1
mineral_salts|fosforyty i potas|phosphates and potash|ore|4500|1|1
aggregates|kruszywa i piasek|sand and aggregates|ore|70000|1|0.15
timber|drewno|timber|agri|11000|0.99|0.8
cereals|zboża|cereals|agri|4200|0.98|1
rice|ryż|rice|agri|2200|0.98|1
oilseeds|rośliny oleiste|oilseeds|agri|2100|0.98|1
fruit_veg|owoce i warzywa|fruit and vegetables|agri|1000|0.6|0.9
sugar_crops|cukier|sugar|agri|2100|0.98|1
cotton_fibers|bawełna i włókna|cotton and fibres|agri|550|0.99|1
livestock|zwierzęta hodowlane|livestock|agri|420|0.9|0.5
fish|ryby|fish|agri|330|0.6|0.9
coffee_cocoa|kawa, kakao i herbata|coffee, cocoa and tea|agri|230|0.98|1
rubber|kauczuk|natural rubber|agri|600|0.99|1
electricity|energia elektryczna|electricity|energy|0|0|0.5
motor_fuels|paliwa silnikowe|motor fuels|energy|1150|1|1
aviation_fuel|paliwo lotnicze i okrętowe|aviation and marine fuel|energy|1200|1|1
nuclear_fuel|paliwo jądrowe|nuclear fuel|energy|0.5|1|1
steel|stal|steel|material|1350|1|1
aluminium|aluminium|aluminium|material|400|1|1
copper|miedź|copper|material|110|1|1
other_metals|inne metale|other metals|material|250|1|1
battery_materials|materiały bateryjne|battery materials|material|45|1|1
cement|cement|cement|material|9500|0.97|0.3
glass_ceramics|szkło i ceramika|glass and ceramics|material|1100|1|0.7
lumber|tarcica i płyty|lumber and boards|material|2300|1|0.9
paper|papier|paper|material|1000|1|1
plastics|tworzywa sztuczne|plastics|material|650|1|1
basic_chemicals|chemikalia|basic chemicals|material|1100|1|1
fertilizers|nawozy|fertilisers|material|2700|1|1
textiles|tkaniny|textiles|material|200|1|1
composites|materiały zaawansowane|advanced materials|material|30|1|1
processed_food|żywność przetworzona|processed food|consumer|500|0.93|1
meat_dairy|mięso i nabiał|meat and dairy|consumer|270|0.7|0.9
beverages|napoje|beverages|consumer|1000|0.99|0.6
alcohol|alkohol|alcohol|consumer|300|1|0.9
cigarettes|wyroby tytoniowe|tobacco products|consumer|60|0.99|0.9
clothing|odzież i obuwie|clothing and footwear|consumer|45|1|1
furniture|meble|furniture|consumer|250|1|0.9
appliances|sprzęt AGD|household appliances|consumer|120|1|1
consumer_electronics|elektronika użytkowa|consumer electronics|consumer|9|1|1
household_chemicals|chemia domowa i kosmetyki|household chemicals|consumer|180|1|1
pharmaceuticals|leki|pharmaceuticals|consumer|7|0.98|1
medical_equipment|sprzęt medyczny|medical equipment|capital|8|1|1
machinery|maszyny|machinery|capital|70|1|1
electrical_equipment|urządzenia elektryczne|electrical equipment|capital|65|1|1
semiconductors|układy scalone i pamięci|chips and memory|capital|0.6|1|1
advanced_chips|zaawansowane procesory|leading-edge chips|capital|0.05|1|1
chip_equipment|maszyny do produkcji chipów|chipmaking equipment|capital|4|1|1
computers|komputery i serwery|computers and servers|capital|6|1|1
telecom_equipment|sprzęt telekomunikacyjny|telecom equipment|capital|5|1|1
batteries|akumulatory|batteries|capital|55|1|1
instruments|aparatura precyzyjna|precision instruments|capital|7|1|1
robots|roboty i automatyka|robots and automation|capital|25|1|1
cars|samochody osobowe|cars|consumer|55|1|1
trucks_buses|ciężarówki i autobusy|trucks and buses|capital|95|1|1
vehicle_parts|części samochodowe|vehicle parts|capital|110|1|1
trains|tabor kolejowy|rolling stock|capital|70|1|0.7
ships|statki|ships|capital|350|1|1
aircraft|samoloty|aircraft|capital|1.5|1|1
renewables_equipment|turbiny i panele|turbines and solar panels|capital|180|1|1
small_arms|broń strzelecka i amunicja|small arms and ammunition|military|40|1|0.6
military_vehicles|pojazdy bojowe|military vehicles|military|12|1|0.6
advanced_weapons|rakiety i lotnictwo bojowe|missiles and combat aircraft|military|2|1|0.6
drones|drony|drones|military|5|1|0.8
warships|okręty wojenne|warships|military|15|1|0.4
construction|budownictwo|construction|service|0|0|0.03
retail|handel detaliczny i hurtowy|retail and wholesale|service|0|0|0.02
freight|transport towarów|freight transport|service|0|0|0.3
passenger_transport|transport pasażerski|passenger transport|service|0|0|0.2
telecom|telekomunikacja|telecommunications|service|0|0|0.1
software|oprogramowanie i usługi IT|software and IT services|service|0|0|0.8
finance|finanse i ubezpieczenia|finance and insurance|service|0|0|0.4
housing|mieszkania i nieruchomości|housing and real estate|service|0|0|0
business_services|usługi dla firm|business services|service|0|0|0.4
media|media i rozrywka|media and entertainment|service|0|0|0.4
hospitality|turystyka i gastronomia|tourism and catering|service|0|0|0.35
education|edukacja|education|service|0|0|0.05
healthcare|opieka zdrowotna|healthcare|service|0|0|0.02
public_admin|administracja publiczna|public administration|service|0|0|0
water_waste|woda i odpady|water and waste|service|0|0|0.02
research|badania i rozwój|research and development|service|0|0|0.3
opiates|opiaty|opiates|illegal|0.05|1|1
cocaine|kokaina|cocaine|illegal|0.02|1|1
cannabis|marihuana|cannabis|illegal|0.2|0.97|1
synthetic_drugs|narkotyki syntetyczne|synthetic drugs|illegal|0.05|1|1
illicit_arms|nielegalna broń|illicit arms|illegal|20|1|1
contraband|przemyt akcyzowy|contraband|illegal|50|1|1
counterfeits|podróbki|counterfeits|illegal|40|1|1
""".strip().splitlines()
I = """
oil_extraction|wydobycie ropy|oil extraction|mining|crude_oil:1|business_services:.0866,construction:.0559,machinery:.0353,freight:.0299,finance:.0214,steel:.0179,basic_chemicals:.0174,motor_fuels:.012,electricity:.0115,software:.0112,water_waste:.0068|.14|2.6|20/55/25
gas_extraction|wydobycie gazu|gas extraction|mining|natural_gas:1|business_services:.0866,construction:.0559,machinery:.0353,freight:.0299,finance:.0214,steel:.0179,basic_chemicals:.0174,motor_fuels:.012,electricity:.0115,software:.0112,water_waste:.0068|.14|2.6|20/55/25
coal_mining|górnictwo węgla|coal mining|mining|coal:1|business_services:.0892,finance:.0316,machinery:.0308,freight:.0283,construction:.0271,motor_fuels:.0248,electricity:.0207,vehicle_parts:.02,steel:.0104,basic_chemicals:.0097,fertilizers:.0071,cement:.0065|.42|1.5|45/45/10
uranium_mining|wydobycie uranu|uranium mining|mining|uranium:1|electricity:.0915,business_services:.0888,machinery:.0561,motor_fuels:.0533,vehicle_parts:.0421,freight:.0314,steel:.0311,basic_chemicals:.0298,construction:.0247,finance:.022,lumber:.0122|.28|2|30/50/20
iron_mining|wydobycie rud żelaza|iron ore mining|mining|iron_ore:1|electricity:.0915,business_services:.0888,machinery:.0561,motor_fuels:.0533,vehicle_parts:.0421,freight:.0314,steel:.0311,basic_chemicals:.0298,construction:.0247,finance:.022,lumber:.0122|.2|1.8|45/43/12
nonferrous_mining|wydobycie metali kolorowych|non-ferrous mining|mining|copper_ore:.55,nickel_zinc_ore:.35,titanium:.1|construction:.0885,business_services:.0745,software:.0721,motor_fuels:.056,freight:.0556,electricity:.0456,machinery:.0383,finance:.0279,basic_chemicals:.014,vehicle_parts:.0105|.24|2|45/43/12
bauxite_mining|wydobycie boksytu|bauxite mining|mining|bauxite:1|electricity:.0915,business_services:.0888,machinery:.0561,motor_fuels:.0533,vehicle_parts:.0421,freight:.0314,steel:.0311,basic_chemicals:.0298,construction:.0247,finance:.022,lumber:.0122|.25|1.5|50/40/10
critical_minerals|wydobycie metali krytycznych|critical minerals mining|mining|lithium:.45,cobalt:.25,rare_earths:.3|business_services:.0843,electricity:.0757,motor_fuels:.0546,machinery:.0501,construction:.0477,freight:.0402,vehicle_parts:.0311,software:.027,basic_chemicals:.0244,finance:.0243,steel:.0236|.25|2|45/40/15
gold_mining|wydobycie metali szlachetnych|precious metals mining|mining|precious_metals:1|electricity:.0915,business_services:.0888,machinery:.0561,motor_fuels:.0533,vehicle_parts:.0421,freight:.0314,steel:.0311,basic_chemicals:.0298,construction:.0247,finance:.022,lumber:.0122|.27|1.8|50/40/10
salts_quarrying|kamieniołomy i sole|quarrying and salts|mining|aggregates:.75,mineral_salts:.25|business_services:.1606,construction:.0589,electricity:.0426,finance:.0418,machinery:.0415,motor_fuels:.036,freight:.032,basic_chemicals:.0269,vehicle_parts:.025,steel:.0179|.3|1.2|55/38/7
grain_farming|uprawa zbóż|grain farming|agri|cereals:.62,oilseeds:.38|fertilizers:.13,motor_fuels:.07,machinery:.06,basic_chemicals:.05,business_services:.03|.32|1.8|60/33/7
rice_farming|uprawa ryżu|rice farming|agri|rice:1|fertilizers:.12,motor_fuels:.05,machinery:.03,basic_chemicals:.04|.5|1|75/22/3
horticulture|ogrodnictwo|horticulture|agri|fruit_veg:1|fertilizers:.06,motor_fuels:.05,electricity:.03,plastics:.03,machinery:.03,basic_chemicals:.03|.45|1.2|65/29/6
cash_crops|uprawy przemysłowe|cash crops|agri|sugar_crops:.3,cotton_fibers:.25,coffee_cocoa:.33,rubber:.12|fertilizers:.1,motor_fuels:.05,machinery:.04,basic_chemicals:.05|.48|1|75/21/4
livestock_farming|hodowla|livestock farming|agri|livestock:1|cereals:.24,oilseeds:.1,electricity:.03,motor_fuels:.03,machinery:.03,pharmaceuticals:.02|.32|1.5|60/34/6
forestry|leśnictwo|forestry|agri|timber:1|motor_fuels:.06,machinery:.06,freight:.05|.4|1.2|60/33/7
fishing|rybołówstwo|fishing|agri|fish:1|motor_fuels:.14,ships:.05,machinery:.03,cereals:.06|.4|1.2|65/30/5
power_coal|elektrownie węglowe|coal power|utility|electricity:1|coal:.42,machinery:.04,business_services:.03|.12|2.4|15/55/30
power_gas|elektrownie gazowe|gas power|utility|electricity:1|natural_gas:.5,machinery:.04,business_services:.03|.08|1.6|15/55/30
power_nuclear|elektrownie jądrowe|nuclear power|utility|electricity:1|nuclear_fuel:.09,machinery:.05,business_services:.06|.17|5|10/45/45
power_renewable|energia odnawialna|renewable power|utility|electricity:1|machinery:.03,renewables_equipment:.04,business_services:.04|.1|5|10/55/35
oil_refining|rafinerie|oil refining|heavy|motor_fuels:.72,aviation_fuel:.14,basic_chemicals:.14|crude_oil:.76,electricity:.02,natural_gas:.02,machinery:.01,basic_chemicals:.02|.04|.6|15/55/30
nuclear_fuel_ind|paliwo jądrowe|nuclear fuel production|heavy|nuclear_fuel:1|uranium:.42,electricity:.08,basic_chemicals:.05,machinery:.06|.2|2.5|10/40/50
steelmaking|hutnictwo stali|steelmaking|heavy|steel:1|iron_ore:.24,coal:.16,electricity:.09,natural_gas:.04,machinery:.04,freight:.05|.15|1.2|30/55/15
aluminium_smelting|hutnictwo aluminium|aluminium smelting|heavy|aluminium:1|bauxite:.14,electricity:.32,basic_chemicals:.07,natural_gas:.04,machinery:.04,freight:.04|.12|1.4|30/55/15
metal_refining|hutnictwo metali kolorowych|non-ferrous smelting|heavy|copper:.55,other_metals:.45|copper_ore:.38,nickel_zinc_ore:.2,electricity:.08,titanium:.02,machinery:.03,freight:.03|.1|1.1|30/55/15
battery_materials_ind|materiały bateryjne|battery materials production|heavy|battery_materials:1|lithium:.26,cobalt:.12,nickel_zinc_ore:.12,electricity:.08,basic_chemicals:.11,machinery:.04|.1|1.2|20/50/30
cement_works|cementownie|cement works|heavy|cement:1|aggregates:.14,coal:.13,electricity:.12,natural_gas:.04,machinery:.05,freight:.09|.16|1.3|35/53/12
glassworks|szkło i ceramika|glass and ceramics|light|glass_ceramics:1|aggregates:.09,natural_gas:.11,electricity:.08,basic_chemicals:.09,machinery:.05,freight:.05|.27|1|35/53/12
sawmills|tartaki|sawmills|light|lumber:1|timber:.44,electricity:.05,basic_chemicals:.04,machinery:.05,freight:.05|.2|.8|45/47/8
paper_mills|papiernie|paper mills|light|paper:1|timber:.24,electricity:.1,natural_gas:.05,basic_chemicals:.1,machinery:.05,freight:.06|.18|1.2|30/55/15
petrochemicals|petrochemia|petrochemicals|heavy|plastics:.52,basic_chemicals:.48|crude_oil:.22,natural_gas:.16,electricity:.07,basic_chemicals:.12,machinery:.04,freight:.04|.12|1.1|20/50/30
fertilizer_plants|nawozy|fertiliser production|heavy|fertilizers:1|natural_gas:.38,mineral_salts:.17,electricity:.06,basic_chemicals:.05,machinery:.03,freight:.05|.1|1.1|25/52/23
textile_mills|włókiennictwo|textile mills|light|textiles:1|cotton_fibers:.24,plastics:.16,electricity:.08,basic_chemicals:.07,machinery:.04|.23|.8|55/39/6
advanced_materials|materiały zaawansowane|advanced materials|high|composites:1|basic_chemicals:.17,plastics:.1,rare_earths:.04,titanium:.05,electricity:.07,research:.08,machinery:.05|.24|1.4|10/45/45
food_processing|przetwórstwo spożywcze|food processing|light|processed_food:1|cereals:.1,rice:.06,oilseeds:.09,sugar_crops:.07,fruit_veg:.09,fish:.05,coffee_cocoa:.05,electricity:.03,paper:.03,plastics:.03,machinery:.02,freight:.03|.15|.6|45/45/10
meat_dairy_ind|mięso i nabiał|meat and dairy production|light|meat_dairy:1|livestock:.56,electricity:.03,plastics:.03,machinery:.02,freight:.03|.14|.5|50/42/8
beverage_ind|napoje i alkohol|beverages and alcohol|light|beverages:.55,alcohol:.45|cereals:.07,sugar_crops:.07,fruit_veg:.07,glass_ceramics:.07,plastics:.05,aluminium:.03,electricity:.03,business_services:.06|.16|.8|35/50/15
tobacco_ind|przemysł tytoniowy|tobacco industry|light|cigarettes:1|cotton_fibers:.05,fruit_veg:.12,paper:.06,machinery:.03,business_services:.08|.12|.6|35/50/15
clothing_ind|przemysł odzieżowy|clothing industry|light|clothing:1|textiles:.42,plastics:.05,rubber:.02,electricity:.02,business_services:.05|.3|.4|65/30/5
furniture_ind|meblarstwo|furniture industry|light|furniture:1|lumber:.27,textiles:.07,steel:.06,plastics:.07,electricity:.03,freight:.04|.28|.6|45/47/8
appliance_ind|przemysł AGD|appliance industry|light|appliances:1|steel:.14,plastics:.12,copper:.04,electrical_equipment:.14,semiconductors:.03,electricity:.02,business_services:.05|.2|.6|35/50/15
electronics_ind|elektronika|electronics industry|high|consumer_electronics:.42,computers:.36,telecom_equipment:.22|semiconductors:.18,advanced_chips:.14,plastics:.06,glass_ceramics:.04,electrical_equipment:.1,batteries:.05,other_metals:.03,rare_earths:.01,software:.05,business_services:.05|.14|.6|30/45/25
chip_ind|układy scalone i pamięci|chip and memory industry|high|semiconductors:1|basic_chemicals:.09,electricity:.06,instruments:.06,machinery:.05,chip_equipment:.03,rare_earths:.01,precious_metals:.02,research:.1,software:.05|.2|2.2|8/37/55
advanced_chip_ind|zaawansowane procesory|leading-edge chip industry|high|advanced_chips:1|basic_chemicals:.07,electricity:.05,instruments:.04,chip_equipment:.04,rare_earths:.01,precious_metals:.01,research:.18,software:.1,business_services:.03|.17|3|4/32/64
chip_tools_ind|maszyny do produkcji chipów|chipmaking equipment industry|high|chip_equipment:1|instruments:.12,machinery:.1,electrical_equipment:.07,semiconductors:.05,steel:.03,aluminium:.03,software:.08,research:.12,business_services:.05|.21|.9|4/34/62
household_chem_ind|chemia domowa|household chemicals industry|light|household_chemicals:1|basic_chemicals:.27,plastics:.1,oilseeds:.04,electricity:.02,business_services:.1|.18|.6|25/50/25
pharma_ind|farmacja|pharmaceutical industry|high|pharmaceuticals:1|basic_chemicals:.16,plastics:.04,research:.16,electricity:.02,business_services:.1,instruments:.03|.23|1.2|8/37/55
medical_ind|aparatura medyczna i precyzyjna|medical and precision instruments|high|medical_equipment:.5,instruments:.5|semiconductors:.09,plastics:.07,steel:.04,electrical_equipment:.08,composites:.04,software:.05,research:.08,business_services:.05|.29|.9|10/45/45
machinery_ind|przemysł maszynowy|machinery industry|heavy|machinery:.86,robots:.14|steel:.18,aluminium:.03,electrical_equipment:.11,semiconductors:.03,vehicle_parts:.03,plastics:.03,electricity:.02,software:.03,business_services:.05|.28|.8|15/60/25
electrical_ind|przemysł elektrotechniczny|electrical industry|heavy|electrical_equipment:1|copper:.17,steel:.09,plastics:.08,semiconductors:.06,aluminium:.04,electricity:.02,business_services:.05|.25|.7|20/57/23
battery_ind|produkcja akumulatorów|battery industry|high|batteries:1|battery_materials:.4,aluminium:.06,copper:.07,plastics:.05,electricity:.05,machinery:.04|.13|1.4|20/50/30
car_ind|motoryzacja|car industry|heavy|cars:.8,trucks_buses:.2|vehicle_parts:.36,steel:.08,batteries:.08,semiconductors:.03,plastics:.03,glass_ceramics:.02,rubber:.01,electricity:.01,software:.02,business_services:.05|.14|.7|20/58/22
parts_ind|części samochodowe|vehicle parts industry|heavy|vehicle_parts:1|steel:.17,plastics:.1,aluminium:.07,rubber:.04,electrical_equipment:.1,semiconductors:.03,electricity:.03,business_services:.04|.21|.8|25/57/18
transport_equipment|tabor i stocznie|rolling stock and shipyards|heavy|trains:.4,ships:.6|steel:.22,machinery:.13,electrical_equipment:.1,aluminium:.03,electricity:.02,business_services:.06|.25|.9|20/58/22
aerospace|lotnictwo|aerospace industry|high|aircraft:1|composites:.12,aluminium:.06,titanium:.03,instruments:.07,machinery:.1,semiconductors:.03,software:.05,research:.1,business_services:.05|.25|1.2|8/42/50
renewables_ind|turbiny i panele|renewables equipment industry|high|renewables_equipment:1|steel:.14,glass_ceramics:.08,semiconductors:.1,composites:.05,copper:.06,electrical_equipment:.12,rare_earths:.02,electricity:.05|.17|.9|20/52/28
arms_ind|przemysł zbrojeniowy|arms industry|military|small_arms:.24,military_vehicles:.4,drones:.36|steel:.15,basic_chemicals:.07,machinery:.09,vehicle_parts:.06,semiconductors:.05,electrical_equipment:.08,research:.06,business_services:.04|.25|1|15/55/30
advanced_arms|rakiety, lotnictwo i okręty|missiles, combat aircraft and warships|military|advanced_weapons:.72,warships:.28|composites:.09,steel:.07,titanium:.02,semiconductors:.05,advanced_chips:.01,instruments:.08,machinery:.08,software:.06,research:.12,rare_earths:.01|.27|1.4|8/42/50
construction_ind|budownictwo|construction|service|construction:1|cement:.08,steel:.07,lumber:.04,glass_ceramics:.04,aggregates:.04,plastics:.03,electrical_equipment:.05,machinery:.04,motor_fuels:.03,business_services:.07,freight:.04|.31|.5|45/45/10
retail_ind|handel|retail and wholesale|service|retail:1|electricity:.03,housing:.06,freight:.07,software:.03,business_services:.08,finance:.03|.42|.7|30/57/13
freight_ind|spedycja i logistyka|freight and logistics|service|freight:1|motor_fuels:.17,aviation_fuel:.04,trucks_buses:.05,vehicle_parts:.03,ships:.03,trains:.02,business_services:.06,electricity:.02|.33|1.4|35/57/8
passenger_ind|przewozy pasażerskie|passenger transport|service|passenger_transport:1|motor_fuels:.1,aviation_fuel:.11,aircraft:.05,trains:.05,trucks_buses:.04,electricity:.05,business_services:.06|.34|1.8|25/60/15
telecom_ind|telekomunikacja|telecommunications|service|telecom:1|telecom_equipment:.08,electricity:.04,software:.08,computers:.03,business_services:.09,construction:.03|.21|1.6|8/47/45
software_ind|IT|IT industry|service|software:1|computers:.05,telecom:.03,electricity:.02,business_services:.09,housing:.02|.5|.5|3/27/70
finance_ind|finanse|finance|service|finance:1|software:.07,telecom:.02,business_services:.11,housing:.04,computers:.02|.38|.5|3/37/60
real_estate|nieruchomości|real estate|service|housing:1|construction:.09,business_services:.04,finance:.05,electricity:.01|.07|9|15/50/35
business_ind|usługi dla firm|business services|service|business_services:1|software:.06,telecom:.02,housing:.05,passenger_transport:.03,computers:.02,electricity:.01,finance:.02|.52|.4|20/35/45
media_ind|media|media industry|service|media:1|software:.05,telecom:.04,paper:.03,computers:.03,business_services:.1,electricity:.01|.36|.6|7/38/55
hospitality_ind|turystyka i gastronomia|hospitality|service|hospitality:1|processed_food:.12,meat_dairy:.07,beverages:.04,alcohol:.05,electricity:.03,housing:.07,business_services:.05|.36|.8|45/45/10
education_ind|edukacja|education|public|education:1|electricity:.02,computers:.02,paper:.01,construction:.03,business_services:.04|.72|1.2|8/22/70
healthcare_ind|ochrona zdrowia|healthcare|public|healthcare:1|pharmaceuticals:.13,medical_equipment:.06,electricity:.02,software:.02,business_services:.04,household_chemicals:.01|.55|.9|12/38/50
public_ind|administracja|public administration|public|public_admin:1|electricity:.02,software:.04,computers:.02,construction:.03,business_services:.06,paper:.01|.7|1.2|10/45/45
water_ind|wodociągi i odpady|water and waste|utility|water_waste:1|electricity:.09,basic_chemicals:.04,machinery:.05,motor_fuels:.04,construction:.05|.33|3|35/50/15
research_ind|badania naukowe|research|service|research:1|instruments:.06,computers:.04,software:.05,basic_chemicals:.02,electricity:.02,business_services:.05|.57|1|2/18/80
drug_crops|uprawa narkotyków|drug cultivation|illegal|opiates:.34,cocaine:.38,cannabis:.28|fertilizers:.02,basic_chemicals:.03,freight:.02|.3|.1|80/18/2
drug_labs|laboratoria narkotykowe|drug laboratories|illegal|synthetic_drugs:1|basic_chemicals:.07,electricity:.01|.2|.1|50/35/15
smuggling|przemyt|smuggling|illegal|contraband:.7,illicit_arms:.3|cigarettes:.25,alcohol:.12,small_arms:.12,motor_fuels:.04|.2|.1|65/32/3
counterfeiting|podrabianie|counterfeiting|illegal|counterfeits:1|textiles:.22,plastics:.08,electricity:.02,paper:.02|.28|.2|65/31/4
""".strip().splitlines()
def pairs(s): return {k: float(v) for k, v in (x.split(":") for x in s.split(","))} if s else {}
goods = [dict(zip(("id", "name_pl", "name_en", "category"), g.split("|")[:4]), tonnes=float(g.split("|")[4]), durability=float(g.split("|")[5]), tradability=float(g.split("|")[6])) for g in G]
ids = {g["id"] for g in goods}; inds = []
for l in I:
    i, pl, en, sec, out, inp, lab, k, sk = l.split("|"); out, inp = pairs(out), pairs(inp); sk = [int(x) / 100 for x in sk.split("/")]
    assert set(out) | set(inp) <= ids, (i, (set(out) | set(inp)) - ids); assert abs(sum(out.values()) - 1) < 1e-6 and abs(sum(sk) - 1) < 1e-6, i
    margin = 1 - sum(inp.values()) - float(lab); assert margin > 0.03, (i, margin)
    inds.append(dict(id=i, name_pl=pl, name_en=en, sector=sec, outputs=out, inputs=inp, labor=float(lab), capital=float(k), skills=sk))
made = {g for i in inds for g in i["outputs"]}; assert made == ids, ids - made
(D / "goods.json").write_text(json.dumps(goods, ensure_ascii=False, indent=0)); (D / "industries.json").write_text(json.dumps(inds, ensure_ascii=False, indent=0))
print(len(goods), "goods,", len(inds), "industries")

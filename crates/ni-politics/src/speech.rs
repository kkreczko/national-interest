use crate::reform::Crowd;
use ni_core::prelude::*;

pub fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ą' | 'ä' | 'à' | 'â' => 'a', 'ć' | 'ç' => 'c', 'ę' | 'é' | 'è' | 'ê' => 'e', 'ł' => 'l', 'ń' | 'ñ' => 'n', 'ó' | 'ö' | 'ô' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', 'ü' | 'û' => 'u', '’' => '\'', c => c }).collect()
}
pub fn words(s: &str) -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect() }
fn stem(w: &str) -> String { let n = w.chars().count(); let keep = match n { 0..=4 => n, 5..=6 => n - 1, _ => (n - 2).min(7) }; w.chars().take(keep).collect() }
fn has(ws: &[String], st: &str) -> bool { match st.strip_suffix('$') { Some(x) => ws.iter().any(|w| w == x), None => ws.iter().any(|w| w.starts_with(st)) } }
pub fn grade(ws: &[String], say: &str) -> usize {
    say.split('|').filter(|x| !x.is_empty()).map(|a| {
        let t: Vec<&str> = a.split([' ', '-']).filter(|x| !x.is_empty()).collect();
        if t.iter().all(|s| has(ws, s)) { t.iter().map(|s| s.trim_end_matches('$').len()).sum::<usize>() + 2 * (t.len() - 1) } else { 0 }
    }).max().unwrap_or(0)
}
pub fn any(ws: &[String], say: &str) -> bool { grade(ws, say) > 0 }

const GOODS: &[(&str, &str)] = &[
    ("alcohol", "alkohol|wodk|piwo$|piwa$|wino$|wina$|trunk|prohibicj|prohibition|booze|liquor|alcohol|beer|spirits|wine$"), ("cigarettes", "papieros|tyton|fajk|cigaret|tobacco"), ("meat_dairy", "mies|wedlin|kielbas|meat|dairy|nabial"),
    ("opiates", "heroin|opium|opiat|opioid|fentanyl|twarde narkot|hard drugs"), ("cocaine", "kokain|cocaine|crack$"), ("synthetic_drugs", "amfetamin|dopalacz|metamfetamin|ecstasy|lsd$|meth$|amphetamin|synthetic drug|narkotyk|drugs$"), ("cannabis", "marihuan|konop|trawk|cannabis|marijuana|weed$"),
    ("small_arms", "bron paln|broni paln|bron$|broni$|pistolet|karabin|gun$|guns$|firearm|rifle"), ("motor_fuels", "benzyn|paliw$|paliwa$|paliw siln|petrol|gasoline|diesel fuel"), ("coal", "wegiel$|wegla$|coal$"), ("pharmaceuticals", "lek$|leki$|lekow$|lekarstw|medicin|pharmaceutic"), ("coffee_cocoa", "kawa$|kawy$|herbat|kakao|coffee|tea$"),
    ("sugar_crops", "cukier$|cukru$|sugar$"), ("fish", "ryby$|ryb$|polow ryb|fish"), ("cars", "samochod osobow|samochody$|samochodow$|passenger car|cars$"), ("consumer_electronics", "smartfon|telefonow komork|telewizor|smartphone"), ("clothing", "odziez|ubran|clothing|clothes"), ("robots", "robot"), ("drones", "dron"), ("military_vehicles", "czolg|tanks$"),
    ("housing", "czynsz|najem|najm|mieszkan|rent$|rents$|housing"), ("electricity", "prad$|pradu$|energi elektr|electricity"), ("processed_food", "chleb|zywnosc|jedzeni|bread|food$|groceries"),
];
const INDUSTRIES: &[(&[&str], &str)] = &[
    (&["finance_ind"], "bank|ubezpieczyciel|firmy ubezpieczen|insurer|insurance compan|financial sector"), (&["real_estate"], "dewelop|kamienicz|nieruchomosc|landlord|real estate|developer|housing compan|property compan"), (&["construction_ind"], "budowlan|budownictw|construction"),
    (&["coal_mining"], "kopaln|gornictw|coal min|coal compan|mines$"), (&["pharma_ind"], "fabryk lek|producen lek|farmac|koncern lek|pharma|drug compan|drugmaker"), (&["retail_ind"], "aptek|sklep|supermarket|hipermarket|handel$|handlu$|sieci handl|pharmacies|supermarkets|retail|shops|stores"),
    (&["power_coal", "power_gas", "power_nuclear", "power_renewable"], "energetyk|elektrown|energy compan|power plant|power compan|utilities|energy sector|electricity compan"), (&["oil_refining", "oil_extraction"], "naftow|rafineri|paliwow|stacj benzyn|oil compan|oil industr|refiner|drill|petrol station|oil$"), (&["gas_extraction"], "gazown|wydobyci gaz|gas compan"),
    (&["telecom_ind"], "telekom|operator komork|operatorow|telecom|internet provider|phone compan"), (&["beverage_ind"], "sprzedaz alkohol|gorzeln|browar|monopol alkohol|alcohol sale|liquor|brewer|distiller|alcohol trade"), (&["tobacco_ind"], "tytoniow|tobacco compan|tobacco industr"), (&["passenger_ind"], "taksow|taxi|uber|przewozni|przewoz osob|lini lotnicz|lotnisk|airline|airport|bus compan|cab driver"),
    (&["media_ind"], "stacj telewizyj|gazet|prywat medi|wydawc|hazard|kasyn|loteri|newspaper|tv station|media compan|gambling|casino|lottery"), (&["software_ind"], "informatyczn|big tech|tech compan|gigant technolog|tech giant"), (&["hospitality_ind"], "restaurac|hotel|gastronom|restaurant|bars$"), (&["business_ind"], "fryzjer|kosmetycz|detektyw|ochroniarz|adwokat|prawnik|notariusz|hairdress|barber|lawyer|security firm|plumber|beautician"),
    (&["steelmaking"], "hut stal|huty$|hutnictw|steel"), (&["arms_ind", "advanced_arms"], "zbrojeniow|arms compan|arms industr|weapon maker|defence compan|defense compan"), (&["car_ind"], "fabryk samochod|motoryzac|car industr|carmaker|car factor"), (&["grain_farming", "horticulture", "livestock_farming"], "kolektywiz|gospodarstw roln|ziemi roln|farms$|farmland|agricultur"), (&["freight_ind"], "spedyc|firmy transport|ciezarow|haulage|logistic|trucking"),
    (&["food_processing"], "spozywcz|cukrown|mlyn|food compan|food industr"), (&["gold_mining"], "zloto$|kopaln zlota|gold min"), (&["uranium_mining"], "uran$|uranium"), (&["fishing"], "rybolow|fishing"), (&["forestry"], "tartak|drzewn|timber compan"), (&["transport_equipment"], "stoczni|shipyard"), (&["chip_ind", "advanced_chip_ind", "chip_tools_ind"], "polprzewodnik|semiconductor|chip mak"), (&["real_estate", "construction_ind"], "mieszkaniow spolk|house builder|homebuilder"), (&["petrochemicals"], "chemiczn|chemical"), (&["water_ind"], "smieciar|wywoz smiec|waste compan|garbage compan"),
];
const ALIASES: &[(&str, &str)] = &[
    ("income_tax_low", "podat najbied|podat najuboz|podat nisk doch|tax poor|tax low incom"), ("income_tax_mid", "podat klas sredn|podat dochod|pit|incom tax|tax middle"), ("income_tax_high", "podat bogat|podat najbog|podat wysok|tax rich|tax wealthy|tax high|tax top"),
    ("corporate_tax", "cit|podat korpor|podat firm|podat przedsieb|corporat tax|tax compan"), ("vat", "vat"), ("vat_food", "vat zywn|vat jedz|vat food"), ("excise_fuel", "podatk paliw|opodatkowan paliw|fuel tax|tax fuel|petrol tax|akcyz paliw|podat paliw|fuel tax|fuel duty|akcyz benzyn"), ("excise_alcohol_tobacco", "akcyz alkohol|akcyz papieros|akcyz tyton|tobacco tax|alcohol tax"),
    ("property_tax", "podat nieruch|podat katastr|property tax"), ("wealth_tax", "podat majat|wealth tax"), ("capital_gains_tax", "podat belk|zysk kapital|capital gain"), ("bank_levy", "podat bank|bank levy|bank tax"), ("carbon_tax", "podat wegl|podat emisj|oplat emisj|carbon tax"), ("windfall_tax", "nadmiar zysk|windfall"),
    ("audit_large", "kontrol skarb|kontrol duz firm|kontrol korpor|audit large|tax audit"), ("audit_small", "kontrol mal firm|audit small"), ("tariff_general", "clo ogoln|cla ogoln|general tariff"), ("export_controls", "kontrol eksport|export control"), ("capital_controls", "przeplyw kapital|capital control"), ("foreign_ownership", "obcy kapital|obceg kapital|zagran kapital|zagran inwest|foreign owner|foreign invest"),
    ("pension_level", "emerytur|pension"), ("retirement_age", "wiek emeryt|retirement age"), ("unemployment_benefit", "zasil bezrob|unemploy benefit"), ("child_benefit", "swiadcz dziec|zasil rodzin|500 plus|800 plus|child benefit"), ("social_assistance", "pomoc spol|zasil spol|social assist|welfare"),
    ("minimum_wage", "plac minim|pensj minim|minim wage"), ("labor_protection", "ochron pracown|kodeks prac|labour protect|labor protect"), ("union_rights", "zwiaz zawod|trade union|union right"), ("working_week", "tydz prac|tydzien prac|czas prac|godzin prac|work week"), ("public_wages", "plac budzet|podwyz budzetow|plac nauczyc|plac lekarz|plac pielegniar|public pay|public sector pay|teacher pay|doctor pay|nurse pay|pay doctor|pay nurse"),
    ("spend_education", "wydat edukac|wydat szkol|nakl edukac|education spend|school fund"), ("spend_health", "wydat zdrow|wydat szpital|nakl zdrow|health spend|hospital fund"), ("spend_infrastructure", "wydat infrastr|infrastructure spend"), ("spend_research", "wydat nauk|research spend"), ("spend_military", "budzet wojsk|budzet armi|nakl obron|nakl wojsk|army budget|military budget|wydat wojsk|wydat obron|wydat armi|military spend|defence spend|defense spend"),
    ("spend_police", "wydat polic|police spend|police fund"), ("speed_limits", "ogranicz predk|limit predk|speed limit|mandat predk"), ("drink_driving", "jazd alkohol|jazd pijan|pijan kierowc|drunk driv|drink driv"), ("road_policing", "fotoradar|kontrol drog|kontrol kierowc|speed camera|road check|traffic polic"), ("vehicle_standards", "przeglad technicz|przeglad pojazd|pasy bezpiecz|seat belt|helmet|vehicle inspect|vehicle standard"), ("spend_intelligence", "wydat sluzb|wydat wywiad|intelligence spend"), ("spend_culture", "wydat kultur|culture spend"), ("spend_housing", "budown spolecz|mieszkan spolecz|mieszkan komunal|budow mieszkan|council hous|social hous"), ("spend_foreign_aid", "pomoc zagran|foreign aid"),
    ("subsidy_farming", "doplat rolnic|dotac rolnic|farm subsid"), ("subsidy_energy", "doplat energ|doplat prad|energy subsid"), ("subsidy_industry", "wspar przemys|industry support"), ("subsidy_hightech", "wspar technolog|doplat technolog|high tech"), ("subsidy_renewables", "wspar odnawial|doplat odnawial|doplat wiatr|doplat slon|renewabl"),
    ("business_regulation", "koncesj|zezwol firm|pozwolen firm|licencj zawod|permits business|licences business|licenses business|regulac gospod|biurokr|deregul|red tape|business regulat"), ("environment_regulation", "zielon lad|green deal|norm srodow|ochron srodow|environment"), ("antitrust", "ochron konkur|monopol|antitrust"), ("nuclear_power", "energ jadr|energ atom|elektrown atom|elektrown jadr|nuclear power|nuclear energ"), ("crypto_policy", "kryptowal|crypto"),
    ("cb_independence", "niezal bank|bank centraln|central bank"), ("inflation_target", "cel inflac|inflation target"), ("platform_rules", "nadzor platform|regulac platform|regulac medi spolecz|moderac tresc|platform regulat|regulat platform|online platform|content moderat"), ("media_transparency", "jawnosc wlasnosc medi|wlasciciel medi|media owner|media transparen"), ("press_freedom", "woln pras|woln medi|press freedom"), ("state_media", "medi publicz|state media"), ("propaganda", "propagand"), ("assembly_rights", "zgromadz|protest|assembly"), ("surveillance", "inwigil|podsluch|surveil"),
    ("judicial_independence", "niezal sad|judicial|court independ"), ("internet_control", "kontrol internet|cenzur internet|internet control"), ("gun_rights", "bron paln|broni paln|dostep bron|pozwolen bron|posiad bron|gun"), ("abortion_access", "aborc|abort|przeryw ciaz|usuwan ciaz|terminat pregnan|pregnanc"), ("same_sex_rights", "zwiazk partner|zwiazek partner|civil partner|civil union|lgbt|jednoplc|zwiaz partner|same sex|gay marr"), ("gender_equality", "rown plc|gender equal"),
    ("religion_state", "finansowan kosciol|fundusz koscieln|pieniadz kosciol|dotac kosciol|church fund|fund church|konkordat|rozdzial kosciol|religi|kosciol panst|church state"), ("minority_rights", "praw mniejsz|minority right"), ("immigration", "imigrant|uchodz|refugee|asylum|azyl|imigrac|migrant|immigra"), ("integration_programs", "integrac imigr|integrac cudzoz|integration"), ("drug_policy", "kar narkot|walk narkot|drug polic"), ("cannabis_legal", "marihuan|konop|cannabis|marijuana"), ("alcohol_control", "sprzedaz alkohol|zakaz alkohol|alcohol restrict"),
    ("education_compulsory", "obowiaz szkol|compulsory school"), ("tuition_fees", "czesne|tuition"), ("engineering_focus", "kierun techn|politechn|engineer"), ("vocational_focus", "szkoln zawod|vocation"), ("private_healthcare", "prywat medyc|prywat sluzb zdrow|private health"), ("public_health", "szczep|profilakt|vaccin"),
    ("conscription", "pobor wojsk|obowiaz sluzb wojsk|sluzb wojsk|conscript|military service"), ("police_powers", "uprawn polic|police power"), ("sentencing", "surow kar|kary wiez|sentenc"), ("anticorruption", "korupc|corrupt"), ("organized_crime_focus", "przestep zorganiz|mafi|organi crime"), ("cyber_defense", "cyberobron|cyberbezp|cyber defen"),
    ("border_control", "plot granic|mur granic|zapor granic|border fence|border wall|kontrol granic|granic|border"), ("election_fairness", "uczciw wybor|election fair"), ("decentralization", "decentral|samorzad"), ("lobbying_transparency", "lobbing|lobby"), ("party_funding_limits", "finans partii|party fund"),
];

const PARDON: &str = "amnest|ulaskaw|pardon|clemency";
const LETOUT: &str = "uwoln|zwolnic$|zwolnij|wypusc|wypuszcz|release|freeing|set free|let out|free all|free the|free every|free political|free people|free half";
const INMATE: &str = "wiezn|wiezi|skazan|osadzon|aresztan|aresztowan|inmate|prison|convict|detainee|serving|odsiad|sentenced|jail";
const BAN: &str = "zakaz|zadn|nie wpuszcz|poza$ szkol|out$ school|zdelegaliz|delegaliz|zabron|zabrania|nielegaln|nie woln|koniec$|precz$|wytepi|wyeliminow|prohib|ban$|bans$|banned$|banning$|outlaw|forbid|illegal|criminali|crack down|no more|stop$|end$";
const HARDBAN: &str = "zakaz|zdelegaliz|delegaliz|zabron|nielegaln|nie woln|prohib|ban$|bans$|banned$|banning$|outlaw|forbid|illegal";
const ALLOW: &str = "zalegaliz|legaliz|legaln|zezwal|zezwolic$|zezwolmy$|dopusc|pozwol|depenaliz|dekryminal|allow|permit|legal$|decriminal|legalis";
const REMOVE: &str = "zlikwid|likwid|znies|znos|zniesien|skasow|rozwiaz|rozwal|zamkn|zamyk|usun|wyrzuc|koniec$|pozby|wygas|zaora|abolish|scrap|rid$|close$|closing|shut|dissolv|end$|ending|eliminat|dismantl|phase out|axe$|disband|repeal|lift$|remov|wind down";
const SELL: &str = "komercjaliz|sprywatyz|prywatyz|prywat|prywaciarz|sprzeda|najemni|privat|sell$|selling|contractor|outsourc|mercenar";
const TAKE: &str = "upanstw|znacjonal|nacjonal|uspolecz|wywlaszcz|przejm|przejac|przejec|przejecie|konfisk|panstwow$|kontrol panstw|nationali|expropriat|public ownership|take over|taking over|seize|state owned|state run|socialis|renationali";
const LOCAL: &str = "samorzad|gmin|powiat|wojewodz|local council|municipal|councils|local government|cities run";
const CHARITY: &str = "kosciol|fundacj|stowarzysz|rodzice$|zakon$|zakony$|spoldziel|church|charit|nonprofit|non profit|parents$|foundation|ngos|cooperativ|volunteer";
const TIMES: &[(&str, f64)] = &[("dwukrot|podwoj|podwoi|dwa razy|double|twice|two times", 2.0), ("trzykrot|potroj|trzy razy|triple|three times", 3.0), ("czterokrot|cztery razy|quadrupl|four times", 4.0), ("pieciokrot|piec razy|five times", 5.0), ("dziesieciokrot|dziesiec razy|tenfold|ten times", 10.0)];
const FREE: &str = "darmow|bezplat|za darmo|free$|no charge";
const POCKET: &str = "kieszen|platna$|platne$|platny$|odplatn|sam placi|sami placa|kto zaplaci|kto placi|zarabial siebie|zarabialy siebie|odklada sam|save for yourself|out of pocket|who pay|who can pay|pay themselves|fee paying|pay per use";
const INSURANCE: &str = "prywat ubezpiecz|polis|private insurance|insurance compan|through insurance|private insurers";
const TAXES: &str = "z podatk|z budzet|leczy podatk|finansowan panstw|oplac panstw|zaplaci panstw|placi panstw|from taxes|tax funded|taxpayer|funded state|paid by state|government pays|state pays";
const ALLWHO: &str = "dla wszystk|dla kazdego|dla kazdej|kazdy obywatel|obcokrajow|for all|for everyone|for everybody|universal|every citizen";
const POORWHO: &str = "najuboz|najbied|biedn|ubogi|potrzebuj|poor$|poorest|needy|low income";
const INSURED: &str = "ubezpieczonych|ubezpieczon|insured|contributors";
const LEVY: &str = "podat|opodatk|oplata$|oplaty$|oplate$|oplat$|danin|akcyz|myto$|bykow|poglown|abonament|haracz|tax$|taxes$|taxing|taxed|levy|levies|fee$|fees$|duty$|charge$|toll";
const BENEFIT: &str = "refund|dofinans|sfinans|reimburs|in vitro darmow|ivf free|zasil|swiadcz|dodatek|dodatk|premi|bon$|bony$|bonow|becikow|doplat|doplac|wyplac|stypend|trzynast|czternast|zapomog|dochod podstaw|dochod gwarant|rent wdow|rozda|dostaj|dostanie|dac$|dajmy|bonus|allowance|benefit|voucher|stamps|grant$|grants$|give$|pay$|stipend|basic income|ubi$|cash for|handout|payment";
const LIMIT: &str = "najwyzej|maksym|maksimum|gorn limit|nie wiec|wiecej niz|limit|ogranicz|co najmniej|przynajmniej|minimum$|obowiazk|obowiazek|przymus|musi$|musza$|kazdy ma|tylko do|nie drozs|nie dluz|polow|zamroz|zabiera|zmniejsz|at most|no more than|max$|maximum|cap$|capped|at least|mandatory|compulsory|must$|may own|nobody|no one|lower|freeze|only$|quota|every company|raise";
const LIFT: &str = "znies zakaz|zniesien zakaz|zlikwid zakaz|skasow zakaz|uchyl|cofn zakaz|koniec$ zakaz|lift ban|lifting ban|repeal ban|repeal prohibition|end$ ban|end$ prohibition|scrap ban|unban";
const DUTY: &str = "obowiazk|obowiazek|przymus|musi$|musza$|nakaz|mandatory|compulsory|must$|require";
const UP: &str = "latwiejsz|easier|szerszy|przywroc|bring back|restore|podnies|podwyz|podnos|zwieksz|wzmocn|rozszerz|wprowad|wieksz|wiecej|podwoi|dwa razy|raise|increas|expand|strength|introduc|more$|double|bigger|boost";
const DOWN: &str = "deport|nizsz|niska$|niski$|tansz|obniz|zmniejsz|ogranicz|oslab|ciec$|cieci|tnie$|tniemy|redu|zabra|odebra|zabier|mniejsz|polow|lower|cut$|cuts$|decreas|weaken|less$|halve|smaller|slash|defund|take away";
const SKIP: [&str; 34] = ["od", "dla", "na", "nowy", "nowa", "wprowadzic", "wprowadzam", "wprowadzamy", "a", "an", "the", "on", "of", "for", "is", "be", "it", "make", "ze", "z", "zeby", "chce", "we", "should", "nie", "mozna", "wolno", "introduce", "new", "kazdy", "ma", "musi", "everyone", "must"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Percent, Money, Plain }
#[derive(Clone, Debug)]
struct Num { value: f64, kind: Kind, relative: bool, unit: String }
impl Num {
    fn years(&self) -> bool { ["lat", "rok", "year"].iter().any(|x| self.unit.starts_with(x)) }
    fn weeks(&self) -> bool { ["tyg", "week"].iter().any(|x| self.unit.starts_with(x)) }
    fn months(&self) -> bool { ["mies", "month"].iter().any(|x| self.unit.starts_with(x)) }
}
fn spoken(w: &str) -> Option<f64> {
    Some(match w {
        "jeden" | "jedno" | "jedna" | "jednego" | "one" => 1.0, "dwa" | "dwie" | "dwoch" | "dwoje" | "two" => 2.0, "trzy" | "trzech" | "three" => 3.0, "cztery" | "czterech" | "four" => 4.0, "piec" | "pieciu" | "five" => 5.0, "szesc" | "szesciu" | "six" => 6.0, "siedem" | "siedmiu" | "seven" => 7.0, "osiem" | "osmiu" | "eight" => 8.0, "dziesiec" | "dziesieciu" | "ten" => 10.0,
        "dwanascie" | "twelve" => 12.0, "pietnascie" | "fifteen" => 15.0, "dwadziescia" | "dwudziestu" | "twenty" => 20.0, "trzydziesci" | "trzydziestu" | "thirty" => 30.0, "czterdziesci" | "forty" => 40.0, "piecdziesiat" | "fifty" => 50.0, "szescdziesiat" | "sixty" => 60.0, "siedemdziesiat" | "seventy" => 70.0, "sto" | "stu" | "hundred" => 100.0, "tysiac" | "tysiaca" | "thousand" => 1000.0, "polowa" | "polowe" | "half" => 0.5,
        _ => [("dwudziestogodz", 20.0), ("trzydziestogodz", 30.0), ("trzydziestopieciogodz", 35.0), ("czterdziestogodz", 40.0), ("osmiu", 8.0), ("czterodniow", 4.0), ("trzydniow", 3.0), ("szesciodniow", 6.0), ("szescdziesiat", 60.0), ("siedemdziesiat", 70.0), ("osiemdziesiat", 80.0)].iter().find(|x| w.starts_with(x.0))?.1,
    })
}
fn numbers(p: &str) -> Vec<Num> {
    let loose: Vec<char> = p.chars().collect();
    let p: String = loose.iter().enumerate().map(|(i, c)| if *c == '-' && i > 0 && loose[i - 1].is_ascii_digit() && loose.get(i + 1).is_some_and(|x| x.is_alphabetic()) { ' ' } else { *c }).collect();
    let toks: Vec<String> = p.replace('$', " $ ").replace('€', " € ").replace('£', " £ ").split_whitespace().map(|t| t.trim_matches(|c: char| !c.is_alphanumeric() && !"%$€£".contains(c)).to_string()).filter(|t| !t.is_empty()).collect();
    let cash = |t: &str| ["zl", "zloty", "zlote", "zlotych", "pln", "euro", "eur", "usd", "dolar", "dolarow", "dollars", "dollar", "funtow", "pounds", "gbp", "koron", "frankow", "rubli", "hrywien", "$", "€", "£", "yen", "jenow"].contains(&t);
    let mut out: Vec<Num> = vec![];
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        let raw = t.trim_end_matches('%').replace(',', ".");
        let digits = raw.trim_end_matches(|c: char| c.is_alphabetic());
        let tail = &raw[digits.len()..];
        let plain = digits.parse::<f64>().ok();
        let Some(mut value) = plain.or_else(|| spoken(t)) else { i += 1; continue };
        let from = i;
        let mut j = i + 1;
        if plain.is_some() { while value >= 1.0 && value.fract() == 0.0 && toks.get(j).is_some_and(|x| x.len() == 3 && x.chars().all(|c| c.is_ascii_digit())) { value = value * 1000.0 + toks[j].parse::<f64>().unwrap_or(0.0); j += 1; } }
        if ["k", "tys"].contains(&tail) { value *= 1e3; }
        if let Some(x) = toks.get(j) { if x.starts_with("tys") || x == "thousand" { value *= 1e3; j += 1; } else if x.starts_with("mln") || x.starts_with("milion") || x.starts_with("million") { value *= 1e6; j += 1; } }
        let next = toks.get(j).map_or("", String::as_str);
        if next.starts_with("plus") { i = j + 1; continue; }
        let kind = if t.ends_with('%') || next == "%" || next.starts_with("proc") || next.starts_with("perc") { Kind::Percent } else if cash(next) || from > 0 && cash(&toks[from - 1]) || ["zl", "pln", "eur", "usd"].contains(&tail) { Kind::Money } else { Kind::Plain };
        out.push(Num { value, kind, relative: from > 0 && ["o", "by"].contains(&toks[from - 1].as_str()), unit: next.to_string() });
        i = j.max(i + 1);
    }
    out
}

type Guess = Option<(usize, Vec<LawOp>)>;
pub struct Ear<'a> { pub w: &'a World, pub data: &'a GameData, pub c: CountryId, crowd: Crowd, vocab: std::collections::BTreeSet<String>, pub spell: std::cell::Cell<bool> }
pub struct Clause { pub raw: String, p: String, pub ws: Vec<String>, nums: Vec<Num> }
impl Clause {
    fn new(s: &str) -> Self { let p = plain(s); Clause { raw: s.trim().to_string(), ws: words(&p), nums: numbers(&p), p } }
    pub fn count(&self) -> Option<f64> { self.nums.iter().find(|x| x.kind == Kind::Plain && !x.years()).map(|x| x.value) }
    pub fn times(&self) -> Option<f64> { TIMES.iter().find(|t| self.is(t.0)).map(|t| t.1).or_else(|| self.nums.iter().find(|x| x.value > 1.0 && (x.unit.starts_with("razy") || x.unit.starts_with("krotn") || x.unit.starts_with("times"))).map(|x| x.value)) }
    fn half(&self) -> bool { self.is("o$ polow|by$ half|halv|in half|half of|cut$ half") }
    pub fn is(&self, say: &str) -> bool { any(&self.ws, say) }
    fn keeps(&self) -> bool { self.nums.is_empty() && self.ws.first().is_some_and(|w| any(std::slice::from_ref(w), "zostaw|pozostaw|zachowa|leave$|keep$|spare$")) }
}
fn top<'a, T>(it: impl Iterator<Item = (usize, &'a T)>) -> Option<(usize, &'a T)> { it.filter(|x| x.0 > 0).fold(None, |a, b| if a.is_none_or(|a: (usize, &T)| b.0 > a.0) { Some(b) } else { a }) }

fn sounds(w: &str) -> String { w.replace("rz", "z").replace("sz", "s").replace("ch", "h").replace('w', "f") }
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 { return false; }
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let rest = |s: &[char], k: usize| s.get(k..).map(<[char]>::to_vec).unwrap_or_default();
    rest(&a, i + 1) == rest(&b, i + 1) || rest(&a, i + 1) == rest(&b, i) || rest(&a, i) == rest(&b, i + 1)
}
impl<'a> Ear<'a> {
    pub fn new(w: &'a World, data: &'a GameData, c: CountryId) -> Self {
        let mut vocab = std::collections::BTreeSet::new();
        let mut take = |s: &str| for x in s.split(['|', ' ', '-']) { let x = x.trim_end_matches('$'); if x.len() >= 5 { vocab.insert(x.to_string()); } };
        for s in [BAN, ALLOW, REMOVE, SELL, TAKE, LOCAL, CHARITY, LEVY, BENEFIT, LIMIT, DUTY, PARDON, LETOUT, INMATE, UP, DOWN, INSURANCE, POORWHO, crate::plan::WORDS] { take(s); }
        for (_, s) in GOODS { take(s); }
        for (_, s) in INDUSTRIES { take(s); }
        for (_, s) in ALIASES { take(s); }
        for d in &data.book.institutions { take(&d.say); }
        for d in &data.book.matters { take(&d.say); }
        for d in &data.countries { for x in words(&plain(&d.name_pl)).iter().chain(&words(&plain(&d.name_en))) { take(&stem(x)); } }
        for d in &data.goods { for x in words(&plain(&d.name_pl)).iter().chain(&words(&plain(&d.name_en))) { take(&stem(x)); } }
        for d in &data.policies { for x in words(&plain(&d.name_pl)).iter().chain(&words(&plain(&d.name_en))) { take(&stem(x)); } }
        Ear { w, data, c, crowd: Crowd::of(w.country(c)), vocab, spell: std::cell::Cell::new(false) }
    }
    fn known(&self, w: &str) -> bool { self.vocab.iter().any(|v| w.starts_with(v.as_str()) && v.len() * 10 >= w.len() * 6) }
    fn respell(&self, w: &str) -> Option<String> {
        let n = w.chars().count();
        if n < 6 || w.chars().any(|c| c.is_ascii_digit()) || self.known(w) { return None; }
        let cut = |s: &str, k: usize| s.chars().take(k).collect::<String>();
        let first = sounds(w).chars().next();
        self.vocab.iter().filter(|v| sounds(v).chars().next() == first).filter(|v| { let k = v.chars().count(); k <= n + 1 && (sounds(w).starts_with(&sounds(v)) || n >= 7 && k >= 6 && (k.saturating_sub(1)..=k + 1).any(|j| near(&cut(w, j), v))) }).max_by_key(|v| v.len()).cloned()
    }
    pub fn clause(&self, s: &str) -> Clause { let mut c = Clause::new(s); if self.spell.get() { for w in &mut c.ws { if let Some(x) = self.respell(w) { *w = x; } } } c }
}
const SETS: &[(&str, &[&str])] = &[("polityk klimat|climate polic|zielon lad|green deal", &["carbon_tax", "environment_regulation", "subsidy_renewables"]), ("wszystk zasil|wszystk swiadcz|wszelk zasil|caly socjal|all benefit|all welfare|every benefit", &["unemployment_benefit", "social_assistance", "child_benefit"])];
const PIT: &str = "pit$|pitu$|pitem$|podat dochod|podat od dochod|income tax|incom tax";
const SYSTEMS: &[(Regime, &str)] = &[(Regime::SemiPresidential, "polprezydenc|semi presidential"), (Regime::Presidential, "system prezydenc|ustroj prezydenc|republik prezydenc|presidential system|presidential republic"), (Regime::Parliamentary, "system parlament|ustroj parlament|republik parlament|parliamentary system|parliamentary republic"), (Regime::AbsoluteMonarchy, "monarch absol|absolut monarch|absolut king"), (Regime::ConstitutionalMonarchy, "monarch|restore king"), (Regime::Junta, "wojskow junt|rzady wojsk|military rule|military junta"), (Regime::OneParty, "jednoparty|one party state|single party state"), (Regime::Theocracy, "teokrac|panstw wyznan|theocra"), (Regime::Autocracy, "dyktatur|autokrac|wladz absolut|dictatorship|absolute power")];

impl Ear<'_> {
    fn co(&self) -> &Country { self.w.country(self.c) }
    fn local(&self, x: f64) -> f64 { x / self.co().currency.per_usd.max(1e-9) }
    pub fn named(&self, ws: &[String], names: [&str; 2]) -> usize { names.iter().map(|n| { let st: Vec<String> = words(&plain(n)).iter().filter(|x| x.len() > 2).map(|x| stem(x)).collect(); if !st.is_empty() && st.iter().all(|s| has(ws, s)) { st.iter().map(String::len).sum() } else { 0 } }).max().unwrap_or(0) }
    pub fn good(&self, ws: &[String]) -> Option<(usize, String)> {
        let mut best: Option<(usize, String)> = None;
        let mut offer = |n: usize, id: &str| if n > 2 && best.as_ref().is_none_or(|b| n > b.0) { best = Some((n, id.to_string())); };
        for (id, say) in GOODS { offer(grade(ws, say), id); }
        for d in &self.data.goods { offer(self.named(ws, [&d.name_pl, &d.name_en]), &d.id); }
        best
    }
    fn industries(&self, ws: &[String]) -> Option<(usize, Vec<String>)> {
        let mut best: Option<(usize, Vec<String>)> = None;
        for (ids, say) in INDUSTRIES { let n = grade(ws, say); if n > 0 && best.as_ref().is_none_or(|b| n > b.0) { best = Some((n, ids.iter().map(|x| x.to_string()).collect())); } }
        for d in &self.data.industries { let n = self.named(ws, [&d.name_pl, &d.name_en]); if n > 3 && best.as_ref().is_none_or(|b| n > b.0) { best = Some((n, vec![d.id.clone()])); } }
        best
    }
    fn matter(&self, ws: &[String], kind: &str) -> Option<(usize, &MatterDef)> { top(self.data.book.of(kind).map(|m| (grade(ws, &m.say), m))) }
    fn institution(&self, ws: &[String]) -> Option<(usize, &InstitutionDef)> { top(self.data.book.institutions.iter().map(|m| (grade(ws, &m.say).max(self.named(ws, [&m.name_pl, &m.name_en])), m))) }
    fn policy(&self, ws: &[String]) -> Option<(usize, PolicyId)> {
        let mut found: Option<(usize, PolicyId)> = None;
        let mut offer = |n: usize, id: PolicyId| if n > 0 && found.is_none_or(|f| n > f.0) { found = Some((n, id)); };
        for (id, say) in ALIASES { if let Some(p) = self.data.find_policy(id) { offer(grade(ws, say), p); } }
        for (i, d) in self.data.policies.iter().enumerate() { offer(self.named(ws, [&d.name_pl, &d.name_en]), PolicyId(i as u16)); }
        found
    }
    pub fn country(&self, ws: &[String]) -> Option<String> { let me = &self.co().iso3; top(self.data.countries.iter().map(|d| (self.named(ws, [&d.name_pl, &d.name_en]), d)).filter(|x| x.0 >= 3 && x.1.iso3 != *me)).map(|x| x.1.iso3.clone()) }
    fn label(&self, cl: &Clause) -> String {
        let clean = |t: &str| plain(t.trim_matches(|c: char| !c.is_alphanumeric()));
        let skip = |w: &str| { let ws = [w.to_string()]; SKIP.contains(&w) || [BAN, ALLOW, REMOVE, LEVY, BENEFIT, DUTY].iter().any(|v| any(&ws, v)) };
        let toks: Vec<&str> = cl.raw.split_whitespace().collect();
        let from = toks.iter().position(|t| !skip(&clean(t))).unwrap_or(0);
        toks[from..].iter().take(9).copied().collect::<Vec<_>>().join(" ").trim_matches(|c: char| ".,;!?".contains(c)).to_string()
    }

    fn trade(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        let off = cl.is(REMOVE);
        let good = self.good(&cl.ws).map(|g| g.1);
        let rate = cl.nums.first().map(|n| n.value / 100.0);
        if cl.is("embarg") { let country = self.country(&cl.ws)?; return Some(vec![LawOp::Embargo { country, good, on: !off }]); }
        if cl.is("clo$|cla$|cel$|tariff") { let country = self.country(&cl.ws); if country.is_some() || good.is_some() { return Some(vec![LawOp::Tariff { country, good, rate: if off { 0.0 } else { rate.unwrap_or(0.2) } }]); } }
        if cl.is("eksport|wywoz$|wywozu$|export") && (cl.is(BAN) || off) { return Some(vec![LawOp::ExportBan { good: good?, on: !off }]); }
        None
    }
    fn frontier(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        const SHUT: &str = "zamkn|zamyk|zablok|blokad|blokow|wstrzym|zatrzym|zakaz|odci$|odciac|odciec|zakrec|przykrec|nie wpuszcz|zero$|close|closing|closure|shut|block|ban$|bans$|banning|stop|halt|cut off|deny|no$";
        const FREED: &str = "otworz|otwier|otwar|wznow|wznaw|odblok|zniesien|znies|przywroc ruch|open|reopen|resume|lift|unblock|abolish";
        let transit = cl.is("tranzyt|transit");
        let pipes = cl.is("gazociag|ropociag|rurociag|pipeline|interkonektor|interconnector");
        let ports = cl.is("port$|porty$|portow$|portach$|ports$|harbour|harbor");
        let sky = cl.is("przestrzen powietrz|przestrzeni powietrz|airspace|air space");
        let line = cl.is("granic|przejsc|przejsci|border|crossing|frontier") && !cl.is("mur$|muru$|plot$|plotu$|zapor|wall$|fence|szczeln|uszczeln|seal|straz|guard");
        if !(transit || pipes || ports || sky || line) { return None; }
        const PEOPLES: [(&str, &str); 34] = [("RUS", "rosyjsk|rosjan|russian"), ("BLR", "bialorusk|belarusian"), ("UKR", "ukrainsk|ukrainian"), ("DEU", "niemieck|german$"), ("CZE", "czesk|czech"), ("SVK", "slowack|slovak"), ("LTU", "litewsk|lithuanian"), ("LVA", "lotewsk|latvian"), ("EST", "estonsk|estonian"), ("FIN", "finsk|finnish"), ("SWE", "szwedzk|swedish"), ("NOR", "norwesk|norwegian"), ("HUN", "wegiersk|hungarian"), ("ROU", "rumunsk|romanian"), ("FRA", "francusk|french"), ("GBR", "brytyjsk|british"), ("ESP", "hiszpansk|spanish"), ("ITA", "wlosk|italian"), ("TUR", "tureck|turkish"), ("CHN", "chinsk|chinese"), ("IND", "indyjsk|indian"), ("PAK", "pakistansk|pakistani"), ("IRN", "iransk|iranian"), ("ISR", "izraelsk|israeli"), ("USA", "amerykansk|american"), ("CAN", "kanadyjsk|canadian"), ("MEX", "meksykansk|mexican"), ("KAZ", "kazachsk|kazakh"), ("SRB", "serbsk|serbian"), ("POL", "polsk|polish"), ("GEO", "gruzinsk|georgian"), ("AZE", "azersk|azerbejdzansk|azerbaijani"), ("ARM", "ormiansk|armenian"), ("MDA", "moldawsk|moldovan")];
        let me = &self.co().iso3;
        let country = self.country(&cl.ws).or_else(|| PEOPLES.iter().find(|x| x.0 != me && cl.is(x.1)).map(|x| x.0.to_string()));
        let op = |matter: &str, level: &str, rate: f64, quota: f64| LawOp::Border { country: country.clone().filter(|k| k != me), matter: matter.into(), level: level.into(), rate, quota };
        let fits = |v: Vec<LawOp>| ni_core::laws::validate(self.w, self.data, self.c, &v).is_ok().then_some(v);
        if transit {
            let pct = cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(0.02, |x| x.value / 100.0);
            let fee = cl.is("oplat|myto|myta$|fee$|fees$|toll|charge");
            let level = if cl.is(FREED) || cl.is("zlikwid|skasow|scrap|repeal") { "open" } else if fee { "fee" } else if cl.is("kontyngent|limit|pozwolen|zezwolen|quota|permit|ogranicz") { "quota" } else if cl.is(SHUT) { "closed" } else { return None };
            let count = cl.nums.iter().find(|x| x.kind == Kind::Plain && !x.years() && !x.months()).map_or(0.0, |x| if x.value >= 1000.0 { x.value / 1000.0 } else { x.value });
            return fits(vec![op("transit", level, if level == "fee" { pct } else { 0.0 }, if level == "quota" { count } else { 0.0 })]);
        }
        country.as_ref()?;
        let level = if cl.is("kontrol|control|checks$|check$|wiz$|wizy$|visa") { if cl.is(FREED) || cl.is(REMOVE) { "open" } else { "checks" } } else if cl.is(FREED) { "open" } else if cl.is(SHUT) { "closed" } else if pipes && cl.is(DOWN) { "reduced" } else { return None };
        if pipes { return fits(vec![op("pipes", if level == "checks" { "reduced" } else { level }, 0.0, 0.0)]); }
        if ports || sky { return if level == "checks" { None } else { fits(vec![op(if ports { "ports" } else { "air" }, level, 0.0, 0.0)]) }; }
        let folk = cl.is("ludzi|osob|podroz|turyst|migrant|people|travel|tourist|visa|wiz$|wizy$");
        let goods = cl.is("towar|ciezarow|tir$|tiry$|tirow$|ladun|goods|cargo|truck|freight|lorr");
        let mut v = vec![];
        if folk || !goods { v.push(op("people", level, 0.0, 0.0)); }
        if goods || !folk && level != "checks" { v.push(op("goods", level, 0.0, 0.0)); }
        fits(v)
    }
    fn fixed(&self, id: &str, value: f64) -> LawOp { let d = &self.data.policies[self.data.policy(id).i()]; LawOp::SetPolicy { policy: id.into(), value: value.clamp(d.min, d.max) } }
    fn pit(&self, cl: &Clause) -> Guess {
        const ALL: [&str; 3] = ["income_tax_low", "income_tax_mid", "income_tax_high"];
        if !cl.is(PIT) || cl.is("firm|cit$|korpor|corporat|spolek|najbog|bogat|najbied|klas sredn|rich$|wealthy|middle") { return None; }
        let now = |id: &str| self.co().policy(self.data.policy(id));
        let pct = cl.nums.iter().find(|x| x.kind == Kind::Percent);
        let to = |f: &dyn Fn(f64) -> f64| ALL.iter().map(|id| self.fixed(id, f(now(id)))).collect::<Vec<_>>();
        let ops = if cl.is(REMOVE) || cl.is("zero$|zera$|zerow") { to(&|_| 0.0) }
            else if let Some(x) = pct { let v = x.value / 100.0; if cl.is("powyz|ponad|above|over$|more than") { vec![self.fixed("income_tax_high", v)] } else if x.relative { to(&|o| if cl.is(DOWN) { o - v } else { o + v }) } else { to(&|_| v) } }
            else if cl.half() { to(&|o| o * 0.5) } else if cl.is(DOWN) { to(&|o| o * 0.8) } else if cl.is(UP) { to(&|o| o * 1.2) } else { return None };
        Some((30, ops))
    }
    fn many(&self, cl: &Clause) -> Guess {
        if let Some((_, ids)) = SETS.iter().find(|s| cl.is(s.0)) { if cl.is(REMOVE) || cl.is("zrezygn|rezygnac|wypowiedz|odrzuc|give up|reject|ditch") {
            let mut ops: Vec<LawOp> = ids.iter().map(|id| self.fixed(id, if *id == "environment_regulation" { self.co().policy(self.data.policy(id)) * 0.4 } else { 0.0 })).collect();
            if ids.contains(&"social_assistance") { ops.extend(self.co().measures.iter().filter_map(|m| match &m.op { LawOp::Benefit { who, label, .. } => Some(LawOp::Benefit { who: who.clone(), label: label.clone(), amount: 0.0, condition: String::new() }), _ => None })); }
            return Some((34, ops));
        } }
        if cl.is("spolk panstw|spolek panstw|panstwow spol|panstwow firm|firm panstw|state compan|state firm|state owned compan|state owned enterpr") && cl.is(SELL) {
            let keep = ["power", "arms", "advanced_arms", "gas_extraction", "oil", "water"];
            let budget = |f: &Firm| { let d = &self.data.industries[f.industry.i()]; matches!(d.sector.as_str(), "public" | "illegal") || d.id == "research_ind" };
            let spare = cl.is("zbedn|niepotrzeb|unnecessary|surplus|needless");
            let mut firms: Vec<&Firm> = self.co().firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::State && !budget(f) && !(spare && keep.iter().any(|k| self.data.industries[f.industry.i()].id.starts_with(k)))).collect();
            firms.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
            let ops: Vec<LawOp> = firms.iter().take(12).map(|f| LawOp::Privatize { firm: f.id, share: 1.0 }).collect();
            return (!ops.is_empty()).then_some((34, ops));
        }
        if cl.is("import|przywoz|przywozu") && (cl.is(BAN) || cl.is(DOWN) || cl.is(LIMIT)) {
            let rate = cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(if cl.is(HARDBAN) { 5.0 } else { 0.3 }, |x| x.value / 100.0);
            let goods: Vec<String> = if cl.is("zywnosc|zywnosci|jedzen|food") { ["processed_food", "meat_dairy", "cereals", "fruit_veg", "sugar_crops"].iter().filter(|g| self.data.find_good(g).is_some()).map(|g| g.to_string()).collect() } else { self.good(&cl.ws).map(|g| g.1).into_iter().collect() };
            let country = self.country(&cl.ws);
            if !goods.is_empty() { return Some((30, goods.into_iter().map(|g| LawOp::Tariff { country: country.clone(), good: Some(g), rate }).collect())); }
        }
        if cl.is("mieszkan|dom$|domow$|flats|homes|houses|apartments") && cl.is("wynajem|najem|spolecz|komunal|panstw|tani|budow|zbud|wybud|social|rent$|cheap|affordable|build") {
            if let Some(n) = cl.nums.iter().find(|x| x.kind == Kind::Plain && x.value >= 1000.0) {
                let cost = n.value * self.crowd.mean * 12.0 * 7.0 / 1e6 / 5.0;
                let now = self.co().policy(self.data.policy("spend_housing"));
                return Some((30, vec![self.fixed("spend_housing", now + cost / self.crowd.gdp)]));
            }
        }
        if cl.is("jednolit|uniform|single rate|flat$") && cl.is("vat") { if let Some(x) = cl.nums.iter().find(|x| x.kind == Kind::Percent) { return Some((34, vec![self.fixed("vat", x.value / 100.0), self.fixed("vat_food", x.value / 100.0)])); } }
        if cl.is("aborc|abort|przeryw ciaz|pregnan") && !cl.is(HARDBAN) { if let Some(x) = cl.nums.iter().find(|x| x.weeks() || x.months()) { let weeks = if x.weeks() { x.value } else { x.value * 4.35 }; return Some((30, vec![self.fixed("abortion_access", 0.35 + 0.027 * weeks)])); } }
        if cl.is("zwiazk partner|zwiazek partner|civil partner|civil union") && !cl.is(HARDBAN) && !cl.is(REMOVE) { return Some((30, vec![self.fixed("same_sex_rights", self.co().policy(self.data.policy("same_sex_rights")).max(0.65))])); }
        None
    }
    fn system(&self, cl: &Clause) -> Guess {
        if cl.is(HARDBAN) || cl.is("wybor|election") { return None; }
        SYSTEMS.iter().find(|s| cl.is(s.1)).map(|s| (22, vec![LawOp::ChangeRegime { regime: s.0 }]))
    }
    fn swap(&self, s: &str) -> Option<Vec<LawOp>> {
        let p = plain(s);
        let marks = [("zastap", vec![" jednym ", " jedna ", " podatkiem ", " oplata ", " danina "]), ("zamiast ", vec![" podat", " danin", " oplat"]), ("replace", vec![" with ", " by "]), ("instead of ", vec![" a tax", " a levy", ", "])];
        let (start, ends) = marks.iter().find(|m| p.contains(m.0))?;
        let from = p.find(start)?;
        let at = ends.iter().filter_map(|e| p[from..].find(e).map(|i| from + i)).min()?;
        let (old, new) = (&p[from..at], &p[at..]);
        let mut ops = vec![];
        let mut sum = 0.0;
        let now = |id: &str| self.co().policy(self.data.policy(id));
        let o = Clause::new(old);
        if o.is(PIT) { sum += now("income_tax_mid"); for id in ["income_tax_low", "income_tax_mid", "income_tax_high"] { ops.push(self.fixed(id, 0.0)); } }
        for (say, id) in [("zus$|zusu$|skladk|contributions", "social_contributions"), ("cit$|citu$|podat firm|corporate tax", "corporate_tax"), ("vat$|vatu$", "vat")] { if o.is(say) { sum += now(id); ops.push(self.fixed(id, 0.0)); if id == "vat" { ops.push(self.fixed("vat_food", 0.0)); } } }
        if ops.is_empty() { return None; }
        let n = self.clause(&format!("podatek {new}"));
        let (_, mut fresh) = self.levy(&n)?;
        if let Some(LawOp::Levy { rate, .. }) = fresh.first_mut() { if !n.nums.iter().any(|x| x.kind == Kind::Percent) { *rate = if n.is("polow|half") { sum * 0.5 } else { sum }; } }
        ops.append(&mut fresh);
        Some(ops)
    }
    fn dials(&self, cl: &Clause) -> Guess {
        let (n, pid) = self.policy(&cl.ws)?;
        let key = self.data.policies[pid.i()].id.as_str();
        if key == "minimum_wage" && cl.times().or(cl.is("krotnos").then_some(1.0)).is_some() && self.matter(&cl.ws, "limit").is_some_and(|m| m.1.unit == "times") { return None; }
        if key == "antitrust" && self.institution(&cl.ws).is_some() { return None; }
        let d = &self.data.policies[pid.i()];
        let old = self.co().policy(pid);
        let set = |value: f64| vec![LawOp::SetPolicy { policy: d.id.clone(), value: value.clamp(d.min, d.max) }];
        if d.id == "working_week" { if let Some(x) = cl.nums.iter().find(|x| (2.0..=7.0).contains(&x.value)) { return Some((n + 8, set(x.value * 8.0))); } }
        let (up, down, allow) = (cl.is(UP), cl.is(DOWN), cl.is(ALLOW));
        if d.id == "border_control" && cl.is("zamkn|zamyk|szczeln|uszczeln|mur$|muru$|plot$|plotu$|zapor|close|seal|shut|wall$|fence") { return Some((n + 6, set(d.max))); }
        if d.id == "border_control" && cl.is("otworz|otwart|open") { return Some((n + 6, set(d.min))); }
        if d.id == "immigration" && (cl.is("nielegaln|illegal") || cl.is("uchodz|refugee|asylum|azyl") && cl.is("zadn|nie wpuszcz|no$|zero$|stop$")) { return Some((n + 14, set(old * if cl.is("uchodz|refugee|asylum|azyl") { 0.4 } else { 0.7 }))); }
        if d.id == "immigration" && cl.is("wpusc|wpuszcz|przyjm|admit|welcome|let$") && cl.is("nie$|zadn|no$|not$|never|nobody") { return Some((n + 8, set(d.min))); }
        if d.id == "immigration" && cl.is("otworz|otwier|otwar|wpusc|wpuszcz|przyjm|open|admit|welcome|let$") && !cl.is(BAN) && !cl.is("nie$|no$|not$|never") { return Some((n + 8, set(if cl.is("wszystk|kazd|all$|every|everyone|anyone|granic|border") { d.max } else { old + 0.3 * (d.max - d.min) }))); }
        if !cl.is(REMOVE) || cl.half() { if let Some(k) = cl.times().map(|k| if down { 1.0 / k } else { k }).or(cl.half().then_some(if up { 1.5 } else { 0.5 })) { if d.unit != "bool" { return Some((n + 7, set(old * k))); } } }
        let up = up || !down && cl.is("dla kazd|dla wszystk|for every|for all");
        let allow = (allow || cl.is(DUTY)) && !cl.is(REMOVE) || cl.is(LIFT);
        let ban = (cl.is(BAN) || cl.is(REMOVE)) && !(allow && !cl.is("nielegaln|illegal"));
        let k = if d.unit == "years" { 1.0 } else { 100.0 };
        let fit = |x: &&Num| x.kind != Kind::Money && if d.unit == "years" { x.kind == Kind::Plain && (x.relative || (d.min * 0.7..=d.max * 1.3).contains(&x.value)) } else { x.kind == Kind::Percent || x.value <= 100.0 && x.relative };
        let span = d.max - d.min;
        let value = if d.unit == "bool" { if ban { 0.0 } else { 1.0 } }
            else if cl.is("zera$|zero$|zerow") { 0.0 }
            else if let Some(x) = cl.nums.iter().find(|x| d.unit == "wage" && x.kind == Kind::Money) { let v = self.local(x.value) / self.co().econ.m.wage.max(1e-9); if x.relative { old + if down { -v } else { v } } else { v } }
            else if let Some(x) = cl.nums.iter().find(fit) { if x.relative { old + if down { -x.value } else { x.value } / k } else { x.value / k } }
            else if cl.is("dwa razy|podwoi|double") { old * 2.0 }
            else if ban { d.min } else if allow || cl.is("peln|full$|complete") { d.max } else if down { old - span * 0.15 } else if up { old + span * 0.15 } else { return None };
        Some((n + 4, set(value)))
    }
    fn levy(&self, cl: &Clause) -> Guess {
        if !cl.is(LEVY) || cl.is(TAXES) { return None; }
        let hit = self.matter(&cl.ws, "levy");
        let tax = self.policy(&cl.ws).filter(|x| self.data.policies[x.1.i()].domain == "tax" && hit.is_none_or(|h| x.0 > h.0 + 8));
        if let Some((n, p)) = tax { let d = &self.data.policies[p.i()]; let old = self.co().policy(p); return Some(self.dials(cl).map_or_else(|| (n + 6, vec![LawOp::SetPolicy { policy: d.id.clone(), value: (old + (d.max - d.min) * 0.15).min(d.max) }]), |x| (x.0 + 2, x.1))); }
        let (n, m) = match hit { Some(h) => h, None => (2, self.data.book.matter("levy", "other")?) };
        let pct = cl.nums.iter().find(|x| x.kind == Kind::Percent).map(|x| (x.value / 100.0).min(1.0));
        let cash = cl.nums.iter().find(|x| x.kind == Kind::Money).map(|x| self.local(x.value) * if cl.is("miesieczn|per month|a month|monthly") { 12.0 } else { 1.0 });
        let usual = m.amount * self.crowd.mean * 12.0;
        let (rate, amount) = if cl.is(REMOVE) { (0.0, 0.0) } else { match (pct, cash) { (_, Some(a)) => (0.0, a), (Some(r), _) => (r, 0.0), _ => (m.rate, if m.rate > 0.0 { 0.0 } else { usual }) } };
        Some((n + 8, vec![LawOp::Levy { base: m.id.clone(), label: if m.id == "other" { self.label(cl) } else { String::new() }, who: String::new(), rate, amount }]))
    }
    fn benefit(&self, cl: &Clause) -> Guess {
        let cash = cl.nums.iter().find(|x| x.kind == Kind::Money);
        let asked = cl.is(BENEFIT);
        if !(asked || cash.is_some() && cl.is("dla$|kazdy$|kazda$|for$|every$|to$")) || cl.is(LEVY) && !asked { return None; }
        let idle = || cl.is("zasil|allowance|benefit").then(|| self.data.book.matter("benefit", "jobless")).flatten().map(|m| (2, m));
        let voucher = || cl.is("bon$|bony$|bonow$|bonu$|voucher").then(|| self.data.book.of("benefit").find(|m| m.id.ends_with("voucher") && any(&cl.ws, &m.say))).flatten().map(|m| (12, m));
        let (n, m) = voucher().or_else(|| self.matter(&cl.ws, "benefit")).or_else(idle)?;
        let condition = if m.id != "all" && cl.is("pracuj|podejm prac|prac spol|who work|working people|if they work") { "work" } else if cl.is("szczep|vaccin") { "vaccinated" } else if cl.is("chodz szkol|attend school") { "school" } else if cl.is(POORWHO) && m.id != "poor" { "poor" } else { "" };
        let yearly = cl.is("roczn|na rok|per year|a year|yearly|annual") && m.id != "newborn";
        let amount = if cl.is(REMOVE) { 0.0 } else { cash.map_or(m.amount * self.crowd.mean, |x| self.local(x.value) / if yearly { 12.0 } else { 1.0 }) };
        Some((n + if cash.is_some() { 9 } else { 7 }, vec![LawOp::Benefit { who: m.id.clone(), label: String::new(), amount, condition: condition.into() }]))
    }
    fn ban(&self, cl: &Clause) -> Guess {
        let allow = cl.is(ALLOW) && !cl.is("nielegaln|illegal|nie wolno") || cl.is(LIFT);
        if !allow && !cl.is(BAN) && !cl.is(REMOVE) { return None; }
        let penalty = if cl.is("kar smierc|death penalty|execut") { Penalty::Death } else if cl.is("wiezien|prison|jail|odsiadk") { Penalty::Prison } else if cl.is("licencj|licence|license") { Penalty::License } else if cl.is("upomnien|warning") { Penalty::Warning } else { Penalty::Fine };
        let enforcement = if cl.is("surow|bezwzgled|bezlitos|strict|zero toleranc|harsh") { 0.8 } else { 0.5 };
        let make = |subject: String, label: String| LawOp::Ban { subject, label, on: !allow, penalty, enforcement, months: 0 };
        let compared = cl.is("wiecej niz|ponad|powyz|mniej niz|poniz|dluz|krotsz|more than|less than|over$|above|below|longer|under$") && !cl.nums.is_empty();
        if compared && self.matter(&cl.ws, "ban").is_none() && self.matter(&cl.ws, "limit").is_some() { return None; }
        let hard = if cl.is(HARDBAN) || allow { 9 } else { 0 };
        if cl.is("depenaliz|dekryminal|decriminal") && (cl.is("narkotyk|drugs$") || self.good(&cl.ws).is_some_and(|g| crate::reform::ILLICIT.contains(&g.1.as_str()))) {
            let now = self.co().policy(self.data.find_policy("drug_policy")?);
            return Some((30, vec![LawOp::SetPolicy { policy: "drug_policy".into(), value: now * (1.0 - prison_rules(self.data).possession) }]));
        }
        if cl.is("narkotyk|drugs$") && !cl.is("heroin|kokain|cocaine|marihuan|marijuana|cannabis") { return Some((14, ["opiates", "cocaine", "synthetic_drugs"].map(|g| make(g.into(), String::new())).to_vec())); }
        match (self.matter(&cl.ws, "ban"), self.good(&cl.ws)) {
            (Some((n, m)), g) if g.as_ref().is_none_or(|g| n + 4 >= g.0) => Some((n + 5 + hard, vec![make(m.id.clone(), if matches!(m.id.as_str(), "dress" | "other_faith") { self.label(cl) } else { String::new() })])),
            (_, Some((n, g))) => Some((n + 5 + hard, vec![make(g, String::new())])),
            _ if !allow && hard > 0 => Some((3, vec![make("other".into(), self.label(cl))])),
            _ => None,
        }
    }
    fn limit(&self, cl: &Clause) -> Guess {
        let marked = cl.is(LIMIT) || cl.is(BAN) || cl.times().is_some() || cl.is("zrownowazon|balanced|zlozon");
        let bare = !cl.is(REMOVE) && !cl.is(LEVY);
        let Some((n, m)) = self.matter(&cl.ws, "limit") else { return (cl.is(DUTY) && cl.ws.len() > 1).then(|| (2, vec![LawOp::Limit { matter: "other".into(), label: self.label(cl), who: String::new(), min: None, max: None, on: true, months: 0 }])) };
        let counted = cl.nums.iter().any(|x| !x.relative);
        if !marked && !(counted && m.unit != "none") && !(m.unit == "none" && (bare || m.id == "foreign_benefits")) { return None; }
        let pick = |x: &Num| -> Option<f64> { match (m.unit.as_str(), x.kind) {
            ("share", Kind::Percent) => Some(x.value / 100.0), ("share", _) => (x.value < 1.0).then_some(x.value),
            ("money", Kind::Percent) => None, ("money", _) => Some(self.local(x.value) / self.crowd.mean.max(1e-9)),
            (_, Kind::Percent | Kind::Money) => None,
            ("months", _) => Some(if x.years() { x.value * 12.0 } else if x.weeks() { x.value / 4.35 } else { x.value }),
            ("days", _) => Some(if x.weeks() { x.value * 5.0 } else { x.value }),
            ("kmh", _) => Some(if cl.p.contains("mph") { x.value * 1.61 } else { x.value }),
            _ => Some(x.value),
        } };
        let forbid = cl.is(BAN) && m.side == "max" && cl.nums.is_empty();
        let share = cl.nums.iter().find(|x| x.relative).map(|x| if x.kind == Kind::Percent { x.value / 100.0 } else { x.value }).filter(|x| *x < 1.0);
        let multiple = if m.unit != "times" && m.unit != "multiple" { None } else if cl.is("plac minim|minimum wage|najnizsz kraj") { cl.times().map(|k| k * self.co().policy(self.data.policy("minimum_wage"))) } else { cl.times() };
        let cut = if m.side == "max" && (cl.half() || share.is_some()) { Some(m.free * (1.0 - share.unwrap_or(0.5))) } else { None };
        let v = multiple.or(cut).or(cl.nums.iter().find_map(pick)).or(forbid.then_some(m.strict)).unwrap_or(if m.unit == "months" && cl.is("rok$|roczny|year$") { 12.0 } else if m.id == "politician_pay" && cl.is("najnizsz|minimaln|minimum") { 0.55 } else { m.default });
        if m.id == "immigrants" {
            let c = self.co();
            let now = (c.society.migration.max(0.0) * 1000.0).max(c.population() * 4.0);
            let share = (cl.nums.first()?.value / now.max(1.0)).clamp(0.0, 3.0);
            return Some((n + 9, vec![LawOp::SetPolicy { policy: "immigration".into(), value: (c.policy(self.data.policy("immigration")) * share).min(1.0) }]));
        }
        let on = m.id == "foreign_benefits" || !cl.is("znies|zniesien|zlikwid|uwoln|scrap|abolish|lift$|repeal") && !(cl.is(HARDBAN) && m.unit == "none") || cl.is("przywroc|bring back");
        if let Some(good) = m.price.clone() { return Some((n + 7, vec![LawOp::PriceControl { good, max_price: on.then_some(v) }])); }
        let (min, max) = match m.side.as_str() { "min" => (Some(v), None), "max" => (None, Some(v)), _ => (None, None) };
        Some((n + if counted { 8 } else { 5 } + if marked { 2 } else { 0 }, vec![LawOp::Limit { matter: m.id.clone(), label: String::new(), who: String::new(), min, max, on, months: 0 }]))
    }
    fn industry(&self, cl: &Clause) -> Guess {
        let permits = "licencj|koncesj|zezwol|licen|permits";
        let rule = if cl.is("monopol") && !cl.is("rozbi|zlam|koniec|break|end$|znies") { Rule::Monopoly }
            else if cl.is(TAKE) { Rule::State }
            else if cl.is("uwoln|otworz|kazdy moze|let anyone|anyone can|open up|liberali|dereg") || cl.is("znies|zlikwid|scrap|abolish|bez$|without") && cl.is(permits) { Rule::Open }
            else if cl.is(permits) { Rule::Licensed }
            else if cl.is(SELL) { Rule::Private } else if cl.is(REMOVE) || cl.is(HARDBAN) { Rule::Closed } else { return None };
        let (n, ids) = self.industries(&cl.ws)?;
        let score = n + if matches!(rule, Rule::Monopoly | Rule::Open | Rule::Licensed) { 9 } else if rule == Rule::Closed { 1 } else { 5 };
        Some((score, ids.into_iter().map(|industry| LawOp::IndustryRule { industry, rule, compensation: 1.0, months: 0 }).collect()))
    }
    fn agency(&self, cl: &Clause) -> Guess {
        let (n, d) = self.institution(&cl.ws)?;
        let now = self.co().institutions.list.get(&d.id).map(|i| i.now).unwrap_or_default();
        let own: Vec<&str> = d.say.split(['|', ' ']).map(|s| s.trim_end_matches('$')).filter(|s| s.len() > 3).collect();
        let rest: Vec<String> = cl.ws.iter().filter(|w| !own.iter().any(|s| w.starts_with(s))).cloned().collect();
        let on = |v: &str| any(&cl.ws, v);
        let off = |v: &str| any(&rest, v);
        let (mut provider, mut funding, mut access, mut scope) = (None, None, None, None);
        let sale = "sprywatyz|prywatyz|privati";
        let private = on("prywat|privat");
        let gone = on(REMOVE);
        if on("monopol") && gone { if d.id == "health" { funding = Some(Funding::Insurance); } else { provider = Some(Provider::Firms); } }
        else if d.id == "health" && gone && on("ubezpiecz|insurance|skladk") && !private { funding = Some(Funding::Insurance); }
        else if (gone || on(HARDBAN) || on("no more")) && (private || on("komercj|commerc")) && !on(sale) { provider = Some(Provider::State); }
        else if on(TAKE) { provider = Some(Provider::State); }
        else if on(SELL) || on("firm$|firmy$|firmom$|firmie$|companies|company") { provider = Some(Provider::Firms); }
        else if off(CHARITY) { provider = Some(Provider::Nonprofit); }
        else if on(LOCAL) { provider = Some(Provider::Local); }
        else if gone { provider = Some(Provider::Nobody); }
        if on("defund") { provider = None; scope = Some((now.scope * 0.5).max(0.1)); }
        if funding.is_some() {} else if off(INSURANCE) { funding = Some(Funding::Insurance); if provider == Some(Provider::Firms) && !on(sale) { provider = None; } }
        else if on(TAXES) { funding = Some(Funding::Taxes); }
        else if on(POCKET) { funding = Some(Funding::Pocket); }
        if on(FREE) { access = Some(Access::All); if matches!(now.funding, Funding::Pocket | Funding::Insurance) || now.access == Access::Workers { funding = Some(Funding::Taxes); } }
        else if on(INSURED) && funding != Some(Funding::Insurance) { access = Some(Access::Insured); }
        else if on(POORWHO) { access = Some(Access::Poor); }
        else if off(ALLWHO) { access = Some(Access::All); if matches!(now.funding, Funding::Pocket | Funding::Insurance) && funding.is_none() { funding = Some(Funding::Taxes); } }
        if on("nfz|krankenkass") && provider == Some(Provider::Nobody) { funding = funding.or(Some(Funding::Taxes)); }
        if funding.is_some() && provider == Some(Provider::Nobody) { provider = None; }
        if d.id == "pensions" && provider.is_none() && funding == Some(Funding::Pocket) { provider = Some(Provider::Nobody); funding = None; }
        if provider == Some(Provider::Firms) && funding.is_none() && matches!(now.funding, Funding::Taxes | Funding::Contributions) && !on("contractor|najemni|outsourc|ochron|zastap|mercenar") { funding = Some(d.sold); }
        if provider == Some(Provider::State) && funding.is_none() && now.provider == Provider::Firms && now.funding != d.funding && d.funding != Funding::Pocket { funding = Some(d.funding); }
        if funding == Some(now.funding) && (provider.is_some() || access.is_some()) { funding = None; }
        if provider.is_none() && funding.is_none() && access.is_none() && scope.is_none() {
            let (up, down) = (on(UP), on(DOWN));
            let (p, _) = d.spend.as_ref().filter(|_| up || down)?;
            let pid = self.data.find_policy(p)?;
            let def = &self.data.policies[pid.i()];
            let k = if on("dwa razy|podwoi|double") { 2.0 } else if on("polow|halve|half") { 0.5 } else if let Some(x) = cl.nums.iter().find(|x| x.kind == Kind::Percent) { if down { 1.0 - x.value / 100.0 } else { 1.0 + x.value / 100.0 } } else if down { 0.75 } else { 1.3 };
            return Some((n + 3, vec![LawOp::SetPolicy { policy: p.clone(), value: (self.co().policy(pid) * k).clamp(def.min, def.max) }]));
        }
        Some((n + 6, vec![LawOp::Institution { institution: d.id.clone(), provider, funding, access, scope, months: 0, compensation: 0.0 }]))
    }
    fn pardon(&self, cl: &Clause) -> Option<Vec<LawOp>> {
        let spared = cl.is(PARDON) && !cl.is("podat|tax$|taxes$|rebel|partyzant|separat|migra|imigra|uchodz|refugee|zus$|dlug|debt") || cl.is(LETOUT) && cl.is(INMATE) && { let at = |say: &str| cl.ws.iter().position(|w| any(std::slice::from_ref(w), say)); cl.is("wiezn|skazan|osadzon|inmate|prisoner|convict") || at("uwoln|zwolnic$|zwolnij|wypusc|wypuszcz|release|free|let$").is_some_and(|i| at(INMATE).is_none_or(|j| i < j)) };
        if !spared || cl.is("jencow|jency|prisoners war") || cl.is("nie$|not$|never$|no$|zakaz|koniec$|end$|stop$|ban$") { return None; }
        let kinds = [("violent", "przemoc|zabojc|zabojst|morder|rozboj|pobic|violen|murder|killer|robber|assault"), ("property", "kradziez|zlodzie|wlaman|majatk|oszust|mieni|theft|thie|burgl|property|fraud"), ("drugs", "narkot|drug|marihuan|marijuana|cannabis"), ("political", "polityczn|political|opozyc|opposition|dysydent|dissident|sumieni|conscience")];
        let mild = cl.is("bez przemoc|nonviolent|non violent|without violen");
        let except = cl.is("oprocz|wyjatk|poza$|except|excluding|but$|apart");
        let named: Vec<&str> = kinds.iter().filter(|x| cl.is(x.1) && !(mild && x.0 == "violent")).map(|x| x.0).collect();
        let who: Vec<&str> = if except && !named.is_empty() { HELD.into_iter().filter(|k| !named.contains(k)).collect() }
            else if !named.is_empty() { named }
            else if mild { vec!["property", "drugs", "other"] }
            else if cl.is("tymczasow|remand|awaiting|pretrial|bez wyrok|przed proces|before trial") { vec!["remand"] }
            else { vec!["all"] };
        let share = cl.nums.iter().find(|x| x.kind == Kind::Percent).map(|x| x.value / 100.0).or(cl.is("polow|half").then_some(0.5)).or(cl.is("jedn trzeci|co trzeci|a$ third|one third|every third").then_some(1.0 / 3.0)).or(cl.is("co dziesiat|jedn dziesiat|every tenth|a$ tenth|one tenth").then_some(0.1)).unwrap_or(1.0).clamp(0.0, 1.0);
        let term = cl.nums.iter().find(|x| x.kind == Kind::Plain && (x.years() || x.months())).map(|x| if x.years() { x.value * 12.0 } else { x.value });
        let months = term.or(cl.is("krotk|drobn|short|petty|minor").then_some(12.0)).unwrap_or(0.0) as i32;
        Some(who.into_iter().map(|k| LawOp::Amnesty { who: k.into(), share, months }).collect())
    }
    fn solemn(&self, cl: &Clause) -> Guess {
        if cl.is(LEVY) || cl.is(BENEFIT) || cl.is("prac|handl|work|trade") { return None; }
        let (n, m) = self.matter(&cl.ws, "declaration")?;
        Some((n + 6, vec![LawOp::Declaration { matter: m.id.clone(), label: cl.raw.trim_matches(|c: char| ".,;!?".contains(c)).chars().take(80).collect(), on: !cl.is("znies|zlikwid|abolish|scrap") }]))
    }

    fn parse(&self, s: &str) -> Option<Vec<LawOp>> {
        let cl = self.clause(s);
        if cl.ws.is_empty() { return None; }
        if let Some(v) = self.pardon(&cl) { return Some(v); }
        if let Some(v) = self.frontier(&cl) { return Some(v); }
        if let Some(v) = self.trade(&cl) { return Some(v); }
        if let Some(v) = self.swap(s) { return Some(v); }
        let mut all: Vec<(usize, Vec<LawOp>)> = [self.pit(&cl), self.many(&cl), self.system(&cl), self.agency(&cl), self.levy(&cl), self.benefit(&cl), self.limit(&cl), self.ban(&cl), self.industry(&cl), self.dials(&cl), self.solemn(&cl)].into_iter().flatten().collect();
        let pct = cl.nums.iter().find(|x| x.kind == Kind::Percent).map(|x| x.value / 100.0);
        if cl.is("dotac|doplat|subsyd|subsid") { if let Some((n, ids)) = self.industries(&cl.ws) { all.push((n + 6, ids.into_iter().map(|industry| LawOp::Subsidy { industry, rate: if cl.is(REMOVE) { 0.0 } else { pct.unwrap_or(0.1) } }).collect())); } }
        if cl.is("cen$|ceny$|cena$|price") && cl.is("zamroz|maksym|gorn|cap$|freez|max|nie drozs|limit") { if let Some((n, good)) = self.good(&cl.ws) { all.push((n + 8, vec![LawOp::PriceControl { good, max_price: Some(pct.unwrap_or(1.0)) }])); } }
        let mut best = all.into_iter().fold(None, |a: Guess, b| if a.as_ref().is_none_or(|a| b.0 > a.0) { Some(b) } else { a })?.1;
        for op in &mut best { self.modify(op, &cl, false); }
        Some(best)
    }
    fn modify(&self, op: &mut LawOp, cl: &Clause, alone: bool) -> bool {
        let slow = cl.is("w$|in$") && cl.nums.iter().any(|x| x.years() || x.months()) || cl.is("ciagu$|przez$|stopniow|okres przejsc|over$|within$|gradual|phase") || alone && cl.is("za$|od$|in$|after$");
        let span = cl.nums.iter().filter(|x| slow && x.kind == Kind::Plain).find_map(|x| if x.years() { Some((x.value * 12.0) as i32) } else if x.months() { Some(x.value as i32) } else { None }).or(cl.is("stopniow|gradual").then_some(60));
        let earned = cl.is("praw nabyt|nabyt praw|acquired right|vested right");
        let owed = if earned { Some(1.0) } else if cl.is("bez odszkod|bez rekompens|without compens|no compens") { Some(0.0) } else if cl.is("odszkod|rekompens|oddac skladk|oddac ludzi|zwroc skladk|zwrot skladk|compensat|refund|pay back|buy out|wykup") { Some(cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(1.0, |x| (x.value / 100.0).clamp(0.0, 1.0))) } else { None };
        let mut done = false;
        match op {
            LawOp::Institution { months, compensation, access, funding, provider, .. } => {
                if let Some(m) = span.or(earned.then_some(240)) { *months = m; done = true; }
                if let Some(x) = owed { *compensation = x; done = true; }
                if alone {
                    let mut pays = |f: Funding| { *funding = Some(f); if *provider == Some(Provider::Nobody) { *provider = None; } done = true; };
                    if cl.is(POORWHO) { if cl.is(TAXES) || cl.is("panstw|state|government|pomoc|oplac") { *access = Some(Access::Poor); done = true; } }
                    else if cl.is(TAXES) { pays(Funding::Taxes); }
                    else if cl.is(INSURANCE) { pays(Funding::Insurance); }
                    else if cl.is(POCKET) || cl.is("placi$|placa$|zaplaci") && cl.is("kazdy|sam$|sami$|wlasn") { pays(Funding::Pocket); }
                }
            }
            LawOp::IndustryRule { months, compensation, .. } => { if let Some(m) = span { *months = m; done = true; } if let Some(x) = owed { *compensation = x; done = true; } }
            LawOp::Ban { months, penalty, enforcement, .. } => {
                if let Some(m) = span { *months = m; done = true; }
                if alone { if cl.is("wiezien|prison|jail") { *penalty = Penalty::Prison; done = true; } else if cl.is("kar smierc|death") { *penalty = Penalty::Death; done = true; } else if cl.is("grzywn|mandat|kara|fine$|fines$") { *penalty = Penalty::Fine; *enforcement = enforcement.max(0.55); done = true; } }
            }
            LawOp::Limit { months, .. } if alone => { if let Some(m) = span { *months = m; done = true; } done |= cl.is("grzywn|mandat|kara|fine$|penalt"); }
            LawOp::Benefit { condition, .. } if alone => { let c = if cl.is("pracuj|podejm prac|work") { "work" } else if cl.is("szczep|vaccin") { "vaccinated" } else if cl.is(POORWHO) { "poor" } else { "" }; if !c.is_empty() { *condition = c.into(); done = true; } }
            _ => {}
        }
        done
    }
    fn verb(&self, s: &str) -> String {
        let t: Vec<&str> = s.split_whitespace().collect();
        let at = t.iter().take(5).position(|w| { let ws = words(&plain(w)); [BAN, ALLOW, REMOVE, SELL, TAKE, LEVY, UP, DOWN, "refund|dofinans|darmow|reimburs"].iter().any(|v| any(&ws, v)) });
        let p = plain(s);
        let governed = ["podatku ", "podatkow ", "oplaty ", "oplat ", "skladek ", "danin ", "akcyzy "].iter().any(|x| p.starts_with(x)) || p.ends_with(" tax") && !p.contains("a ") && at.is_some_and(|i| i + 1 == t.len());
        if governed { return String::new(); }
        at.map_or(String::new(), |i| t[..=i].join(" "))
    }
}

pub fn pieces(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![String::new()];
    for (i, ch) in chars.iter().enumerate() {
        let digit = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(|x| x.is_ascii_digit());
        let split = match ch { ';' | '\n' | '!' => true, '.' | ',' => !(digit(i.checked_sub(1)) && digit(Some(i + 1))), _ => false };
        if split { out.push(String::new()); } else if let Some(l) = out.last_mut() { l.push(*ch); }
    }
    out.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
pub fn conjuncts(s: &str) -> Vec<String> {
    let verbal = s.contains(" ma ") || s.contains(" są ") || s.contains(" była ") || s.contains(" by ") || s.contains(" żeby ");
    let mut v = vec![s.to_string()];
    for sep in [" oraz ", " i ", " and ", " a ", " ale ", " but "] { if sep == " a " && !verbal { continue; } v = v.iter().flat_map(|x| x.split(sep).map(String::from).collect::<Vec<_>>()).collect(); }
    let mut out: Vec<String> = vec![];
    for x in v.iter().map(|x| x.trim()).filter(|x| !x.is_empty()) {
        match out.last_mut().filter(|l| any(&words(&plain(l.rsplit(' ').next().unwrap_or_default())), ORDINAL)) { Some(l) => { l.push_str(if s.contains(" and ") { " and " } else { " i " }); l.push_str(x); } None => out.push(x.to_string()) }
    }
    out
}
const ORDINAL: &str = "pierwsz$|pierwszego$|drugi$|drugiego$|drugiej$|trzeci$|trzeciego$|trzeciej$|czwart|piateg$|piatego$|kazdy$|kazdego$|kazdej$|kolejny$|kolejnego$|nastepnego$|first$|second$|third$|fourth$|every$|each$";
const EXCEPT: &str = "oprocz$|procz$|except$|excluding$|wyjatkiem$";
fn spare(s: &str) -> (String, Option<String>) {
    let all: Vec<&str> = s.split_whitespace().collect();
    let at = all.iter().enumerate().position(|(i, x)| { let w = words(&plain(x)); any(&w, "oprocz$|procz$|except$|excluding$") || any(&w, "wyjatkiem$") && i > 0 && all[i - 1].eq_ignore_ascii_case("z") });
    let Some(i) = at.map(|i| if any(&words(&plain(all[i])), "wyjatkiem$") { i - 1 } else { i }).filter(|i| *i > 0) else { return (s.to_string(), None) };
    (all[..i].join(" "), Some(all[i..].join(" ")))
}
fn same_subject(a: &LawOp, b: &LawOp) -> bool {
    match (a, b) {
        (LawOp::SetPolicy { policy: x, .. }, LawOp::SetPolicy { policy: y, .. }) | (LawOp::Institution { institution: x, .. }, LawOp::Institution { institution: y, .. }) | (LawOp::Ban { subject: x, .. }, LawOp::Ban { subject: y, .. })
        | (LawOp::Limit { matter: x, .. }, LawOp::Limit { matter: y, .. }) | (LawOp::Levy { base: x, .. }, LawOp::Levy { base: y, .. }) | (LawOp::Benefit { who: x, .. }, LawOp::Benefit { who: y, .. }) | (LawOp::IndustryRule { industry: x, .. }, LawOp::IndustryRule { industry: y, .. }) => x == y && x != "other",
        (LawOp::Border { country: a, matter: x, .. }, LawOp::Border { country: b, matter: y, .. }) => a == b && x == y,
        _ => a == b,
    }
}
fn merge(out: &mut Vec<LawOp>, op: LawOp) {
    if let LawOp::Institution { institution, provider, funding, access, scope, months, compensation } = &op {
        if let Some(LawOp::Institution { provider: a, funding: b, access: c, scope: d, months: m, compensation: x, .. }) = out.iter_mut().find(|o| matches!(o, LawOp::Institution { institution: q, .. } if q == institution)) {
            *a = provider.or(*a); *b = funding.or(*b); *c = access.or(*c); *d = scope.or(*d); *m = (*m).max(*months); *x = x.max(*compensation);
            return;
        }
    }
    out.retain(|o| !same_subject(o, &op));
    out.push(op);
}

pub fn draft_from_text(w: &World, data: &GameData, c: CountryId, text: &str) -> (Vec<LawOp>, Vec<String>) {
    let ear = Ear::new(w, data, c);
    let first = hear(&ear, text);
    if murky(&first.0, &first.1) == 0 { return first; }
    ear.spell.set(true);
    let second = hear(&ear, text);
    if murky(&second.0, &second.1) < murky(&first.0, &first.1) { second } else { first }
}
pub fn murky(ops: &[LawOp], lost: &[String]) -> usize { lost.len() * 2 + ops.iter().filter(|o| crate::reform::unset(o)).count() + if ops.is_empty() { 100 } else { 0 } }
pub fn hear(ear: &Ear, text: &str) -> (Vec<LawOp>, Vec<String>) {
    if let Some(v) = ear.swap(text) { return (v, vec![]); }
    let (mut ops, mut lost): (Vec<LawOp>, Vec<String>) = (vec![], vec![]);
    let vague = |v: &Option<Vec<LawOp>>| v.as_ref().is_none_or(|v| v.iter().any(crate::reform::unset));
    let mut saved: Vec<(String, String)> = vec![];
    let mut inner = String::new();
    let mut place: Option<&InstitutionDef> = None;
    let mut lead = String::new();
    for part in pieces(text) {
        let (kept, bits): (Vec<String>, Vec<String>) = conjuncts(&part).into_iter().partition(|b| ear.clause(b).keeps());
        let part = if kept.is_empty() { part } else { bits.join(" oraz ") };
        lost.extend(kept);
        let (bits, spared): (Vec<String>, Vec<Option<String>>) = bits.into_iter().map(|b| if ear.clause(&b).is(INMATE) || ear.clause(&b).is(PARDON) { (b, None) } else { spare(&b) }).unzip();
        let part = if spared.iter().any(Option::is_some) { bits.join(" oraz ") } else { part };
        let verb = bits.iter().map(|b| ear.verb(b)).find(|v| !v.is_empty()).unwrap_or_default();
        saved.extend(spared.into_iter().flatten().map(|t| (format!("{verb} {}", t.split_whitespace().filter(|x| !any(&words(&plain(x)), EXCEPT) && *x != "z").collect::<Vec<_>>().join(" ")), t)));
        let mut parsed: Vec<Option<Vec<LawOp>>> = vec![];
        for b in &bits {
            let cl = ear.clause(b);
            let named = ear.institution(&cl.ws).map(|x| x.1);
            let source = named.is_none() && cl.is("finansow|oplacan|financed|funded|paid for");
            let mut got = match place.filter(|_| source) { Some(d) => ear.parse(&format!("{} {b}", d.name_pl)), None => ear.parse(b) };
            if named.is_some() { place = named; }
            if source && !vague(&got) { parsed.push(got); continue; }
            let own = ear.verb(b);
            if own.is_empty() && !lead.is_empty() && vague(&got) { let more = ear.parse(&format!("{lead} {b}")); if !vague(&more) { got = more; } }
            if own.is_empty() && !inner.is_empty() { let more = ear.parse(&format!("{inner} {b}")); if !vague(&more) && got.as_ref().is_none_or(|g| matches!((g.first(), more.as_ref().and_then(|m| m.first())), (Some(a), Some(b)) if same_subject(a, b))) { got = more; } }
            let stub = b.rsplit_once(' ').map_or(String::new(), |x| x.0.to_string());
            if !own.is_empty() { inner = own; lead = stub; } else if !stub.is_empty() && !inner.is_empty() && !vague(&got) { lead = format!("{inner} {stub}"); }
            parsed.push(got);
        }
        let whole = if bits.len() > 1 { ear.parse(&part) } else { None };
        let fresh = whole.as_ref().is_some_and(|v| v.iter().any(|o| !parsed.iter().flatten().flatten().any(|p| same_subject(o, p))));
        if fresh && !vague(&whole) && parsed.iter().any(vague) {
            let tail = ear.clause(&part);
            for mut op in whole.into_iter().flatten() { ear.modify(&mut op, &tail, true); merge(&mut ops, op); }
            for op in parsed.into_iter().filter(|v| !vague(v)).flatten().flatten() { if !ops.iter().any(|o| same_subject(o, &op)) { merge(&mut ops, op); } }
            continue;
        }
        for (b, got) in bits.iter().zip(parsed) {
            if vague(&got) { let cl = ear.clause(b); if ops.last_mut().is_some_and(|last| ear.modify(last, &cl, true)) { continue; } }
            match got { Some(v) => for op in v { merge(&mut ops, op); }, None => lost.push(b.clone()) }
        }
    }
    for (order, words) in saved {
        let kept = ear.parse(&order).unwrap_or_default();
        let before = ops.len();
        ops.retain(|o| !kept.iter().any(|k| same_subject(o, k)));
        if ops.len() == before { lost.push(words); }
    }
    if ear.clause(text).is("praw nabyt|nabyt praw|acquired right|vested right") { for op in &mut ops { if let LawOp::Institution { months, compensation, .. } = op { *compensation = 1.0; *months = (*months).max(240); } } }
    (ops, lost)
}

pub fn alternatives(ops: &[LawOp]) -> Vec<Vec<LawOp>> {
    let mut out = vec![];
    for (i, op) in ops.iter().enumerate() {
        let new = match op.clone() {
            LawOp::Institution { institution, provider: Some(Provider::Firms), access, scope, months, compensation, .. } => LawOp::Institution { institution, provider: Some(Provider::Firms), funding: Some(Funding::Taxes), access, scope, months, compensation },
            LawOp::Institution { institution, provider: Some(Provider::Nobody), access, scope, months: 0, .. } => LawOp::Institution { institution, provider: Some(Provider::Nobody), funding: None, access, scope, months: 120, compensation: 1.0 },
            LawOp::IndustryRule { industry, rule: Rule::State, compensation, months } => LawOp::IndustryRule { industry, rule: Rule::State, compensation: if compensation > 0.5 { 0.0 } else { 1.0 }, months },
            LawOp::Ban { subject, label, on: true, penalty: Penalty::Fine, enforcement, months } => LawOp::Ban { subject, label, on: true, penalty: Penalty::Prison, enforcement: enforcement.max(0.8), months },
            _ => continue,
        };
        let mut v = ops.to_vec();
        v[i] = new;
        if v != ops { out.push(v); }
    }
    out.truncate(3);
    out
}

use crate::reform::Crowd;
use ni_core::prelude::*;

pub fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ą' | 'ä' | 'à' | 'â' => 'a', 'ć' | 'ç' => 'c', 'ę' | 'é' | 'è' | 'ê' => 'e', 'ł' => 'l', 'ń' | 'ñ' => 'n', 'ó' | 'ö' | 'ô' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', 'ü' | 'û' => 'u', '’' => '\'', c => c }).collect()
}
fn words(s: &str) -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect() }
fn stem(w: &str) -> String { let n = w.chars().count(); let keep = match n { 0..=4 => n, 5..=6 => n - 1, _ => (n - 2).min(7) }; w.chars().take(keep).collect() }
fn has(ws: &[String], st: &str) -> bool { match st.strip_suffix('$') { Some(x) => ws.iter().any(|w| w == x), None => ws.iter().any(|w| w.starts_with(st)) } }
fn grade(ws: &[String], say: &str) -> usize {
    say.split('|').filter(|x| !x.is_empty()).map(|a| {
        let t: Vec<&str> = a.split([' ', '-']).filter(|x| !x.is_empty()).collect();
        if t.iter().all(|s| has(ws, s)) { t.iter().map(|s| s.trim_end_matches('$').len()).sum::<usize>() + 2 * (t.len() - 1) } else { 0 }
    }).max().unwrap_or(0)
}
fn any(ws: &[String], say: &str) -> bool { grade(ws, say) > 0 }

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
    (&["food_processing"], "spozywcz|cukrown|mlyn|food compan|food industr"), (&["gold_mining"], "zloto$|kopaln zlota|gold min"), (&["uranium_mining"], "uran$|uranium"), (&["fishing"], "rybolow|fishing"), (&["forestry"], "tartak|drzewn|timber compan"), (&["transport_equipment"], "stoczni|shipyard"), (&["chip_ind"], "polprzewodnik|semiconductor|chip mak"), (&["real_estate", "construction_ind"], "mieszkaniow spolk|house builder|homebuilder"), (&["petrochemicals"], "chemiczn|chemical"), (&["water_ind"], "smieciar|wywoz smiec|waste compan|garbage compan"),
];
const ALIASES: &[(&str, &str)] = &[
    ("income_tax_low", "podat najbied|podat najuboz|podat nisk doch|tax poor|tax low incom"), ("income_tax_mid", "podat klas sredn|podat dochod|pit|incom tax|tax middle"), ("income_tax_high", "podat bogat|podat najbog|podat wysok|tax rich|tax wealthy|tax high|tax top"),
    ("corporate_tax", "cit|podat korpor|podat firm|podat przedsieb|corporat tax|tax compan"), ("vat", "vat"), ("vat_food", "vat zywn|vat jedz|vat food"), ("excise_fuel", "akcyz paliw|podat paliw|fuel tax|fuel duty|akcyz benzyn"), ("excise_alcohol_tobacco", "akcyz alkohol|akcyz papieros|akcyz tyton|tobacco tax|alcohol tax"),
    ("property_tax", "podat nieruch|podat katastr|property tax"), ("wealth_tax", "podat majat|wealth tax"), ("capital_gains_tax", "podat belk|zysk kapital|capital gain"), ("bank_levy", "podat bank|bank levy|bank tax"), ("carbon_tax", "podat wegl|podat emisj|oplat emisj|carbon tax"), ("windfall_tax", "nadmiar zysk|windfall"),
    ("audit_large", "kontrol skarb|kontrol duz firm|kontrol korpor|audit large|tax audit"), ("audit_small", "kontrol mal firm|audit small"), ("tariff_general", "clo ogoln|cla ogoln|general tariff"), ("export_controls", "kontrol eksport|export control"), ("capital_controls", "przeplyw kapital|capital control"), ("foreign_ownership", "obcy kapital|obceg kapital|zagran kapital|zagran inwest|foreign owner|foreign invest"),
    ("pension_level", "emerytur|pension"), ("retirement_age", "wiek emeryt|retirement age"), ("unemployment_benefit", "zasil bezrob|unemploy benefit"), ("child_benefit", "swiadcz dziec|zasil rodzin|500 plus|800 plus|child benefit"), ("social_assistance", "pomoc spol|zasil spol|social assist|welfare"),
    ("minimum_wage", "plac minim|pensj minim|minim wage"), ("labor_protection", "ochron pracown|kodeks prac|labour protect|labor protect"), ("union_rights", "zwiaz zawod|trade union|union right"), ("working_week", "tydz prac|tydzien prac|czas prac|godzin prac|work week"), ("public_wages", "plac budzet|podwyz budzetow|plac nauczyc|public pay|public sector pay|teacher pay"),
    ("spend_education", "wydat edukac|wydat szkol|nakl edukac|education spend|school fund"), ("spend_health", "wydat zdrow|wydat szpital|nakl zdrow|health spend|hospital fund"), ("spend_infrastructure", "wydat infrastr|infrastructure spend"), ("spend_research", "wydat nauk|research spend"), ("spend_military", "wydat wojsk|wydat obron|wydat armi|military spend|defence spend|defense spend"),
    ("spend_police", "wydat polic|police spend|police fund"), ("spend_intelligence", "wydat sluzb|wydat wywiad|intelligence spend"), ("spend_culture", "wydat kultur|culture spend"), ("spend_housing", "budown spolecz|mieszkan spolecz|mieszkan komunal|budow mieszkan|council hous|social hous"), ("spend_foreign_aid", "pomoc zagran|foreign aid"),
    ("subsidy_farming", "doplat rolnic|dotac rolnic|farm subsid"), ("subsidy_energy", "doplat energ|doplat prad|energy subsid"), ("subsidy_industry", "wspar przemys|industry support"), ("subsidy_hightech", "wspar technolog|doplat technolog|high tech"), ("subsidy_renewables", "wspar odnawial|doplat odnawial|doplat wiatr|doplat slon|renewabl"),
    ("business_regulation", "koncesj|zezwol firm|pozwolen firm|licencj zawod|permits business|licences business|licenses business|regulac gospod|biurokr|deregul|red tape|business regulat"), ("environment_regulation", "norm srodow|ochron srodow|environment"), ("antitrust", "ochron konkur|monopol|antitrust"), ("nuclear_power", "energ jadr|energ atom|elektrown atom|elektrown jadr|nuclear power|nuclear energ"), ("crypto_policy", "kryptowal|crypto"),
    ("cb_independence", "niezal bank|bank centraln|central bank"), ("inflation_target", "cel inflac|inflation target"), ("press_freedom", "woln pras|woln medi|press freedom"), ("state_media", "medi publicz|state media"), ("propaganda", "propagand"), ("assembly_rights", "zgromadz|protest|assembly"), ("surveillance", "inwigil|podsluch|surveil"),
    ("judicial_independence", "niezal sad|judicial|court independ"), ("internet_control", "kontrol internet|cenzur internet|internet control"), ("gun_rights", "bron paln|dostep bron|posiad bron|gun"), ("abortion_access", "aborc|abort"), ("same_sex_rights", "jednoplc|zwiaz partner|same sex|gay marr"), ("gender_equality", "rown plc|gender equal"),
    ("religion_state", "religi|kosciol panst|church state"), ("minority_rights", "praw mniejsz|minority right"), ("immigration", "imigrac|migrant|immigra"), ("integration_programs", "integrac imigr|integrac cudzoz|integration"), ("drug_policy", "kar narkot|walk narkot|drug polic"), ("cannabis_legal", "marihuan|konop|cannabis|marijuana"), ("alcohol_control", "sprzedaz alkohol|zakaz alkohol|alcohol restrict"),
    ("education_compulsory", "obowiaz szkol|compulsory school"), ("tuition_fees", "czesne|tuition"), ("engineering_focus", "kierun techn|politechn|engineer"), ("vocational_focus", "szkoln zawod|vocation"), ("private_healthcare", "prywat medyc|prywat sluzb zdrow|private health"), ("public_health", "szczep|profilakt|vaccin"),
    ("conscription", "pobor wojsk|obowiaz sluzb wojsk|sluzb wojsk|conscript|military service"), ("police_powers", "uprawn polic|police power"), ("sentencing", "surow kar|kary wiez|sentenc"), ("anticorruption", "korupc|corrupt"), ("organized_crime_focus", "przestep zorganiz|mafi|organi crime"), ("cyber_defense", "cyberobron|cyberbezp|cyber defen"),
    ("border_control", "kontrol granic|granic|border"), ("election_fairness", "uczciw wybor|election fair"), ("decentralization", "decentral|samorzad"), ("lobbying_transparency", "lobbing|lobby"), ("party_funding_limits", "finans partii|party fund"),
];

const BAN: &str = "zakaz|zdelegaliz|delegaliz|zabron|zabrania|nielegaln|nie woln|koniec$|precz$|wytepi|wyeliminow|prohib|ban$|bans$|banned$|banning$|outlaw|forbid|illegal|criminali|crack down|no more|stop$|end$";
const HARDBAN: &str = "zakaz|zdelegaliz|delegaliz|zabron|nielegaln|nie woln|prohib|ban$|bans$|banned$|banning$|outlaw|forbid|illegal";
const ALLOW: &str = "zalegaliz|legaliz|legaln|zezwal|zezwolic$|zezwolmy$|dopusc|pozwol|depenaliz|dekryminal|allow|permit|legal$|decriminal|legalis";
const REMOVE: &str = "zlikwid|likwid|znies|znos|zniesien|skasow|rozwiaz|rozwal|zamkn|zamyk|usun|wyrzuc|koniec$|pozby|wygas|zaora|abolish|scrap|rid$|close$|closing|shut|dissolv|end$|ending|eliminat|dismantl|phase out|axe$|disband|repeal|lift$|remov|wind down";
const SELL: &str = "sprywatyz|prywatyz|prywat|prywaciarz|sprzeda|najemni|privat|sell$|selling|contractor|outsourc|mercenar";
const TAKE: &str = "upanstw|znacjonal|nacjonal|uspolecz|wywlaszcz|przejm|przejac|przejec|przejecie|konfisk|panstwow$|kontrol panstw|nationali|expropriat|public ownership|take over|taking over|seize|state owned|state run|socialis|renationali";
const LOCAL: &str = "samorzad|gmin|powiat|wojewodz|local council|municipal|councils|local government|cities run";
const CHARITY: &str = "kosciol|fundacj|stowarzysz|rodzice$|zakon$|zakony$|spoldziel|church|charit|nonprofit|non profit|parents$|foundation|ngos|cooperativ|volunteer";
const FREE: &str = "darmow|bezplat|za darmo|free$|no charge";
const POCKET: &str = "kieszen|platna$|platne$|platny$|odplatn|sam placi|sami placa|kto zaplaci|kto placi|zarabial siebie|zarabialy siebie|odklada sam|save for yourself|out of pocket|who pay|who can pay|pay themselves|fee paying|pay per use";
const INSURANCE: &str = "prywat ubezpiecz|polis|private insurance|insurance compan|through insurance|private insurers";
const TAXES: &str = "z podatk|z budzet|leczy podatk|finansowan panstw|oplac panstw|zaplaci panstw|placi panstw|from taxes|tax funded|taxpayer|funded state|paid by state|government pays|state pays";
const ALLWHO: &str = "dla wszystk|dla kazdego|dla kazdej|kazdy obywatel|obcokrajow|for all|for everyone|for everybody|universal|every citizen";
const POORWHO: &str = "najuboz|najbied|biedn|ubogi|potrzebuj|poor$|poorest|needy|low income";
const INSURED: &str = "ubezpieczonych|ubezpieczon|insured|contributors";
const LEVY: &str = "podat|opodatk|oplata$|oplaty$|oplate$|oplat$|danin|akcyz|myto$|bykow|poglown|abonament|haracz|tax$|taxes$|taxing|taxed|levy|levies|fee$|fees$|duty$|charge$|toll";
const BENEFIT: &str = "zasil|swiadcz|dodatek|dodatk|premi|bon$|bony$|bonow|becikow|doplat|doplac|wyplac|stypend|trzynast|czternast|zapomog|dochod podstaw|dochod gwarant|rent wdow|rozda|dostaj|dostanie|dac$|dajmy|bonus|allowance|benefit|voucher|stamps|grant$|grants$|give$|pay$|stipend|basic income|ubi$|cash for|handout|payment";
const LIMIT: &str = "najwyzej|maksym|maksimum|gorn limit|nie wiec|wiecej niz|limit|ogranicz|co najmniej|przynajmniej|minimum$|obowiazk|obowiazek|przymus|musi$|musza$|kazdy ma|tylko do|nie drozs|nie dluz|polow|zamroz|zabiera|zmniejsz|at most|no more than|max$|maximum|cap$|capped|at least|mandatory|compulsory|must$|may own|nobody|no one|lower|freeze|only$|quota|every company|raise";
const LIFT: &str = "znies zakaz|zniesien zakaz|zlikwid zakaz|skasow zakaz|uchyl|cofn zakaz|koniec$ zakaz|lift ban|lifting ban|repeal ban|repeal prohibition|end$ ban|end$ prohibition|scrap ban|unban";
const DUTY: &str = "obowiazk|obowiazek|przymus|musi$|musza$|nakaz|mandatory|compulsory|must$|require";
const UP: &str = "podnies|podwyz|podnos|zwieksz|wzmocn|rozszerz|wprowad|wieksz|wiecej|podwoi|dwa razy|raise|increas|expand|strength|introduc|more$|double|bigger|boost";
const DOWN: &str = "obniz|zmniejsz|ogranicz|oslab|ciec$|cieci|tnie$|tniemy|redu|zabra|odebra|zabier|mniejsz|polow|lower|cut$|cuts$|decreas|weaken|less$|halve|smaller|slash|defund|take away";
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
        _ => [("czterodniow", 4.0), ("trzydniow", 3.0), ("szesciodniow", 6.0), ("szescdziesiat", 60.0), ("siedemdziesiat", 70.0), ("osiemdziesiat", 80.0)].iter().find(|x| w.starts_with(x.0))?.1,
    })
}
fn numbers(p: &str) -> Vec<Num> {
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
struct Ear<'a> { w: &'a World, data: &'a GameData, c: CountryId, crowd: Crowd }
struct Clause { raw: String, p: String, ws: Vec<String>, nums: Vec<Num> }
impl Clause {
    fn new(s: &str) -> Self { let p = plain(s); Clause { raw: s.trim().to_string(), ws: words(&p), nums: numbers(&p), p } }
    fn is(&self, say: &str) -> bool { any(&self.ws, say) }
}
fn top<'a, T>(it: impl Iterator<Item = (usize, &'a T)>) -> Option<(usize, &'a T)> { it.filter(|x| x.0 > 0).fold(None, |a, b| if a.is_none_or(|a: (usize, &T)| b.0 > a.0) { Some(b) } else { a }) }

impl Ear<'_> {
    fn co(&self) -> &Country { self.w.country(self.c) }
    fn local(&self, x: f64) -> f64 { x / self.co().currency.per_usd.max(1e-9) }
    fn named(&self, ws: &[String], names: [&str; 2]) -> usize { names.iter().map(|n| { let st: Vec<String> = words(&plain(n)).iter().filter(|x| x.len() > 2).map(|x| stem(x)).collect(); if !st.is_empty() && st.iter().all(|s| has(ws, s)) { st.iter().map(String::len).sum() } else { 0 } }).max().unwrap_or(0) }
    fn good(&self, ws: &[String]) -> Option<(usize, String)> {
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
    fn country(&self, ws: &[String]) -> Option<String> { let me = &self.co().iso3; top(self.data.countries.iter().map(|d| (self.named(ws, [&d.name_pl, &d.name_en]), d)).filter(|x| x.0 >= 3 && x.1.iso3 != *me)).map(|x| x.1.iso3.clone()) }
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
    fn dials(&self, cl: &Clause) -> Guess {
        let (n, pid) = self.policy(&cl.ws)?;
        let d = &self.data.policies[pid.i()];
        let old = self.co().policy(pid);
        let set = |value: f64| vec![LawOp::SetPolicy { policy: d.id.clone(), value: value.clamp(d.min, d.max) }];
        if d.id == "working_week" { if let Some(x) = cl.nums.iter().find(|x| (2.0..=7.0).contains(&x.value)) { return Some((n + 8, set(x.value * 8.0))); } }
        let (up, down, allow) = (cl.is(UP), cl.is(DOWN), cl.is(ALLOW));
        if d.id == "border_control" && cl.is("zamkn|zamyk|uszczeln|mur$|close|seal|shut|wall$") { return Some((n + 6, set(d.max))); }
        if d.id == "border_control" && cl.is("otworz|otwart|open") { return Some((n + 6, set(d.min))); }
        let up = up || !down && cl.is("dla kazd|dla wszystk|for every|for all");
        let allow = (allow || cl.is(DUTY)) && !cl.is(REMOVE) || cl.is(LIFT);
        let ban = (cl.is(BAN) || cl.is(REMOVE)) && !(allow && !cl.is("nielegaln|illegal"));
        let k = if d.unit == "years" { 1.0 } else { 100.0 };
        let fit = |x: &&Num| x.kind != Kind::Money && if d.unit == "years" { x.kind == Kind::Plain && (x.relative || (d.min * 0.7..=d.max * 1.3).contains(&x.value)) } else { x.kind == Kind::Percent || x.value <= 100.0 && x.relative };
        let span = d.max - d.min;
        let value = if d.unit == "bool" { if ban { 0.0 } else { 1.0 } }
            else if cl.is("zera$|zero$|zerow") { 0.0 }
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
        let (n, m) = self.matter(&cl.ws, "benefit").or_else(idle)?;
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
        if cl.is("narkotyk|drugs$") && !cl.is("heroin|kokain|cocaine|marihuan|marijuana|cannabis") { return Some((14, ["opiates", "cocaine", "synthetic_drugs"].map(|g| make(g.into(), String::new())).to_vec())); }
        match (self.matter(&cl.ws, "ban"), self.good(&cl.ws)) {
            (Some((n, m)), g) if g.as_ref().is_none_or(|g| n + 4 >= g.0) => Some((n + 5 + hard, vec![make(m.id.clone(), String::new())])),
            (_, Some((n, g))) => Some((n + 5 + hard, vec![make(g, String::new())])),
            _ if !allow && hard > 0 => Some((3, vec![make("other".into(), self.label(cl))])),
            _ => None,
        }
    }
    fn limit(&self, cl: &Clause) -> Guess {
        let marked = cl.is(LIMIT);
        let Some((n, m)) = self.matter(&cl.ws, "limit") else { return (cl.is(DUTY) && cl.ws.len() > 1).then(|| (2, vec![LawOp::Limit { matter: "other".into(), label: self.label(cl), who: String::new(), min: None, max: None, on: true, months: 0 }])) };
        let counted = cl.nums.iter().any(|x| !x.relative);
        if !marked && !(counted && m.unit != "none") && !(m.unit == "none" && cl.is("wprowadz|introduc|make$")) { return None; }
        let pick = |x: &Num| -> Option<f64> { match (m.unit.as_str(), x.kind) {
            ("share", Kind::Percent) => Some(x.value / 100.0), ("share", _) => (x.value < 1.0).then_some(x.value),
            ("money", Kind::Percent) => None, ("money", _) => Some(self.local(x.value) / self.crowd.mean.max(1e-9)),
            (_, Kind::Percent | Kind::Money) => None,
            ("months", _) => Some(if x.years() { x.value * 12.0 } else if x.weeks() { x.value / 4.35 } else { x.value }),
            ("days", _) => Some(if x.weeks() { x.value * 5.0 } else { x.value }),
            ("kmh", _) => Some(if cl.p.contains("mph") { x.value * 1.61 } else { x.value }),
            _ => Some(x.value),
        } };
        let v = cl.nums.iter().find_map(pick).unwrap_or(if m.unit == "months" && cl.is("rok$|roczny|year$") { 12.0 } else if m.id == "politician_pay" && cl.is("najnizsz|minimaln|minimum") { 0.55 } else { m.default });
        if m.id == "immigrants" {
            let c = self.co();
            let now = (c.society.migration.max(0.0) * 1000.0).max(c.population() * 4.0);
            let share = (cl.nums.first()?.value / now.max(1.0)).clamp(0.0, 3.0);
            return Some((n + 9, vec![LawOp::SetPolicy { policy: "immigration".into(), value: (c.policy(self.data.policy("immigration")) * share).min(1.0) }]));
        }
        let on = !cl.is("znies|zniesien|zlikwid|uwoln|scrap|abolish|lift$|repeal");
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
        if (gone || on(HARDBAN) || on("no more")) && private && !on(sale) { provider = Some(Provider::State); }
        else if on(TAKE) { provider = Some(Provider::State); }
        else if on(SELL) || on("firm$|firmy$|firmom$|firmie$|companies|company") { provider = Some(Provider::Firms); }
        else if off(CHARITY) { provider = Some(Provider::Nonprofit); }
        else if on(LOCAL) { provider = Some(Provider::Local); }
        else if gone { provider = Some(Provider::Nobody); }
        if on("defund") { provider = None; scope = Some((now.scope * 0.5).max(0.1)); }
        if off(INSURANCE) { funding = Some(Funding::Insurance); if provider == Some(Provider::Firms) && !on(sale) { provider = None; } }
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
    fn solemn(&self, cl: &Clause) -> Guess {
        if cl.is(LEVY) || cl.is(BENEFIT) || cl.is("prac|handl|work|trade") { return None; }
        let (n, m) = self.matter(&cl.ws, "declaration")?;
        Some((n + 6, vec![LawOp::Declaration { matter: m.id.clone(), label: cl.raw.trim_matches(|c: char| ".,;!?".contains(c)).chars().take(80).collect(), on: !cl.is("znies|zlikwid|abolish|scrap") }]))
    }

    fn parse(&self, s: &str) -> Option<Vec<LawOp>> {
        let cl = Clause::new(s);
        if cl.ws.is_empty() { return None; }
        if let Some(v) = self.trade(&cl) { return Some(v); }
        let mut all: Vec<(usize, Vec<LawOp>)> = [self.agency(&cl), self.levy(&cl), self.benefit(&cl), self.limit(&cl), self.ban(&cl), self.industry(&cl), self.dials(&cl), self.solemn(&cl)].into_iter().flatten().collect();
        let pct = cl.nums.iter().find(|x| x.kind == Kind::Percent).map(|x| x.value / 100.0);
        if cl.is("dotac|doplat|subsyd|subsid") { if let Some((n, ids)) = self.industries(&cl.ws) { all.push((n + 6, ids.into_iter().map(|industry| LawOp::Subsidy { industry, rate: if cl.is(REMOVE) { 0.0 } else { pct.unwrap_or(0.1) } }).collect())); } }
        if cl.is("cen$|ceny$|cena$|price") && cl.is("zamroz|maksym|gorn|cap$|freez|max|nie drozs|limit") { if let Some((n, good)) = self.good(&cl.ws) { all.push((n + 8, vec![LawOp::PriceControl { good, max_price: Some(pct.unwrap_or(1.0)) }])); } }
        let mut best = all.into_iter().fold(None, |a: Guess, b| if a.as_ref().is_none_or(|a| b.0 > a.0) { Some(b) } else { a })?.1;
        for op in &mut best { self.modify(op, &cl, false); }
        Some(best)
    }
    fn modify(&self, op: &mut LawOp, cl: &Clause, alone: bool) -> bool {
        let slow = cl.is("ciagu$|przez$|stopniow|okres przejsc|over$|within$|gradual|phase") || alone && cl.is("za$|od$|in$|after$");
        let span = cl.nums.iter().filter(|x| slow && x.kind == Kind::Plain).find_map(|x| if x.years() { Some((x.value * 12.0) as i32) } else if x.months() { Some(x.value as i32) } else { None }).or(cl.is("stopniow|gradual").then_some(60));
        let owed = if cl.is("bez odszkod|bez rekompens|without compens|no compens") { Some(0.0) } else if cl.is("odszkod|rekompens|oddac skladk|oddac ludzi|zwroc skladk|zwrot skladk|compensat|refund|pay back|buy out|wykup") { Some(cl.nums.iter().find(|x| x.kind == Kind::Percent).map_or(1.0, |x| (x.value / 100.0).clamp(0.0, 1.0))) } else { None };
        let mut done = false;
        match op {
            LawOp::Institution { months, compensation, access, funding, provider, .. } => {
                if let Some(m) = span { *months = m; done = true; }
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
        let at = t.iter().take(5).position(|w| { let ws = words(&plain(w)); [BAN, ALLOW, REMOVE, SELL, TAKE, LEVY, UP, DOWN].iter().any(|v| any(&ws, v)) });
        at.map_or(String::new(), |i| t[..=i].join(" "))
    }
}

fn pieces(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![String::new()];
    for (i, ch) in chars.iter().enumerate() {
        let digit = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(|x| x.is_ascii_digit());
        let split = match ch { ';' | '\n' | '!' => true, '.' | ',' => !(digit(i.checked_sub(1)) && digit(Some(i + 1))), _ => false };
        if split { out.push(String::new()); } else if let Some(l) = out.last_mut() { l.push(*ch); }
    }
    out.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
fn conjuncts(s: &str) -> Vec<String> {
    let verbal = s.contains(" ma ") || s.contains(" są ") || s.contains(" była ") || s.contains(" by ") || s.contains(" żeby ");
    let mut v = vec![s.to_string()];
    for sep in [" oraz ", " i ", " and ", " a ", " ale ", " but "] { if sep == " a " && !verbal { continue; } v = v.iter().flat_map(|x| x.split(sep).map(String::from).collect::<Vec<_>>()).collect(); }
    v.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}
fn same_subject(a: &LawOp, b: &LawOp) -> bool {
    match (a, b) {
        (LawOp::SetPolicy { policy: x, .. }, LawOp::SetPolicy { policy: y, .. }) | (LawOp::Institution { institution: x, .. }, LawOp::Institution { institution: y, .. }) | (LawOp::Ban { subject: x, .. }, LawOp::Ban { subject: y, .. })
        | (LawOp::Limit { matter: x, .. }, LawOp::Limit { matter: y, .. }) | (LawOp::Levy { base: x, .. }, LawOp::Levy { base: y, .. }) | (LawOp::Benefit { who: x, .. }, LawOp::Benefit { who: y, .. }) | (LawOp::IndustryRule { industry: x, .. }, LawOp::IndustryRule { industry: y, .. }) => x == y && x != "other",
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
    let ear = Ear { w, data, c, crowd: Crowd::of(w.country(c)) };
    let (mut ops, mut lost): (Vec<LawOp>, Vec<String>) = (vec![], vec![]);
    let vague = |v: &Option<Vec<LawOp>>| v.as_ref().is_none_or(|v| v.iter().any(crate::reform::unset));
    let mut inner = String::new();
    for part in pieces(text) {
        let bits = conjuncts(&part);
        let mut parsed: Vec<Option<Vec<LawOp>>> = vec![];
        for b in &bits {
            let mut got = ear.parse(b);
            let own = ear.verb(b);
            if own.is_empty() && !inner.is_empty() { let more = ear.parse(&format!("{inner} {b}")); if got.is_none() && !vague(&more) { got = more; } }
            if !own.is_empty() { inner = own; }
            parsed.push(got);
        }
        let whole = if bits.len() > 1 { ear.parse(&part) } else { None };
        let fresh = whole.as_ref().is_some_and(|v| v.iter().any(|o| !parsed.iter().flatten().flatten().any(|p| same_subject(o, p))));
        if fresh && !vague(&whole) && parsed.iter().any(vague) {
            let tail = Clause::new(&part);
            for mut op in whole.into_iter().flatten() { ear.modify(&mut op, &tail, true); merge(&mut ops, op); }
            for op in parsed.into_iter().filter(|v| !vague(v)).flatten().flatten() { if !ops.iter().any(|o| same_subject(o, &op)) { merge(&mut ops, op); } }
            continue;
        }
        for (b, got) in bits.iter().zip(parsed) {
            if vague(&got) { let cl = Clause::new(b); if ops.last_mut().is_some_and(|last| ear.modify(last, &cl, true)) { continue; } }
            match got { Some(v) => for op in v { merge(&mut ops, op); }, None => lost.push(b.clone()) }
        }
    }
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

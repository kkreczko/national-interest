//! Zapis ustaw: opis dla ludzi, schemat dla modelu, katalog identyfikatorów i układanie projektu bez modelu.
use ni_core::prelude::*;

/// Płaskie pola jednej operacji; każde poza `op` może być `null`.
const FIELDS: &[(&str, &str)] = &[
    ("policy", "string"), ("value", "number"), ("country", "string"), ("good", "string"), ("industry", "string"), ("rate", "number"), ("on", "boolean"), ("legal", "boolean"), ("max_price", "number"),
    ("firm", "integer"), ("compensation", "number"), ("share", "number"), ("name", "string"), ("kind", "string"), ("target", "string"), ("budget", "number"), ("months", "integer"), ("regime", "string"), ("party", "integer"),
];
pub const OPS: [&str; 14] = ["set_policy", "tariff", "embargo", "export_ban", "subsidy", "good_legality", "price_control", "nationalize", "privatize", "program", "cancel_program", "change_regime", "term_length", "ban_party"];
pub const REGIMES: [Regime; 9] = [Regime::Parliamentary, Regime::SemiPresidential, Regime::Presidential, Regime::ConstitutionalMonarchy, Regime::AbsoluteMonarchy, Regime::OneParty, Regime::Theocracy, Regime::Junta, Regime::Autocracy];

/// Schemat JSON jednej operacji: płaski obiekt, wszystkie pola wymagane, nieużywane = null.
pub fn law_schema(data: &GameData) -> Value {
    let mut props = serde_json::Map::new();
    props.insert("op".into(), json!({"type": "string", "enum": OPS}));
    let with_null = |ids: Vec<Value>| { let mut v = ids; v.push(Value::Null); v };
    for (k, t) in FIELDS {
        let mut f = json!({"type": [t, "null"]});
        let ids: Option<Vec<Value>> = match *k {
            "policy" => Some(data.policies.iter().map(|p| json!(p.id)).collect()),
            "good" => Some(data.goods.iter().map(|g| json!(g.id)).collect()),
            "industry" => Some(data.industries.iter().map(|g| json!(g.id)).collect()),
            "regime" => Some(REGIMES.iter().map(|r| json!(r)).collect()),
            _ => None,
        };
        if let Some(ids) = ids { f["enum"] = Value::Array(with_null(ids)); }
        props.insert(k.to_string(), f);
    }
    let required: Vec<&str> = std::iter::once("op").chain(FIELDS.iter().map(|x| x.0)).collect();
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

/// Płaski obiekt ze schematu -> `LawOp`. Pola puste i niepasujące do operacji pomija.
pub fn parse_op(v: &Value) -> Result<LawOp, String> {
    let get = |k: &str| v.get(k).filter(|x| !x.is_null());
    let op = get("op").and_then(Value::as_str).ok_or("brak pola „op”")?;
    let text = |k: &str| get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let need_text = |k: &str| text(k).ok_or(format!("{op}: brak pola „{k}”"));
    let num = |k: &str| get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
    let need = |k: &str| num(k).ok_or(format!("{op}: brak liczby „{k}”"));
    let flag = |k: &str, d: bool| get(k).and_then(Value::as_bool).unwrap_or(d);
    let firm = || need("firm").and_then(|x| if x >= 0.0 && x <= u32::MAX as f64 { Ok(FirmId(x as u32)) } else { Err("zły numer firmy".into()) });
    Ok(match op {
        "set_policy" => LawOp::SetPolicy { policy: need_text("policy")?, value: need("value")? },
        "tariff" => LawOp::Tariff { country: text("country"), good: text("good"), rate: need("rate")? },
        "embargo" => LawOp::Embargo { country: need_text("country")?, good: text("good"), on: flag("on", true) },
        "export_ban" => LawOp::ExportBan { good: need_text("good")?, on: flag("on", true) },
        "subsidy" => LawOp::Subsidy { industry: need_text("industry")?, rate: need("rate")? },
        "good_legality" => LawOp::GoodLegality { good: need_text("good")?, legal: get("legal").and_then(Value::as_bool).ok_or("good_legality: brak pola „legal”")? },
        "price_control" => LawOp::PriceControl { good: need_text("good")?, max_price: num("max_price") },
        "nationalize" => LawOp::Nationalize { firm: firm()?, compensation: num("compensation").unwrap_or(1.0) },
        "privatize" => LawOp::Privatize { firm: firm()?, share: num("share").unwrap_or(1.0) },
        "program" => LawOp::Program { name: need_text("name")?, kind: text("kind").unwrap_or("cash".into()), target: text("target").unwrap_or("all".into()), budget: need("budget")?, months: num("months").unwrap_or(24.0) as i32 },
        "cancel_program" => LawOp::CancelProgram { name: need_text("name")? },
        "change_regime" => LawOp::ChangeRegime { regime: serde_json::from_value(get("regime").cloned().ok_or("change_regime: brak pola „regime”")?).map_err(|_| "nieznany ustrój".to_string())? },
        "term_length" => LawOp::TermLength { months: need("months")? as i32 },
        "ban_party" => { let p = need("party")?; if !(0.0..=255.0).contains(&p) { return Err("zły numer partii".into()); } LawOp::BanParty { party: p as u8, on: flag("on", true) } }
        o => return Err(format!("nieznana operacja „{o}”")),
    })
}

/// Zwarty spis tego, czym ustawa może operować w danym państwie, do podpowiedzi dla modelu.
pub fn law_catalog(w: &World, data: &GameData, actor: CountryId, lang: &str) -> Value {
    let pl = lang == "pl";
    let c = w.country(actor);
    let named = |id: &str, a: &str, b: &str| json!([id, if pl { a } else { b }]);
    let policies: Vec<Value> = data.policies.iter().enumerate().map(|(i, p)| json!({"id": p.id, "name": if pl { &p.name_pl } else { &p.name_en }, "unit": p.unit, "range": [p.min, p.max], "now": round(c.policies[i], 4)})).collect();
    let mut firms: Vec<&Firm> = c.firms.iter().filter(|f| !f.bankrupt).collect();
    firms.sort_by(|a, b| b.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&b.id)));
    json!({
        "policies": policies,
        "goods": data.goods.iter().map(|g| named(&g.id, &g.name_pl, &g.name_en)).collect::<Vec<_>>(),
        "industries": data.industries.iter().map(|g| named(&g.id, &g.name_pl, &g.name_en)).collect::<Vec<_>>(),
        "countries": data.countries.iter().map(|g| named(&g.iso3, &g.name_pl, &g.name_en)).collect::<Vec<_>>(),
        "firms": firms.iter().take(40).map(|f| json!([f.id.0, f.name, data.industries[f.industry.i()].id])).collect::<Vec<_>>(),
        "parties": c.politics.parties.iter().enumerate().map(|(i, p)| json!([i, if pl { &p.name_pl } else { &p.name_en }])).collect::<Vec<_>>(),
        "groups": GroupKind::ALL.iter().map(|g| g.id()).collect::<Vec<_>>(),
        "regime": c.politics.regime, "term_months": c.politics.term_months,
        "measures": c.measures.iter().map(|m| m.op.clone()).collect::<Vec<_>>(),
    })
}

pub fn round(x: f64, digits: i32) -> f64 { let k = 10f64.powi(digits); (x * k).round() / k }
fn trim_num(x: f64, digits: i32) -> String { format!("{}", round(x, digits)) }

/// Wartość polityki w czytelnej postaci.
pub fn format_value(data: &GameData, lang: &str, p: &PolicyDef, v: f64) -> String {
    let t = |k: &str, s: String| data.text(lang, k).replace("{x}", &if lang == "pl" { s.replace('.', ",") } else { s });
    match p.unit.as_str() {
        "bool" => data.text(lang, if v >= 0.5 { "law.unit.yes" } else { "law.unit.no" }).to_string(),
        "level" => t("law.unit.level", trim_num(v * 100.0, 0)),
        "wage" => t("law.unit.wage", trim_num(v * 100.0, 1)),
        "gdp" => t("law.unit.gdp", trim_num(v * 100.0, 2)),
        "years" => t(if p.id == "working_week" { "law.unit.hours" } else { "law.unit.years" }, trim_num(v, 1)),
        _ => t("law.unit.rate", trim_num(v * 100.0, 2)),
    }
}

/// Opis operacji zdanie po zdaniu. Bez wskazanego państwa odnosi się do tego, które prowadzi gracz.
pub fn describe_ops(w: &World, data: &GameData, lang: &str, ops: &[LawOp]) -> Vec<String> {
    let me = w.countries.iter().find(|c| matches!(c.controller, Controller::Player { .. })).map(|c| c.id);
    describe_ops_for(w, data, me, lang, ops)
}
pub fn describe_ops_for(w: &World, data: &GameData, c: Option<CountryId>, lang: &str, ops: &[LawOp]) -> Vec<String> {
    let pl = lang == "pl";
    let pick = |a: &String, b: &String| if pl { a.clone() } else { b.clone() };
    let good = |g: &str| data.find_good(g).map_or(g.to_string(), |i| { let d = &data.goods[i.i()]; pick(&d.name_pl, &d.name_en) });
    let country = |g: &str| data.find_country(g).map_or(g.to_string(), |i| { let d = &data.countries[i.i()]; pick(&d.name_pl, &d.name_en) });
    let industry = |g: &str| data.find_industry(g).map_or(g.to_string(), |i| { let d = &data.industries[i.i()]; pick(&d.name_pl, &d.name_en) });
    let pct = |x: f64| { let s = trim_num(x * 100.0, 1); format!("{}%", if pl { s.replace('.', ",") } else { s }) };
    let fill = |key: &str, a: &[(&str, String)]| a.iter().fold(data.text(lang, key).to_string(), |s, (k, v)| s.replace(&format!("{{{k}}}"), v));
    ops.iter().map(|op| match op {
        LawOp::SetPolicy { policy, value } => match data.find_policy(policy) {
            None => policy.clone(),
            Some(i) => {
                let p = &data.policies[i.i()];
                let name = pick(&p.name_pl, &p.name_en);
                match c.map(|c| w.country(c).policy(i)) {
                    Some(old) if (old - value).abs() > 1e-9 => fill("law.op.set_policy", &[("policy", name), ("old", format_value(data, lang, p, old)), ("new", format_value(data, lang, p, *value))]),
                    _ => fill("law.op.set_policy_plain", &[("policy", name), ("new", format_value(data, lang, p, *value))]),
                }
            }
        },
        LawOp::Tariff { country: k, good: g, rate } => {
            let key = match (k, g) { (Some(_), Some(_)) => "law.op.tariff_both", (Some(_), None) => "law.op.tariff_country", (None, Some(_)) => "law.op.tariff_good", _ => "law.op.tariff_all" };
            fill(key, &[("country", k.as_deref().map(country).unwrap_or_default()), ("good", g.as_deref().map(good).unwrap_or_default()), ("rate", pct(*rate))])
        }
        LawOp::Embargo { country: k, good: g, on } => fill(match (g, on) { (Some(_), true) => "law.op.embargo_good", (None, true) => "law.op.embargo", (Some(_), false) => "law.op.embargo_good_off", _ => "law.op.embargo_off" }, &[("country", country(k)), ("good", g.as_deref().map(good).unwrap_or_default())]),
        LawOp::ExportBan { good: g, on } => fill(if *on { "law.op.export_ban" } else { "law.op.export_ban_off" }, &[("good", good(g))]),
        LawOp::Subsidy { industry: i, rate } => fill(if *rate == 0.0 { "law.op.subsidy_off" } else if *rate > 0.0 { "law.op.subsidy" } else { "law.op.subsidy_tax" }, &[("industry", industry(i)), ("rate", pct(rate.abs()))]),
        LawOp::GoodLegality { good: g, legal } => fill(if *legal { "law.op.legalize" } else { "law.op.outlaw" }, &[("good", good(g))]),
        LawOp::PriceControl { good: g, max_price } => match max_price { Some(p) => fill("law.op.price_control", &[("good", good(g)), ("price", pct(*p))]), None => fill("law.op.price_control_off", &[("good", good(g))]) },
        LawOp::Nationalize { firm, compensation } => fill("law.op.nationalize", &[("firm", w.name(data, EntityRef::Firm(*firm), lang)), ("x", pct(*compensation))]),
        LawOp::Privatize { firm, share } => fill("law.op.privatize", &[("firm", w.name(data, EntityRef::Firm(*firm), lang)), ("x", pct(*share))]),
        LawOp::Program { name, target, budget, months, .. } => {
            let key = format!("group.{target}");
            let who = data.text(lang, &key);
            fill(if who == key { "law.op.program_all" } else { "law.op.program" }, &[("name", name.clone()), ("target", who.to_string()), ("budget", pct(*budget)), ("months", months.to_string())])
        }
        LawOp::CancelProgram { name } => fill("law.op.cancel_program", &[("name", name.clone())]),
        LawOp::ChangeRegime { regime } => fill("law.op.change_regime", &[("regime", data.text(lang, &format!("regime.{}", regime_id(*regime))).to_string())]),
        LawOp::TermLength { months } => fill("law.op.term_length", &[("months", months.to_string())]),
        LawOp::BanParty { party, on } => fill(if *on { "law.op.ban_party" } else { "law.op.ban_party_off" }, &[("party", c.map_or_else(|| party.to_string(), |c| w.name(data, EntityRef::Party(c, *party), lang)))]),
    }).collect()
}
pub fn regime_id(r: Regime) -> &'static str {
    match r {
        Regime::Parliamentary => "parliamentary", Regime::SemiPresidential => "semi_presidential", Regime::Presidential => "presidential", Regime::ConstitutionalMonarchy => "constitutional_monarchy", Regime::AbsoluteMonarchy => "absolute_monarchy",
        Regime::OneParty => "one_party", Regime::Theocracy => "theocracy", Regime::Junta => "junta", Regime::Autocracy => "autocracy",
    }
}

// --- projekt ustawy bez modelu językowego ---

fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', c => c }).collect()
}
fn words(s: &str) -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(String::from).collect() }
/// Rdzeń słowa: bez końcówki, żeby odmiana nie przeszkadzała.
fn stem(w: &str) -> String { let n = w.chars().count(); let keep = match n { 0..=4 => n, 5..=6 => n - 1, _ => (n - 2).min(7) }; w.chars().take(keep).collect() }
fn has(ws: &[String], st: &str) -> bool { ws.iter().any(|w| w.starts_with(st)) }

/// Potoczne określenia: wszystkie rdzenie z jednego wariantu muszą wystąpić. Warianty rozdziela `|`.
const ALIASES: &[(&str, &str)] = &[
    ("income_tax_low", "podat najbied|podat najuboz|podat nisk doch|tax poor|tax low incom"), ("income_tax_mid", "podat klas sredn|podat dochod|pit|incom tax|tax middle"), ("income_tax_high", "podat bogat|podat najbog|podat wysok|tax rich|tax wealthy|tax high|tax top"),
    ("corporate_tax", "cit|podat korpor|podat firm|podat przedsieb|corporat tax|tax compan"), ("vat", "vat"), ("vat_food", "vat zywn|vat jedz|vat food"), ("excise_fuel", "akcyz paliw|podat paliw|fuel tax|fuel duty|akcyz benzyn"), ("excise_alcohol_tobacco", "akcyz alkohol|akcyz papieros|akcyz tyton|tobacco tax|alcohol tax"),
    ("property_tax", "podat nieruch|podat katastr|property tax"), ("wealth_tax", "podat majat|wealth tax"), ("capital_gains_tax", "podat belk|zysk kapital|capital gain"), ("bank_levy", "podat bank|bank levy|bank tax"), ("carbon_tax", "podat wegl|podat emisj|oplat emisj|carbon tax"), ("windfall_tax", "nadmiar zysk|windfall"),
    ("audit_large", "kontrol skarb|kontrol duz firm|kontrol korpor|audit large|tax audit"), ("audit_small", "kontrol mal firm|audit small"), ("tariff_general", "clo ogoln|cla ogoln|general tariff"), ("export_controls", "kontrol eksport|export control"), ("capital_controls", "przeplyw kapital|capital control"), ("foreign_ownership", "obcy kapital|obceg kapital|zagran kapital|zagran inwest|foreign owner|foreign invest"),
    ("pension_level", "emerytur|pension"), ("retirement_age", "wiek emeryt|retirement age"), ("unemployment_benefit", "zasil bezrob|unemploy benefit"), ("child_benefit", "swiadcz dziec|zasil rodzin|500 plus|800 plus|child benefit"), ("social_assistance", "pomoc spol|zasil spol|social assist|welfare"),
    ("minimum_wage", "plac minim|pensj minim|minim wage"), ("labor_protection", "ochron pracown|kodeks prac|labour protect|labor protect"), ("union_rights", "zwiaz zawod|trade union|union right"), ("working_week", "tydz prac|tydzien prac|czas prac|godzin prac|work week"), ("public_wages", "plac budzet|podwyz budzetow|plac nauczyc|public pay|public sector pay|teacher pay"),
    ("spend_education", "wydat edukac|wydat szkol|nakl edukac|education spend|school fund"), ("spend_health", "wydat zdrow|wydat szpital|nakl zdrow|health spend|hospital fund"), ("spend_infrastructure", "wydat infrastr|infrastructure spend"), ("spend_research", "wydat nauk|research spend"), ("spend_military", "wydat wojsk|wydat obron|wydat armi|military spend|defence spend|defense spend"),
    ("spend_police", "wydat polic|police spend|police fund"), ("spend_intelligence", "wydat sluzb|wydat wywiad|intelligence spend"), ("spend_culture", "wydat kultur|culture spend"), ("spend_housing", "budown spolecz|mieszkan spolecz|social hous"), ("spend_foreign_aid", "pomoc zagran|foreign aid"),
    ("subsidy_farming", "doplat rolnic|dotac rolnic|farm subsid"), ("subsidy_energy", "doplat energ|doplat prad|energy subsid"), ("subsidy_industry", "wspar przemys|industry support"), ("subsidy_hightech", "wspar technolog|doplat technolog|high tech"), ("subsidy_renewables", "wspar odnawial|doplat odnawial|doplat wiatr|doplat slon|renewabl"),
    ("business_regulation", "regulac gospod|biurokr|deregul|red tape|business regulat"), ("environment_regulation", "norm srodow|ochron srodow|environment"), ("antitrust", "ochron konkur|monopol|antitrust"), ("nuclear_power", "energ jadr|energ atom|elektrown atom|elektrown jadr|nuclear power|nuclear energ"), ("crypto_policy", "kryptowal|crypto"),
    ("cb_independence", "niezal bank|bank centraln|central bank"), ("inflation_target", "cel inflac|inflation target"), ("press_freedom", "woln pras|woln medi|press freedom"), ("state_media", "medi publicz|state media"), ("propaganda", "propagand"), ("assembly_rights", "zgromadz|protest|assembly"), ("surveillance", "inwigil|podsluch|surveil"),
    ("judicial_independence", "niezal sad|judicial|court independ"), ("internet_control", "kontrol internet|cenzur internet|internet control"), ("gun_rights", "bron paln|dostep bron|posiad bron|gun"), ("abortion_access", "aborc|abort"), ("same_sex_rights", "jednoplc|zwiaz partner|same sex|gay marr"), ("gender_equality", "rown plc|gender equal"),
    ("religion_state", "religi|kosciol panst|church state"), ("minority_rights", "praw mniejsz|minority right"), ("immigration", "imigrac|migrant|immigra"), ("integration_programs", "integrac imigr|integrac cudzoz|integration"), ("drug_policy", "kar narkot|walk narkot|drug polic"), ("cannabis_legal", "marihuan|konop|cannabis|marijuana"), ("alcohol_control", "sprzedaz alkohol|zakaz alkohol|alcohol restrict"),
    ("education_compulsory", "obowiaz szkol|compulsory school"), ("tuition_fees", "czesne|tuition"), ("engineering_focus", "kierun techn|politechn|engineer"), ("vocational_focus", "szkoln zawod|vocation"), ("private_healthcare", "prywat medyc|prywat sluzb zdrow|private health"), ("public_health", "szczep|profilakt|vaccin"),
    ("conscription", "pobor wojsk|obowiaz sluzb wojsk|sluzb wojsk|conscript|military service"), ("police_powers", "uprawn polic|police power"), ("sentencing", "surow kar|kary wiez|sentenc"), ("anticorruption", "korupc|corrupt"), ("organized_crime_focus", "przestep zorganiz|mafi|organi crime"), ("cyber_defense", "cyberobron|cyberbezp|cyber defen"),
    ("border_control", "kontrol granic|granic|border"), ("election_fairness", "uczciw wybor|election fair"), ("decentralization", "decentral|samorzad"), ("lobbying_transparency", "lobbing|lobby"), ("party_funding_limits", "finans partii|party fund"),
];

/// Układa projekt z tekstu bez modelu: rozpoznaje nazwę parametru, kierunek i liczbę. Zdania, których nie rozumie, zwraca osobno.
pub fn draft_from_text(w: &World, data: &GameData, c: CountryId, text: &str) -> (Vec<LawOp>, Vec<String>) {
    let (mut ops, mut unsupported) = (vec![], vec![]);
    let co = w.country(c);
    // Przecinek dziesiętny nie dzieli zdania.
    let chars: Vec<char> = text.chars().collect();
    let mut clauses = vec![String::new()];
    for (i, ch) in chars.iter().enumerate() {
        let digit = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(|x| x.is_ascii_digit());
        let split = match ch { ';' | '\n' => true, '.' | ',' => !(digit(i.checked_sub(1)) && digit(Some(i + 1))), _ => false };
        if split { clauses.push(String::new()); } else { clauses.last_mut().unwrap().push(*ch); }
    }
    let clauses: Vec<String> = clauses.iter().flat_map(|s| s.split(" oraz ")).flat_map(|s| s.split(" i ")).flat_map(|s| s.split(" and ")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    for cl in clauses {
        let p = plain(&cl);
        let ws = words(&p);
        let any = |l: &[&str]| l.iter().any(|s| has(&ws, s));
        let up = any(&["podnies", "podwyz", "podnos", "zwieksz", "wzmocn", "rozszerz", "wprowad", "raise", "increas", "expand", "strength", "introduc", "more"]);
        let down = any(&["obniz", "zmniejsz", "ogranicz", "oslab", "ciec", "tnie", "redu", "lower", "cut", "decreas", "weaken", "less"]);
        let ban = any(&["zakaz", "zdelegaliz", "ban", "prohibit", "outlaw", "forbid"]);
        let off = any(&["znies", "znos", "zlikwid", "abolish", "scrap", "repeal", "lift", "remov"]);
        let allow = any(&["zalegaliz", "legaliz", "zezwol", "dopusc", "allow", "permit"]);
        let nums = numbers(&p);
        // Państwo, towar i branża wymienione w zdaniu.
        let hit = |names: [&str; 2]| names.iter().map(|n| { let st: Vec<String> = words(&plain(n)).iter().filter(|x| x.len() > 2).map(|x| stem(x)).collect(); if !st.is_empty() && st.iter().all(|s| has(&ws, s)) { st.iter().map(String::len).sum() } else { 0 } }).max().unwrap_or(0);
        fn best<'a, T>(v: &'a [T], f: impl Fn(&T) -> usize) -> Option<&'a T> { v.iter().map(|x| (f(x), x)).filter(|x| x.0 >= 3).fold(None, |a: Option<(usize, &T)>, b| if a.is_none_or(|a| b.0 > a.0) { Some(b) } else { a }).map(|x| x.1) }
        let country = best(&data.countries, |d| hit([&d.name_pl, &d.name_en])).filter(|d| d.iso3 != co.iso3).map(|d| d.iso3.clone());
        let good = best(&data.goods, |d| hit([&d.name_pl, &d.name_en])).map(|d| d.id.clone());
        let industry = best(&data.industries, |d| hit([&d.name_pl, &d.name_en])).map(|d| d.id.clone());
        let pct = nums.first().map(|n| n.value / 100.0);
        if any(&["embarg"]) && country.is_some() { ops.push(LawOp::Embargo { country: country.unwrap(), good, on: !off }); continue; }
        if ws.iter().any(|x| ["clo", "cla", "cel"].contains(&x.as_str())) || any(&["tariff"]) {
            if country.is_some() || good.is_some() { ops.push(LawOp::Tariff { country, good, rate: if off { 0.0 } else { pct.unwrap_or(0.2) } }); continue; }
        }
        if any(&["eksport", "wywoz", "export"]) && (ban || off) && good.is_some() { ops.push(LawOp::ExportBan { good: good.unwrap(), on: !off }); continue; }
        // Parametr: najdłuższe dopasowanie potocznej nazwy, potem nazwy z danych.
        let mut found: Option<(usize, PolicyId)> = None;
        let mut offer = |n: usize, id: PolicyId| if n > 0 && found.is_none_or(|f| n > f.0) { found = Some((n, id)); };
        for (id, al) in ALIASES {
            let Some(pid) = data.find_policy(id) else { continue };
            for a in al.split('|') { let st: Vec<&str> = a.split(' ').collect(); if st.iter().all(|s| has(&ws, s)) { offer(a.len(), pid); } }
        }
        for (i, d) in data.policies.iter().enumerate() { offer(hit([&d.name_pl, &d.name_en]), PolicyId(i as u16)); }
        if let Some((_, pid)) = found {
            let d = &data.policies[pid.i()];
            let old = co.policy(pid);
            let k = if d.unit == "years" { 1.0 } else { 100.0 };
            let value = if d.unit == "bool" { if ban || off { 0.0 } else { 1.0 } } else if let Some(n) = nums.iter().find(|n| d.unit != "years" || !n.percent) {
                if n.relative { old + if down { -n.value } else { n.value } / k } else { n.value / k }
            } else if ban || off { d.min } else if allow { d.max } else if down { old - (d.max - d.min) * 0.15 } else if up { old + (d.max - d.min) * 0.15 } else { unsupported.push(cl); continue };
            ops.push(LawOp::SetPolicy { policy: d.id.clone(), value: value.clamp(d.min, d.max) });
            continue;
        }
        if any(&["dotac", "doplat", "subsyd", "subsid"]) && industry.is_some() { ops.push(LawOp::Subsidy { industry: industry.unwrap(), rate: if off { 0.0 } else { pct.unwrap_or(0.1) } }); continue; }
        if (ban || allow) && good.is_some() { ops.push(LawOp::GoodLegality { good: good.unwrap(), legal: allow }); continue; }
        if any(&["cen", "price"]) && any(&["zamroz", "maksym", "gorn", "cap", "freez", "max"]) && good.is_some() { ops.push(LawOp::PriceControl { good: good.unwrap(), max_price: Some(pct.unwrap_or(1.0)) }); continue; }
        unsupported.push(cl);
    }
    // Późniejsze zdanie o tym samym parametrze wygrywa.
    let mut out: Vec<LawOp> = vec![];
    for op in ops { if let LawOp::SetPolicy { policy, .. } = &op { out.retain(|o| !matches!(o, LawOp::SetPolicy { policy: q, .. } if q == policy)); } out.push(op); }
    (out, unsupported)
}
struct Num { value: f64, percent: bool, relative: bool }
fn numbers(p: &str) -> Vec<Num> {
    let mut out: Vec<Num> = vec![];
    let toks: Vec<&str> = p.split_whitespace().collect();
    for (i, t) in toks.iter().enumerate() {
        let t = t.trim_matches(|c: char| !c.is_ascii_digit() && c != '%');
        let raw = t.trim_end_matches('%').replace(',', ".");
        let Ok(value) = raw.parse::<f64>() else { continue };
        // „500 plus” to nazwa programu, nie wartość.
        if toks.get(i + 1).is_some_and(|x| x.starts_with("plus")) { continue; }
        out.push(Num { value, percent: t.ends_with('%') || toks.get(i + 1).is_some_and(|x| x.starts_with("proc") || x.starts_with("perc")), relative: i > 0 && ["o", "by"].contains(&toks[i - 1]) });
    }
    out
}

/// Zmiany polityk w projekcie: (parametr, było, będzie, zmiana względem zakresu −1..1).
pub fn changes(c: &Country, data: &GameData, ops: &[LawOp]) -> Vec<(PolicyId, f64, f64, f64)> {
    ops.iter().filter_map(|o| match o {
        LawOp::SetPolicy { policy, value } => { let p = data.find_policy(policy)?; let d = &data.policies[p.i()]; let old = c.policy(p); Some((p, old, *value, (value - old) / span(d))) }
        _ => None,
    }).collect()
}
/// Skala „dużej zmiany”: dla podatków i wydatków pełny zakres jest nierealny, więc liczymy względem wartości typowej.
pub fn span(d: &PolicyDef) -> f64 {
    match d.unit.as_str() { "rate" | "gdp" | "wage" => (d.default * 1.5).max((d.max - d.min) * 0.12).min(d.max - d.min), "years" => (d.max - d.min) * 0.5, _ => d.max - d.min }
}
/// Rozmiar reformy 0..1: suma względnych zmian z wagą ideologiczną.
pub fn size(c: &Country, data: &GameData, ops: &[LawOp]) -> f64 {
    let pol: f64 = changes(c, data, ops).iter().map(|(p, _, _, d)| d.abs() * (0.35 + axis_norm(&data.policies[p.i()].axes))).sum();
    let other: f64 = ops.iter().map(|o| match o {
        LawOp::SetPolicy { .. } => 0.0, LawOp::ChangeRegime { .. } => 1.0, LawOp::BanParty { .. } => 0.6, LawOp::Nationalize { compensation, .. } => 0.35 + 0.3 * (1.0 - compensation), LawOp::Privatize { share, .. } => 0.3 * share,
        LawOp::TermLength { .. } => 0.3, LawOp::Embargo { good, .. } => if good.is_some() { 0.2 } else { 0.5 }, LawOp::Tariff { good, country, rate } => rate.min(1.0) * match (country, good) { (None, None) => 0.8, (Some(_), None) => 0.4, _ => 0.2 },
        LawOp::Program { budget, .. } => (budget * 25.0).min(0.8), LawOp::Subsidy { rate, .. } => rate.abs() * 0.6, LawOp::PriceControl { .. } => 0.25, LawOp::GoodLegality { .. } => 0.3, LawOp::ExportBan { .. } => 0.2, LawOp::CancelProgram { .. } => 0.1,
    }).sum();
    1.0 - (-(pol + other) * 1.4).exp()
}
pub fn axis_norm(a: &Views) -> f64 { a.iter().map(|x| x * x).sum::<f64>().sqrt() }

/// Koszt zmian dla budżetu jako ułamek PKB rocznie (dodatni = wydatek). Zgrubnie, do ocen partii.
pub fn fiscal(c: &Country, data: &GameData, ops: &[LawOp]) -> f64 {
    let base = |id: &str| match id { "vat" => 0.4, "vat_food" => 0.06, "income_tax_low" => 0.08, "income_tax_mid" => 0.2, "income_tax_high" => 0.1, "social_contributions" => 0.42, "corporate_tax" => 0.12, "property_tax" => 1.2, "wealth_tax" => 1.2, "capital_gains_tax" => 0.03, "tariff_general" => 0.12, "carbon_tax" => 0.01, "excise_fuel" => 0.012, "excise_alcohol_tobacco" => 0.008, "bank_levy" => 0.6, "resource_royalty" => 0.03, _ => 0.0 };
    let old = c.regions.iter().map(|r| r.pop.aged(65, 85)).sum::<f64>() / c.population().max(1.0);
    changes(c, data, ops).iter().map(|(p, a, b, _)| { let d = &data.policies[p.i()]; match (d.domain.as_str(), d.unit.as_str()) {
        ("tax", _) | ("trade", "rate") => -(b - a) * base(&d.id),
        (_, "gdp") => b - a,
        _ => match d.id.as_str() { "pension_level" => (b - a) * old * 0.55, "retirement_age" => -(b - a) * 0.0025, "child_benefit" => (b - a) * 0.1, "unemployment_benefit" => (b - a) * c.econ.m.unemployment * 0.25, "social_assistance" => (b - a) * 0.05, "public_wages" => (b - a) * 0.09, _ => 0.0 },
    } }).sum::<f64>() + ops.iter().map(|o| match o { LawOp::Program { budget, .. } => *budget, LawOp::Subsidy { rate, .. } => rate * 0.01, _ => 0.0 }).sum::<f64>()
}

/// Czy rząd może to zrobić rozporządzeniem: `Some(koszt legitymacji)` albo `None`.
pub fn decree_cost(c: &Country, data: &GameData, date: Date, ops: &[LawOp]) -> Option<f64> {
    let p = &c.politics;
    let exec = c.policy(data.policy("executive_power"));
    let emergency = p.emergency.is_some_and(|e| e >= date);
    let auth = !p.regime.democratic();
    let mut cost = 0.0;
    for op in ops {
        let own = match op {
            LawOp::SetPolicy { policy, .. } => data.find_policy(policy).is_some_and(|i| data.policies[i.i()].basis == "decree"),
            LawOp::Embargo { .. } | LawOp::ExportBan { .. } => true,
            LawOp::Tariff { .. } => exec > 0.6,
            _ => false,
        };
        if own { continue; }
        let s = size(c, data, std::slice::from_ref(op));
        let big = matches!(op, LawOp::ChangeRegime { .. } | LawOp::BanParty { .. } | LawOp::TermLength { .. });
        if auth { cost += s * (0.03 + 0.05 * (1.0 - exec)) + if big { 0.05 } else { 0.0 }; }
        else if big { return None; }
        else if emergency { cost += 0.02 + s * 0.12; }
        else if exec > 0.75 { cost += 0.02 + s * 0.15; }
        else { return None; }
    }
    Some(cost)
}

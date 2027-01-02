use crate::{args, laws::{LawOp, Measure}, data::*, explain::Explain, ids::*, ledger::*, model::*, rng::Rng};
use std::collections::BTreeMap;

pub const START_YEAR: i32 = 2027;

fn ages(data: &GameData, d: &CountryDef, total: f64, rel_income: f64) -> Vec<[f64; 3]> {
    let w = folk_book(data).of(&d.iso3, data.start).unwrap_or_else(|| panic!("data/society/people.json has no ages for {}", d.iso3)).bands();
    let all = w.iter().sum::<f64>().max(1e-9);
    let ter = (d.ind("tertiary") * 0.55).clamp(0.01, 0.6) * rel_income.powf(0.35).clamp(0.6, 1.7);
    let sec = d.ind("secondary").clamp(0.1, 1.0);
    w.iter().enumerate().map(|(i, x)| {
        let n = x / all * total;
        let cohort = (1.0 - (i as f64 - 5.0).max(0.0) * 0.045).max(0.35);
        let (h, s) = match i { 0..=2 => (0.0, 0.0), 3 => (0.0, 0.45 * sec), 4 => (0.35 * ter, 0.85 * sec), _ => { let h = (ter * cohort).min(0.75); (h, (1.0 - h) * (sec * cohort).min(0.97)) } };
        let s = s.min(1.0 - h);
        [n * (1.0 - h - s), n * s, n * h]
    }).collect()
}

fn group_shares(d: &CountryDef, r: &RegionDef, pop: &Population, retire: f64) -> [f64; 10] {
    let i = |k: &str| d.ind(k);
    let rural = (1.0 - r.urban).clamp(0.05, 0.95) / (1.0 - i("urban")).clamp(0.05, 0.95);
    let agr = (i("emp_agr") * rural).min(0.85);
    let (ind, srv) = (i("emp_ind"), (1.0 - agr - i("emp_ind")).max(0.1));
    let skilled = (i("tertiary") * 0.5).clamp(0.02, 0.45);
    let publ = (0.08 + i("gov_cons") * 0.5).clamp(0.05, 0.28);
    let job = 1.0 - i("unemployment");
    let adults = (pop.total() - pop.aged(0, 15)).max(1e-9);
    let old: f64 = pop.ages.iter().enumerate().map(|(k, a)| a.iter().sum::<f64>() * (k as f64 + 1.0 - retire / 5.0).clamp(0.0, 1.0)).sum::<f64>() * 0.92 / adults;
    let study = pop.aged(15, 25) / adults * (0.55 * (i("secondary").min(1.0) * 0.6 + i("tertiary").min(1.0) * 0.4) + 0.1).min(0.85);
    let mut g = [0.0; 10];
    g[GroupKind::Workers.i()] = ind * 0.78;
    g[GroupKind::Farmers.i()] = agr;
    g[GroupKind::PublicServants.i()] = srv * publ * 1.3;
    let rest = (srv * (1.0 - publ * 1.3) + ind * 0.22).max(0.05);
    g[GroupKind::Professionals.i()] = rest * skilled * 0.75;
    g[GroupKind::Entrepreneurs.i()] = rest * 0.13;
    g[GroupKind::MiddleClass.i()] = rest * (0.18 + skilled * 0.7);
    let used = g[GroupKind::Professionals.i()] + g[GroupKind::Entrepreneurs.i()] + g[GroupKind::MiddleClass.i()];
    g[GroupKind::ServiceWorkers.i()] = (rest - used).max(0.02);
    let s: f64 = g.iter().sum();
    let active = (1.0 - old - study).max(0.1);
    g.iter_mut().for_each(|x| *x *= active * job / s);
    g[GroupKind::Jobless.i()] = active * (1.0 - job);
    g[GroupKind::Students.i()] = study;
    g[GroupKind::Retirees.i()] = old;
    let s: f64 = g.iter().sum();
    g.map(|x| x / s)
}

fn policies(data: &GameData, d: &CountryDef, extra: Option<&serde_json::Value>) -> Vec<f64> {
    let mut v: Vec<f64> = data.policies.iter().map(|p| p.default).collect();
    let i = |k: &str| d.ind(k);
    let mut set = |k: &str, x: f64| { let p = data.policy(k); let def = &data.policies[p.i()]; v[p.i()] = x.clamp(def.min, def.max); };
    let tax = (i("tax_gdp") / 0.22).clamp(0.15, 1.7);
    for (k, base) in [("income_tax_low", 0.1), ("income_tax_mid", 0.19), ("income_tax_high", 0.32), ("corporate_tax", 0.2), ("vat", 0.17), ("social_contributions", 0.2)] { set(k, base * tax); }
    set("spend_education", i("edu_gdp"));
    set("spend_health", i("health_gdp"));
    set("spend_military", i("mil_gdp"));
    set("spend_research", i("rnd_gdp") * 0.35);
    set("spend_infrastructure", 0.015 + i("invest") * 0.05);
    let free = i("voice");
    for (k, a, b) in [("press_freedom", 0.02, 0.98), ("assembly_rights", 0.05, 0.95), ("election_fairness", 0.0, 1.0), ("union_rights", 0.1, 0.75), ("same_sex_rights", -0.25, 0.95), ("gender_equality", 0.05, 0.75), ("minority_rights", 0.1, 0.8), ("abortion_access", 0.2, 0.85)] { set(k, a + (b - a) * free); }
    for (k, a, b) in [("state_media", 0.95, 0.1), ("propaganda", 0.8, 0.05), ("surveillance", 0.85, 0.2), ("internet_control", 0.8, 0.03), ("party_restrictions", 0.95, 0.02), ("police_powers", 0.9, 0.35), ("executive_power", 0.95, 0.4)] { set(k, a + (b - a) * free); }
    set("judicial_independence", i("rule_of_law"));
    set("cb_independence", 0.15 + 0.8 * i("reg_quality"));
    set("anticorruption", i("corruption") * USUAL);
    set("merit_service", 0.1 + 0.75 * i("gov_eff"));
    set("open_tenders", 0.1 + 0.75 * i("corruption"));
    set("business_regulation", 0.75 - 0.4 * i("reg_quality"));
    set("audit_large", 0.15 + 0.35 * i("gov_eff"));
    set("platform_rules", 0.05 + if d.blocs.iter().any(|b| b == "EU") { 0.4 } else { 0.25 * i("reg_quality") });
    set("media_transparency", 0.1 + 0.55 * i("corruption"));
    set("foreign_ownership", 0.15 + 0.75 * i("reg_quality"));
    set("tariff_general", 0.12 - 0.1 * i("reg_quality"));
    set("inflation_target", if i("inflation") > 0.08 { 0.05 } else { let rich = i("gdp_musd") * 1e6 / i("population").max(1.0); if rich < 6000.0 { 0.04 } else if rich < 18000.0 { 0.03 } else { 0.022 } });
    for (k, x) in extra.and_then(|e| e["policies"].as_object()).into_iter().flatten() { if let Some(x) = x.as_f64() { set(k, x); } }
    v
}

pub fn new_world(data: &GameData, seed: u64, lang: &str) -> World {
    let start = Date::new(data.start, 1);
    let (nc, ng) = (data.countries.len(), data.goods.len());
    let mut countries: Vec<Country> = data.countries.iter().enumerate().map(|(ci, d)| {
        let mut l = Ledger::new();
        let gov = l.open(AccKind::Gov, true);
        let central_bank = l.open(AccKind::CentralBank, true);
        let bank = l.open(AccKind::Bank, true);
        let fx_dealer = l.open(AccKind::FxDealer, true);
        let extra = data.extra(&format!("politics/{}.json", d.iso3));
        let rules = policies(data, d, extra.as_ref());
        Country {
            id: CountryId(ci as u16), iso3: d.iso3.clone(), tier: if d.tier == "Full" { Tier::Full } else { Tier::Simple }, color: d.color.clone(),
            capital: data.find_region(&d.capital_region).unwrap_or_default(), currency: d.currency.clone(), blocs: d.blocs.clone(),
            controller: Controller::Algorithm, institutions: crate::statute::start(data, &d.iso3, &rules, start), policies: rules, measures: vec![], pending_ops: vec![], regions: vec![], firms: vec![],
            econ: Econ {
                ledger: l, gov, central_bank, bank, fx_dealer, plants: vec![], price: vec![1.0; ng], supply: vec![0.0; ng], demand: vec![0.0; ng], imports: vec![0.0; ng], exports: vec![0.0; ng],
                loans: 0.0, bad_loans: 0.0, bank_equity: 0.0, reserves: vec![0.0; ng], x: EconX::default(),
                m: Macro { gdp: d.ind("gdp_musd"), gdp_real: d.ind("gdp_musd"), growth: d.ind("growth"), cpi: 1.0, inflation: d.ind("inflation"), unemployment: d.ind("unemployment"), fx: 1.0, debt: d.ind("debt_gdp") * d.ind("gdp_musd"), reserves: d.ind("reserves_musd"), gini: d.ind("gini"), ..Default::default() },
            },
            society: Society { mood: 0.5, trust: 0.25 + 0.5 * d.ind("gov_eff"), cohesion: 0.3 + 0.5 * d.ind("stability"), education: d.ind("secondary").min(1.0) * 0.6 + d.ind("tertiary").min(1.0) * 0.4, health: ((d.ind("life_exp") - 50.0) / 35.0).clamp(0.0, 1.0), crime: 1.0 - d.ind("rule_of_law"), ..Default::default() },
            politics: Politics {
                government: Government { since: start, ..Default::default() }, regime: extra.as_ref().and_then(|x| serde_json::from_value(x["regime"].clone()).ok()).unwrap_or_default(),
                term_months: 48, capital: 50.0, capital_gain: 5.0, approval: 0.5, stability: d.ind("stability"), legitimacy: 0.6, pillars: [0.6; 4], ..Default::default()
            },
            services: Services { intel: vec![0.0; nc], ..Default::default() },
            military: Military { personnel: d.ind("mil_personnel"), ..Default::default() }, forces: Forces::default(), tech: Tech::default(),
            media: vec![], ai: AiState::default(), history: BTreeMap::new(), explain: Explain::default(), why: Default::default(), market: Floor::default(), bureaus: Bureaus::seed(data, d),
        }
    }).collect();
    let mut region_loc = vec![(CountryId(0), 0); data.regions.len()];
    for (ri, r) in data.regions.iter().enumerate() {
        let ci = data.find_country(&r.iso3).expect("checked on load");
        let d = &data.countries[ci.i()];
        let c = &mut countries[ci.i()];
        let mut rng = Rng::derive(seed, 0, "genesis.region", ri as u64);
        let rel = (r.gdp_share * d.ind("population") / r.population.max(1.0)).clamp(0.2, 4.0);
        let pop = Population { ages: ages(data, d, r.population / 1000.0, rel), health: ((d.ind("life_exp") - 50.0) / 35.0).clamp(0.05, 1.0), ..Default::default() };
        let adults = pop.total() - pop.aged(0, 15);
        let shares = group_shares(d, r, &pop, c.policies[data.policy("retirement_age").i()]);
        let groups = shares.iter().map(|s| Group {
            size: s * adults, acc: c.econ.ledger.open(AccKind::Group, false), income: 0.0, spending: 0.0, debt: 0.0, income_ref: 0.0, roots: [0.0; 4], shock: 0.0,
            views: [0.0; 4].map(|x: f64| x + rng.normal() * 0.02), view_spread: 0.45, approval: 0.5, mood: 0.5, radicalism: 0.05, fear: 0.1, party_support: vec![],
        }).collect();
        let small_acc = Some(c.econ.ledger.open(AccKind::SmallFirms, false));
        region_loc[ri] = (ci, c.regions.len() as u16);
        c.regions.push(Region {
            id: RegionId(ri as u16), lat: r.lat, lon: r.lon, area: r.area_km2, coastal: r.coastal, occupied_by: r.occupied_by.as_deref().and_then(|k| data.find_country(k)),
            pop, groups, econ: RegionEcon { stock: vec![0.0; ng], price: vec![1.0; ng], small_acc, transport: 1.0, power: 1.0, digital: d.ind("internet"), housing: 1.0, ..Default::default() }, damage: 0.0, unrest: 0.0, sparks: vec![], ward: Ward::default(),
        });
    }
    let nr = data.regions.len();
    let node = |k: &str| data.find_region(k).map(|r| r.0).or_else(|| data.network.basins.iter().position(|b| b.id == k).map(|i| (nr + i) as u16));
    let shoal = shoals(data);
    let edges = data.network.edges.iter().enumerate().filter_map(|(i, e)| {
        let mode = match e.mode.as_str() { "road" => Mode::Road, "rail" => Mode::Rail, "sea" => Mode::Sea, "pipeline_oil" => Mode::PipelineOil, "pipeline_gas" => Mode::PipelineGas, "power" => Mode::Power, _ => return None };
        Some(Edge { a: node(&e.a)?, b: node(&e.b)?, mode, km: e.km, capacity: e.capacity, load: 0.0, damage: 0.0, closed: e.capacity <= 0.0, def: Some(i as u32), narrow: e.narrow, hold: 0.0, dues: e.dues, keeper: e.keeper.as_deref().and_then(|k| data.find_region(k)), shoal: shoal[i] })
    }).collect();
    let mut w = World {
        seed, date: start, week: 0, settings: Settings { lang: lang.into(), edited: false, start, minds: MindSettings::default() }, countries, region_loc, people: vec![], ties: Ties::default(),
        network: Network { regions: nr as u16, edges, projects: vec![] }, trade: Trade::default(), diplomacy: Diplomacy::new(nc),
        crypto: vec![], gangs: vec![], ops: vec![], wars: vec![], causes: vec![], events: vec![], impacts: vec![], talks: vec![], climate: Climate::default(), progress: Progress::default(), warfare: Warfare::default(), orgs: Orgs::default(), plagues: Plagues::default(), territory: Territory::default(), info: Info::default(), borders: Borders::default(), interest: Interest::default(), god: God::default(), conflict: Conflicts::default(), market: Market::default(), lanes: Lanes::default(), minds: Minds::default(), opening: None,
    };
    if let Some(x) = data.extra("nations/setup.json") { nations(&mut w, data, &x); }
    for k in data.dormant.iter().filter(|k| k.autonomy > 0.0) { for r in k.regions.iter().filter_map(|r| data.find_region(r)) { w.territory.rule.insert(r, Selfrule { autonomy: k.autonomy, since: start, ..Default::default() }); } }
    w
}
fn shoals(data: &GameData) -> Vec<bool> {
    let net = &data.network;
    let basin = |k: &str| net.basins.iter().position(|b| b.id == k);
    let passes = |e: &EdgeDef| e.draught.is_none_or(|x| x >= net.gas_ship_draught);
    let mut sea: Vec<usize> = (0..net.basins.len()).collect();
    for e in net.edges.iter().filter(|e| e.mode == "sea" && passes(e)) {
        if let (Some(a), Some(b)) = (basin(&e.a), basin(&e.b)) { let (a, b) = (sea[a], sea[b]); for x in &mut sea { if *x == a { *x = b; } } }
    }
    let ocean = sea.iter().copied().max_by_key(|x| sea.iter().filter(|y| *y == x).count());
    net.edges.iter().map(|e| e.mode == "sea" && (!passes(e) || [&e.a, &e.b].into_iter().filter_map(|k| basin(k)).any(|b| Some(sea[b]) != ocean))).collect()
}
fn nations(w: &mut World, data: &GameData, x: &serde_json::Value) {
    let id = |v: &serde_json::Value| v.as_str().and_then(|k| data.find_country(k));
    let list = |v: &serde_json::Value| -> Vec<CountryId> { v.as_array().into_iter().flatten().filter_map(id).collect() };
    let start = w.date;
    for (k, v) in x["relations"].as_object().into_iter().flatten() {
        let Some((a, b)) = k.split_once('-').and_then(|(a, b)| Some((data.find_country(a)?, data.find_country(b)?))) else { continue };
        let r = w.diplomacy.rel_mut(a, b);
        r.score = v.as_f64().unwrap_or(0.0);
        r.base = r.score;
    }
    for t in x["treaties"].as_array().into_iter().flatten() {
        let Ok(kind) = serde_json::from_value(t["kind"].clone()) else { continue };
        w.diplomacy.treaties.push(Treaty { kind, members: list(&t["members"]), since: t["recorded"].as_i64().map_or(start.plus(-60), |y| Date::new(y as i32, 1)), until: None, name: t["name"].as_str().map(str::to_string), secret: false, pays: None, scope: serde_json::from_value(t["scope"].clone()).ok() });
    }
    let month = |v: &serde_json::Value| v.as_str().and_then(|s| { let (y, m) = s.split_once('-')?; Some(Date::new(y.parse().ok()?, m.parse().ok()?)) });
    for s in x["support"].as_array().into_iter().flatten() {
        let (Some(from), Some(to), Some(musd)) = (id(&s["from"]), id(&s["to"]), s["musd"].as_f64()) else { continue };
        let share = musd / data.countries[from.i()].ind("gdp_musd").max(1e-9);
        w.diplomacy.treaties.push(Treaty { kind: TreatyKind::Aid, members: vec![from, to], since: month(&s["since"]).unwrap_or(start), until: month(&s["until"]), name: None, secret: false, pays: Some(Pays { share, line: 0.0 }), scope: None });
    }
    w.diplomacy.neutral = list(&x["neutral"]);
    let cause = w.cause(None, "cause.history", args! {}, false);
    for e in x["embargoes"].as_array().into_iter().flatten() {
        let (Some(a), Some(b)) = (id(&e[0]), e[1].as_str()) else { continue };
        w.country_mut(a).measures.push(Measure { op: LawOp::Embargo { country: b.into(), good: e[2].as_str().map(str::to_string), on: true }, since: start.plus(-12), until: None, cause });
    }
    let date = |v: &serde_json::Value| month(v).unwrap_or(start);
    for (k, m) in x["trouble"].as_object().into_iter().flatten() {
        let Some(r) = data.find_region(k) else { continue };
        let r = w.region_mut(r);
        r.damage = m[0].as_f64().unwrap_or(0.0);
        r.unrest = m[1].as_f64().unwrap_or(0.0);
    }
    for v in x["wars"].as_array().into_iter().flatten() {
        let (attackers, defenders) = (list(&v["attackers"]), list(&v["defenders"]));
        let regions = |k: &str| -> Vec<RegionId> { v[k].as_array().into_iter().flatten().filter_map(|r| data.find_region(r.as_str()?)).collect() };
        let pair = |k: &str| [v[k][0].as_f64().unwrap_or(0.0), v[k][1].as_f64().unwrap_or(0.0)];
        for r in regions("occupied") { w.region_mut(r).occupied_by = attackers.first().copied(); }
        for (r, d) in v["damage"].as_object().into_iter().flatten() { if let (Some(r), Some(d)) = (data.find_region(r), d.as_f64()) { w.region_mut(r).damage = d; } }
        let front = v["front"].as_object().into_iter().flatten().filter_map(|(r, p)| Some((data.find_region(r)?, p.as_f64()?))).collect();
        let cause = w.cause(attackers.first().copied(), "cause.war_start", args! {}, false);
        w.wars.push(War { name: v["name"].as_str().unwrap_or("").into(), attackers, defenders, since: date(&v["since"]), until: None, goal: v["goal"].as_str().unwrap_or("regions").into(), targets: regions("targets"), score: v["score"].as_f64().unwrap_or(0.0), exhaustion: [0.0; 2], losses: pair("losses"), civilian: v["civilian"].as_f64().unwrap_or(0.0), cause, front, outcome: None, ask: None });
    }
}

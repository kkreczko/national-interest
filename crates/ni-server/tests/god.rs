use ni_core::prelude::*;
use std::{path::Path, sync::Arc};

fn data() -> Arc<GameData> { Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), ni_core::genesis::START_YEAR).unwrap()) }

#[test]
fn every_power_is_described_in_both_languages() {
    let d = data();
    let e = ni_server::new_engine(d.clone(), 1, "en");
    let r = e.query(Viewer { country: None, omniscient: true }, "god.powers", &json!({})).unwrap();
    let mut fields = serde_json::Map::new();
    let mut bad = vec![];
    for p in r["powers"].as_array().unwrap() {
        let id = p["id"].as_str().unwrap();
        let short = id.strip_prefix("god.").unwrap();
        let mut mine = serde_json::Map::new();
        for f in p["fields"].as_array().unwrap() {
            let f_id = f["id"].as_str().unwrap();
            mine.insert(f_id.into(), f.get("options").cloned().unwrap_or(json!([])));
            if !d.has_text(&format!("param.{id}.{f_id}")) { bad.push(format!("param.{id}.{f_id}")); }
            for o in f["options"].as_array().into_iter().flatten() { let k = format!("choice.{short}.{f_id}.{}", o.as_str().unwrap()); if !d.has_text(&k) { bad.push(k); } }
        }
        for k in [format!("action.{id}"), format!("action.{id}.desc"), format!("god.group.{}", p["group"].as_str().unwrap())] { if !d.has_text(&k) { bad.push(k); } }
        fields.insert(short.into(), Value::Object(mine));
    }
    if let Ok(p) = std::env::var("NI_GOD_FIELDS") { std::fs::write(p, Value::Object(fields).to_string()).unwrap(); }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn world(seed: u64) -> Engine { let mut e = ni_server::new_engine(data(), seed, "en"); e.paranoid = true; e }
fn try_cast(e: &mut Engine, power: &str, target: Value, mut params: Value) -> Result<Outcome, String> {
    params["target"] = target;
    let actor = e.world.country_ids().next().unwrap();
    let c = Command::new(actor, Source::Editor, &format!("god.{power}"), params);
    let p = e.preview(&c)?;
    assert!(p.effects.values().all(|x| x.is_finite()), "{power}: {:?}", p.effects);
    let out = e.execute(c)?;
    e.check().unwrap_or_else(|x| panic!("{power}: {x}"));
    sane(e, power);
    Ok(out)
}
fn cast(e: &mut Engine, power: &str, target: Value, params: Value) -> Outcome { try_cast(e, power, target, params).unwrap_or_else(|x| panic!("{power}: {x}")) }
fn sane(e: &Engine, what: &str) {
    for c in e.world.countries.iter().filter(|c| c.alive()) {
        for r in &c.regions {
            assert!(r.pop.ages.iter().flatten().all(|x| x.is_finite() && *x >= -1e-9), "{what}: {} region {} ages {:?}", c.iso3, r.id.0, r.pop.ages);
            assert!(r.groups.iter().all(|g| g.size.is_finite() && g.size >= -1e-9), "{what}: {} group sizes", c.iso3);
        }
        assert!(c.econ.plants.iter().all(|p| p.capacity.is_finite() && p.capacity >= 0.0 && p.workers.is_finite() && p.workers >= 0.0), "{what}: {} plants", c.iso3);
    }
}
fn id(e: &Engine, iso: &str) -> CountryId { e.data.find_country(iso).unwrap() }
fn c<'a>(e: &'a Engine, iso: &str) -> &'a Country { e.world.country(id(e, iso)) }
fn s(iso: &str) -> Value { json!({"states": [iso]}) }
fn run(e: &mut Engine, months: usize) { for _ in 0..months { e.step_month(&[]); } sane(e, "after a month"); }
fn real_wage(e: &Engine, iso: &str) -> f64 { let m = &c(e, iso).econ.m; m.wage / m.cpi }
fn births(e: &Engine, iso: &str) -> f64 { c(e, iso).regions.iter().map(|r| r.pop.births_y).sum() }
fn price(e: &Engine, good: &str) -> f64 { let g = e.data.find_good(good).unwrap().i(); let (a, b) = e.world.countries.iter().filter(|c| c.alive()).fold((0.0, 0.0), |s, c| { let w = c.econ.m.gdp / c.econ.m.fx; (s.0 + w * c.econ.price[g] / c.econ.m.cpi, s.1 + w) }); a / b }

#[test]
fn a_power_changes_the_world_through_the_models_that_exist() {
    let mut plain = world(7);
    let mut a = world(7);
    let mut b = world(7);
    let people = c(&a, "ROU").population();
    cast(&mut a, "remove_people", s("ROU"), json!({"share": 0.2, "ages": "working"}));
    assert!(c(&a, "ROU").population() < 0.9 * people);
    cast(&mut a, "money", s("TUR"), json!({"holder": "households", "gdp": 0.4}));
    cast(&mut a, "currency", s("EGY"), json!({"change": -0.4}));
    cast(&mut a, "fertility", s("KEN"), json!({"factor": 2.0, "months": 60}));
    cast(&mut a, "army", s("GRC"), json!({"factor": 0.1}));
    cast(&mut a, "bank", s("CHL"), json!({"loss": 1.0}));
    cast(&mut a, "weather", s("ARG"), json!({"sky": "drought", "strength": 3.5, "months": 10}));
    let harvest = cast(&mut b, "price", json!({"world": true}), json!({"good": "crude_oil", "change": 1.0, "months": 12}));
    assert!(harvest.args["output_share"].as_f64().unwrap() > 0.99);
    cast(&mut b, "plague", s("THA"), json!({"disease": "coronavirus", "spread": 5.0, "lethality": 0.03, "cases": 20000}));
    cast(&mut b, "eruption", s("IDN"), json!({"size": 8.0}));
    cast(&mut b, "story", s("BRA"), json!({"story": "bank_panic", "belief": 0.6}));
    cast(&mut b, "supply", s("CHL"), json!({"good": "copper_ore", "change": -0.9, "months": 12}));
    assert!(b.world.info.list.iter().any(|n| n.kind == "bank_panic" && n.home == id(&b, "BRA")));
    let mut held = [f64::INFINITY; 2];
    for _ in 0..12 {
        for e in [&mut plain, &mut a, &mut b] { run(e, 1); }
        for (k, e) in [&plain, &b].into_iter().enumerate() { let x = c(e, "BRA"); held[k] = held[k].min(x.society.trust); }
    }
    let mut bad = vec![];
    let mut see = |what: &str, usual: f64, now: f64, up: bool, by: f64| {
        let k = now / usual - 1.0;
        println!("{what}: {usual:.4} -> {now:.4} ({:+.1}%)", 100.0 * k);
        if !(if up { k > by } else { k < -by }) { bad.push(format!("{what}: {usual} -> {now}")); }
    };
    see("ROU real GDP", c(&plain, "ROU").econ.m.gdp_real, c(&a, "ROU").econ.m.gdp_real, false, 0.03);
    see("ROU real wage", real_wage(&plain, "ROU"), real_wage(&a, "ROU"), true, 0.0);
    see("TUR prices", c(&plain, "TUR").econ.m.cpi, c(&a, "TUR").econ.m.cpi, true, 0.02);
    see("EGY per dollar", c(&plain, "EGY").econ.m.fx, c(&a, "EGY").econ.m.fx, true, 0.15);
    see("KEN births", births(&plain, "KEN"), births(&a, "KEN"), true, 0.5);
    see("GRC personnel", c(&plain, "GRC").military.personnel, c(&a, "GRC").military.personnel, false, 0.3);
    see("CHL credit", c(&plain, "CHL").econ.loans / c(&plain, "CHL").econ.m.gdp, c(&a, "CHL").econ.loans / c(&a, "CHL").econ.m.gdp, false, 0.0);
    let cereal = |e: &Engine| c(e, "ARG").econ.x.book.made[e.data.find_good("cereals").unwrap().i()];
    see("ARG cereals", cereal(&plain), cereal(&a), false, 0.05);
    see("oil price", price(&plain, "crude_oil"), price(&b, "crude_oil"), true, 0.25);
    see("fuel price", price(&plain, "motor_fuels"), price(&b, "motor_fuels"), true, 0.05);
    see("THA deaths", 1.0, 1.0 + b.world.plagues.list.last().unwrap().dead, true, 0.1);
    let sky = |e: &Engine| 10.0 + e.world.climate.warming;
    see("warming", sky(&plain), sky(&b), false, 0.02);
    see("BRA lowest trust in the state", held[0], held[1], false, 0.0);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_year_after_every_power_the_books_still_balance() {
    let mut e = world(11);
    run(&mut e, 1);
    let leader = |x: &str| json!({"subject": format!("leader:{x}")});
    let secret = e.world.people.iter().find(|p| p.active() && p.secrets.iter().any(|s| !s.public)).unwrap().id;
    let party = c(&e, "SWE").politics.parties.iter().rposition(Party::live).unwrap().to_string();
    let region = |e: &Engine, iso: &str, n: usize| json!({"regions": [format!("region:{}", c(e, iso).regions.iter().filter(|r| r.id != c(e, iso).capital).nth(n).unwrap().id.0)]});
    let private = c(&e, "POL").firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::Private).max_by(|a, b| a.revenue_y.total_cmp(&b.revenue_y)).unwrap().id;
    let ruler = { let me = id(&e, "HUN"); let now = c(&e, "HUN").politics.leader(); e.world.people.iter().filter(|p| p.country == me && p.active() && p.id != now).max_by(|a, b| a.influence.total_cmp(&b.influence)).unwrap().id };
    let rival = c(&e, "POL").politics.parties.iter().enumerate().find(|(i, p)| p.live() && !c(&e, "POL").politics.governing(*i as u8)).unwrap().1.short.clone();
    let list: Vec<(&str, Value, Value)> = vec![
        ("remove_people", s("ROU"), json!({"share": 0.9, "ages": "all"})), ("remove_people", s("BGR"), json!({"share": 0.5, "group": "farmers"})), ("add_people", s("ISL"), json!({"people": 3000})),
        ("move_people", s("NGA"), json!({"share": 0.3, "to": "POL"})), ("fertility", s("KEN"), json!({"factor": 0.05, "months": 6})), ("mortality", s("PRT"), json!({"factor": 15.0, "months": 5})),
        ("feeling", s("ITA"), json!({"mood": "anger", "strength": 1.0})), ("feeling", json!({"groups": ["bloc:GCC"]}), json!({"mood": "hope"})), ("beliefs", s("FRA"), json!({"axis": "auth", "shift": 1.0})),
        ("plague", s("VNM"), json!({"disease": "filovirus", "spread": 6.0, "lethality": 0.6, "incubation": 8, "cases": 5000})), ("vaccine", json!(null), json!({"maker": "CUB"})), ("plague", s("PER"), json!({"disease": "influenza", "medicine": "vaccine"})), ("cure", json!(null), json!({})), ("outbreak", s("SDN"), json!({"disease": "cholera", "share": 0.02})), ("eradicate", json!(null), json!({"disease": "malaria"})), ("health", s("HTI"), json!({"years": -8.0})),
        ("weather", json!({"groups": ["continent:Oceania"]}), json!({"sky": "rain", "strength": 4.0, "months": 3})), ("weather", s("CAN"), json!({"sky": "frost", "strength": 4.0, "months": 3})), ("strike", s("BGD"), json!({"disaster": "flood", "force": 5.0})), ("strike", s("PHL"), json!({"disaster": "hurricane", "force": 5.0})), ("strike", s("AUS"), json!({"disaster": "wildfire"})), ("strike", s("CZE"), json!({"disaster": "accident"})),
        ("quake", s("JPN"), json!({"magnitude": 9.4, "aim": 2.0})), ("eruption", s("ISL"), json!({"size": 7.0})), ("climate", json!(null), json!({"degrees": 3.0, "months": 6})), ("harvest", s("UKR"), json!({"change": -0.9, "months": 4})), ("soil", s("ETH"), json!({"change": 0.8})), ("river", s("EGY"), json!({"change": -0.9, "months": 6})),
        ("discover", s("POL"), json!({"deposit": "oil_extraction", "size": 0.1, "months": 6})), ("discover", s("LUX"), json!({"deposit": "gold_mining", "size": 0.05, "months": 0})), ("exhaust", s("KWT"), json!({"deposit": "oil_extraction", "share": 1.0})),
        ("supply", s("TWN"), json!({"good": "semiconductors", "change": -0.95, "months": 5})), ("price", json!({"world": true}), json!({"good": "coffee_cocoa", "change": 3.0})), ("price", json!({"world": true}), json!({"good": "software", "change": -0.5})), ("stock", json!({"world": true}), json!({"good": "cereals", "change": -1.0})), ("stock", s("USA"), json!({"good": "steel", "change": 5.0})),
        ("currency", s("TUR"), json!({"change": -0.9})), ("currency", s("SAU"), json!({"change": -0.5})), ("debt", s("GRC"), json!({"way": "cancel", "share": 1.0})), ("debt", s("AUT"), json!({"way": "impose", "share": 2.0})), ("money", s("VEN"), json!({"holder": "households", "gdp": 2.0})), ("money", s("NLD"), json!({"holder": "firms", "gdp": -0.4})), ("money", s("DNK"), json!({"holder": "government", "gdp": -0.5})),
        ("bank", s("ESP"), json!({"loss": 1.0})), ("crash", s("USA"), json!({"fall": 0.9})), ("mania", s("JPN"), json!({"rise": 1.0})), ("firm", json!({"subject": "largest:DEU"}), json!({"fate": "bankrupt"})), ("firm", json!({"subject": format!("firm:{}", private.0)}), json!({"fate": "nationalize"})), ("firm", json!({"subject": "largest:IND"}), json!({"fate": "windfall"})),
        ("tech_give", s("MNG"), json!({"tech": "fusion_power"})), ("tech_take", json!({"world": true}), json!({"tech": "smartphone"})), ("tech_year", s("GHA"), json!({"years": 50.0})), ("tech_year", s("CHE"), json!({"field": "computing", "years": -50.0})), ("tech_leak", s("PRK"), json!({"from": "USA", "field": "missiles"})),
        ("regime", s("NOR"), json!({"regime": "theocracy"})), ("regime", s("BLR"), json!({"regime": "parliamentary"})), ("ruler", json!({"subject": format!("person:{}", ruler.0)}), json!({})), ("party", s("SWE"), json!({"party": party, "support": 0.8})), ("election", s("SWE"), json!({})), ("coup", s("THA"), json!({"pillar": "army"})), ("revolution", s("IRN"), json!({"wins": true})), ("revolution", s("CUB"), json!({"wins": false})),
        ("scandal", leader("GBR"), json!({"secret": "bribe_taken", "weight": 1.0})), ("illness", leader("CHN"), json!({"illness": "stroke"})), ("recovery", leader("CHN"), json!({})), ("convert", leader("BRA"), json!({"axis": "econ", "shift": 2.0})), ("attitude", leader("ARG"), json!({"toward": "leader:CHL", "shift": -2.0})), ("death", leader("RUS"), json!({})), ("reveal", json!({"subject": format!("person:{}", secret.0)}), json!({})),
        ("war", s("CHL"), json!({"by": "ARG", "goal": "regions"})), ("war", s("LAO"), json!({"by": "KHM", "goal": "punish"})), ("peace", json!({"states": ["LAO", "KHM"]}), json!({"terms": "puppet", "winner": "KHM"})), ("relations", s("ISR"), json!({"with": "IRN", "score": 80.0})), ("pact", s("ISR"), json!({"with": "IRN", "treaty": "alliance"})), ("pact", s("ISR"), json!({"with": "IRN", "treaty": "alliance", "on": false})),
        ("army", s("MEX"), json!({"factor": 5.0})), ("army", s("ZAF"), json!({"factor": 0.0})), ("warheads", s("BRA"), json!({"count": 40})), ("warheads", s("GBR"), json!({"count": 0})), ("nuke", region(&e, "HRV", 1), json!({"by": "BRA", "scale": "tactical"})), ("border", s("DEU"), json!({"by": "POL", "lane": "goods", "months": 3})),
        ("story", s("DEU"), json!({"story": "cover_up", "belief": 0.7})), ("story", s("KAZ"), json!({"story": "sick_leader"})), ("silence", s("TUN"), json!({"strength": 1.0, "months": 4})),
        ("throne", s("BEL"), json!({"regime": "absolute_monarchy", "heir": "disputed", "age": 71})), ("throne", s("IRL"), json!({"regime": "constitutional_monarchy", "name": "Maeve Tarleton", "female": true, "heir": "none"})), ("throne", s("PAK"), json!({"regime": "theocracy"})), ("throne", s("ARG"), json!({"regime": "one_party", "ruler": "present"})), ("throne", s("NPL"), json!({"regime": "junta", "heir": "disputed"})),
        ("party_new", s("AUT"), json!({"name_en": "Workers' Dawn", "name_pl": "Świt Robotniczy", "kind": "left", "econ": -0.9, "auth": 0.6, "support": 0.55, "governs": true})), ("party_new", s("EGY"), json!({"name_en": "River League", "support": 0.05, "leader": "Adam Riverton"})), ("party_ban", s("POL"), json!({"party": rival})), ("party_ban", s("POL"), json!({"party": rival, "on": false})), ("ballot", s("NLD"), json!({"after": 3})), ("policy", json!({"groups": ["income:low"]}), json!({"policy": "vat", "value": 0.05})),
        ("ownership", s("CHN"), json!({"owner": "private"})), ("ownership", s("NZL"), json!({"owner": "state", "paid": 0.2})), ("control", s("KEN"), json!({"who": "model"})), ("control", s("KEN"), json!({"who": "algorithm"})),
        ("bloc_found", json!({"states": ["SWE", "NOR", "DNK"]}), json!({"name": "Northern Pact", "led_by": "DNK"})), ("bloc_join", s("ISL"), json!({"bloc": "Northern Pact"})), ("bloc_leave", s("NOR"), json!({"bloc": "Northern Pact"})), ("bloc_end", json!(null), json!({"bloc": "NATO"})), ("bloc_leave", s("ESP"), json!({"bloc": "EU"})),
        ("sanctions", s("KOR"), json!({"by": {"states": ["JPN", "USA"]}, "scope": "technology"})), ("sanctions", s("KOR"), json!({"by": "JPN", "on": false})), ("join_war", s("URY"), json!({"side": "CHL"})), ("occupy", json!({"regions": ["UKR-ODE"]}), json!({"by": "RUS"})), ("withdraw", s("RUS"), json!({"from": {"regions": ["UKR-DON"]}})), ("puppet", s("PRY"), json!({"master": "BRA"})), ("patron", leader("GEO"), json!({"by": "RUS"})),
        ("movement", s("PER"), json!({"band": "insurgency", "men": 4000, "backer": "VEN"})), ("movement", region(&e, "ESP", 0), json!({"band": "separatist", "men": 2000})), ("civil_war", s("MNG"), json!({"share": 0.4})), ("rebel_help", s("MNG"), json!({"by": "CHN", "side": "state", "men": 3000})), ("rebel_help", s("PER"), json!({"by": "VEN", "side": "nobody"})), ("rebel_end", s("PER"), json!({"outcome": "autonomy"})),
        ("sever", s("EST"), json!({"line": "power", "share": 0.9})), ("peril", s("YEM"), json!({"kind": "raid", "hits": 40.0, "loss": 0.2, "stop": 0.3, "months": 6})), ("ruin", s("ISR"), json!({"good": "semiconductors", "share": 0.8})),
        ("walls", s("AUS"), json!({"lane": "people"})), ("walls", s("CHE"), json!({"lane": "everything", "months": 6})), ("trust", s("BGR"), json!({"level": 0.05})),
        ("cede", region(&e, "FIN", 0), json!({"to": "RUS"})), ("found", region(&e, "GBR", 0), json!({"name_pl": "Nowa Kraina", "name_en": "New Land", "regime": "one_party"})), ("found", region(&e, "ESP", 0), json!({})), ("merge", s("MDA"), json!({"into": "ROU"})), ("partition", s("UGA"), json!({})),
    ];
    let used: std::collections::BTreeSet<&str> = list.iter().map(|x| x.0).collect();
    let all = e.query(Viewer { country: None, omniscient: true }, "god.powers", &json!({})).unwrap();
    for p in all["powers"].as_array().unwrap() { let p = p["id"].as_str().unwrap().trim_start_matches("god."); assert!(used.contains(p), "{p} is not tried"); }
    let n = list.len();
    let bad: Vec<String> = list.into_iter().filter_map(|(p, t, x)| try_cast(&mut e, p, t.clone(), x).err().map(|why| format!("{p} {t}: {why}"))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert_eq!(e.world.god.list.len(), n);
    assert!(!c(&e, "BLR").politics.regime.needs_majority() || c(&e, "BLR").politics.regime == Regime::Parliamentary);
    let (bel, irl) = (c(&e, "BEL").politics.ruler.clone().unwrap(), c(&e, "IRL").politics.ruler.clone().unwrap());
    let old = e.world.person(bel.person.unwrap());
    assert_eq!((c(&e, "BEL").politics.leader(), old.age(e.world.date), old.roles[0]), (old.id, 71, Role::Royal));
    let heir = bel.heir.unwrap();
    assert!(heir.person.is_some_and(|h| e.world.person(h).active() && h != old.id) && bel.clarity < 0.3);
    assert!(irl.heir.is_none() && irl.name == "Maeve Tarleton" && c(&e, "IRL").politics.regime.democratic() && c(&e, "IRL").politics.leader() != irl.person.unwrap());
    let aut = &c(&e, "AUT").politics;
    assert_eq!(aut.parties[aut.government.coalition[0] as usize].name_en, "Workers' Dawn");
    assert!(aut.parties[aut.government.coalition[0] as usize].polls > 0.45 && c(&e, "CHN").pending_ops.len() > 3);
    assert!(c(&e, "DNK").in_bloc("Northern Pact") && c(&e, "ISL").in_bloc("Northern Pact") && !c(&e, "NOR").in_bloc("Northern Pact") && !e.world.countries.iter().any(|x| x.in_bloc("NATO")));
    let armed = |k: &str| e.world.conflict.movements.iter().filter(|m| m.home == id(&e, k) && m.phase.armed()).count();
    assert!(armed("MNG") == 1 && armed("ESP") >= 1);
    let held = |k: &str| { let r = e.data.find_region(k).unwrap(); e.world.region(r).occupied_by };
    assert_eq!((held("UKR-ODE"), held("UKR-DON")), (Some(id(&e, "RUS")), None));
    run(&mut e, 1);
    assert!(!c(&e, "MDA").alive() && !c(&e, "UGA").alive());
    assert!(e.world.countries.iter().any(|x| e.data.countries[x.id.i()].name_en == "New Land" && x.alive()));
    run(&mut e, 11);
    let log = e.query(Viewer { country: None, omniscient: true }, "god.log", &json!({})).unwrap();
    assert_eq!(log["deeds"].as_array().unwrap().len(), n);
    assert!(c(&e, "KEN").society.birth_k > 0.2, "the end of a spell gives the births back: {}", c(&e, "KEN").society.birth_k);
}

#[test]
fn a_refusal_says_why_and_an_ordinary_player_has_no_powers() {
    let mut e = world(3);
    for (p, t, x, why) in [
        ("remove_people", json!(null), json!({}), "name the regions"), ("remove_people", s("ATL"), json!({}), "unknown country ATL"), ("remove_people", s("POL"), json!({"share": 3.0}), "“share” must lie between 0.001 and 0.95"),
        ("remove_people", s("POL"), json!({"colour": 1}), "this power has no parameter “colour”"), ("nuke", s("DEU"), json!({"by": "POL"}), "this country has no nuclear weapons"), ("exhaust", s("POL"), json!({"deposit": "oil_extraction", "share": 2.0}), "“share” must lie between 0.01 and 1"),
        ("peace", s("POL"), json!({}), "these states are not at war"), ("war", s("POL"), json!({"by": "POL"}), "choose another country"), ("found", s("POL"), json!({}), "the old state must keep at least one region"), ("cure", json!(null), json!({"plague": "nothing"}), "no such disease is spreading"),
    ] { assert_eq!(try_cast(&mut e, p, t, x).unwrap_err(), why, "{p}"); }
    assert!(e.world.god.is_empty() && e.log.is_empty());
    let me = id(&e, "POL");
    let c = Command::new(me, Source::Player, "god.remove_people", json!({"target": "DEU"}));
    assert_eq!(e.execute(c).unwrap_err(), "this action is available only in the editor");
    assert!(e.query(Viewer { country: Some(me), omniscient: false }, "god.log", &json!({})).is_err());
}

#[test]
fn an_experiment_compares_the_same_world_with_and_without_an_intervention() {
    use ni_server::lab;
    use std::cell::Cell;
    let e = world(5);
    let mut plan: lab::Plan = serde_json::from_value(json!({"years": 1, "countries": ["ROU"], "branches": [{"name": "plain"}, {"name": "empty"}, {"name": "fewer", "steps": [{"action": "god.remove_people", "params": {"target": "ROU", "share": 0.5}, "after": 1}]}]})).unwrap();
    lab::check(&e, &mut plan).unwrap();
    let packed = Engine::pack(&e.raw().unwrap()).unwrap();
    let steps = Cell::new(0);
    let r = lab::execute(data(), &packed, e.world.date, &plan, || true, |done, total, _| { assert!(done <= total); steps.set(done); }).unwrap();
    assert_eq!((r.runs.len(), steps.get()), (3, 36));
    let end = |b: usize, m: &str| *r.runs[b].series["ROU"][m].last().unwrap();
    assert_eq!(end(0, "gdp"), end(1, "gdp"), "the same world must run the same way twice");
    assert!(end(2, "population") < 0.55 * end(0, "population") && end(2, "gdp_real") < end(0, "gdp_real"));
    assert!(r.runs.iter().all(|x| x.refused.is_empty() && x.series["world"]["gdp"].len() == 13));
    let v = lab::summary(&r);
    assert!(v["only"].as_array().unwrap().iter().any(|x| x["key"] == "god.vanished"));
    assert!(lab::csv(&r).lines().count() > 1000);
    let half = Cell::new(0);
    let cut = lab::execute(data(), &packed, e.world.date, &plan, || { half.set(half.get() + 1); half.get() < 8 }, |_, _, _| {}).unwrap();
    assert!(cut.cancelled && cut.runs.is_empty());
    plan.branches[2].steps[0].action = "god.nothing".into();
    assert_eq!(lab::check(&e, &mut plan).unwrap_err(), "unknown action god.nothing");
}

#[test]
fn a_price_that_is_set_is_the_price_that_people_pay() {
    let list = [("crude_oil", 1.0), ("coffee_cocoa", 3.0), ("steel", -0.4)];
    let mut e = world(7);
    let first: Vec<f64> = list.iter().map(|x| price(&e, x.0)).collect();
    for (g, k) in list { cast(&mut e, "price", json!({"world": true}), json!({"good": g, "change": k, "months": 24})); }
    let mut sum = [0.0; 3];
    for m in 0..18 { run(&mut e, 1); if m >= 5 { for (i, x) in list.iter().enumerate() { sum[i] += price(&e, x.0) / first[i] / 13.0; } } }
    for (i, x) in list.iter().enumerate() {
        println!("{} asked {:.2}, mean of 13 months {:.2}", x.0, 1.0 + x.1, sum[i]);
        assert!((sum[i] / (1.0 + x.1)).ln().abs() < 0.18, "{}: {}", x.0, sum[i]);
    }
}

#[test]
fn an_observer_intervenes_goes_back_in_time_and_runs_an_experiment() {
    use ni_server::{game::Shared, views::handle};
    use std::time::{Duration, Instant};
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("god-{}", std::process::id()));
    let s = Shared::new(data(), dir.join("saves"), dir.join("config"));
    std::thread::spawn({ let s = s.clone(); move || s.clock() });
    let ask = |m: &str, p: Value| handle(&s, 0, m, &p);
    let deed = json!({"action": "god.remove_people", "params": {"target": "POL", "share": 0.5}});
    s.new_game(&json!({"mode": "play", "country": "DEU", "seed": 4, "name": "played", "turn_months": 1})).unwrap();
    assert!(ask("action.execute", deed.clone()).is_err() && ask("action.preview", deed.clone()).is_err());
    assert!(ask("lab.start", json!({"plan": {"branches": [{"name": "a"}]}})).is_err() && ask("god.log", json!({})).is_err() && ask("game.rewind", json!({"file": "auto-4-2027-01"})).is_err());
    std::thread::sleep(Duration::from_millis(1100));
    s.new_game(&json!({"mode": "observer", "country": "DEU", "seed": 4, "name": "watched", "turn_months": 1})).unwrap();
    let people = || s.with(|g| Ok(c(&g.engine, "POL").population())).unwrap();
    let before = people();
    ask("action.preview", deed.clone()).unwrap();
    assert_eq!(people(), before);
    let r = ask("action.execute", deed.clone()).unwrap();
    assert!(r["text"].as_str().unwrap().starts_with("Done: ") || r["text"].as_str().unwrap().starts_with("Stało się: "), "{r}");
    assert!(people() < 0.55 * before);
    let times = ask("game.times", json!({})).unwrap();
    assert_eq!(times.as_array().unwrap().len(), 1, "{times}");
    s.end_turn(0).unwrap();
    let t = Instant::now();
    while s.busy() { assert!(t.elapsed() < Duration::from_secs(120)); std::thread::sleep(Duration::from_millis(20)); }
    ask("game.rewind", json!({"file": times[0]["file"]})).unwrap();
    assert!((people() / before - 1.0).abs() < 1e-9 && ask("god.log", json!({})).unwrap()["deeds"].as_array().unwrap().is_empty());
    assert!(ask("game.rewind", json!({"file": "auto-9-2027-01"})).is_err());
    ask("lab.start", json!({"plan": {"name": "half of Poland", "years": 1, "countries": ["POL"], "branches": [{"name": "with", "steps": [deed]}]}})).unwrap();
    assert!(ask("lab.start", json!({"plan": {"years": 1, "branches": [{"name": "x"}]}})).is_err());
    while ask("lab.status", json!({})).unwrap()["running"] == true { assert!(t.elapsed() < Duration::from_secs(240)); std::thread::sleep(Duration::from_millis(50)); }
    let end = ask("lab.status", json!({})).unwrap();
    let name = end["result"].as_str().unwrap_or_else(|| panic!("{end}")).to_string();
    let r = ask("lab.report", json!({"name": name})).unwrap();
    assert_eq!(r["curves"]["POL"]["gdp"][0]["mean"].as_array().unwrap().len(), 13);
    assert!(Path::new(r["csv"].as_str().unwrap()).exists());
    assert!((people() / before - 1.0).abs() < 1e-9, "an experiment leaves the world itself alone");
    ask("lab.remove", json!({"name": name})).unwrap();
    assert!(ask("lab.list", json!({})).unwrap().as_array().unwrap().is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_strike_on_a_whole_state_is_one_volley_however_many_regions_it_has() {
    let mut e = world(5);
    let find = |e: &Engine, k: &str| e.data.find_country(k).unwrap();
    let (rus, usa) = (find(&e, "RUS"), find(&e, "USA"));
    let before = e.world.country(rus).military.nukes;
    assert!(e.world.country(usa).regions.len() > 10 && before > 2000);
    let any = e.world.country_ids().next().unwrap();
    e.execute(Command::new(any, Source::Editor, "god.nuke", json!({"target": {"states": ["USA"]}, "by": "RUS", "scale": "cities"}))).unwrap();
    let strikes = e.world.events.iter().filter(|x| ["nuke_strike", "nuke_failed"].contains(&x.key.as_str()) && x.countries.first() == Some(&rus)).count();
    assert_eq!(strikes, 1);
    assert_eq!(before - e.world.country(rus).military.nukes, 600);
    e.execute(Command::new(any, Source::Editor, "god.nuke", json!({"target": {"regions": ["DEU-BY", "DEU-HE"]}, "by": "RUS", "scale": "tactical"}))).unwrap();
    assert_eq!(before - e.world.country(rus).military.nukes, 602);
}

#[test]
fn a_blockade_can_be_aimed_at_the_ships_of_one_state() {
    let ask = |whose: Value| json!({"kind": "blockade", "hits": 0, "loss": 0, "stop": 0.9, "days": 10, "months": 6, "whose": whose});
    let mut e = world(3);
    assert!(try_cast(&mut e, "peril", s("TWN"), ask(json!("Atlantis"))).is_err());
    let mut wide = world(3);
    cast(&mut e, "peril", s("TWN"), ask(json!("TWN")));
    cast(&mut wide, "peril", s("TWN"), ask(Value::Null));
    let me = id(&e, "TWN");
    let near = ["JPN", "KOR", "CHN"].map(|k| id(&e, k));
    let usual = e.world.trade.routes.clone();
    run(&mut e, 2);
    run(&mut wide, 2);
    let iso = |c: CountryId| &e.data.countries[c.i()].iso3;
    let held = |e: &Engine, ends: &dyn Fn(&Route) -> bool| { let v: Vec<f64> = e.world.trade.routes.iter().filter(|r| ends(r) && r.edges.iter().any(|i| e.world.network.edges[*i as usize].mode == Mode::Sea)).map(|r| r.stop).collect(); v.iter().sum::<f64>() / v.len() as f64 };
    let island = |r: &Route| r.from == me || r.to == me;
    assert!(held(&e, &island) > 0.85, "the island's cargo passes the blockade: {}", held(&e, &island));
    let passes = |r: &Route| r.edges.iter().any(|i| wide.world.dangers(*i).any(|d| d.kind == Peril::Blockade));
    let find = |w: &World, k: &(CountryId, CountryId, Cargo)| w.trade.routes.iter().find(|r| (r.from, r.to, r.cargo) == *k).unwrap().clone();
    let (mut stopped, mut round) = (0, 0);
    for old in usual.iter().filter(|r| near.contains(&r.from) && near.contains(&r.to)) {
        let k = (old.from, old.to, old.cargo);
        let (aimed, all) = (find(&e.world, &k), find(&wide.world, &k));
        println!("{} to {} {:?}: passed the blockaded waters {}, passes now {}, stopped {:.3} by a blockade of all, {:.3} by one of the island", iso(old.from), iso(old.to), old.cargo, passes(old), passes(&all), all.stop, aimed.stop);
        assert!(aimed.stop < 0.1, "a blockade of one state stops its neighbours: {}", aimed.stop);
        if passes(&all) { stopped += 1; assert!(all.stop > 0.9 - 1e-9, "a danger with no state named falls on everyone: {}", all.stop); }
        else { assert!(all.stop < 0.1, "stopped far from the blockade: {}", all.stop); round += u32::from(passes(old)); }
    }
    println!("{stopped} routes between the neighbours are stopped, {round} sail round");
    assert!(stopped + round > 0, "no route between the neighbours passed the waters of the island");
}

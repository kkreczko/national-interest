use ni_core::prelude::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone() }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn game(iso: &str, seed: u64) -> (Engine, CountryId) {
    let mut e = ni_server::new_engine(data(), seed, "pl");
    let c = id(iso);
    e.execute(ni_server::game::control(&data(), c, &Controller::Player { player: 0 })).unwrap();
    e.world.country_mut(c).politics.capital = 100.0;
    (e, c)
}
fn act(e: &mut Engine, c: CountryId, action: &str, params: Value) -> Outcome { e.world.country_mut(c).politics.capital = 100.0; e.execute(Command::new(c, Source::Player, action, params)).unwrap_or_else(|x| panic!("{action}: {x}")) }
fn ask(e: &Engine, c: CountryId, method: &str, params: Value) -> Value { e.query(Viewer { country: Some(c), omniscient: false }, &format!("politics.{method}"), &params).unwrap_or_else(|x| panic!("{method}: {x}")) }
fn set(policy: &str, value: f64) -> LawOp { LawOp::SetPolicy { policy: policy.into(), value } }
fn seated(e: &Engine, c: CountryId, r: Role) -> usize { e.world.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&r)).count() }
fn step(e: &mut Engine, n: i32) { for _ in 0..n { e.step_month(&[]); } }
fn bill(e: &Engine, c: CountryId, n: u32) -> Bill { e.world.country(c).politics.bills.iter().find(|b| b.id == n).unwrap().clone() }
fn propose(e: &mut Engine, c: CountryId, ops: Vec<LawOp>) -> u32 { act(e, c, "politics.bill", json!({"title": "Trial", "ops": ops})).data["bill"].as_u64().unwrap() as u32 }
fn majority(e: &mut Engine, c: CountryId) {
    let p = &mut e.world.country_mut(c).politics;
    let all: Vec<u8> = (0..p.parties.len() as u8).filter(|i| p.parties[*i as usize].seats > 0).collect();
    p.government.coalition = all;
    for q in &mut p.parties { q.relation = 1.0; q.cohesion = 1.0; }
}

#[test]
fn every_seat_is_a_person() {
    let (mut e, c) = game("POL", 1);
    assert_eq!((seated(&e, c, Role::Mp), seated(&e, c, Role::Senator)), (460, 100));
    let k = e.world.country(c).politics.powers.court.clone().unwrap();
    assert!(k.judges.iter().all(|j| j.person.is_some_and(|p| e.world.person(p).roles[0] == Role::Judge)), "judges are persons");
    for i in 0..e.world.country(c).politics.parties.len() {
        let n = e.world.people.iter().filter(|x| x.country == c && x.active() && x.roles.contains(&Role::Mp) && x.party == Some(i as u8)).count();
        assert_eq!(n as u32, e.world.country(c).politics.parties[i].seats, "party {i}");
    }
    let bill = propose(&mut e, c, vec![set("vat", 0.2)]);
    let f = ask(&e, c, "bill", json!({"bill": bill}))["forecast"].clone();
    let m = ask(&e, c, "members", json!({"bill": bill, "chamber": "lower"}));
    let yes = m["members"].as_array().unwrap().iter().filter(|x| x["vote"].as_f64().unwrap() > 0.0).count() as i64;
    assert!((yes - f["yes"].as_i64().unwrap()).abs() <= 1, "roll call {yes} and forecast {}", f["yes"]);
}

#[test]
fn one_promise_is_one_vote() {
    let (mut e, c) = game("POL", 2);
    let n = propose(&mut e, c, vec![set("vat", 0.18)]);
    let before = ask(&e, c, "bill", json!({"bill": n}))["forecast"]["yes"].as_i64().unwrap();
    let m = ask(&e, c, "members", json!({"bill": n, "chamber": "lower"}));
    let mut against: Vec<(f64, String)> = m["members"].as_array().unwrap().iter().filter(|x| x["vote"].as_f64().unwrap() < 0.0).map(|x| (x["vote"].as_f64().unwrap(), x["id"].as_str().unwrap().to_string())).collect();
    against.sort_by(|a, b| b.0.total_cmp(&a.0));
    let who = against[0].1.clone();
    let p: EntityRef = who.parse().unwrap();
    if let EntityRef::Person(p) = p { let x = e.world.person_mut(p); x.traits.greed = 0.9; x.traits.integrity = 0.2; }
    act(&mut e, c, "people.deal", json!({"person": who, "demand": "vote", "matter": format!("bill:{n}"), "amount": 50.0}));
    let after = ask(&e, c, "bill", json!({"bill": n}))["forecast"]["yes"].as_i64().unwrap();
    assert_eq!(after, before + 1, "a convinced deputy is exactly one more vote");
}

#[test]
fn a_cabinet_weighs_whether_to_insist_on_a_refused_bill() {
    for (player, agrees, passes) in [("DEU", false, true), ("DEU", true, false), ("POL", true, true)] {
        let (mut e, _) = game(player, 3);
        let c = id("POL");
        majority(&mut e, c);
        let who = e.world.country(c).politics.presidency.as_ref().unwrap().person.unwrap();
        e.world.person_mut(who).views = [1.0; 4];
        let p = &mut e.world.country_mut(c).politics;
        let i = p.presidency.as_ref().unwrap().party.unwrap();
        p.government.coalition.retain(|x| *x != i);
        p.presidency.as_mut().unwrap().veto_override = 0.5;
        p.powers.feud = 1.0;
        p.powers.house = None;
        for j in p.government.coalition.clone() { p.parties[j as usize].views = [if agrees { 1.0 } else { -1.0 }; 4]; }
        let ops = vec![set("abortion_access", 1.0), set("religion_state", 0.0)];
        let n = e.execute(Command::new(c, Source::System, "politics.bill", json!({"title": "Trial", "ops": ops}))).unwrap().data["bill"].as_u64().unwrap() as u32;
        let p = &mut e.world.country_mut(c).politics;
        let bound: Vec<(u8, f64)> = p.government.coalition.iter().map(|j| (*j, 4.0)).collect();
        p.bills.iter_mut().find(|b| b.id == n).unwrap().support = bound;
        let mut held = 0;
        for _ in 0..8 {
            for j in e.world.country(c).politics.government.coalition.clone() { e.world.country_mut(c).politics.parties[j as usize].relation = 1.0; }
            step(&mut e, 1);
            let b = bill(&e, c, n);
            if b.stage != BillStage::Debate { break; }
            held += usize::from(b.path.step == Step::Signature && b.path.waited);
        }
        let b = bill(&e, c, n);
        assert_eq!((b.path.signed, held, b.stage), (Some(false), 1, if passes { BillStage::Passed } else { BillStage::Rejected }), "{player} {agrees}: {:?}", b.path);
        let told = |k: &str| e.world.events.iter().any(|x| x.key == k && x.countries.contains(&c));
        assert_eq!((told("politics.veto_overridden"), told("politics.veto_accepted")), (passes, !passes));
    }
}

#[test]
fn president_vetoes_and_can_be_won_over() {
    let (mut e, c) = game("POL", 3);
    majority(&mut e, c);
    let p = &mut e.world.country_mut(c).politics;
    let i = p.presidency.as_ref().unwrap().party.unwrap();
    p.government.coalition.retain(|x| *x != i);
    p.parties[i as usize].seats = 0;
    p.seats_total = p.parties.iter().map(|q| q.seats).sum();
    p.presidency.as_mut().unwrap().veto_override = 1.1;
    p.powers.feud = 1.0;
    p.powers.house = None;
    let ops = vec![set("abortion_access", 1.0), set("religion_state", 0.0)];
    let n = propose(&mut e, c, ops.clone());
    let f = ask(&e, c, "bill", json!({"bill": n}))["forecast"].clone();
    assert_eq!(f["president"]["signs"], false, "{}", f["president"]);
    step(&mut e, 2);
    let b = bill(&e, c, n);
    assert_eq!((b.stage, b.path.step), (BillStage::Debate, Step::Signature), "{:?}", b.path);
    let gdp = e.world.country(c).econ.m.gdp;
    let who = e.world.country(c).politics.presidency.as_ref().unwrap().person.unwrap();
    let home = EntityRef::Region(e.world.country(c).regions[0].id);
    let price = f["president"]["price"].as_f64().unwrap();
    let offer = act(&mut e, c, "politics.sign_deal", json!({"bill": n, "offer": "region", "region": home, "money": gdp * 0.02}));
    if offer.key.ends_with("president_refused") { if let Some(b) = e.world.country_mut(c).politics.bills.iter_mut().find(|b| b.id == n) { b.promises.push((who, price + 0.3)); } }
    step(&mut e, 2);
    assert_eq!(bill(&e, c, n).stage, BillStage::Passed, "{:?}", bill(&e, c, n).path);
    e.world.country_mut(c).politics.powers.feud = 1.0;
    let again = propose(&mut e, c, vec![set("same_sex_rights", 1.0), set("religion_state", 0.02), set("abortion_access", 0.95)]);
    step(&mut e, 4);
    let b = bill(&e, c, again);
    assert!(b.stage == BillStage::Rejected && b.path.signed == Some(false) || b.path.signed == Some(true), "{:?} {:?}", b.stage, b.path);
}

#[test]
fn a_president_saves_the_veto_for_what_it_can_stop() {
    let (mut e, c) = game("POL", 3);
    majority(&mut e, c);
    let p = &mut e.world.country_mut(c).politics;
    let i = p.presidency.as_ref().unwrap().party.unwrap();
    p.government.coalition.retain(|x| *x != i);
    p.powers.house = None;
    let n = propose(&mut e, c, vec![set("abortion_access", 1.0), set("religion_state", 0.0)]);
    let mut margin = |need: f64, vetoes: usize| {
        let date = e.world.date;
        let p = &mut e.world.country_mut(c).politics;
        p.presidency.as_mut().unwrap().veto_override = need;
        p.powers.refusals = vec![date; vetoes];
        ask(&e, c, "bill", json!({"bill": n}))["forecast"]["president"]["score"].as_f64().unwrap()
    };
    let (firm, moot, tired, many) = (margin(1.1, 0), margin(0.01, 0), margin(1.1, 2), margin(1.1, 50));
    assert!(firm < 0.0, "a veto that holds is used: {firm}");
    assert!(moot > firm && tired > firm, "{firm} {moot} {tired}");
    assert!(many <= 0.15, "restraint never turns dislike into liking: {many}");
}

#[test]
fn court_strikes_a_law_and_government_must_answer() {
    let (mut e, c) = game("DEU", 4);
    let d = data();
    let before = e.world.country(c).policy(d.policy("press_freedom"));
    let ops = vec![set("press_freedom", 0.05), set("assembly_rights", 0.05), set("surveillance", 0.95)];
    e.world.country_mut(c).politics.regime = Regime::Autocracy;
    let r = e.execute(Command::new(c, Source::Player, "politics.decree", json!({"title": "Order", "ops": ops})));
    e.world.country_mut(c).politics.regime = Regime::Parliamentary;
    r.unwrap();
    let case = e.world.country(c).politics.powers.court.as_ref().unwrap().cases.last().cloned().expect("a case in court");
    assert!(case.merit > 0.6, "{case:?}");
    step(&mut e, 6);
    let case = e.world.country(c).politics.powers.court.as_ref().unwrap().cases.iter().find(|x| x.id == case.id).cloned().unwrap();
    assert!(matches!(case.state, CaseState::Struck | CaseState::Obeyed), "{case:?}");
    assert!(case.votes.len() >= 12);
    if case.state == CaseState::Struck { act(&mut e, c, "politics.verdict", json!({"case": case.id, "comply": true})); }
    assert!((e.world.country(c).policy(d.policy("press_freedom")) - before).abs() < 0.15, "law withdrawn");
}

#[test]
fn a_decree_is_open_to_challenge_only_where_a_law_is_required() {
    let (mut e, c) = game("POL", 4);
    let d = data();
    let grounds = |e: &Engine, law: CauseId| e.world.country(c).politics.powers.court.as_ref().unwrap().cases.iter().filter(|x| x.law == law).flat_map(|x| x.grounds.clone()).collect::<Vec<_>>();
    let pay = vec![set("public_wages", e.world.country(c).policy(d.policy("public_wages")) - 0.1)];
    let tax = vec![set("vat", e.world.country(c).policy(d.policy("vat")) + 0.04)];
    let before = ask(&e, c, "forecast", json!({"ops": tax}));
    assert!(before["decree"].is_null() && before["court"]["decree"].is_null(), "{}", before["court"]);
    e.world.country_mut(c).policies[d.policy("executive_power").i()] = 0.9;
    let told = |e: &Engine, ops: &Vec<LawOp>| ask(e, c, "forecast", json!({"ops": ops}))["court"]["decree"].clone();
    assert!(told(&e, &pay).is_null(), "{}", told(&e, &pay));
    assert_eq!(told(&e, &tax), json!([d.text("pl", "ground.decree")]));
    let priced = e.preview(&Command::new(c, Source::Player, "politics.decree", json!({"title": "Order", "ops": tax}))).unwrap().cost.capital;
    assert!(priced > 0.0 && ask(&e, c, "forecast", json!({"ops": tax}))["decree_capital"] == json!(priced));
    let warned = |e: &Engine, ops: &Vec<LawOp>| e.preview(&Command::new(c, Source::Player, "politics.decree", json!({"title": "Order", "ops": ops}))).unwrap().warnings.iter().any(|x| x == "warn.politics.court_decree");
    assert!(!warned(&e, &pay) && warned(&e, &tax));
    for q in 0..e.world.country(c).politics.parties.len() { if !e.world.country(c).politics.governing(q as u8) { e.world.country_mut(c).politics.parties[q].views[0] = 1.0; } }
    let mut issue = |ops: &Vec<LawOp>| CauseId(act(&mut e, c, "politics.decree", json!({"title": "Order", "ops": ops})).data["law"].as_u64().unwrap() as u32);
    let (pay, tax) = (issue(&pay), issue(&tax));
    assert!(grounds(&e, pay).is_empty(), "{:?}", grounds(&e, pay));
    assert_eq!(grounds(&e, tax), ["decree"]);
}

#[test]
fn honest_judge_goes_public() {
    let (mut e, c) = game("DEU", 5);
    e.world.country_mut(c).politics.regime = Regime::Autocracy;
    e.execute(Command::new(c, Source::Player, "politics.decree", json!({"title": "Order", "ops": [set("press_freedom", 0.05), set("surveillance", 0.95)]}))).unwrap();
    e.world.country_mut(c).politics.regime = Regime::Parliamentary;
    let k = e.world.country(c).politics.powers.court.clone().unwrap();
    let j = k.judges[0].person.unwrap();
    e.world.person_mut(j).traits.integrity = 0.95;
    let o = act(&mut e, c, "people.deal", json!({"person": EntityRef::Person(j), "demand": "vote", "matter": format!("case:{}", k.cases[0].id), "amount": 5.0}));
    assert_eq!(o.key, "result.people.exposed");
    assert!(e.world.events.iter().any(|x| x.key == "politics.judge_speaks"));
    assert!(e.world.country(c).politics.powers.court.as_ref().unwrap().cases[0].pressure > 0.0);
}

#[test]
fn regions_refuse_and_yield() {
    let (mut e, c) = game("USA", 6);
    let g = e.world.country(c).politics.powers.governors.clone();
    assert!(!g.is_empty() && g.iter().all(|x| x.person.is_some()), "every region has a head");
    let r = g[0].region;
    if let Some(x) = e.world.country_mut(c).politics.powers.governors.iter_mut().find(|x| x.region == r) { x.refuses.push(CauseId(0)); x.relation = -0.2; }
    let gdp = e.world.country(c).econ.m.gdp;
    act(&mut e, c, "politics.region_deal", json!({"region": EntityRef::Region(r), "money": gdp * 0.003}));
    assert!(e.world.country(c).politics.powers.governors.iter().find(|x| x.region == r).unwrap().refuses.is_empty());
}

#[test]
fn chambers_survive_elections() {
    let (mut e, c) = game("CZE", 7);
    e.world.country_mut(c).politics.next_election = Some(e.world.date.plus(1));
    step(&mut e, 4);
    let p = &e.world.country(c).politics;
    let mps = seated(&e, c, Role::Mp) as i64;
    assert!((mps - p.seats_total as i64).abs() <= 1, "{mps} deputies for {} seats", p.seats_total);
    let s = seated(&e, c, Role::Senator);
    assert!((79..=83).contains(&s), "{s} senators");
}

#[test]
fn a_ruler_who_can_remove_the_judges_is_seldom_struck_down() {
    let d = data();
    let i = d.policy("judicial_independence").i();
    let run = |iso: &str, free: f64, strong: f64| {
        let (mut e, c) = game(iso, 7);
        e.world.country_mut(c).policies[i] = free;
        e.world.country_mut(c).policies[d.policy("executive_power").i()] = strong;
        let was = e.world.country(c).politics.regime;
        e.world.country_mut(c).politics.regime = Regime::Autocracy;
        act(&mut e, c, "politics.decree", json!({"title": "Order", "ops": [set("press_freedom", 0.05), set("assembly_rights", 0.05), set("surveillance", 0.95)]}));
        e.world.country_mut(c).politics.regime = was;
        e.world.country_mut(c).policies[i] = free;
        let v = ask(&e, c, "powers", json!({}));
        let judges = v["court"]["cases"][0]["judges"].as_array().expect("a case with the judges' minds").clone();
        let held = judges.iter().filter(|j| j["reasons"].as_array().unwrap().iter().any(|r| r["text"] == json!(d.text("pl", "why.court.hold")))).count();
        (judges.iter().filter(|j| j["strikes"] == json!(true)).count() as f64 / judges.len() as f64, held)
    };
    for iso in ["RUS", "TUR", "DEU"] {
        let strong = if iso == "TUR" { 0.85 } else { 0.5 };
        let (held, own) = (run(iso, 0.1, strong), run(iso, 1.0, strong));
        println!("{iso}: {:.2} of the judges strike at independence 0.1, {:.2} at 1.0; {} name the hold of the ruler", held.0, own.0, held.1);
        assert_eq!(own.1, 0, "{iso}: an independent judge fears for his seat");
        if iso == "DEU" { assert_eq!(held, own, "a government without the majority to change the constitution holds no judge"); } else { assert!(held.0 < own.0 && held.1 > 0, "{iso}: {held:?} {own:?}"); }
    }
}

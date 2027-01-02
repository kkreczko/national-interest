use EntityRef as E;
use ni_core::prelude::*;
use ni_nations::{diplomacy::*, *};
use ni_people::files::{choose, proof, share};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn engine() -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(ni_people::PeopleSystem), Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 11, "en");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.services.points = 1e3; }
    e.world.country_mut(id("POL")).controller = Controller::Player { player: 0 };
    e
}
fn plot(e: &mut Engine, by: &str, against: &str, kind: &str) -> usize {
    let (by, against) = (id(by), id(against));
    let date = e.world.date;
    let cause = e.world.cause(Some(by), "cause.people.info_exposed", args! {}, false);
    let op = OpId(e.world.ops.len() as u32);
    e.world.ops.push(Operation { id: op, kind: kind.into(), actor: by, target: E::Country(against), params: json!({}), insiders: vec![], status: OpStatus::Succeeded, started: date, progress: 1.0, budget: 0.0, cause, detected_by: vec![], leak: None, versions: vec![], published: None, intercepted: None, case: Default::default() });
    e.world.ops.len() - 1
}
fn seen(e: &mut Engine, op: usize, by: CountryId) {
    let (a, t, kind) = (e.world.ops[op].actor, e.world.ops[op].target, format!("#op.{}", e.world.ops[op].kind));
    e.world.ops[op].detected_by.push(by);
    let d = data();
    ni_people::intel::finding(&mut e.world, by, E::Country(a), "finding.people.foreign_op", args! {"actor" => E::Country(a), "target" => t, "kind" => kind}, 0.9, true, ni_people::rules::rules(&d));
}
fn minister(e: &Engine, c: &str) -> PersonId { let l = e.world.country(id(c)).politics.leader(); choose::cabinet(&e.world, id(c)).into_iter().find(|p| *p != l).unwrap() }
fn bribed(e: &mut Engine, p: PersonId, by: &str) { e.world.person_mut(p).secrets = vec![Secret { key: "bribe_taken".into(), args: args! {"year" => 2020}, severity: 0.7, known_by: vec![E::Country(id(by))], public: false, fake: false }]; }
fn leaf(w: &World, a: CountryId, p: PersonId) -> Option<E> { w.country(a).services.files.get(&E::Person(p)).and_then(|f| f.leaves.iter().find_map(|l| l.from)) }
fn pact(e: &mut Engine, a: &str, b: &str, k: Sharing) { sign(&mut e.world, id(a), id(b), TreatyKind::IntelSharing, false, None); e.world.diplomacy.treaties.last_mut().unwrap().scope = Some(k); }
fn month(e: &mut Engine) { let mut w = e.world.clone(); share::month(&mut w, &e.ctx()); e.world = w; }
fn lay(c: &str, file: E, way: &str, more: Value) -> Command { let mut v = more; v["file"] = json!(file); v["way"] = json!(way); Command::new(id(c), Source::Player, "people.give_file", v) }

#[test]
fn evidence_moves_a_state_that_fears_it_and_offends_a_proud_one() {
    let mut e = engine();
    let (pl, hu) = (id("POL"), id("HUN"));
    let op = plot(&mut e, "HUN", "DEU", "assassinate");
    seen(&mut e, op, pl);
    let now = |e: &Engine| sum(&terms(&e.world, &data(), hu, pl, TreatyKind::NonAggression, None));
    let before = now(&e);
    let p = e.preview(&lay("POL", E::Country(hu), "table", json!({}))).unwrap();
    let net = p.effects["files_fear"] - p.effects["files_pride"];
    assert!(p.effects["files_fear"] > 0.0);
    let score = e.world.diplomacy.score(pl, hu);
    e.execute(lay("POL", E::Country(hu), "table", json!({}))).unwrap();
    let asked = e.world.diplomacy.score(pl, hu);
    assert!(asked < score, "nobody likes to be pressed");
    e.world.diplomacy.rel_mut(pl, hu).score = score;
    assert!((now(&e) - before - net).abs() < 1e-6, "{} {net}", now(&e) - before);
    assert!(e.world.diplomacy.tabled.iter().any(|x| x.own && x.to == hu));
    assert_eq!(sum(&shown(&e.world, id("FRA"), pl, true)), 0.0, "a state it does not concern is not moved");
    e.world.ops[op].published = Some(e.world.date);
    let mut w = e.world.clone();
    proof::month(&mut w, &data());
    assert!(w.diplomacy.tabled.is_empty(), "what is public presses nobody");
}

#[test]
fn a_weak_service_that_shows_what_it_knows_loses_its_source() {
    for (ours, theirs, burnt) in [(0.1, 0.9, true), (0.9, 0.3, false)] {
        let mut e = engine();
        let (pl, hu) = (id("POL"), id("HUN"));
        let p = minister(&e, "HUN");
        bribed(&mut e, p, "POL");
        e.world.country_mut(pl).services.foreign = ours;
        e.world.country_mut(hu).services.counter = theirs;
        let source = plot(&mut e, "POL", "HUN", "gather");
        e.world.ops[source].target = E::Person(p);
        e.world.country_mut(pl).services.files.clear();
        e.world.country_mut(pl).services.intel[hu.i()] = 0.5;
        let out = e.execute(lay("POL", E::Person(p), "table", json!({}))).unwrap();
        assert_eq!(out.data["burnt"], json!(burnt), "{ours} against {theirs}");
        let lost = e.world.ops[source].detected_by.contains(&hu) || e.world.country(pl).services.intel[hu.i()] < 0.5;
        assert_eq!(lost, burnt);
        assert_eq!(e.world.events.iter().any(|x| x.key == "people.source_burnt"), burnt);
    }
}

#[test]
fn partners_share_within_the_article_and_never_what_was_given_to_them() {
    for (scope, comes) in [(Sharing::Threats, false), (Sharing::Rivals, true)] {
        let mut e = engine();
        let (pl, de, fr) = (id("POL"), id("DEU"), id("FRA"));
        let p = minister(&e, "BLR");
        bribed(&mut e, p, "DEU");
        e.world.country_mut(fr).controller = Controller::Player { player: 1 };
        for (a, b) in [(pl, de), (pl, fr)] { e.world.diplomacy.rel_mut(a, b).score = 60.0; }
        pact(&mut e, "DEU", "POL", scope);
        pact(&mut e, "POL", "FRA", Sharing::All);
        for _ in 0..12 { month(&mut e); }
        assert_eq!(leaf(&e.world, pl, p), comes.then_some(E::Country(de)), "{scope:?}");
        assert_eq!(leaf(&e.world, fr, p), None, "what came from a partner goes no further");
        assert_eq!(e.world.events.iter().any(|x| x.key == "people.share_month" && x.countries.contains(&pl)), e.world.diplomacy.shared.iter().any(|s| s.to == pl));
        if comes {
            let trust = e.world.diplomacy.trust(de, pl);
            e.execute(lay("POL", E::Person(p), "press", json!({}))).unwrap();
            assert!(e.world.diplomacy.trust(de, pl) < trust, "a file used without asking costs trust");
        }
    }
}

#[test]
fn a_wider_article_is_signed_in_place_of_the_old_and_rivals_mind_it() {
    let mut e = engine();
    let (pl, cz, ru) = (id("POL"), id("CZE"), id("RUS"));
    e.world.diplomacy.rel_mut(pl, cz).score = 90.0;
    e.world.diplomacy.rel_mut(cz, ru).score = -80.0;
    pact(&mut e, "POL", "CZE", Sharing::Threats);
    let ask = |k: &str| Command::new(pl, Source::Player, "nations.treaty", json!({"country": "CZE", "kind": "intel_sharing", "scope": k}));
    assert!(e.preview(&ask("threats")).is_err());
    assert!(e.preview(&ask("all")).is_ok());
    let cold = e.world.diplomacy.score(ru, pl);
    let d = data();
    ni_nations::proof::article(&mut e.world, &d, pl, cz, Sharing::All, false);
    assert_eq!(share::scope(&e.world, pl, cz), Some(Sharing::All));
    assert!(e.world.diplomacy.score(ru, pl) < cold);
}

#[test]
fn a_threat_to_publish_is_carried_out() {
    let mut e = engine();
    let (pl, hu) = (id("POL"), id("HUN"));
    let ask = |e: &Engine| e.preview(&Command::new(pl, Source::Player, "nations.demand", json!({"country": "HUN", "demand": "open_market", "means": "evidence", "months": 1})));
    assert!(ask(&e).is_err(), "nothing is held, so there is nothing to threaten with");
    let op = plot(&mut e, "HUN", "POL", "sabotage");
    seen(&mut e, op, pl);
    if let Err(x) = ask(&e) { assert!(!x.contains("nothing this state would fear"), "{x}"); }
    let mut w = e.world.clone();
    ni_nations::proof::publish(&mut w, &e.ctx(), pl, hu).unwrap();
    assert!(w.ops[op].published.is_some());
}

#[test]
fn a_file_sold_to_a_state_is_paid_from_its_budget() {
    let mut e = engine();
    let (pl, cz) = (id("POL"), id("CZE"));
    let p = minister(&e, "BLR");
    bribed(&mut e, p, "POL");
    e.world.diplomacy.rel_mut(pl, cz).score = 50.0;
    let c = lay("POL", E::Person(p), "state", json!({"to": E::Country(cz), "ask": "money"}));
    let due = e.preview(&c).unwrap().effects["files_money"];
    let held = |e: &Engine| { let c = e.world.country(pl); c.econ.ledger.balance(c.econ.gov) };
    let before = held(&e);
    assert_eq!(e.execute(c).unwrap().key, "result.people.files_state_money");
    assert!(due > 0.0 && (held(&e) - before - due).abs() < 1e-6 * due.max(1.0), "{} {due}", held(&e) - before);
}

#[test]
fn a_rival_that_knows_a_secret_of_our_minister_uses_it_and_an_honest_free_state_less() {
    let mut e = engine();
    let (pl, ru) = (id("POL"), id("RUS"));
    let p = minister(&e, "POL");
    bribed(&mut e, p, "RUS");
    e.world.person_mut(p).influence = 0.9;
    let n = e.world.countries.len();
    if e.world.diplomacy.designs.len() < n * n { e.world.diplomacy.designs = vec![[0.0; 3]; n * n]; }
    let at = ru.i() * n + pl.i();
    e.world.diplomacy.designs[at] = [1.0, 0.0, 0.0];
    let moves = |e: &Engine, scruple: f64| choose::candidates(&e.world, &e.ctx(), ru, scruple, &[], 0.0, &[(pl, 1.0)]);
    let list = moves(&e, 0.0);
    let ways: Vec<&str> = list.iter().filter(|c| c.params["file"] == json!(E::Person(p))).filter_map(|c| c.params["way"].as_str()).collect();
    assert!(ways.contains(&"leak"), "{ways:?}");
    let sum = |v: &[Candidate]| v.iter().map(|c| c.value.values().sum::<f64>()).sum::<f64>();
    assert!(sum(&moves(&e, 1.0)) <= sum(&list), "a scruple never makes a move worth more");
    let leak = list.iter().find(|c| c.params["way"] == "leak").unwrap();
    e.execute(Command::new(ru, Source::Algorithm, "people.give_file", leak.params.clone())).unwrap();
    assert!(e.world.countries.iter().any(|c| c.media.iter().any(|m| m.inquiries.iter().any(|q| q.about == E::Person(p)))), "a newsroom now works on our minister");
}

#[test]
fn a_rival_shows_a_state_led_by_a_player_what_it_holds() {
    let mut e = engine();
    let (pl, ru) = (id("POL"), id("RUS"));
    let p = minister(&e, "POL");
    bribed(&mut e, p, "RUS");
    e.execute(Command::new(ru, Source::Algorithm, "people.give_file", json!({"file": E::Person(p), "way": "table"}))).unwrap();
    assert!(e.world.events.iter().any(|x| x.key == "people.evidence_person" && x.countries.contains(&pl)));
    let v = e.query(Viewer { country: Some(pl), omniscient: false }, "people.sharing", &json!({})).unwrap();
    assert!(v["tabled"].as_array().unwrap().iter().any(|t| t["ours"] == false && t["country"] == json!(E::Country(ru))), "{v}");
}

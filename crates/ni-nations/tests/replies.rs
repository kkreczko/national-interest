use ni_core::prelude::*;
use ni_nations::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn engine() -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(ni_people::PeopleSystem), Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Idle), 5, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; }
    e
}
fn act(e: &mut Engine, who: &str, action: &str, p: Value) -> Result<Outcome, String> { e.execute(Command::new(id(who), Source::Player, &format!("nations.{action}"), p)) }
fn officer(e: &Engine, c: &str) -> PersonId { e.world.people.iter().filter(|p| p.country == id(c) && p.active() && p.roles.contains(&Role::Spy)).max_by(|a, b| a.influence.total_cmp(&b.influence)).unwrap().id }
fn exposed(e: &mut Engine, by: &str, against: &str, who: PersonId, weight: f64) {
    let (by, against) = (id(by), id(against));
    let cause = e.world.cause(Some(by), "cause.people.info_exposed", args! {}, false);
    let date = e.world.date;
    let op = OpId(e.world.ops.len() as u32);
    e.world.ops.push(Operation { id: op, kind: "sabotage".into(), actor: by, target: EntityRef::Country(against), params: json!({}), insiders: vec![Insider { person: who, version: 0, since: date }], status: OpStatus::Succeeded, started: date, progress: 1.0, budget: 0.0, cause, detected_by: vec![against], leak: None, versions: vec![], published: Some(date), intercepted: None, case: Default::default() });
    e.world.info.unmasked.push(Unmasked { by, against, date, weight, hands: weight, story: 0, cause });
}
fn person(p: PersonId) -> String { EntityRef::Person(p).to_string() }

#[test]
fn a_listed_person_loses_what_lies_in_the_listing_state_until_the_name_is_taken_off() {
    let mut e = engine();
    let x = officer(&e, "IND");
    let cash = |place: &str, value: f64| Asset { kind: AssetKind::Property, place: id(place), value, declared: true, trace: 1.0, dirty: 0.0, frozen: None };
    e.world.person_mut(x).office = Some(Office::IntelligenceChief);
    e.world.person_mut(x).fortune.assets = vec![cash("IND", 100.0), cash("BRA", 100.0), cash("ZAF", 100.0)];
    let frozen = |e: &Engine| e.world.person(x).fortune.assets.iter().filter(|a| a.frozen.is_some()).map(|a| a.place).collect::<Vec<_>>();
    let settle = |e: &mut Engine| { let mut w = e.world.clone(); ni_people::interest::risk::freeze(&mut w, &e.ctx()); e.world = w; };
    settle(&mut e);
    assert!(frozen(&e).is_empty());
    let before = e.world.diplomacy.score(id("BRA"), id("IND"));
    act(&mut e, "BRA", "list_person", json!({"country": "IND", "who": person(x)})).unwrap();
    assert!(act(&mut e, "BRA", "list_person", json!({"country": "IND", "who": person(x)})).is_err());
    assert!(e.world.diplomacy.score(id("BRA"), id("IND")) < before && e.world.country(id("BRA")).politics.capital < 100.0);
    settle(&mut e);
    assert_eq!(frozen(&e), vec![id("BRA")]);
    act(&mut e, "BRA", "list_person", json!({"country": "IND", "who": person(x), "lift": true})).unwrap();
    settle(&mut e);
    assert!(frozen(&e).is_empty());
}

#[test]
fn a_charge_needs_an_exposed_operation_and_a_person_tied_to_it() {
    let mut e = engine();
    let x = officer(&e, "RUS");
    let civil = e.world.people.iter().find(|p| p.country == id("RUS") && p.active() && p.roles.contains(&Role::Politician)).unwrap().id;
    let charge = |e: &mut Engine, p: PersonId| act(e, "GBR", "indict", json!({"country": "RUS", "person": person(p)}));
    assert!(charge(&mut e, x).is_err());
    exposed(&mut e, "RUS", "GBR", x, 0.9);
    assert!(charge(&mut e, civil).is_err());
    charge(&mut e, x).unwrap();
    assert!(e.world.diplomacy.marked(id("GBR"), EntityRef::Person(x), NamedKind::Charged));
    assert!(charge(&mut e, x).is_err());
}

#[test]
fn broken_off_talks_close_the_table_for_both_until_they_are_resumed() {
    let mut e = engine();
    let deal = |e: &Engine, a: &str, b: &str| e.preview(&Command::new(id(a), Source::Player, "nations.treaty", json!({"country": b, "kind": "non_aggression"})));
    assert!(deal(&e, "BRA", "IND").is_ok());
    ni_nations::diplomacy::offer(&mut e.world, id("IND"), id("BRA"), OfferKind::Treaty { treaty: TreatyKind::FreeTrade, secret: false, scope: None });
    act(&mut e, "BRA", "talks", json!({"country": "IND", "step": "halt"})).unwrap();
    assert!(e.world.diplomacy.offers.is_empty());
    for (a, b) in [("BRA", "IND"), ("IND", "BRA")] { assert_eq!(deal(&e, a, b).unwrap_err(), "talks with this country are broken off"); }
    assert!(act(&mut e, "IND", "talks", json!({"country": "BRA", "step": "resume"})).is_err());
    act(&mut e, "BRA", "talks", json!({"country": "IND", "step": "resume"})).unwrap();
    assert!(deal(&e, "IND", "BRA").is_ok());
}

#[test]
fn a_struck_state_weighs_the_new_answers_and_a_blow_is_returned_once() {
    let mut e = engine();
    let x = officer(&e, "RUS");
    let keys = |e: &Engine, c: &str| e.candidates(id(c)).into_iter().filter(|k| k.args.get("country").is_some_and(|v| *v == json!(EntityRef::Country(id("RUS"))) || *v == json!(EntityRef::Country(id("GBR"))))).map(|k| k.key).collect::<Vec<_>>();
    let new = ["option.list_person", "option.indict", "option.halt_talks"];
    assert!(new.iter().all(|k| !keys(&e, "GBR").iter().any(|x| x == k)));
    exposed(&mut e, "RUS", "GBR", x, 0.9);
    let got = keys(&e, "GBR");
    assert!(new.iter().all(|k| got.iter().any(|x| x == k)), "{got:?}");
    act(&mut e, "GBR", "diplomatic_ties", json!({"country": "RUS", "step": "expel"})).unwrap();
    assert!(keys(&e, "RUS").contains(&"option.expel_back".to_string()));
    act(&mut e, "RUS", "diplomatic_ties", json!({"country": "GBR", "step": "expel"})).unwrap();
    assert!(!keys(&e, "RUS").contains(&"option.expel_back".to_string()) && !keys(&e, "GBR").contains(&"option.expel_back".to_string()));
    for k in new.iter().chain(&["option.expel_back", "option.list_back", "option.resume_talks"]) { assert!(data().has_text(k), "{k}"); }
}

#[test]
fn a_peace_closes_the_operations_of_the_war_and_not_those_begun_after_it() {
    let mut e = engine();
    let x = officer(&e, "RUS");
    let (rus, ukr) = (id("RUS"), id("UKR"));
    let halts = |e: &Engine| e.candidates(ukr).into_iter().any(|k| k.key == "option.halt_talks" && k.args["country"] == json!(EntityRef::Country(rus)));
    let anger = |e: &Engine| designs::grievance(&e.world, &e.data, ukr, rus);
    e.world.info.unmasked.clear();
    exposed(&mut e, "RUS", "UKR", x, 0.9);
    assert!(anger(&e) > 0.8 && !halts(&e), "at war there are no talks to break off");
    let date = e.world.date;
    for r in e.world.wars.iter_mut().filter(|r| r.until.is_none() && r.attackers.contains(&rus) && r.defenders.contains(&ukr)) { r.until = Some(date); }
    e.world.diplomacy.broken.retain(|x| (x.0, x.1) != (rus.min(ukr), rus.max(ukr)));
    e.world.date = date.plus(1);
    assert!(anger(&e) == 0.0 && !halts(&e));
    exposed(&mut e, "RUS", "UKR", x, 0.9);
    assert!(anger(&e) > 0.8 && halts(&e));
}

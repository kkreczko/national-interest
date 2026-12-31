use ni_core::prelude::*;
use ni_nations::{blocs, brain, power::neighbors, *};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn at(d: Arc<GameData>) -> Engine {
    let mut e = Engine::new(d, vec![Box::new(NationsSystem), Box::new(ni_military::MilitarySystem)], Box::new(Strategist), 1, "en");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.approval = 0.5; c.politics.stability = 0.6; }
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn asks(e: &Engine, k: &str, bloc: &str) -> bool { blocs::would_ask(&e.world, &e.ctx(), &neighbors(&e.world), id(k), bloc) }
fn turn(e: &mut Engine, k: &str, by: f64) { for g in e.world.country_mut(id(k)).regions.iter_mut().flat_map(|r| &mut r.groups) { g.views[3] += by; } }
fn elect(e: &mut Engine, k: &str, view: f64) {
    let now = e.world.date.plus(1);
    e.world.date = now;
    let p = &mut e.world.country_mut(id(k)).politics;
    p.elections.push(Election { date: now, kind: ElectionKind::Parliament, votes: vec![], seats: vec![], turnout: 0.6, fraud: 0.0, winner: None });
    p.government.since = now;
    if p.parties.is_empty() { p.parties.push(Party::default()); }
    p.government.coalition = vec![0];
    p.parties[0].views[3] = view;
}
fn act(e: &mut Engine, k: &str, action: &str, p: Value) -> Result<Outcome, String> { e.execute(Command::new(id(k), Source::Editor, action, p)) }
fn events(e: &Engine, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == key).count() }

#[test]
fn a_people_that_refused_a_union_is_asked_only_by_a_new_government_with_the_people_behind_it() {
    let e = at(data());
    for k in ["GBR", "NOR", "CHE", "ISL"] { assert!(blocs::refusal(&e.world, id(k), "EU").is_some() && !asks(&e, k, "EU"), "{k}"); }
    let trial = |voted: bool, view: f64, by: f64| {
        let mut e = at(data());
        if voted { elect(&mut e, "NOR", view); }
        turn(&mut e, "NOR", by);
        asks(&e, "NOR", "EU")
    };
    assert_eq!([trial(false, -0.3, -0.2), trial(true, 0.3, -0.2), trial(true, -0.3, 0.0), trial(true, -0.3, -0.2)], [false, false, false, true]);

    let mut e = at(data());
    let apply = json!({"bloc": "EU", "step": "apply"});
    let told = e.preview(&Command::new(id("NOR"), Source::Editor, "nations.bloc", apply.clone())).unwrap();
    assert!((told.effects["why.peoples_vote"] - 0.478).abs() < 1e-6 && told.warnings.iter().any(|x| x == "warn.bloc_vote"));
    assert_eq!(act(&mut e, "NOR", "nations.bloc", apply.clone()).unwrap().key, "result.bloc_vote_no");
    assert!(e.world.diplomacy.accessions.is_empty() && events(&e, "bloc_vote_no") == 1 && events(&e, "bloc_applied") == 0);
    turn(&mut e, "NOR", -0.2);
    act(&mut e, "NOR", "nations.bloc", apply).unwrap();
    assert!(events(&e, "bloc_vote_yes") == 1 && events(&e, "bloc_applied") == 1 && blocs::refusal(&e.world, id("NOR"), "EU").is_none());

    act(&mut e, "HUN", "nations.bloc", json!({"bloc": "EU", "step": "leave"})).unwrap();
    assert!(!asks(&e, "HUN", "EU"), "a state that has just left does not turn back at once");
}

#[test]
fn the_record_of_refusals_follows_the_year_of_the_start() {
    let of = |year: i32, k: &str| { let e = at(Arc::new(GameData::load_start(&GameData::locate(), year).unwrap())); blocs::refusal(&e.world, id(k), "EU").and_then(|r| r.yes) };
    assert_eq!([of(2014, "GBR"), of(2022, "GBR")], [None, Some(0.4811)]);
    assert_eq!([of(2000, "CHE"), of(2008, "CHE")], [Some(0.497), Some(0.232)]);
}

#[test]
fn neutrality_is_given_up_only_under_a_threat_next_door() {
    let mut e = at(data());
    for k in ["AUT", "CHE", "IRL", "MLT"] { assert!(!asks(&e, k, "NATO"), "{k}"); }
    let next = *neighbors(&e.world)[id("AUT").i()].iter().next().unwrap();
    *e.world.diplomacy.threat_mut(id("AUT"), next) = 0.6;
    assert!(asks(&e, "AUT", "NATO"));
}

#[test]
fn a_member_of_a_customs_union_signs_no_trade_treaty_of_its_own() {
    let mut e = at(data());
    let free = |a: &str, b: &str| blocs::trades_alone(&e.world, id(a), id(b));
    assert!(!free("ISR", "DEU") && !free("DEU", "ISR") && !free("BRA", "CHN") && !free("KAZ", "TUR") && free("ARE", "IND") && free("GBR", "NZL"));
    let treaty = |k: &str| json!({"country": k, "kind": "free_trade"});
    assert!(act(&mut e, "ISR", "nations.treaty", treaty("DEU")).unwrap_err().contains("customs union"));
    assert!(act(&mut e, "BRA", "nations.treaty", treaty("CHN")).unwrap_err().contains("customs union"));
    let r = e.world.diplomacy.rel_mut(id("ISR"), id("DEU"));
    r.score = 90.0;
    let r = e.world.diplomacy.rel_mut(id("ISR"), id("GBR"));
    r.score = 90.0;
    let offers: Vec<String> = brain::candidates(&e.world, &e.ctx(), id("ISR")).into_iter().filter(|c| c.key == "option.free_trade").map(|c| c.params["country"].as_str().unwrap().to_string()).collect();
    assert!(offers.contains(&"GBR".to_string()) && !offers.contains(&"DEU".to_string()), "{offers:?}");
}

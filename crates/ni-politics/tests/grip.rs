use ni_core::prelude::*;
use ni_people::PeopleSystem;
use ni_politics::{PoliticsSystem, grip};
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> {
    static D: OnceLock<Arc<GameData>> = OnceLock::new();
    D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).expect("game data"))).clone()
}
fn engine(seed: u64) -> Engine { let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem)], Box::new(Idle), seed, "en"); e.paranoid = true; e }
fn id(iso: &str) -> CountryId { data().find_country(iso).expect("country") }
fn events(e: &Engine, c: CountryId, key: &str) -> usize { e.world.events.iter().filter(|x| x.key == format!("politics.{key}") && x.countries.contains(&c)).count() }
fn put(e: &mut Engine, c: CountryId, policy: &str, value: f64) { let p = data().policy(policy); e.world.country_mut(c).policies[p.i()] = value; }
fn step(e: &mut Engine, c: CountryId, title: &str, policy: &str, to: f64) {
    let old = e.world.country(c).policy(data().policy(policy));
    let cause = e.world.cause(Some(c), "cause.grip", args! {}, false);
    let date = e.world.date;
    e.world.country_mut(c).politics.laws.push(Law { title: title.into(), ops: vec![LawOp::SetPolicy { policy: policy.into(), value: to }], date, cause, previous: vec![LawOp::SetPolicy { policy: policy.into(), value: old }], decree: false, repealed: false });
    put(e, c, policy, to);
}
fn behind(e: &mut Engine, c: CountryId, taint: f64) {
    let p = &mut e.world.country_mut(c).politics;
    let l = p.government.coalition[0] as usize;
    for (i, q) in p.parties.iter_mut().enumerate() { q.polls = if i == l { 0.1 } else { 0.9 / (1.0 + i as f64) }; }
    p.parties[l].taint = taint;
}

#[test]
fn a_leader_with_much_to_lose_is_drawn_to_weaken_the_checks_where_they_are_weak() {
    let c = id("GRC");
    let stake = |taint: f64, guards: f64| {
        let mut e = engine(3);
        e.step_month(&[]);
        behind(&mut e, c, taint);
        for k in ["judicial_independence", "press_freedom"] { put(&mut e, c, k, guards); }
        e.world.country_mut(c).politics.forming = None;
        grip::stake(&e.world, &data(), c).value
    };
    let (clean, dirty, watched) = (stake(0.0, 0.4), stake(0.9, 0.4), stake(0.9, 1.0));
    println!("{clean:.2} {dirty:.2} {watched:.2}");
    assert!(dirty > clean + 0.1, "a trial after the defeat is a reason");
    assert!(dirty > watched + 0.1, "strong courts and a free press hold the same leader back");
}

#[test]
fn a_democracy_ends_only_after_steps_that_can_be_named() {
    let c = id("GRC");
    let mut idle = engine(4);
    idle.step_month(&[]);
    idle.step_month(&[]);
    assert!(idle.world.country(c).politics.regime.democratic() && events(&idle, c, "democracy_ends") == 0);
    let mut e = engine(4);
    e.step_month(&[]);
    for (title, k, to) in [("Courts act", "judicial_independence", 0.05), ("Press act", "press_freedom", 0.1), ("Electoral act", "election_fairness", 0.05)] { step(&mut e, c, title, k, to); }
    e.step_month(&[]);
    assert_eq!(e.world.country(c).politics.regime, Regime::Autocracy);
    let x = e.world.events.iter().find(|x| x.key == "politics.democracy_ends").expect("the event");
    let steps = x.args["steps"].as_str().unwrap();
    assert!(steps.contains("Courts act") && steps.contains("Electoral act"), "{steps}");
    e.step_month(&[]);
    assert_eq!(events(&e, c, "democracy_ends"), 1);
}

#[test]
fn an_executive_that_wore_the_vote_down_can_still_lose_it() {
    let c = id("GRC");
    let mut e = engine(5);
    e.step_month(&[]);
    for (title, k, to) in [("Press act", "press_freedom", 0.1), ("Electoral act", "election_fairness", 0.1), ("Courts act", "judicial_independence", 0.1)] { step(&mut e, c, title, k, to); }
    e.step_month(&[]);
    assert_eq!(e.world.country(c).politics.regime, Regime::Autocracy);
    for k in ["press_freedom", "election_fairness", "judicial_independence"] { put(&mut e, c, k, 0.6); }
    let date = e.world.date;
    let p = &mut e.world.country_mut(c).politics;
    let small = (0..p.parties.len()).filter(|i| p.parties[*i].seats > 0).min_by_key(|i| p.parties[*i].seats).unwrap() as u8;
    p.government.coalition = vec![small];
    p.next_election = Some(date);
    e.step_month(&[]);
    e.step_month(&[]);
    let p = &e.world.country(c).politics;
    assert!(p.regime.democratic(), "{:?}", p.elections.last());
    assert!(!p.governing(small));
}

#[test]
fn a_failed_coup_leaves_marks_on_the_plotters_and_on_the_country() {
    let c = id("TUR");
    let mut e = Engine::new(data(), vec![Box::new(PoliticsSystem), Box::new(PeopleSystem)], Box::new(Idle), 4, "en");
    e.step_month(&[]);
    let leader = e.world.country(c).politics.leader();
    let members: Vec<PersonId> = e.world.people.iter().filter(|x| x.country == c && x.active() && x.id != leader).map(|x| x.id).take(3).collect();
    assert!(!members.is_empty(), "nobody to plot");
    let since = e.world.date;
    let co = e.world.country_mut(c);
    co.politics.pillars = [0.9; 4];
    co.politics.plot = Some(Plot { since, strength: 1.6, exposure: 0.0, pillar: 0, members: members.clone(), foreign: None });
    let before = co.politics.pillar_power[0];
    e.step_month(&[]);
    let p = &e.world.country(c).politics;
    assert_eq!((events(&e, c, "coup_failed"), events(&e, c, "coup")), (1, 0));
    assert_eq!(p.leader(), leader);
    assert!(p.plot.is_none() && p.pillar_power[0] < before);
    for m in &members { assert!(matches!(e.world.person(*m).status, LifeStatus::Arrested | LifeStatus::Exiled), "{:?}", e.world.person(*m).status); }
    assert!(p.anchors.get("grip/plot").is_some_and(|x| *x > 0.5), "the leader remembers it");
}

#[test]
fn partners_do_not_give_away_the_checks_that_protect_them() {
    let c = id("GRC");
    let mut e = engine(6);
    e.step_month(&[]);
    let p = &e.world.country(c).politics;
    let lead = p.government.coalition[0];
    let ask = |ops: Value| e.query(Viewer { country: Some(c), omniscient: false }, "politics.forecast", &json!({"ops": ops})).unwrap();
    let level = e.world.country(c).policy(data().policy("election_fairness"));
    let v = ask(json!([LawOp::SetPolicy { policy: "election_fairness".into(), value: level - 0.24 }]));
    for x in v["forecast"]["parties"].as_array().expect("parties") {
        let mine = x["party"]["id"] == lead;
        let told = x["reasons"].to_string().contains("no longer needs them");
        assert_eq!(told, !mine, "{x}");
    }
}

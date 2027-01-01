mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;

fn post(e: &mut Engine, a: CountryId, c: CountryId, place: &str, depth: f64) -> usize {
    rich(e, a);
    let i = e.execute(cmd(a, "people.source", json!({"country": E::Country(c), "place": place}))).unwrap().data["op"].as_u64().unwrap() as usize;
    hold::begin(&mut e.world, &e.data, i);
    e.world.ops[i].case.hold.as_mut().unwrap().depth = depth;
    i
}

#[test]
fn a_source_in_an_institution_needs_no_person_by_name() {
    let mut e = engine(1);
    let (a, c) = (id("POL"), id("RUS"));
    rich(&mut e, a);
    assert_eq!(e.execute(cmd(a, "people.source", json!({"country": E::Country(c), "place": "kitchen"}))).unwrap_err(), "choose an institution");
    let all = crew::free(&e.world, &e.data, a);
    let i = post(&mut e, a, c, "ministry", 0.8);
    assert_eq!(e.world.ops[i].target, E::Country(c));
    assert_eq!(crew::free(&e.world, &e.data, a), all, "a source that stands ties no team");
    assert_eq!(e.execute(cmd(a, "people.source", json!({"country": E::Country(c), "place": "ministry"}))).unwrap_err(), "our people are already at work on this");
    let before = e.world.country(a).services.intel[c.i()];
    let d = data();
    hold::month(&mut e.world, &Ctx { data: &d, seed: 3, tick: 0, systems: &[] }, i);
    assert!(e.world.country(a).services.intel[c.i()] > before);
}

#[test]
fn a_content_staff_is_harder_to_win_than_a_bitter_one() {
    let mut e = engine(1);
    let (a, c) = (id("POL"), id("RUS"));
    let at = |e: &Engine| station::willing(&e.world, &e.data, a, c, "staff", 0.0);
    e.world.country_mut(c).politics.pillars[0] = 0.95;
    let calm = at(&e);
    e.world.country_mut(c).politics.pillars[0] = 0.15;
    assert!(at(&e) > calm, "{} {calm}", at(&e));
}

#[test]
fn a_source_in_their_service_shows_us_what_they_do_to_us() {
    let mut e = engine(1);
    let (a, c) = (id("POL"), id("RUS"));
    let mole = post(&mut e, a, c, "service", 1.0);
    rich(&mut e, c);
    let n = e.execute(cmd(c, "people.implant", json!({"country": E::Country(a), "sector": "government"}))).unwrap().data["op"].as_u64().unwrap() as usize;
    hold::begin(&mut e.world, &e.data, n);
    let d = data();
    for t in 0..200 {
        e.world.ops[mole].status = OpStatus::Running;
        if e.world.ops[n].detected_by.contains(&a) { return; }
        rich(&mut e, a);
        hold::month(&mut e.world, &Ctx { data: &d, seed: 3, tick: t * 4, systems: &[] }, mole);
        if e.world.ops[mole].case.hold.as_ref().is_some_and(|h| h.turned.is_some()) { e.world.ops[mole].case.hold.as_mut().unwrap().turned = None; }
    }
    panic!("the source told us nothing");
}

#[test]
fn expelled_envoys_take_the_station_with_them_and_it_comes_back() {
    let mut e = engine(1);
    let (a, c) = (id("POL"), id("RUS"));
    let r = station::rules(&e.data);
    let d = data();
    assert_eq!(station::at(&e.world, &d, a, c), 1.0);
    hold::sent_home(&mut e.world, &d, c, a, false);
    let left = station::at(&e.world, &d, a, c);
    assert!(left < 1.0 && left > r.bare, "{left}");
    let k = ops::kind("rouse", rules::rules(&d)).unwrap();
    assert!(station::exposed(&e.world, &d, a, c, &k.id) > 0.0);
    station::month(&mut e.world, &d);
    assert!(station::at(&e.world, &d, a, c) > left);
    for _ in 0..r.rebuild as usize { station::month(&mut e.world, &d); }
    assert_eq!(station::at(&e.world, &d, a, c), 1.0);
    hold::sent_home(&mut e.world, &d, c, a, true);
    e.world.diplomacy.broken.push((a.min(c), a.max(c), e.world.date));
    assert!((station::at(&e.world, &d, a, c) - r.bare).abs() < 1e-6);
    for _ in 0..r.rebuild as usize { station::month(&mut e.world, &d); }
    assert!((station::at(&e.world, &d, a, c) - r.bare).abs() < 1e-6, "without an embassy it does not come back");
}

#[test]
fn a_court_wants_evidence_and_an_order_without_it_is_a_case_when_it_comes_out() {
    let mut e = engine(1);
    let c = id("POL");
    let d = data();
    rich(&mut e, c);
    let who = e.world.people.iter().find(|p| p.country == c && p.active() && p.party.is_some() && p.office.is_none() && oversight::grounds(&e.world, &d, c, p.id) == 0.0).unwrap().id;
    let order = json!({"person": E::Person(who)});
    assert!(oversight::asked(&e.world, &d, c) > 0.0);
    let warned = e.preview(&cmd(c, "people.surveil", order.clone())).unwrap().warnings;
    assert!(warned.iter().any(|x| x == "warn.people.outside_law"), "{warned:?}");
    let i = e.execute(cmd(c, "people.surveil", order)).unwrap().data["op"].as_u64().unwrap() as usize;
    assert!((oversight::breach(&e.world.ops[i]) - oversight::asked(&e.world, &d, c)).abs() < 1e-9);
    let chief = e.world.country(c).politics.holder(Office::IntelligenceChief).unwrap();
    let probes = e.world.interest.probes.len();
    ops::expose(&mut e.world, &Ctx { data: &d, seed: 3, tick: 0, systems: &[] }, i, "leak");
    assert!(e.world.events.iter().any(|x| x.key == "people.outside_law"));
    let blamed: Vec<PersonId> = e.world.people.iter().filter(|p| p.secrets.iter().any(|s| s.key == "unlawful_order" && s.public)).map(|p| p.id).collect();
    assert_eq!(blamed.len(), 1, "{blamed:?} {chief:?}");
    assert!(e.world.interest.probes.len() > probes);
}

#[test]
fn where_the_courts_are_the_rulers_own_nobody_asks_for_a_warrant() {
    let mut e = engine(1);
    let c = id("POL");
    let p = e.data.policy("judicial_independence").i();
    e.world.country_mut(c).policies[p] = 0.0;
    let who = e.world.people.iter().find(|p| p.country == c && p.active() && p.party.is_some()).unwrap().id;
    for k in ["surveil", "fabricate", "assassinate"] { assert_eq!(oversight::outside(&e.world, &e.data, c, k, false, E::Person(who)), 0.0); }
}

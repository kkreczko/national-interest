mod common;
use EntityRef as E;
use common::*;
use ni_core::prelude::*;
use ni_people::*;

fn attack(on: CountryId, sector: &str) -> Value { json!({"country": E::Country(on), "sector": sector}) }

#[test]
fn a_service_is_as_large_as_its_people_and_not_as_its_exchange_rate() {
    let mut e = engine(1);
    let c = id("IRN");
    let (before, near) = (crew::share(&e.world, &e.data, c), ops::means(&e.world, &e.data, c));
    e.world.country_mut(c).econ.m.fx *= 10.0;
    assert_eq!(before, crew::share(&e.world, &e.data, c));
    assert_eq!(near, ops::means(&e.world, &e.data, c));
    let k = e.data.policy("spend_intelligence");
    e.world.country_mut(c).policies[k.i()] *= 2.0;
    assert!((crew::share(&e.world, &e.data, c) / before - 2.0).abs() < 1e-9);
    assert!(ops::means(&e.world, &e.data, c) > near);
}

#[test]
fn an_operation_abroad_ties_a_team_until_it_ends() {
    let mut e = engine(1);
    let (c, x) = (id("POL"), id("RUS"));
    rich(&mut e, c);
    let all = crew::free(&e.world, &e.data, c);
    let sectors = ["power", "banks", "government", "media", "military"];
    assert!(all > 0 && all < sectors.len(), "{all}");
    let first = e.execute(cmd(c, "people.cyberattack", attack(x, sectors[0]))).unwrap().data["op"].as_u64().unwrap() as usize;
    assert_eq!(crew::free(&e.world, &e.data, c), all - 1);
    assert_eq!(e.execute(cmd(c, "people.cyberattack", attack(x, sectors[0]))).unwrap_err(), "our people are already at work on this");
    for s in &sectors[1..all] { e.execute(cmd(c, "people.cyberattack", attack(x, s))).unwrap(); }
    assert_eq!(e.execute(cmd(c, "people.cyberattack", attack(x, sectors[all]))).unwrap_err(), "all our teams abroad are busy");
    e.world.ops[first].status = OpStatus::Failed;
    e.execute(cmd(c, "people.cyberattack", attack(x, sectors[0]))).unwrap();
}

#[test]
fn work_at_home_needs_no_team_abroad() {
    let mut e = engine(1);
    let c = id("POL");
    let p = e.world.people.iter().find(|p| p.country == c && p.active() && p.office.is_none()).unwrap().id;
    let before = crew::free(&e.world, &e.data, c);
    rich(&mut e, c);
    e.execute(cmd(c, "people.surveil", json!({"person": E::Person(p)}))).unwrap();
    assert_eq!(crew::free(&e.world, &e.data, c), before);
}

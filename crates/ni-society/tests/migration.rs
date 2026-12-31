use ni_core::prelude::*;
use ni_society::*;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn engine(seed: u64) -> Engine {
    let mut e = Engine::new(data(), vec![Box::new(SocietySystem)], Box::new(Idle), seed, "pl");
    for c in &mut e.world.countries { c.politics.capital = 100.0; c.politics.stability = 0.6; for g in c.regions.iter_mut().flat_map(|r| &mut r.groups) { g.income = 1.0; } }
    e
}
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn natural(c: &Country) -> f64 { c.regions.iter().map(|r| r.pop.births_y - r.pop.deaths_y).sum() }

#[test]
fn a_microstate_is_not_flooded() {
    let mut e = engine(35);
    for k in ["VAT", "MCO", "BTN"] {
        let before = e.world.country(id(k)).population();
        let mut born = 0.0;
        for _ in 0..120 { e.step_month(&[]); born += natural(e.world.country(id(k))) / 12.0; }
        let c = e.world.country(id(k));
        let yearly = ((c.population() - born).max(1e-9) / before).powf(0.1) - 1.0;
        println!("{k}: {before:.2} to {:.2} thousand in ten years, {:.2}% a year from abroad", c.population(), yearly * 100.0);
        assert!(yearly < 0.025, "{k} {yearly}");
    }
}

#[test]
fn a_long_slump_sends_people_abroad_and_draws_nobody() {
    let mut e = engine(35);
    let me = id("MDA");
    let before = e.world.country(me).population();
    let slump = e.world.country(me).econ.m.unemployment + 0.263;
    let (mut born, mut home) = (0.0, 0.0);
    let guests = |e: &Engine| e.world.country(me).society.refuge.counted.iter().map(|x| x.1).sum::<f64>();
    let settle = data().extra("conflict/displacement.json").unwrap()["settle"].as_f64().unwrap();
    for _ in 0..120 {
        e.world.country_mut(me).econ.m.unemployment = slump;
        let there = guests(&e);
        e.step_month(&[]);
        born += natural(e.world.country(me)) / 12.0;
        home += there - guests(&e) / (1.0 - settle);
    }
    let lost = 1.0 - ((e.world.country(me).population() - born + home) / before).powf(0.1);
    println!("Moldova with unemployment 26.3 points above the start loses {:.2}% of its people a year, beside {home:.0} thousand refugees who went home", lost * 100.0);
    assert!((0.009..0.022).contains(&lost), "{lost}");
}

#[test]
fn the_world_moves_about_as_many_people_as_in_life() {
    let mut e = engine(35);
    for _ in 0..24 { e.step_month(&[]); }
    let people: f64 = e.world.countries.iter().map(|c| c.population()).sum();
    let net: f64 = e.world.countries.iter().map(|c| c.society.migration.max(0.0)).sum::<f64>() / people;
    println!("net migration {:.3}% of the world a year", net * 100.0);
    assert!((0.0003..0.0015).contains(&net), "{net}");
}

#[test]
fn a_state_that_shuts_its_borders_to_people_takes_fewer_of_them() {
    let arrivals = |shut: bool| {
        let mut e = engine(35);
        let me = id("DEU");
        if shut { for k in ["POL", "FRA", "AUT", "CZE"] { let since = e.world.date; e.world.borders.orders.push(BorderOrder::new(me, Some(id(k)), Lane::People, Bar::Closed, since, "")); } }
        for _ in 0..36 { e.step_month(&[]); }
        e.world.country(me).society.migration
    };
    let (open, shut) = (arrivals(false), arrivals(true));
    println!("Germany's net migration a year: {open:.0} thousand with open borders, {shut:.0} thousand with four of them shut to people");
    assert!(open > 0.0 && shut < 0.8 * open, "{open} {shut}");
}

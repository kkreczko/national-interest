use ni_core::prelude::*;
use ni_economy::{Economy, state};
use std::sync::Arc;

#[test]
fn lenders_abroad_ask_more_of_a_state_and_its_own_savers_do_not_unless_the_coin_is_shared() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    let r = ni_economy::stat::Stat::new(&d).yields;
    let more = |iso: &str, home: bool| {
        let c = e.world.country(d.find_country(iso).unwrap());
        let (m, mut x) = (&c.econ.m, c.econ.x.clone());
        let before: f64 = state::lent(&r, m, &x).iter().sum();
        if home { x.bonds.domestic += 0.5 * m.gdp } else { x.bonds.foreign += 0.5 * m.gdp }
        state::lent(&r, m, &x).iter().sum::<f64>() - before
    };
    assert!(more("JPN", true).abs() < 1e-9);
    assert!((more("JPN", false) - 0.5 * r.own.abroad).abs() < 1e-9 && more("JPN", false) > 0.01);
    assert!((more("ITA", true) - 0.5 * r.shared.home).abs() < 1e-9 && more("ITA", true) > 0.005);
}

#[test]
fn the_long_rate_follows_a_part_of_the_banks_rate() {
    let d = GameData::load(&GameData::locate()).unwrap();
    let r = ni_economy::stat::Stat::new(&d).yields;
    let long = |rate: f64| rate + state::term(&r, 0.03, rate);
    assert!((long(0.05) - long(0.03) - 0.02 * r.follows).abs() < 1e-9);
}

#[test]
fn a_change_of_coin_does_not_jump_the_premium() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    let id = d.find_country("ITA").unwrap();
    for _ in 0..3 { e.step_month(&[]); }
    let book = |e: &Engine| e.world.country(id).econ.x.lent.unwrap();
    let before = book(&e);
    assert!(before.shared);
    e.world.country_mut(id).econ.x.cur.regime = FxRegime::Float;
    e.step_month(&[]);
    let after = book(&e);
    let sum = |b: &Lent| b.since.iter().sum::<f64>();
    assert!(!after.shared && (sum(&after) - sum(&before)).abs() < 0.002, "{before:?} {after:?}");
}

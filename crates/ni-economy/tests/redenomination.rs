use ni_core::ledger::SCALE;
use ni_core::prelude::*;
use ni_economy::Economy;
use serde_json::json;
use std::sync::Arc;

#[test]
fn cutting_noughts_from_a_currency_changes_nothing_but_the_noughts() {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let c = d.find_country("TUR").unwrap();
    let factor = 1000.0;
    let [mut old, mut new] = [0, 1].map(|_| Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en"));
    let debt = old.world.country(c).econ.x.owing.debt;
    let rest = |e: &Engine| e.query(Viewer { country: Some(c), omniscient: false }, "economy.budget", &json!({})).unwrap()["debt_window"]["rest"].as_f64().unwrap();
    for e in [&mut old, &mut new] { e.step_month(&[]); }
    ni_economy::money::rescale(&mut new.world, c, factor);
    for month in 1..=13 {
        for e in [&mut old, &mut new] { e.step_month(&[]); }
        let (a, b) = (&old.world.country(c).econ, &new.world.country(c).econ);
        for (name, was, now, whole) in [
            ("upkeep", a.x.upkeep.money, b.x.upkeep.money, a.x.upkeep.money),
            ("fresh", a.x.upkeep.fresh, b.x.upkeep.fresh, a.x.upkeep.fresh),
            ("output", a.m.gdp, b.m.gdp * factor, a.m.gdp),
            ("prices", a.m.cpi, b.m.cpi * factor, a.m.cpi),
            ("debt", a.m.debt, b.m.debt * factor, a.m.debt),
            ("new debt", a.x.cur.debt_gain, b.x.cur.debt_gain * factor, a.m.debt),
        ] {
            let off = (now - was) / whole;
            println!("month {month} {name} {was:e} off {off:e}");
            assert!(off.abs() < 1.0 / SCALE, "month {month}: {name} {was} became {now}");
        }
        let left = rest(&new) * factor - rest(&old);
        println!("month {month} rest {left:e}");
        assert!(left.abs() < (1e-9 * debt).max(if month <= 12 { 0.5 / SCALE * factor } else { 0.0 }), "month {month}: {left}");
    }
}

use ni_core::prelude::*;
use ni_economy::{calib, Economy};
use std::sync::Arc;

fn load(year: i32) -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load_start(&GameData::locate(), year).unwrap());
    let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 7, "pl");
    (d, e)
}

#[test]
fn cheap_fuel_is_paid_for_and_dear_fuel_leaves_more_oil_to_sell() {
    let (d, mut a) = load(2014);
    let (motor, crude) = (d.good("motor_fuels").i(), d.good("crude_oil").i());
    let id = d.find_country("SAU").unwrap();
    let mut b = Engine::load(d.clone(), vec![Box::new(Economy)], Box::new(Idle), &a.save().unwrap()).unwrap();
    let asked = calib::pump(&d, &d.countries[id.i()]).unwrap();
    let first = a.world.country(id);
    println!("asked {:.3}, price at home {:.3}, abroad {:.3}", asked.home, first.econ.price[motor], first.econ.x.landed[motor]);
    assert!((first.policies[d.policy("fuel_price").i()] - asked.home).abs() < 1e-9 && first.econ.price[motor] < 1.3 * asked.home);
    let cause = b.world.cause(Some(id), "cause.law", ni_core::args! {}, false);
    ni_core::laws::enact(&mut b.world, &d, id, &[LawOp::SetPolicy { policy: "fuel_price".into(), value: 1.0 }], cause);
    let mut sold = [0.0; 2];
    for _ in 0..24 { for (e, s) in [&mut a, &mut b].into_iter().zip(&mut sold) { e.step_month(&[]); *s += e.world.country(id).econ.exports[crude]; } }
    let (x, y) = (&a.world.country(id).econ, &b.world.country(id).econ);
    let week = |e: &Econ| e.m.gdp / 52.0;
    println!("gap {:.4} of output against {:.4} on record, {:.4} after the law; use {:.1} against {:.1}; crude sold {:.0} against {:.0}", (x.x.fuel_gap[0] + x.x.fuel_gap[1]) / week(x), asked.cost, y.x.fuel_gap[0] / week(y), x.x.dem[motor], y.x.dem[motor], sold[0], sold[1]);
    assert!(x.x.fuel_gap[0] > 0.0 && y.x.fuel_gap == [0.0; 2]);
    assert!(y.x.dem[motor] < 0.9 * x.x.dem[motor]);
    assert!(sold[1] > sold[0]);
    assert!(y.price[motor] > 2.0 * x.price[motor]);
}

#[test]
fn cheap_gas_is_borne_by_the_wells_until_a_law_lets_its_price_go() {
    let (d, mut a) = load(2014);
    let gas = d.good("natural_gas").i();
    let id = d.find_country("RUS").unwrap();
    let mut b = Engine::load(d.clone(), vec![Box::new(Economy)], Box::new(Idle), &a.save().unwrap()).unwrap();
    let rule = d.policy("heat_price").i();
    let first = a.world.country(id);
    println!("rule {:.3}, price at home {:.3}", first.policies[rule], first.econ.price[gas]);
    assert!(first.policies[rule] < 1.0);
    let cause = b.world.cause(Some(id), "cause.law", ni_core::args! {}, false);
    ni_core::laws::enact(&mut b.world, &d, id, &[LawOp::SetPolicy { policy: "heat_price".into(), value: 1.0 }], cause);
    for _ in 0..12 { for e in [&mut a, &mut b] { e.step_month(&[]); } }
    let (x, y) = (&a.world.country(id).econ, &b.world.country(id).econ);
    println!("gap of wells {:.1} and budget {:.1} against {:.1} and {:.1}; price {:.3} against {:.3}; use {:.1} against {:.1}", x.x.heat_gap[0], x.x.heat_gap[1], y.x.heat_gap[0], y.x.heat_gap[1], x.price[gas], y.price[gas], x.x.dem[gas], y.x.dem[gas]);
    assert!(x.x.heat_gap[0] > 0.0 && y.x.heat_gap == [0.0; 2]);
    assert!(y.price[gas] > 1.5 * x.price[gas]);
    assert!(y.x.dem[gas] < x.x.dem[gas]);
}

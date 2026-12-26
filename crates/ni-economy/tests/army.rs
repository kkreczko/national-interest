use ni_core::prelude::*;
use ni_economy::Economy;
use std::sync::{Arc, OnceLock};

fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn started() -> Engine {
    static S: OnceLock<Vec<u8>> = OnceLock::new();
    let save = S.get_or_init(|| { let mut e = Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en"); e.step_month(&[]); e.save().unwrap() });
    let mut e = Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), save).unwrap();
    e.paranoid = true;
    e
}
fn line(c: &Country, key: &str) -> f64 { c.econ.x.budget.spending.iter().find(|i| i.key == key).map_or(0.0, |i| i.month) }
fn month(keep: &[(&str, f64)], build: &[(&str, f64)], granted: f64, unlisted: f64) -> Country {
    let d = data();
    let id = d.find_country("POL").unwrap();
    let mut e = started();
    let army = &mut e.world.country_mut(id).econ.x.army;
    for (o, goods) in [(&mut army.keep, keep), (&mut army.build, build)] {
        o.want = vec![0.0; d.goods.len()];
        for (g, units) in goods { o.want[d.good(g).i()] = *units; }
    }
    (army.granted, army.unlisted) = (granted, unlisted);
    for _ in 0..2 { e.step_month(&[]); }
    e.world.country(id).clone()
}

#[test]
fn what_the_forces_order_is_bought_and_billed_on_a_line_of_its_own() {
    let d = data();
    let (spares, gear) = ([("military_vehicles", 100.0), ("processed_food", 120.0)], [("military_vehicles", 200.0)]);
    let full = month(&spares, &gear, 1.0, 0.0);
    let army = &full.econ.x.army;
    for (o, order) in [(&army.keep, &spares[..]), (&army.build, &gear[..])] {
        for (g, units) in order {
            let got = o.got[d.good(g).i()];
            println!("{g}: ordered {units}, got {got:.1}");
            assert!(got > 0.5 * units && got <= 1.001 * units);
        }
        let worth: f64 = order.iter().map(|(g, _)| o.got[d.good(g).i()] * full.econ.price[d.good(g).i()]).sum();
        println!("paid {:.1}, worth at the prices of the month {worth:.1}", o.paid);
        assert!((o.paid / worth - 1.0).abs() < 0.1);
        assert!(o.got.iter().enumerate().all(|(g, v)| *v == 0.0 || order.iter().any(|k| d.good(k.0).i() == g)));
    }
    let bill = army.keep.paid + army.build.paid;
    assert!(army.rest.paid == 0.0 && (line(&full, "military") / bill - 1.0).abs() < 1e-6);
    let half = month(&spares, &gear, 0.5, 0.0);
    assert!((line(&half, "military") / bill - 0.5).abs() < 0.05);
    assert!((line(&half, "education") / line(&full, "education") - 1.0).abs() < 0.02);
}

#[test]
fn what_the_orders_do_not_explain_is_bought_with_the_usual_basket_and_kept_apart() {
    let c = month(&[("processed_food", 120.0)], &[], 1.0, 0.02);
    let (army, y) = (&c.econ.x.army, c.econ.m.gdp / 12.0);
    println!("listed {:.1}, the rest {:.1}, {:.2}% of output", army.keep.paid, army.rest.paid, 100.0 * army.rest.paid / y);
    assert!((army.rest.paid / y / 0.02 - 1.0).abs() < 0.15);
    assert!(army.keep.paid > 0.0 && army.build.paid == 0.0);
    assert!((line(&c, "military") / (army.keep.paid + army.rest.paid) - 1.0).abs() < 1e-6);
}

#[test]
fn without_an_order_the_policy_buys_as_before_and_the_purchase_is_recorded() {
    let id = data().find_country("POL").unwrap();
    let mut e = started();
    e.step_month(&[]);
    let c = e.world.country(id);
    let army = &c.econ.x.army;
    assert!(!army.ordered && army.keep.paid > 0.0 && army.build.paid > 0.0 && army.rest.paid == 0.0);
    assert!(((army.keep.paid + army.build.paid) / line(c, "military") - 1.0).abs() < 0.1);
}

#[test]
fn a_war_at_stake_widens_the_deficit_the_government_accepts() {
    let id = data().find_country("POL").unwrap();
    let limit = |stake: f64| { let mut e = started(); e.world.country_mut(id).econ.x.army.stake = stake; e.step_month(&[]); e.world.country(id).econ.x.fiscal.limit };
    let gap = limit(0.06) - limit(0.0);
    assert!((gap - 0.06).abs() < 0.002, "{gap}");
}

use ni_core::prelude::*;
use ni_economy::{homes, stat::Stat, Economy};
use std::sync::{Arc, OnceLock};

const WHO: [&str; 3] = ["DEU", "POL", "USA"];
fn data() -> Arc<GameData> { static D: OnceLock<Arc<GameData>> = OnceLock::new(); D.get_or_init(|| Arc::new(GameData::load(&GameData::locate()).unwrap())).clone() }
fn start() -> &'static [u8] { static S: OnceLock<Vec<u8>> = OnceLock::new(); S.get_or_init(|| Engine::new(data(), vec![Box::new(Economy)], Box::new(Idle), 7, "en").save().unwrap()) }
fn engine() -> Engine { Engine::load(data(), vec![Box::new(Economy)], Box::new(Idle), start()).unwrap() }
fn id(k: &str) -> CountryId { data().find_country(k).unwrap() }
fn months(e: &mut Engine, n: u32) { for _ in 0..n { e.step_month(&[]); } }
fn quiet() -> &'static Engine { static Q: OnceLock<Engine> = OnceLock::new(); Q.get_or_init(|| { let mut e = engine(); months(&mut e, 24); e }) }
fn mean(c: &Country, f: impl Fn(&Home) -> f64) -> f64 { let n: f64 = c.regions.iter().map(|r| r.econ.home.count).sum(); c.regions.iter().map(|r| f(&r.econ.home) * r.econ.home.count).sum::<f64>() / n }
fn cap(e: &mut Engine, who: &str) {
    let d = data();
    let op = LawOp::PriceControl { good: "housing".into(), max_price: Some(0.85) };
    let cause = e.world.cause(Some(id(who)), "cause.law", args! {}, false);
    ni_core::laws::enact(&mut e.world, &d, id(who), std::slice::from_ref(&op), cause);
}

#[test]
fn the_start_has_usual_vacancies_and_no_one_without_a_home() {
    let e = engine();
    for c in &e.world.countries {
        for r in &c.regions {
            let h = &r.econ.home;
            assert!(h.known() && h.count > h.lived && h.doubled == 0.0 && (h.vacant - h.usual).abs() < 1e-9, "{}: {h:?}", c.iso3);
            assert!((h.enough() - 1.0).abs() < 1e-9 && (r.pop.total() / h.lived - h.size0).abs() < 1e-6, "{}", c.iso3);
        }
    }
}

#[test]
fn arrivals_raise_rents_and_crowding_where_they_come_and_nowhere_else() {
    let mut e = engine();
    let at: Vec<usize> = WHO.iter().map(|k| { let c = e.world.country(id(k)); (0..c.regions.len()).max_by(|a, b| c.regions[*a].pop.total().total_cmp(&c.regions[*b].pop.total())).unwrap() }).collect();
    for (k, r) in WHO.iter().zip(&at) { for band in &mut e.world.country_mut(id(k)).regions[*r].pop.ages[4..9] { for x in band.iter_mut() { *x *= 1.12; } } }
    months(&mut e, 24);
    for (k, r) in WHO.iter().zip(&at) {
        let (a, b) = (quiet().world.country(id(k)), e.world.country(id(k)));
        let (x, y) = (&a.regions[*r].econ.home, &b.regions[*r].econ.home);
        println!("{k}: asking {:.4} -> {:.4}, vacant {:.4} -> {:.4}, crowded {:.4} -> {:.4}, building {:.3} -> {:.3}", x.ask, y.ask, x.vacant, y.vacant, x.crowded, y.crowded, x.started, y.started);
        assert!(y.ask > x.ask + 0.02 && y.vacant < x.vacant && y.crowded > x.crowded && y.rent > x.rent, "{k}");
        for n in (0..a.regions.len()).filter(|n| n != r) { assert!((a.regions[n].econ.home.ask - b.regions[n].econ.home.ask).abs() < 0.01, "{k} region {n}"); }
    }
}

#[test]
fn a_frozen_rent_makes_a_queue_and_wears_houses() {
    let mut e = engine();
    for k in WHO { cap(&mut e, k); }
    months(&mut e, 24);
    for k in WHO {
        let (a, b) = (quiet().world.country(id(k)), e.world.country(id(k)));
        let f = |c: &Country| [mean(c, |h| h.rent), mean(c, |h| h.queue), mean(c, |h| h.held), mean(c, |h| h.repair), mean(c, |h| h.locked), mean(c, |h| h.side), mean(c, |h| h.started / h.count)];
        let (x, y) = (f(a), f(b));
        println!("{k}: {x:?} -> {y:?}");
        assert!(y[0] < x[0] - 0.05 && y[1] > x[1] && y[2] > 0.0 && y[3] < 0.999 && y[4] > 0.05 && y[5] > 0.0, "{k}");
        assert!(b.econ.x.homes.tenants() < 0.2 || y[6] < 0.95 * x[6], "{k} builds on");
        assert!(x[2] == 0.0 && x[4] == 0.0 && x[5] == 0.0);
    }
}

#[test]
fn a_tax_on_empty_homes_brings_them_to_the_market() {
    let mut e = engine();
    let p = data().find_policy("vacancy_tax").unwrap();
    for k in WHO { e.world.country_mut(id(k)).policies[p.i()] = 0.02; }
    months(&mut e, 24);
    for k in WHO { let (a, b) = (quiet().world.country(id(k)), e.world.country(id(k))); assert!(mean(b, |h| h.away) < 0.9 * mean(a, |h| h.away) && mean(b, |h| h.ask) < mean(a, |h| h.ask), "{k}"); }
}

#[test]
fn public_money_buys_homes_at_the_cost_of_the_day() {
    let (d, mut e) = (data(), engine());
    let st = Stat::new(&d);
    let c = e.world.country_mut(id("POL"));
    let money = 0.001 * c.econ.m.gdp;
    let homes = homes::commission(&st, c, money, None);
    let paid: f64 = c.regions.iter().map(|r| r.econ.home.order * homes::cost(&st, c, r)).sum();
    assert!(homes > 0.0 && (paid / money - 1.0).abs() < 1e-9, "{homes} {paid} {money}");
    let one = homes::commission(&st, c, money, Some(0));
    assert!((one - money / homes::cost(&st, c, &c.regions[0])).abs() < 1e-9);
    months(&mut e, 24);
    let count = |e: &Engine| e.world.country(id("POL")).regions.iter().map(|r| r.econ.home.count).sum::<f64>();
    assert!(count(&e) > count(quiet()) + 0.5 * (homes + one));
}

#[test]
fn an_old_save_without_the_market_is_filled_in() {
    let mut e = engine();
    for c in &mut e.world.countries { for r in &mut c.regions { let h = &mut r.econ.home; let (count, base) = (h.count, h.base); *h = Home { count, base, price: 1.0, income0: h.income0, pipeline: h.pipeline.clone(), plain: h.plain, loans: h.loans, weight: h.weight, loan0: h.loan0, contract: h.contract, pull: 1.0, built: 1.0, ..Home::default() }; } }
    months(&mut e, 2);
    for c in &e.world.countries { for r in c.regions.iter().filter(|r| r.occupied_by.is_none()) { assert!(r.econ.home.known() && r.econ.home.rent > 0.3, "{}", c.iso3); } }
}

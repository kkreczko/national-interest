use ni_core::{genesis::START_YEAR, prelude::*};
use ni_military::{book, need};
use std::path::Path;

fn start(year: i32) {
    let d = std::sync::Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), year).unwrap());
    let e = ni_server::new_engine(d.clone(), 1, "en");
    let (w, b) = (&e.world, book::book(&d));
    let least = b.rates.people.norm.least;
    let (mut over, mut empty, mut beyond) = (vec![], vec![], vec![]);
    for c in w.countries.iter().filter(|c| need::ceiling(c, &d) > 0.0 && book::fights(w, c.id).next().is_none()) {
        let (f, budget) = (&c.forces, need::ceiling(c, &d));
        assert!((least..=1.0).contains(&f.salary), "{} {}: pay {}", year, c.iso3, f.salary);
        let wrong = f.salary <= least && f.asked > budget;
        if wrong { beyond.push(format!("{} {:.2}", c.iso3, f.asked / budget)); }
        if !wrong && f.asked > 1.001 * budget { over.push(format!("{} {:.3} pay {:.2}", c.iso3, f.asked / budget, f.salary)); }
        if !wrong && budget * 12.0 > 1000.0 && c.econ.x.arms.orders.iter().all(|o| o.state != OrderState::Open) { empty.push(format!("{} {:.0}", c.iso3, budget * 12.0)); }
    }
    println!("{year}: past the reach of the pay rule: {}", beyond.join(", "));
    assert!(over.is_empty(), "{year}: over their budgets: {}", over.join(", "));
    assert!(empty.is_empty(), "{year}: no order running: {}", empty.join(", "));
}

#[test]
fn forces_fit_their_budgets_in_2000() { start(2000); }
#[test]
fn forces_fit_their_budgets_in_2008() { start(2008); }
#[test]
fn forces_fit_their_budgets_in_2014() { start(2014); }
#[test]
fn forces_fit_their_budgets_in_2022() { start(2022); }
#[test]
fn forces_fit_their_budgets_today() { start(START_YEAR); }

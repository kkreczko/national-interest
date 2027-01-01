use ni_core::prelude::*;
use std::{collections::BTreeMap, path::Path, sync::Arc};

fn dollars(c: &Country) -> f64 { c.econ.m.gdp / c.econ.m.fx }

#[test]
fn the_books_of_the_world_balance_every_month() {
    let data = Arc::new(GameData::load_start(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data").as_path(), 2000).unwrap());
    let mut e = ni_server::new_engine(data.clone(), 2, "en");
    let mut faults: BTreeMap<String, Vec<String>> = BTreeMap::new();
    while e.world.date < Date::new(2014, 1) {
        e.step_month(&[]);
        let w = &e.world;
        let all: f64 = w.countries.iter().map(dollars).sum();
        for c in &w.countries { if dollars(c) > 0.5 * all { faults.entry(format!("output {}", c.iso3)).or_default().push(format!("{:?} {}: output of {:.0} is more than that of all other states, {:.0}", w.date, c.iso3, dollars(c), all - dollars(c))); } }
        for c in w.countries.iter().filter(|c| c.alive()) {
            let (b, y) = (&c.econ.x.books, c.econ.m.gdp.max(1e-9));
            if (b.rest / y).abs().max((b.balance.sum() / y).abs()) > 1e-7 { faults.entry("sectors".into()).or_default().push(format!("{:?} {}: money without an owner, {:e} of yearly output, {:?}", w.date, c.iso3, b.rest / y, b.balance)); }
            let p = b.balance;
            if ((p.homes + p.firms + p.banks - p.private) / y).abs() > 1e-7 { faults.entry("private sector".into()).or_default().push(format!("{:?} {}: the parts do not sum to the whole, {p:?}", w.date, c.iso3)); }
            let held = c.econ.x.bonds;
            let least = held.bank.min(held.central).min(held.foreign).min(held.domestic) / y;
            if least < -1e-7 { faults.entry("holders".into()).or_default().push(format!("{:?} {}: somebody holds less than no bonds, {:?}", w.date, c.iso3, c.econ.x.bonds)); }
            let paid: f64 = c.econ.x.budget.spending.iter().filter(|i| ["bond_interest", "bond_interest_home", "bond_indexation"].contains(&i.key.as_str())).map(|i| i.month).sum();
            if ((b.coupon.total() - paid) / y).abs() > 1e-7 { faults.entry("interest".into()).or_default().push(format!("{:?} {}: {paid} was paid, {:?} was received", w.date, c.iso3, b.coupon)); }
        }
        let sum = |f: &dyn Fn(&Country) -> f64| w.countries.iter().map(|c| f(c) / c.econ.m.fx).sum::<f64>();
        let (sold, bought) = (sum(&|c| c.econ.m.exports), sum(&|c| c.econ.m.imports));
        if (sold / bought - 1.0).abs() > 0.01 { faults.entry("trade".into()).or_default().push(format!("{:?}: the world sold abroad for {sold:.0} what it bought for {bought:.0}", w.date)); }
        let kept: f64 = w.countries.iter().map(|c| c.econ.x.cur.assets[4]).sum();
        let coins = w.crypto.iter().find(|c| c.code == "VRD").map_or(0.0, |c| c.price * c.supply);
        if kept > coins { faults.entry("coins".into()).or_default().push(format!("{:?}: reserves hold coins worth {kept:.0} when all coins are worth {coins:.0}", w.date)); }
    }
    for (k, v) in &faults { println!("{k}, {} months; {}; {}", v.len(), v[0], v[v.len() - 1]); }
    assert!(faults.is_empty(), "{} books do not balance: {:?}", faults.len(), faults.keys().collect::<Vec<_>>());
}

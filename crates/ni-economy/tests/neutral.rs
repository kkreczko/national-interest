use ni_core::prelude::*;
use ni_economy::{Economy, books, money};
use std::sync::Arc;

fn abroad(e: &Engine, id: CountryId) -> f64 { let m = &e.world.country(id).econ.m; m.gdp / m.fx / m.gdp_real }

fn keep_dollar_loans(c: &mut Country, owed: f64) {
    let debts = books::debts(c);
    let extra = owed.min(debts * 0.5);
    let keep = 1.0 - extra / debts.max(1e-9);
    for f in c.firms.iter_mut().filter(|f| !f.bankrupt) { f.debt *= keep; }
    for r in &mut c.regions { r.econ.small_debt *= keep; }
    c.econ.loans -= extra;
    (c.econ.x.books.owed, c.econ.x.books.seen) = (owed, debts - extra);
}

fn double(w: &mut World, id: CountryId) {
    let (fx, x) = { let e = &w.country(id).econ; (e.m.fx, e.x.clone()) };
    money::rescale(w, id, 0.5);
    keep_dollar_loans(w.country_mut(id), x.books.owed);
    let e = &mut w.country_mut(id).econ;
    e.m.fx = fx;
    (e.x.ext_value, e.x.cpi_months, e.x.core_months, e.x.price_prev) = (x.ext_value, x.cpi_months, x.core_months, x.price_prev);
}

#[test]
fn a_state_whose_money_doubles_every_month_does_not_grow_ever_richer_in_dollars() {
    let data = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let mut e = Engine::new(data.clone(), vec![Box::new(Economy)], Box::new(Idle), 7, "en");
    let ids: Vec<CountryId> = ["RWA", "ZMB"].iter().map(|i| data.find_country(i).unwrap()).collect();
    let first: Vec<f64> = ids.iter().map(|i| abroad(&e, *i)).collect();
    let mut seen: Vec<Vec<f64>> = vec![];
    for _ in 0..16 {
        for i in &ids { double(&mut e.world, *i); }
        e.step_month(&[]);
        seen.push(ids.iter().zip(&first).map(|(i, a)| abroad(&e, *i) / a).collect());
    }
    for (k, i) in ids.iter().enumerate() { println!("{}: dollars per unit of output against the start {:?}", data.countries[i.i()].iso3, seen.iter().map(|v| (v[k] * 100.0).round() / 100.0).collect::<Vec<_>>()); }
    for (k, i) in ids.iter().enumerate() {
        let iso = &data.countries[i.i()].iso3;
        assert!(seen[15][k] < 2.0 * seen[7][k], "{iso} grows dearer abroad from its own inflation: {:.3} after eight months, {:.3} after sixteen", seen[7][k], seen[15][k]);
    }
}

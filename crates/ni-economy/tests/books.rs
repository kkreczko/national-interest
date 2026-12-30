use ni_core::prelude::*;
use ni_economy::{books, stat::Stat, Economy};
use std::sync::Arc;

fn game() -> (Arc<GameData>, Engine) {
    let d = Arc::new(GameData::load(&GameData::locate()).unwrap());
    let e = Engine::new(d.clone(), vec![Box::new(Economy)], Box::new(Idle), 1, "en");
    (d, e)
}

#[test]
fn a_dearer_loan_in_foreign_currency_is_owed_abroad_by_the_bank_that_gave_it() {
    let (d, mut e) = game();
    let st = Stat::new(&d);
    let c = e.world.country_mut(d.find_country("TUR").unwrap());
    let (loans, owed, debts, y) = (c.econ.loans, c.econ.x.books.owed, books::debts(c), c.econ.m.gdp);
    assert!(owed > 0.01 * y && owed < debts);
    let more = books::dearer(c, 0.5);
    assert!((more - 0.5 * owed).abs() < 1e-9 * y);
    for (now, was) in [(c.econ.loans, loans), (c.econ.x.books.owed, owed), (books::debts(c), debts)] { assert!((now - was - more).abs() < 1e-9 * y); }
    let (dealer, owed) = (c.econ.ledger.balance(c.econ.fx_dealer), c.econ.x.books.owed);
    let back: f64 = c.firms.iter_mut().filter(|f| !f.bankrupt).map(|f| { let v = 0.1 * f.debt; f.debt -= v; v }).sum();
    books::lend(&st, c);
    let sent = c.econ.ledger.balance(c.econ.fx_dealer) - dealer;
    assert!((sent - back * owed / (debts + more)).abs() < 1e-6 * y);
    assert!((owed - c.econ.x.books.owed - sent).abs() < 1e-6 * y);
    let usa = e.world.country_mut(d.find_country("USA").unwrap());
    let loans = usa.econ.loans;
    assert_eq!((usa.econ.x.books.owed, books::dearer(usa, 0.5), usa.econ.loans), (0.0, 0.0, loans));
}

#[test]
fn reserves_shared_inside_a_union_of_currencies_leave_a_claim_behind() {
    let (d, mut e) = game();
    let ids: Vec<CountryId> = e.world.countries.iter().filter(|c| c.currency.code == "XAF").map(|c| c.id).collect();
    for _ in 0..24 { e.step_month(&[]); }
    let claims: Vec<f64> = ids.iter().map(|c| e.world.country(*c).econ.x.books.union).collect();
    let moved: f64 = claims.iter().map(|v| v.abs()).sum();
    println!("{:?}", ids.iter().zip(&claims).map(|(c, v)| format!("{} {v:.0}", d.countries[c.i()].iso3)).collect::<Vec<_>>());
    assert!(moved > 1.0);
    assert!(claims.iter().sum::<f64>().abs() < 1e-6 * moved);
}

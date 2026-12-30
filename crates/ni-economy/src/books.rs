use crate::{money::HARD, stat::Stat, state::pace};
use ni_core::prelude::*;

pub fn debts(c: &Country) -> f64 { c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.debt).sum::<f64>() + c.regions.iter().map(|r| r.econ.small_debt).sum::<f64>() }

pub fn hard(st: &Stat, phi: f64) -> f64 { if phi > HARD { phi * st.cash.lent } else { 0.0 } }

pub fn drawn(st: &Stat, c: &Country, phi: f64) -> f64 { hard(st, phi) * debts(c) * pace(&c.econ.x) }

pub fn claims(e: &Econ) -> f64 { let b = &e.x.books; e.x.foreign_assets + b.union + b.owed0 - b.owed / e.m.fx }

pub fn begin(st: &Stat, c: &mut Country) {
    let debt = debts(c);
    let more = (hard(st, c.econ.x.cur.fx_debt) * debt - c.econ.x.books.owed).max(0.0);
    let b = &mut c.econ.x.books;
    b.owed += more;
    b.owed0 += more / c.econ.m.fx.max(1e-12);
    b.seen = debt;
}

pub fn lend(st: &Stat, c: &mut Country) {
    if c.econ.x.books.seen <= 0.0 && c.econ.x.books.owed <= 0.0 { begin(st, c); return; }
    let debt = debts(c);
    let share = hard(st, c.econ.x.cur.fx_debt);
    let Econ { ledger, fx_dealer, x, .. } = &mut c.econ;
    let b = &mut x.books;
    if b.seen > 0.0 {
        let more = debt - b.seen;
        if more > 0.0 { b.owed += ledger.retire(*fx_dealer, more * share, Flow::Loan); } else { b.owed -= ledger.issue(*fx_dealer, -more * b.owed / b.seen, Flow::Repayment); }
    }
    b.seen = debt;
}

pub fn dearer(c: &mut Country, up: f64) -> f64 {
    let (owed, debt) = (c.econ.x.books.owed, debts(c));
    if c.econ.x.cur.fx_debt <= HARD || up.abs() <= 1e-6 || owed <= 0.0 || debt <= 0.0 { return 0.0; }
    let k = owed * up / debt;
    let mut more = 0.0;
    for f in c.firms.iter_mut().filter(|f| !f.bankrupt) { let v = f.debt * k; f.debt += v; more += v; }
    for r in &mut c.regions { let v = r.econ.small_debt * k; r.econ.small_debt += v; more += v; }
    c.econ.loans += more;
    c.econ.x.books.owed += more;
    c.econ.x.books.seen += more;
    more
}

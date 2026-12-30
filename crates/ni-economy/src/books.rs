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
    b.run.found -= more;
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
    c.econ.x.books.run.firms += more;
    more
}

fn outside(b: &Books) -> f64 { b.union + b.swaps }

fn held(e: &Econ) -> ([f64; 3], f64) {
    let (l, x, fx) = (&e.ledger, &e.x, e.m.fx);
    let (dealer, vault) = (l.balance(e.fx_dealer), l.balance(e.central_bank));
    let claims = x.foreign_assets * fx;
    let reserves = (e.m.reserves + outside(&x.books)) * fx;
    let private = l.issued() - l.balance(e.gov) - vault - dealer - e.loans + x.bonds.domestic + claims - x.books.shares;
    let abroad = dealer + x.bonds.foreign + x.owed_abroad() * fx + x.books.owed - reserves - claims;
    let capital = e.loans + x.bonds.bank + x.bonds.central + reserves + x.books.shares + vault - x.books.owed - l.issued();
    ([l.balance(e.gov) - x.debt(fx), private, abroad], capital)
}

pub fn turn(e: &mut Econ, old: f64) {
    let up = e.m.fx - old;
    let (reserves, claims) = (e.m.reserves + outside(&e.x.books), e.x.foreign_assets);
    let run = &mut e.x.books.run;
    run.currency += reserves * up;
    run.savings += claims * up;
}

pub fn open(e: &mut Econ) {
    let (stocks, capital) = held(e);
    let b = &mut e.x.books;
    (b.held, b.capital, b.run, b.known) = (stocks, capital, Vault::default(), true);
}

pub fn close(e: &mut Econ) {
    let ([state, private, abroad], capital) = held(e);
    let m = e.x.owing.month;
    let b = &mut e.x.books;
    if b.known {
        let r = b.run;
        b.revalued = Sides { state: -m.currency, central: r.revalued(), private: r.savings - r.firms, abroad: m.currency + r.firms - r.savings - r.revalued() };
        b.balance = Sides { state: state - b.held[0] + m.assets + m.currency, central: r.earned(), private: private - b.held[1] - b.revalued.private, abroad: abroad - b.held[2] - m.assets - b.revalued.abroad };
        b.rest = capital - b.capital - r.earned() - r.revalued();
        b.month = r;
        if b.past.len() >= 12 { b.past.remove(0); }
        b.past.push(b.balance);
    }
    open(e);
}

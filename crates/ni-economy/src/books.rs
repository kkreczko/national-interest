use crate::{money::HARD, stat::Stat, state::pace};
use ni_core::{ledger::Purse, prelude::*};
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
pub struct ForeignLoans { pub starts: BTreeMap<String, BTreeMap<String, (f64, String, i32)>>, pub unpaid: BTreeMap<String, BTreeMap<String, f64>> }
impl ForeignLoans {
    pub fn table(d: &GameData) -> &'static Self { d.table(|d| serde_json::from_value(d.extra("economy/foreign_loans.json").expect("data/economy/foreign_loans.json")).expect("data/economy/foreign_loans.json")) }
    pub fn at(&self, year: i32, iso: &str) -> (f64, f64) {
        let Some(key) = self.starts.keys().min_by_key(|y| y.parse::<i32>().map_or(i32::MAX, |y| (y - year).abs())) else { return (0.0, 0.0) };
        (self.starts[key].get(iso).map_or(0.0, |v| v.0), self.unpaid.get(key).and_then(|t| t.get(iso)).copied().unwrap_or(0.0))
    }
}

pub fn debts(c: &Country) -> f64 { c.firms.iter().filter(|f| !f.bankrupt).map(|f| f.debt).sum::<f64>() + c.regions.iter().map(|r| r.econ.small_debt).sum::<f64>() }

pub fn hard(st: &Stat, phi: f64) -> f64 { if phi > HARD { phi * st.cash.lent } else { 0.0 } }

fn stock(d: &GameData, c: &Country, year: i32) -> (f64, f64) {
    let (usd, late) = ForeignLoans::table(d).at(year, &c.iso3);
    ((usd * c.econ.m.fx).min(debts(c)), late)
}

pub fn drawn(d: &GameData, c: &Country, year: i32) -> f64 { let (owed, late) = stock(d, c, year); owed * (1.0 - late) * pace(&c.econ.x) }

pub fn claims(e: &Econ) -> f64 { let b = &e.x.books; e.x.foreign_assets + b.union + (b.owed0 - b.owed / e.m.fx) * (1.0 - b.late) }

pub fn begin(d: &GameData, c: &mut Country, year: i32) {
    let (owed, late) = stock(d, c, year);
    c.econ.x.books.late = late;
    raise(c, owed);
}

pub fn renamed(st: &Stat, c: &mut Country) { let owed = hard(st, c.econ.x.cur.fx_debt) * debts(c); raise(c, owed); }

fn raise(c: &mut Country, owed: f64) {
    let debt = debts(c);
    let more = (owed - c.econ.x.books.owed).max(0.0);
    let b = &mut c.econ.x.books;
    b.owed += more;
    b.run.found -= more;
    b.owed0 += more / c.econ.m.fx.max(1e-12);
    b.seen = debt;
    b.part = (b.owed / debt.max(1e-9)).min(1.0);
}

pub fn lend(st: &Stat, c: &mut Country) {
    if c.econ.x.books.seen <= 0.0 && c.econ.x.books.owed <= 0.0 { renamed(st, c); return; }
    let debt = debts(c);
    let Econ { ledger, fx_dealer, x, .. } = &mut c.econ;
    let b = &mut x.books;
    let paid = 1.0 - b.late;
    if b.seen > 0.0 {
        let more = debt - b.seen;
        if more > 0.0 { b.owed += ledger.retire(*fx_dealer, more * b.part * paid, Flow::Loan); } else { b.owed -= ledger.issue(*fx_dealer, -more * b.owed / b.seen * paid, Flow::Repayment); }
    } else { b.part = (b.owed / debt.max(1e-9)).min(1.0); }
    b.seen = debt;
}

pub fn dearer(c: &mut Country, up: f64) -> f64 {
    let (owed, debt) = (c.econ.x.books.owed, debts(c));
    if c.econ.x.books.part <= 0.0 || up.abs() <= 1e-6 || owed <= 0.0 || debt <= 0.0 { return 0.0; }
    let k = owed.min(debt) * up / debt;
    let bank = (owed - debt).max(0.0) * up;
    let mut more = 0.0;
    for f in c.firms.iter_mut().filter(|f| !f.bankrupt) { let v = f.debt * k; f.debt += v; more += v; }
    for r in &mut c.regions { let v = r.econ.small_debt * k; r.econ.small_debt += v; more += v; }
    c.econ.loans += more;
    c.econ.x.books.owed += more + bank;
    c.econ.x.books.run.currency -= bank;
    c.econ.x.books.seen += more;
    c.econ.x.books.run.firms += more;
    more
}

fn outside(b: &Books) -> f64 { b.union + b.swaps }

fn homes_owe(c: &Country) -> f64 { c.regions.iter().map(|r| r.groups.iter().map(|g| g.debt).sum::<f64>() + r.econ.home.loans.iter().sum::<f64>()).sum() }

struct Worth { main: [f64; 3], parts: [f64; 3], capital: f64 }

fn held(c: &Country) -> Worth {
    let e = &c.econ;
    let (l, x, fx) = (&e.ledger, &e.x, e.m.fx);
    let (dealer, vault, owe) = (l.balance(e.fx_dealer), l.balance(e.central_bank), homes_owe(c));
    let claims = x.foreign_assets * fx;
    let reserves = (e.m.reserves + outside(&x.books)) * fx;
    let private = l.issued() - l.balance(e.gov) - vault - dealer - e.loans + x.bonds.domestic + claims - x.books.shares;
    let abroad = dealer + x.bonds.foreign + x.owed_abroad() * fx + x.books.owed - reserves - claims;
    let capital = e.loans + x.bonds.bank + x.bonds.central + reserves + x.books.shares + vault - x.books.owed - l.issued();
    let homes = l.held(Purse::Homes) + x.bonds.domestic + claims - x.books.abroad * fx - owe;
    let banks = l.held(Purse::Banks) + x.books.abroad * fx - x.books.shares;
    Worth { main: [l.balance(e.gov) - x.debt(fx), private, abroad], parts: [homes, l.held(Purse::Firms) - e.loans + owe, banks], capital }
}

pub fn turn(e: &mut Econ, old: f64) {
    let up = e.m.fx - old;
    let (reserves, claims) = (e.m.reserves + outside(&e.x.books), e.x.foreign_assets);
    let run = &mut e.x.books.run;
    run.currency += reserves * up;
    run.savings += claims * up;
    run.lent += e.x.books.abroad * up;
}

pub fn open(c: &mut Country) {
    let w = held(c);
    c.econ.ledger.clear_sides();
    let b = &mut c.econ.x.books;
    (b.held, b.parts, b.capital, b.run, b.known) = (w.main, w.parts, w.capital, Vault::default(), true);
}

pub fn close(c: &mut Country) {
    let Worth { main: [state, private, abroad], parts, capital } = held(c);
    let sold = |s: Purse| c.econ.ledger.side(Flow::Shares, s);
    let traded = Sides { state: sold(Purse::State), central: sold(Purse::Central), private: sold(Purse::Homes) + sold(Purse::Firms) + sold(Purse::Banks), abroad: sold(Purse::Abroad), homes: sold(Purse::Homes), firms: sold(Purse::Firms), banks: sold(Purse::Banks) };
    let m = c.econ.x.owing.month;
    let b = &mut c.econ.x.books;
    if b.known {
        let r = b.run;
        b.revalued = Sides { state: -m.currency, central: r.revalued(), private: r.savings - r.firms, abroad: m.currency + r.firms - r.savings - r.revalued(), homes: r.savings - r.lent, firms: -r.firms, banks: r.lent };
        b.balance = Sides { state: state - b.held[0] + m.assets + m.currency, central: r.earned(), private: private - b.held[1] - b.revalued.private, abroad: abroad - b.held[2] - m.assets - b.revalued.abroad, homes: parts[0] - b.parts[0] - b.revalued.homes, firms: parts[1] - b.parts[1] - b.revalued.firms, banks: parts[2] - b.parts[2] - b.revalued.banks };
        b.rest = capital - b.capital - r.earned() - r.revalued();
        b.traded = traded;
        b.month = r;
        while b.past.len() >= 12 { b.past.remove(0); }
        while b.paid.len() >= 12 { b.paid.remove(0); }
        b.past.push(b.balance.with(&traded, -1.0));
        b.paid.push(b.coupon);
        let year = year(b);
        let k = 1.0 / c.econ.m.gdp.max(1e-9);
        if b.years.len() >= KEPT { b.years.remove(0); }
        b.years.push([year.state, year.private + year.central, year.abroad].map(|v| (v * k) as f32));
    }
    open(c);
}

const KEPT: usize = 120;

pub fn year(b: &Books) -> Sides { b.past.iter().fold(Sides::default(), |s, p| s.with(p, 12.0 / b.past.len() as f64)) }

pub fn interest(b: &Books) -> Bonds {
    let list = if b.paid.is_empty() { std::slice::from_ref(&b.coupon) } else { &b.paid[..] };
    let k = 12.0 / list.len() as f64;
    list.iter().fold(Bonds::default(), |s, p| Bonds { bank: s.bank + k * p.bank, central: s.central + k * p.central, foreign: s.foreign + k * p.foreign, domestic: s.domestic + k * p.domestic })
}

pub const HOLDERS: [&str; 5] = ["banks", "central_bank", "funds", "households", "foreign"];
pub fn by_holder(b: &Bonds, via: f64) -> [f64; 5] { [b.bank, b.central, b.domestic * via, b.domestic * (1.0 - via), b.foreign] }

pub const SIDES: [&str; 7] = ["state", "homes", "firms", "banks", "central", "abroad", "private"];
pub fn by_side(s: &Sides) -> [f64; 7] { [s.state, s.homes, s.firms, s.banks, s.central, s.abroad, s.private + s.central] }

const WEALTH: [f64; 10] = [0.4, 0.4, 0.3, 1.3, 2.0, 0.8, 3.0, 0.05, 1.4, 0.0];

pub fn settle(c: &mut Country) {
    let owed = c.econ.x.bonds.domestic.max(0.0);
    let have: f64 = c.regions.iter().flat_map(|r| r.econ.bonds).sum();
    if have > 0.0 { let k = owed / have; for r in &mut c.regions { r.econ.bonds.iter_mut().for_each(|v| *v *= k); } return; }
    let part = stakes(&c.regions);
    for (r, p) in c.regions.iter_mut().zip(part) {
        let e = &mut r.econ;
        e.bonds = p.map(|v| v * owed);
        for k in 0..10 {
            if e.steady[k] <= 1e-12 { continue; }
            let more = e.bonds[k] / e.steady[k];
            e.nest[k] += more;
            if e.nest0[k] != 0.0 { e.nest0[k] += more; }
        }
    }
}

pub fn stakes(regions: &[Region]) -> Vec<[f64; 10]> {
    let even = |of: &dyn Fn(&Region, usize) -> f64| -> Option<Vec<[f64; 10]>> {
        let v: Vec<[f64; 10]> = regions.iter().map(|r| std::array::from_fn(|k| if r.occupied_by.is_none() && k < r.groups.len() { of(r, k).max(0.0) } else { 0.0 })).collect();
        let all: f64 = v.iter().flatten().sum();
        (all > 0.0).then(|| v.into_iter().map(|r| r.map(|x| x / all)).collect())
    };
    even(&|r, k| r.econ.bonds[k]).or_else(|| even(&|r, k| r.groups[k].size * WEALTH[k])).unwrap_or_else(|| vec![[0.0; 10]; regions.len()])
}

pub fn shared_out(b: &Bonds, usual: [f64; 3]) -> [f64; 3] {
    let v = [b.bank, b.foreign, b.domestic].map(|v| v.max(0.0));
    let all: f64 = v.iter().sum();
    if all > 0.0 { v.map(|x| x / all) } else { usual }
}

pub fn bank_of_issue(st: &Stat, regions: &[Region], e: &mut Econ, frozen: bool) {
    let Econ { ledger, gov, central_bank, bank, fx_dealer, x, m, loans, .. } = e;
    let saved: f64 = regions.iter().flat_map(|r| r.groups.iter()).map(|g| ledger.balance(g.acc)).sum();
    let idle = (saved - *loans - x.bonds.bank).max(0.0);
    let made = (x.bonds.central + x.books.shares - ledger.balance(*gov).max(0.0) - ledger.balance(*fx_dealer).max(0.0) - st.cash.notes * m.gdp).max(0.0);
    let due = (idle * crate::state::saver_rate(m.policy_rate)).max(made * m.policy_rate.max(0.0)) / 12.0;
    let own = ledger.balance(*central_bank).clamp(0.0, due);
    let own = ledger.pay(*central_bank, *bank, own, Flow::Interest);
    let lost = ledger.issue(*bank, due - own, Flow::Interest);
    x.reserve_pay = own + lost;
    x.books.run.reserves -= own + lost;
    if !frozen { x.cb_loss += lost; }
    let back = ledger.balance(*central_bank).max(0.0).min(x.cb_loss);
    x.cb_loss -= ledger.retire(*central_bank, back, Flow::Repayment);
    let left = ledger.balance(*central_bank).max(0.0);
    let sent = ledger.pay(*central_bank, *gov, left, Flow::Interest);
    x.books.run.remitted -= sent;
    x.enter("central_bank_profit", sent, Flow::Interest);
}

pub type Holding = (f64, f64, f64, f64, f64, String, i32);
#[derive(serde::Deserialize)]
pub struct Holders { pub usual: BTreeMap<String, [f64; 4]>, pub starts: BTreeMap<String, BTreeMap<String, Holding>> }
impl Holders {
    pub fn table(d: &GameData) -> &'static Self { d.table(|d| serde_json::from_value(d.extra("economy/holders.json").expect("data/economy/holders.json")).expect("data/economy/holders.json")) }
    pub fn at(&self, year: i32, iso: &str, abroad: f64) -> (Bonds, f64) {
        let key = self.starts.keys().min_by_key(|y| y.parse::<i32>().map_or(i32::MAX, |y| (y - year).abs())).expect("a start in data/economy/holders.json");
        let u = self.usual[key];
        let (bank, central, funds, homes, foreign) = self.starts[key].get(iso).map_or_else(|| { let k = 1.0 - abroad; (k * u[0], k * u[1], k * u[2], k * u[3], abroad) }, |h| (h.0, h.1, h.2, h.3, h.4));
        (Bonds { bank, central, foreign, domestic: funds + homes }, funds / (funds + homes).max(1e-12))
    }
}

#[derive(serde::Deserialize)]
pub struct Abroad { pub bonds: BTreeMap<String, BTreeMap<String, (f64, i32)>>, pub remittances: BTreeMap<String, BTreeMap<String, (f64, i32)>> }
impl Abroad {
    pub fn table(d: &GameData) -> &'static Self { d.table(|d| serde_json::from_value(d.extra("economy/abroad.json").expect("data/economy/abroad.json")).expect("data/economy/abroad.json")) }
    fn parts(table: &BTreeMap<String, BTreeMap<String, (f64, i32)>>, year: i32, w: &World, usual: &dyn Fn(&Country) -> f64, moved: &dyn Fn(&Country) -> f64) -> Vec<f64> {
        let at = table.iter().min_by_key(|(y, _)| y.parse::<i32>().map_or(i32::MAX, |y| (y - year).abs())).expect("a start in data/economy/abroad.json").1;
        let v: Vec<f64> = w.countries.iter().map(|c| if c.alive() { (at.get(&c.iso3).map_or_else(|| usual(c), |v| v.0) + moved(c)).max(0.0) } else { 0.0 }).collect();
        let all: f64 = v.iter().sum();
        v.into_iter().map(|v| if all > 0.0 { v / all } else { 0.0 }).collect()
    }
}

pub fn lenders(d: &GameData, w: &World) -> Vec<f64> { Abroad::parts(&Abroad::table(d).bonds, d.start, w, &|c| c.econ.m.reserves, &|c| claims(&c.econ)) }

pub fn senders(d: &GameData, w: &World) -> Vec<f64> { Abroad::parts(&Abroad::table(d).remittances, d.start, w, &|_| 0.0, &|_| 0.0) }

pub fn returns(d: &GameData, w: &mut World) {
    let share = lenders(d, w);
    let mut all = 0.0;
    for c in &mut w.countries {
        let (i, fx) = (-claims(&c.econ) * c.econ.m.bond_yield.min(0.12) * 0.5 / 12.0, c.econ.m.fx);
        let (bank, dealer) = (c.econ.bank, c.econ.fx_dealer);
        let own = if i > 0.0 { c.econ.ledger.pay(bank, dealer, i * fx, Flow::Interest) } else { 0.0 };
        all += (own + std::mem::take(&mut c.econ.x.books.sent)) / fx;
    }
    for (c, k) in w.countries.iter_mut().zip(share) { income(c, all * k, Flow::Interest); }
}

pub fn income(c: &mut Country, usd: f64, flow: Flow) -> f64 {
    let got = crate::month::capital(c, usd * c.econ.m.fx, flow) / c.econ.m.fx;
    c.econ.x.foreign_assets += got;
    got
}

pub fn gifts(w: &World) -> f64 { w.countries.iter().filter(|c| c.alive()).map(|c| c.econ.x.cur.transfers[0] * c.econ.x.gdp0 / c.econ.m.fx).sum() }

pub fn resend(w: &mut World, before: f64) {
    if before <= 0.0 { return; }
    let k = gifts(w) / before;
    for c in &mut w.countries {
        let x = &mut c.econ.x;
        x.capital_flow += x.books.passed * (k - 1.0);
        x.books.passed *= k;
    }
}

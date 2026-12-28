use crate::{belief, funds, month::note, setup};
use ni_core::{ledger::Ledger, model::market::*, prelude::*};
use ni_economy::{firms::{Note, Out, Remit}, shares, stat::Stat};

pub const SOLD: f64 = 0.35;
const SPIN: f64 = 0.7;
pub const LEAST: f64 = 0.15;
const KEPT: i32 = 84;
const FRESH: f64 = 0.4;
const PRIVATE: f64 = 0.25;
const COST: f64 = 0.07;
const IN_SHARES: f64 = 0.5;
const ROOM: f64 = 0.015;
const BID: f64 = 0.3;
const CUT: f64 = 0.95;
const RETIRED: f64 = 0.7;
const GAIN: f64 = 0.02;

pub struct Till<'a> { pub ledger: &'a mut Ledger, pub books: &'a [Book; BOOKS], pub dealer: Acc, pub fx: f64, pub bills: Vec<(usize, f64)> }
impl Till<'_> {
    pub fn collect(&mut self, home: &[f64; BOOKS], away: &[f64], price: f64, to: Acc) -> f64 {
        let mut sum = 0.0;
        for (k, v) in home.iter().enumerate() { if let Some(a) = self.books[k].acc { sum += self.ledger.pay(a, to, v * price, Flow::AssetSale); } }
        for (n, v) in away.iter().enumerate() { if *v > 0.0 { let q = self.ledger.pay(self.dealer, to, v * price, Flow::AssetSale); self.bills.push((n, q / self.fx)); sum += q; } }
        sum
    }
    pub fn pay_out(&mut self, home: &[f64; BOOKS], away: &[f64], price: f64, from: Acc) -> f64 {
        let mut sum = 0.0;
        for (k, v) in home.iter().enumerate() { if let Some(a) = self.books[k].acc { sum += if *v >= 0.0 { self.ledger.pay(from, a, v * price, Flow::AssetSale) } else { -self.ledger.pay(a, from, -v * price, Flow::AssetSale) }; } }
        for (n, v) in away.iter().enumerate() { if *v > 0.0 { let q = self.ledger.pay(from, self.dealer, v * price, Flow::AssetSale); self.bills.push((n, -q / self.fx)); sum += q; } }
        sum
    }
}

pub fn portion(l: &Listing, q: f64) -> ([f64; BOOKS], Vec<f64>) {
    let base: f64 = l.base.iter().chain(&l.abase).map(|v| v.max(0.0)).sum::<f64>().max(1e-12);
    (l.base.map(|v| v.max(0.0) / base * q), l.abase.iter().map(|v| v.max(0.0) / base * q).collect())
}
pub fn add(l: &mut Listing, home: &[f64; BOOKS], away: &[f64]) {
    for k in 0..BOOKS { l.own[k] += home[k]; l.base[k] += home[k]; }
    for (n, v) in away.iter().enumerate() { l.abroad[n] += v; l.abase[n] += v; }
}

fn fits(c: &Country, v: f64) -> bool {
    let (now, then) = (c.market.abroad[2], c.market.abroad[2] + v);
    then.abs() <= ROOM * c.econ.m.gdp || then.abs() < now.abs()
}
fn takes(c: &Country) -> f64 { ((ROOM * c.econ.m.gdp + c.market.abroad[2]) / c.econ.m.fx.max(1e-12)).max(0.0) }
fn home(e: &EntityRef) -> Option<CountryId> { match e { EntityRef::Firm(f) => Some(f.country()), EntityRef::Country(k) => Some(*k), _ => None } }
fn returns(outs: &mut [Out], w: &mut World, from: CountryId, to: Remit, usd: f64) {
    let k = match to { Remit::Firm(f) | Remit::Sale(f) => f.country(), Remit::Country(k) | Remit::People(k) => k };
    let c = w.country_mut(k);
    c.market.abroad[2] -= usd * c.econ.m.fx;
    outs[from.i()].remit.push((to, usd));
}

pub fn bills(w: &mut World, list: Vec<(usize, f64)>) {
    let origins = w.market.origins.clone();
    let mut sum = vec![0.0; origins.len()];
    for (n, v) in list { sum[n] += v; }
    for (o, v) in origins.iter().zip(sum) {
        let c = w.country_mut(*o);
        let Some(acc) = c.market.world.acc else { continue };
        c.market.abroad[0] += v * c.econ.m.fx;
        let e = &mut c.econ;
        if v > 0.0 { e.ledger.pay(acc, e.fx_dealer, v * e.m.fx, Flow::AssetSale); } else { e.ledger.pay(e.fx_dealer, acc, -v * e.m.fx, Flow::AssetSale); }
    }
}

pub fn month(st: &Stat, w: &mut World, ctx: &Ctx, outs: &mut [Out]) {
    let origins = w.market.origins.clone();
    let pull: Vec<f64> = origins.iter().map(|o| shares::weight(st, ctx.data, w.country(*o))).collect();
    let mut due = vec![];
    let kin = std::mem::take(&mut w.market.kin);
    let mut room: Vec<f64> = w.countries.iter().map(takes).collect();
    for n in 0..w.countries.len() {
        if !w.countries[n].alive() { continue; }
        let to = w.countries[n].id;
        let away = shares::spread(&pull, to, &origins, w.countries[n].market.foreign);
        let before = w.countries[n].econ.ledger.balance(w.countries[n].econ.fx_dealer);
        due.extend(crate::act::sales(st, w, n, &away, &mut outs[n]));
        let c = &mut w.countries[n];
        if !c.alive() || c.market.city[0].is_empty() || c.market.closed > 0 { continue; }
        rate(c);
        let date = outs[n].date;
        c.market.offers.retain(|o| date.months_since(o.3) < KEPT);
        let (bills, sent) = debut(st, c, ctx.data, &w.minds, &away, &kin, &room, &mut outs[n]);
        due.extend(bills);
        due.extend(raise(c, &w.minds, &mut outs[n]));
        c.market.abroad[2] += c.econ.ledger.balance(c.econ.fx_dealer) - before;
        if let Some((f, usd)) = sent { returns(outs, w, to, Remit::Sale(f), usd); room[f.country().i()] = takes(w.country(f.country())); }
        room[n] = takes(&w.countries[n]);
    }
    w.market.kin = kin;
    due.extend(bids(st, w, outs));
    bills(w, due);
    for x in outs.iter().flat_map(|o| &o.notes).filter(|x| x.mind.is_some()) {
        let (what, who) = match x.key.as_str() { "cause.market.ipo" => (LIST, "firm"), "cause.market.takeover" => (TAKEOVER, "buyer"), _ => (ISSUE, "firm") };
        if let Some(Ok(EntityRef::Firm(f))) = x.args[who].as_str().map(str::parse) { w.minds.came(f, what); }
    }
}

fn rate(c: &mut Country) {
    let y = c.econ.m.gdp.max(1e-9);
    for l in &mut c.market.list {
        let f = &c.firms[l.firm as usize];
        let cover = (f.pnl_avg.profit() + f.pnl_avg.interest) / f.pnl_avg.interest.max(1e-9);
        let lever = f.debt / l.capital.max(1e-9);
        let size = (f.revenue_y / (0.002 * y)).max(1e-3).ln().clamp(-3.0, 3.0);
        let score = (0.6 + 0.09 * (cover.clamp(0.1, 30.0) / 4.0).ln() - 0.5 * (lever - 0.2).max(-0.2) + 0.04 * size - 0.5 * ((l.var * WEEKS_PER_YEAR).sqrt() - 0.2)).clamp(0.0, 1.0);
        l.rating = if l.rating <= 0.0 { score.max(0.01) } else { (l.rating + (score - l.rating) * 0.08).max(0.01) };
    }
}

fn whim(f: &Firm, year: i32) -> f64 { (ni_core::rng::mix(f.id.0 as u64 ^ 0x51ab ^ ((year + (f.id.0 % 5) as i32) / 5) as u64 * 0x9e3779b9) >> 11) as f64 / (1u64 << 53) as f64 }

fn usual(c: &Country) -> (f64, f64, f64) {
    let m = &c.market;
    let sum = |f: &dyn Fn(&Listing, &Firm) -> f64| m.list.iter().map(|l| f(l, &c.firms[l.firm as usize])).sum::<f64>();
    let (sales, profit) = (sum(&|_, f| f.revenue_y).max(1e-9), sum(&|_, f| f.profit_y.max(0.0)).max(1e-9));
    let (heavy, flows) = if m.list.is_empty() { (0.9, 0.45) } else { ((sum(&|l, _| l.capital) / sales).clamp(0.2, 4.0), (sum(&|l, _| l.flow) / profit).clamp(0.1, 1.0)) };
    (heavy, flows, if m.list.is_empty() { 0.002 * c.econ.m.gdp } else { sales / m.list.len() as f64 })
}

pub fn floats(c: &Country, d: &GameData, date: Date) -> Vec<(f64, usize)> {
    if c.market.city[0].is_empty() || c.market.closed > 0 { return vec![]; }
    let warm = belief::shift(c);
    let (heavy, _, typical) = usual(c);
    let mut out = vec![];
    for f in c.firms.iter().filter(|f| !f.bankrupt && matches!(f.ownership, Ownership::Private | Ownership::Foreign) && f.profit_y > 0.0 && d.industries[f.industry.i()].sector != "public" && f.profit_hist.len() >= 24) {
        if f.ownership == Ownership::Foreign && !f.owners.iter().any(|o| matches!(o.0, EntityRef::Firm(_)) && o.1 > 0.5) { continue; }
        if c.market.at(f.id.idx()).is_some() || c.market.offers.iter().any(|o| o.0 == f.id) { continue; }
        let size = (f.revenue_y / typical.max(1e-9)).max(1e-3).ln();
        let hungry = (f.debt / (heavy * f.revenue_y).max(1e-9)).clamp(0.0, 1.0);
        let far = if f.ownership == Ownership::Foreign { 0.15 } else { 0.0 };
        out.push((warm + c.market.mind.lean + PRIVATE + 0.08 * size.min(1.5) + 0.3 * hungry - COST - far - 0.7 * whim(f, date.year()), f.id.idx()));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    out
}
pub fn rooms(w: &World) -> Vec<f64> { w.countries.iter().map(takes).collect() }
pub fn debutant(c: &Country, kin: &setup::Kin, room: &[f64], date: Date, list: &[(f64, usize)]) -> Option<usize> {
    list.iter().filter(|x| x.0 > 0.0).map(|x| x.1).find(|n| offered(c, kin, room, *n, date).2 >= LEAST)
}

fn offered(c: &Country, kin: &setup::Kin, room: &[f64], n: usize, date: Date) -> (Listing, Option<FirmId>, f64) {
    let (heavy, flows, _) = usual(c);
    let f = &c.firms[n];
    let mut l = Listing { firm: n as u32, since: date, moved: date, capital: heavy * f.revenue_y, flow: flows * f.profit_y, var: 0.0025, last: f.revenue_y, rating: 0.5, ..Default::default() };
    l.kin = setup::near(kin, f.id);
    l.earn = f.profit_y - crate::month::WEAR * l.capital + l.kin;
    l.dividend = 0.5 * l.flow;
    let parent = f.owners.iter().find_map(|o| if let EntityRef::Firm(x) = o.0 && o.1 > 0.5 { Some(x) } else { None });
    l.fair = belief::fair(c, &l, f);
    let sold = match parent {
        Some(p) if p.country() != c.id => {
            let most = (ROOM * c.econ.m.gdp - c.market.abroad[2]).min(room[p.country().i()] * c.econ.m.fx.max(1e-12));
            (most / (l.fair * belief::shift(c).exp() * (1.0 - FRESH)).max(1e-9)).min(SPIN)
        }
        Some(_) => SPIN,
        None => SOLD,
    };
    (l, parent, sold)
}
pub fn appraise(st: &Stat, c: &Country, kin: &setup::Kin, room: &[f64], n: usize, date: Date) -> (f64, f64, f64) {
    let (mut l, _, sold) = offered(c, kin, room, n, date);
    l.last = l.fair;
    l.fair = belief::fair(c, &l, &c.firms[n]);
    let value = l.fair * belief::shift(c).exp() / (1.0 - FRESH * st.cash.opening * sold.clamp(0.0, 1.0));
    (value, sold.max(0.0), value * st.cash.opening * sold.max(0.0) * FRESH)
}
pub fn proceeds(f: &Firm, l: &Listing, q: f64) -> (f64, f64) { let got = q * l.last / (1.0 - q) * CUT; (got, (RETIRED * got).min(f.debt)) }

#[allow(clippy::too_many_arguments)]
fn debut(st: &Stat, c: &mut Country, d: &GameData, minds: &Minds, away: &[f64], kin: &setup::Kin, room: &[f64], out: &mut Out) -> (Vec<(usize, f64)>, Option<(FirmId, f64)>) {
    let warm = belief::shift(c);
    let mut ready = floats(c, d, out.date);
    let board = |n: usize| minds.board(FirmId::new(c.id, n), out.date);
    let led = ready.iter().map(|x| x.1).find(|n| board(*n).is_some_and(|b| b.ask(LIST).is_some()) && offered(c, kin, room, *n, out.date).2 >= LEAST);
    ready.retain(|x| board(x.1).is_none());
    let mind = led.and_then(board).map(|b| b.decision);
    let Some(n) = led.or_else(|| debutant(c, kin, room, out.date, &ready)) else { return (vec![], None) };
    let (mut l, parent, sold) = offered(c, kin, room, n, out.date);
    list(st.cash.opening, c, n, &mut l, parent, sold, warm, away, mind, out)
}

#[allow(clippy::too_many_arguments)]
fn list(opening: f64, c: &mut Country, n: usize, l: &mut Listing, parent: Option<FirmId>, sold: f64, warm: f64, away: &[f64], mind: Option<u32>, out: &mut Out) -> (Vec<(usize, f64)>, Option<(FirmId, f64)>) {
    let home = shares::holders(c, out.date.year());
    let f = &mut c.firms[n];
    let held = shares::blocks(f);
    let keep = held.min(1.0 - sold);
    if held > keep { for o in &mut f.owners { o.1 *= keep / held; } }
    let gone: f64 = away.iter().sum::<f64>() * sold * l.fair * warm.exp();
    let most = (ROOM * c.econ.m.gdp - c.market.abroad[2]).max(0.0);
    let away: Vec<f64> = away.iter().map(|v| v * (most / gone.max(1e-9)).min(1.0)).collect();
    shares::open_line(l, &home, &away, sold.min(1.0 - keep));
    let (home, away) = (l.own, l.abroad.clone());
    let left = (1.0 - keep - sold).max(0.0);
    l.own[0] += left;
    l.base[0] += left;
    l.fair = belief::fair(c, &l, &c.firms[n]);
    l.fair = belief::fair(c, &Listing { last: l.fair, ..l.clone() }, &c.firms[n]);
    let taken: f64 = home.iter().chain(&away).filter(|v| **v > 0.0).sum();
    let value = l.fair * warm.exp() / (1.0 - FRESH * opening * taken.min(1.0));
    let (h, all) = funds::heads(c);
    let Country { firms, econ, market, regions, .. } = c;
    let f = &mut firms[n];
    let hub = market.hub.unwrap_or(econ.bank);
    let mut till = Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    let got = till.collect(&home, &away, value * opening, hub);
    let due = till.bills;
    let mut sent = None;
    let fresh = econ.ledger.pay(hub, f.acc, got * FRESH, Flow::AssetSale);
    l.once = fresh;
    match parent.filter(|p| p.country() != c.id || !firms[p.idx()].bankrupt) {
        Some(p) if p.country() != c.id => { let q = econ.ledger.pay(hub, econ.fx_dealer, got - fresh, Flow::AssetSale); sent = Some((p, q / econ.m.fx.max(1e-12))); }
        Some(p) => {
            let x = &mut firms[p.idx()];
            let q = econ.ledger.pay(hub, x.acc, got - fresh, Flow::AssetSale);
            let back = econ.ledger.retire(x.acc, (0.6 * q).min(x.debt), Flow::Repayment);
            x.debt -= back;
            econ.loans -= back;
            market.windfall(p.idx(), q - back);
        }
        None => { funds::give(&mut econ.ledger, regions, &h, all, hub, got - fresh); }
    }
    let f = &mut firms[n];
    f.ownership = Ownership::Listed;
    setup::units(f, value);
    setup::price(f, l, value);
    market.month.ipos += 1.0;
    market.month.raised += got;
    let who = EntityRef::Firm(f.id);
    let big = (value / econ.m.gdp * 400.0).min(1.0);
    out.notes.push(Note { mind, ..note("cause.market.ipo", args! {"firm" => who}, Event::new("market.ipo", 18.0 + 22.0 * big).country(c.id).entity(who).args(args! {"firm" => who, "value" => value.round(), "raised" => got.round()})) });
    market.add(l.clone());
    (due, sent)
}

fn place(econ: &mut Econ, books: &[Book; BOOKS], hub: Option<Acc>, f: &mut Firm, l: &mut Listing, q: f64, due: &mut Vec<(usize, f64)>) -> f64 {
    let hub = hub.unwrap_or(econ.bank);
    let price = l.last / (1.0 - q) * CUT;
    l.scale(1.0 - q);
    for o in &mut f.owners { o.1 *= 1.0 - q; }
    f.shares /= 1.0 - q;
    let (home, away) = portion(l, q);
    let mut till = Till { ledger: &mut econ.ledger, books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    let got = till.collect(&home, &away, price, hub);
    due.extend(till.bills);
    add(l, &home, &away);
    l.once += econ.ledger.pay(hub, f.acc, got, Flow::AssetSale);
    l.last += got;
    f.share_price = l.last / f.shares.max(1e-12);
    got
}

pub fn may_raise(f: &Firm, l: &Listing, date: Date) -> bool { !f.bankrupt && date.months_since(l.moved) >= 24 && l.last > 0.0 }
pub fn need(warm: f64, f: &Firm, l: &Listing) -> Option<(f64, bool)> {
    let worth = (l.last + f.debt) / l.capital.max(1e-9);
    let strained = f.debt > 0.6 * l.capital && l.last > 0.35 * f.debt;
    let dear = warm + l.belief > 0.4 && worth > 2.0 && f.debt > 0.25 * l.capital;
    if !strained && !dear { return None; }
    let q = if strained { (0.35 * f.debt / l.last).clamp(0.05, 0.3) } else { 0.06 };
    Some((q / (1.0 + q), strained))
}

fn raise(c: &mut Country, minds: &Minds, out: &mut Out) -> Vec<(usize, f64)> {
    let warm = belief::shift(c);
    let id = c.id;
    let Country { firms, econ, market, .. } = c;
    let mut due = vec![];
    for l in &mut market.list {
        let f = &mut firms[l.firm as usize];
        if !may_raise(f, l, out.date) { continue; }
        let need = need(warm, f, l);
        let board = minds.board(f.id, out.date);
        let (q, strained) = match board { Some(b) => { let Some(q) = b.share() else { continue }; (q, need.is_some_and(|n| n.1)) } None => { let Some(n) = need else { continue }; n } };
        let got = place(econ, &market.books, market.hub, f, l, q, &mut due);
        let back = econ.ledger.retire(f.acc, (RETIRED * got).min(f.debt), Flow::Repayment);
        f.debt -= back;
        econ.loans -= back;
        l.once = (l.once - back).max(0.0);
        l.belief -= 0.03;
        l.moved = out.date;
        market.month.issues += 1.0;
        market.month.raised += got;
        let who = EntityRef::Firm(f.id);
        out.notes.push(Note { mind: board.map(|b| b.decision), ..note(if strained { "cause.market.rescue_issue" } else { "cause.market.issue" }, args! {"firm" => who}, Event::new("market.issue", 12.0 + 20.0 * (got / econ.m.gdp * 1000.0).min(1.0)).country(id).entity(who).args(args! {"firm" => who, "raised" => got.round(), "share" => (q * 100.0).round() as i64})) });
    }
    due
}

pub struct Prey { pub firm: FirmId, industry: IndustryId, pub price: f64, pub hostile: bool }

pub fn preys(w: &World) -> Vec<Prey> {
    let date = w.date;
    let mut prey: Vec<Prey> = vec![];
    for c in w.countries.iter().filter(|c| c.alive() && c.market.closed == 0) {
        let warm = belief::shift(c);
        let fx = c.econ.m.fx.max(1e-12);
        for l in &c.market.list {
            let f = &c.firms[l.firm as usize];
            if f.bankrupt || f.ownership == Ownership::State || l.golden || date.months_since(l.moved) < 24 || date.months_since(l.since) < 24 { continue; }
            let worth = l.fair * warm.min(0.3).exp() * (1.0 + GAIN);
            let price = l.last * (1.0 + BID);
            if price > worth { continue; }
            let held = shares::blocks(f);
            let glad = price > 0.95 * l.fair;
            if held > 0.5 && !glad { continue; }
            if held <= 0.5 || glad { prey.push(Prey { firm: f.id, industry: f.industry, price: price / fx, hostile: held > 0.08 && !glad }); }
        }
    }
    prey.sort_by(|a, b| b.price.total_cmp(&a.price).then(a.firm.cmp(&b.firm)));
    prey
}
fn admitted(st: &Stat, w: &World, c: &Country, p: &Prey) -> bool {
    let to = w.country(p.firm.country());
    c.id == to.id || to.policies[st.p.foreign_ownership] >= 0.3 && w.diplomacy.score(c.id, to.id) >= -20.0 && fits(c, p.price * c.econ.m.fx.max(1e-12)) && fits(to, -p.price * to.econ.m.fx)
}
fn appetite(c: &Country, l: &Listing, p: &Prey, date: Date) -> Option<f64> {
    let (f, fx) = (&c.firms[l.firm as usize], c.econ.m.fx.max(1e-12));
    if f.bankrupt || f.id == p.firm || f.industry != p.industry || date.months_since(l.moved) < 24 { return None; }
    let cap = l.last / fx;
    if cap < 1.6 * p.price || (f.debt / fx + p.price) > 0.75 * l.capital / fx + 0.25 * cap || l.rating < 0.35 { return None; }
    Some(l.rating + 0.5 * l.belief + 0.2 * (cap / p.price).ln().min(3.0) + if c.id == p.firm.country() { 0.4 } else { 0.0 })
}
fn settles(w: &World, p: &Prey) -> bool { !w.firm(p.firm).owners.iter().any(|(e, s)| home(e).is_some_and(|k| k != p.firm.country() && !fits(w.country(k), -p.price * s * w.country(k).econ.m.fx))) }
fn buyer(st: &Stat, w: &World, p: &Prey, minds: Option<&Minds>) -> Option<(FirmId, Option<u32>)> {
    if !settles(w, p) { return None; }
    let mut best: Option<(bool, f64, FirmId, Option<u32>)> = None;
    for c in w.countries.iter().filter(|c| c.alive() && admitted(st, w, c, p)) {
        for l in &c.market.list {
            let Some(score) = appetite(c, l, p, w.date) else { continue };
            let id = c.firms[l.firm as usize].id;
            let board = minds.and_then(|m| m.board(id, w.date));
            if board.is_some_and(|b| b.prey() != Some(p.firm)) { continue; }
            let led = board.is_some();
            if best.is_none_or(|b| led && !b.0 || led == b.0 && score > b.1) { best = Some((led, score, id, board.map(|b| b.decision))); }
        }
    }
    best.map(|b| (b.2, b.3))
}
pub fn reach(st: &Stat, w: &World, by: FirmId, preys: &[Prey]) -> Vec<(FirmId, f64, bool)> {
    let c = w.country(by.country());
    let Some(l) = c.market.of(by.idx()) else { return vec![] };
    preys.iter().filter(|p| settles(w, p) && appetite(c, l, p, w.date).is_some() && admitted(st, w, c, p)).map(|p| (p.firm, p.price, p.hostile)).collect()
}
pub fn hunted(st: &Stat, w: &World, by: FirmId, preys: &[Prey]) -> Option<FirmId> {
    let mut busy = std::collections::BTreeSet::new();
    preys.iter().find(|p| if busy.contains(&p.firm.country()) { false } else { let b = buyer(st, w, p, None); if b.is_some() { busy.insert(p.firm.country()); } b.is_some_and(|b| b.0 == by) }).map(|p| p.firm)
}

fn bids(st: &Stat, w: &mut World, outs: &mut [Out]) -> Vec<(usize, f64)> {
    let mut due = vec![];
    let mut busy = std::collections::BTreeSet::new();
    for p in preys(w) {
        let to = p.firm.country();
        if busy.contains(&to) { continue; }
        let Some((by, mind)) = buyer(st, w, &p, Some(&w.minds)) else { continue };
        busy.insert(to);
        due.extend(merge(w, by, mind, &p, outs));
    }
    due
}

fn merge(w: &mut World, by: FirmId, mind: Option<u32>, p: &Prey, outs: &mut [Out]) -> Vec<(usize, f64)> {
    let (from, to, date) = (by.country(), p.firm.country(), w.date);
    let home = from == to;
    let c = w.country_mut(from);
    let price = p.price * c.econ.m.fx;
    let mut due = vec![];
    let f = &mut c.firms[by.idx()];
    let fresh = match c.market.at(by.idx()) { Some(n) => { let l = &mut c.market.list[n]; let q = (IN_SHARES * price / l.last).min(0.4); let got = place(&mut c.econ, &c.market.books, c.market.hub, f, l, q / (1.0 + q), &mut due); l.once = (l.once - got).max(0.0); got } None => 0.0 };
    let loan = c.econ.ledger.issue(f.acc, (price - fresh).max(0.0), Flow::Loan);
    f.debt += loan;
    c.econ.loans += loan;
    let loan = loan + fresh;
    if let Some(n) = c.market.at(by.idx()) { let l = &mut c.market.list[n]; l.moved = date; l.shock -= 0.12 * (price / l.last).min(1.0); }
    let acc = f.acc;
    if !home { c.market.abroad[2] += c.econ.ledger.pay(acc, c.econ.fx_dealer, loan, Flow::AssetSale); }
    let c = w.country_mut(to);
    let Some(n) = c.market.at(p.firm.idx()) else { return due };
    let l = c.market.list.remove(n);
    let Country { firms, econ, market, regions, .. } = c;
    let hub = market.hub.unwrap_or(econ.bank);
    let total = p.price * econ.m.fx;
    let before = econ.ledger.balance(econ.fx_dealer);
    let paid = if home { econ.ledger.pay(acc, hub, total, Flow::AssetSale) } else { econ.ledger.pay(econ.fx_dealer, hub, total, Flow::AssetSale) };
    let mut till = Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    till.pay_out(&l.own, &l.abroad, paid, hub);
    due.extend(till.bills);
    let owners = std::mem::take(&mut firms[p.firm.idx()].owners);
    let mut fills = vec![];
    let mut sent = vec![];
    for (e, s) in &owners {
        match e {
            EntityRef::Firm(o) if o.country() == to => { let a = firms[o.idx()].acc; let q = econ.ledger.pay(hub, a, paid * s, Flow::AssetSale); market.windfall(o.idx(), q); }
            EntityRef::Firm(o) => { let q = econ.ledger.pay(hub, econ.fx_dealer, paid * s, Flow::AssetSale); sent.push((Remit::Sale(*o), q / econ.m.fx.max(1e-12))); }
            EntityRef::Country(k) if *k == to => { let q = econ.ledger.pay(hub, econ.gov, paid * s, Flow::AssetSale); econ.x.enter("shares", q, Flow::AssetSale); }
            EntityRef::Country(k) => { let q = econ.ledger.pay(hub, econ.fx_dealer, paid * s, Flow::AssetSale); sent.push((Remit::Country(*k), q / econ.m.fx.max(1e-12))); }
            EntityRef::Person(_) => fills.push(Fill { who: *e, firm: p.firm, share: -s, money: paid * s, inside: false, done: true }),
            _ => {}
        }
    }
    let h: Vec<f64> = regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all = h.iter().sum::<f64>().max(1e-9);
    let rest = econ.ledger.balance(hub);
    if rest > 0.0 { funds::give(&mut econ.ledger, regions, &h, all, hub, rest); }
    let f = &mut firms[p.firm.idx()];
    if let Some(pot) = market.pot { econ.ledger.pay(pot, f.acc, l.pot, Flow::Other); }
    f.owners = vec![(EntityRef::Firm(by), 1.0)];
    f.ownership = if home { Ownership::Private } else { Ownership::Foreign };
    market.abroad[2] += econ.ledger.balance(econ.fx_dealer) - before;
    market.month.takeovers += 1.0;
    market.offers.push((p.firm, by, total, date));
    market.offers.retain(|o| date.months_since(o.3) < KEPT);
    if p.hostile { market.month.hostile += 1.0; }
    let (a, b) = (EntityRef::Firm(by), EntityRef::Firm(p.firm));
    let big = (total / econ.m.gdp * 400.0).min(1.0);
    let mut impacts = vec![(b, if p.hostile { -0.1 } else { 0.1 }, 0.0)];
    for (e, s) in owners { impacts.push((e, 0.3 * s, total * s * BID)); }
    let mut x = note("cause.market.takeover", args! {"firm" => b, "buyer" => a}, Event::new(if p.hostile { "market.hostile_takeover" } else { "market.takeover" }, 22.0 + 28.0 * big).country(to).entity(b).entity(a).args(args! {"firm" => b, "buyer" => a, "price" => total.round(), "premium" => (BID * 100.0).round() as i64}));
    if !home && let Some(e) = &mut x.event { e.countries.push(from); }
    x.impacts = impacts;
    x.mind = mind;
    outs[to.i()].notes.push(x);
    w.market.fills.extend(fills);
    for (who, usd) in sent { returns(outs, w, to, who, usd); }
    due
}

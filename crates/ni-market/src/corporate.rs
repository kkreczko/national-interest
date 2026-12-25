use crate::{belief, funds, month::note, setup};
use ni_core::{ledger::Ledger, model::market::*, prelude::*};
use ni_economy::{firms::Out, shares, stat::Stat};

pub const SOLD: f64 = 0.35;
const FRESH: f64 = 0.4;
const BID: f64 = 0.3;
const GAIN: f64 = 0.12;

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

pub fn bills(w: &mut World, list: Vec<(usize, f64)>) {
    let origins = w.market.origins.clone();
    let mut sum = vec![0.0; origins.len()];
    for (n, v) in list { sum[n] += v; }
    for (o, v) in origins.iter().zip(sum) {
        let c = w.country_mut(*o);
        let Some(acc) = c.market.world.acc else { continue };
        let e = &mut c.econ;
        if v > 0.0 { e.ledger.pay(acc, e.fx_dealer, v * e.m.fx, Flow::AssetSale); } else { e.ledger.pay(e.fx_dealer, acc, -v * e.m.fx, Flow::AssetSale); }
    }
}

pub fn month(st: &Stat, w: &mut World, ctx: &Ctx, outs: &mut [Out]) {
    let origins = w.market.origins.clone();
    let pull: Vec<f64> = origins.iter().map(|o| shares::weight(st, ctx.data, w.country(*o))).collect();
    let mut due = vec![];
    for n in 0..w.countries.len() {
        if !w.countries[n].alive() { continue; }
        let to = w.countries[n].id;
        let away = shares::spread(&pull, to, &origins, w.countries[n].market.foreign);
        due.extend(crate::act::sales(st, w, n, &away, &mut outs[n]));
        let c = &mut w.countries[n];
        if !c.alive() || c.market.city[0].is_empty() || c.market.closed > 0 { continue; }
        rate(c);
        due.extend(debut(c, ctx.data, &away, &mut outs[n]));
        due.extend(raise(c, &mut outs[n]));
    }
    due.extend(bids(st, w, outs));
    bills(w, due);
}

fn rate(c: &mut Country) {
    for l in &mut c.market.list {
        let f = &c.firms[l.firm as usize];
        let cover = (f.pnl_avg.profit() + f.pnl_avg.interest) / f.pnl_avg.interest.max(1e-9);
        let lever = f.debt / l.capital.max(1e-9);
        let score = (0.55 + 0.35 * (cover.clamp(0.1, 30.0) / 4.0).ln() / 2.0 - 0.6 * (lever - 0.3)).clamp(0.0, 1.0);
        l.rating = if l.rating <= 0.0 { score.max(0.01) } else { (l.rating + (score - l.rating) * 0.08).max(0.01) };
    }
}

fn patience(f: &Firm) -> f64 { 2.0 * (ni_core::rng::mix(f.id.0 as u64 ^ 0x51ab) >> 11) as f64 / (1u64 << 53) as f64 }

fn debut(c: &mut Country, d: &GameData, away: &[f64], out: &mut Out) -> Vec<(usize, f64)> {
    let warm = belief::shift(c);
    let m = &c.market;
    let sum = |f: &dyn Fn(&Listing, &Firm) -> f64| m.list.iter().map(|l| f(l, &c.firms[l.firm as usize])).sum::<f64>();
    let (sales, profit) = (sum(&|_, f| f.revenue_y).max(1e-9), sum(&|_, f| f.profit_y.max(0.0)).max(1e-9));
    let (heavy, flows) = if m.list.is_empty() { (0.9, 0.45) } else { ((sum(&|l, _| l.capital) / sales).clamp(0.2, 4.0), (sum(&|l, _| l.flow) / profit).clamp(0.1, 1.0)) };
    let typical = if m.list.is_empty() { 0.002 * c.econ.m.gdp } else { sales / m.list.len() as f64 };
    let mut best: Option<(f64, usize)> = None;
    for f in c.firms.iter().filter(|f| !f.bankrupt && f.ownership == Ownership::Private && f.profit_y > 0.0 && d.industries[f.industry.i()].sector != "public" && f.profit_hist.len() >= 24) {
        if f.owners.iter().any(|o| matches!(o.0, EntityRef::Firm(_))) { continue; }
        let size = (f.revenue_y / typical.max(1e-9)).max(1e-3).ln();
        let hungry = (f.debt / (heavy * f.revenue_y).max(1e-9)).clamp(0.0, 1.0);
        let score = 2.5 * warm + 0.35 * size + 0.8 * hungry - patience(f);
        if score > 0.0 && best.is_none_or(|b| score > b.0) { best = Some((score, f.id.idx())); }
    }
    let Some((_, n)) = best else { return vec![] };
    let home = shares::holders(c, out.date.year());
    let f = &mut c.firms[n];
    let mut l = Listing { firm: n as u32, since: out.date, moved: out.date, capital: heavy * f.revenue_y, flow: flows * f.profit_y, var: 0.0025, last: f.revenue_y, rating: 0.5, ..Default::default() };
    l.earn = f.profit_y - 0.055 * l.capital;
    l.dividend = 0.5 * l.flow;
    let held = shares::blocks(f);
    let keep = held.min(0.7);
    if held > keep { for o in &mut f.owners { o.1 *= keep / held; } }
    shares::open_line(&mut l, &home, away, SOLD.min(1.0 - keep));
    let (home, away) = (l.own, l.abroad.clone());
    let left = (1.0 - keep - SOLD).max(0.0);
    l.own[0] += left;
    l.base[0] += left;
    l.fair = belief::fair(c, &l, &c.firms[n]);
    l.fair = belief::fair(c, &Listing { last: l.fair, ..l.clone() }, &c.firms[n]);
    let value = l.fair * warm.exp();
    let (h, all) = funds::heads(c);
    let Country { firms, econ, market, regions, .. } = c;
    let f = &mut firms[n];
    let hub = market.hub.unwrap_or(econ.bank);
    let mut till = Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    let got = till.collect(&home, &away, value * 0.92, hub);
    let due = till.bills;
    let fresh = econ.ledger.pay(hub, f.acc, got * FRESH, Flow::AssetSale);
    funds::give(&mut econ.ledger, regions, &h, all, hub, got - fresh);
    f.ownership = Ownership::Listed;
    setup::units(f, value);
    setup::price(f, &mut l, value);
    market.month.ipos += 1.0;
    market.month.raised += got;
    let who = EntityRef::Firm(f.id);
    let big = (value / econ.m.gdp * 400.0).min(1.0);
    out.notes.push(note("cause.market.ipo", args! {"firm" => who}, Event::new("market.ipo", 18.0 + 22.0 * big).country(c.id).entity(who).args(args! {"firm" => who, "value" => value.round(), "raised" => got.round()})));
    market.add(l);
    due
}

fn raise(c: &mut Country, out: &mut Out) -> Vec<(usize, f64)> {
    let warm = belief::shift(c);
    let id = c.id;
    let Country { firms, econ, market, .. } = c;
    let mut due = vec![];
    for l in &mut market.list {
        let f = &mut firms[l.firm as usize];
        if f.bankrupt || out.date.months_since(l.moved) < 24 || l.last <= 0.0 { continue; }
        let worth = (l.last + f.debt) / l.capital.max(1e-9);
        let strained = f.debt > 0.6 * l.capital && l.last > 0.35 * f.debt;
        let dear = warm + l.belief > 0.4 && worth > 2.0 && f.debt > 0.25 * l.capital;
        if !strained && !dear { continue; }
        let q = if strained { (0.35 * f.debt / l.last).clamp(0.05, 0.3) } else { 0.06 };
        let q = q / (1.0 + q);
        let hub = market.hub.unwrap_or(econ.bank);
        let price = l.last / (1.0 - q) * 0.95;
        l.scale(1.0 - q);
        for o in &mut f.owners { o.1 *= 1.0 - q; }
        f.shares /= 1.0 - q;
        let (home, away) = portion(l, q);
        let mut till = Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
        let got = till.collect(&home, &away, price, hub);
        due.extend(till.bills);
        add(l, &home, &away);
        econ.ledger.pay(hub, f.acc, got, Flow::AssetSale);
        let back = econ.ledger.retire(f.acc, (0.7 * got).min(f.debt), Flow::Repayment);
        f.debt -= back;
        econ.loans -= back;
        l.last += got;
        f.share_price = l.last / f.shares.max(1e-12);
        l.belief -= 0.03;
        l.moved = out.date;
        market.month.issues += 1.0;
        market.month.raised += got;
        let who = EntityRef::Firm(f.id);
        out.notes.push(note(if strained { "cause.market.rescue_issue" } else { "cause.market.issue" }, args! {"firm" => who}, Event::new("market.issue", 12.0 + 20.0 * (got / econ.m.gdp * 1000.0).min(1.0)).country(id).entity(who).args(args! {"firm" => who, "raised" => got.round(), "share" => (q * 100.0).round() as i64})));
    }
    due
}

struct Prey { firm: FirmId, industry: IndustryId, price: f64, hostile: bool }

fn bids(st: &Stat, w: &mut World, outs: &mut [Out]) -> Vec<(usize, f64)> {
    let mut due = vec![];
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
    let mut busy = std::collections::BTreeSet::new();
    prey.sort_by(|a, b| b.price.total_cmp(&a.price).then(a.firm.cmp(&b.firm)));
    for p in prey {
        let to = p.firm.country();
        if busy.contains(&to) { continue; }
        let open = w.country(to).policies[st.p.foreign_ownership];
        let mut best: Option<(f64, FirmId)> = None;
        for c in w.countries.iter().filter(|c| c.alive()) {
            if c.id != to && (open < 0.3 || w.diplomacy.score(c.id, to) < -20.0) { continue; }
            let fx = c.econ.m.fx.max(1e-12);
            for l in &c.market.list {
                let f = &c.firms[l.firm as usize];
                if f.bankrupt || f.id == p.firm || f.industry != p.industry || date.months_since(l.moved) < 24 { continue; }
                let cap = l.last / fx;
                if cap < 1.6 * p.price || (f.debt / fx + p.price) > 0.75 * l.capital / fx + 0.25 * cap || l.rating < 0.35 { continue; }
                let score = l.rating + 0.5 * l.belief + 0.2 * (cap / p.price).ln().min(3.0) + if c.id == to { 0.4 } else { 0.0 };
                if best.is_none_or(|b| score > b.0) { best = Some((score, f.id)); }
            }
        }
        let Some((_, by)) = best else { continue };
        busy.insert(to);
        due.extend(merge(w, by, &p, outs));
    }
    due
}

fn merge(w: &mut World, by: FirmId, p: &Prey, outs: &mut [Out]) -> Vec<(usize, f64)> {
    let (from, to, date) = (by.country(), p.firm.country(), w.date);
    let home = from == to;
    let c = w.country_mut(from);
    let price = p.price * c.econ.m.fx;
    let f = &mut c.firms[by.idx()];
    let loan = c.econ.ledger.issue(f.acc, price, Flow::Loan);
    f.debt += loan;
    c.econ.loans += loan;
    if let Some(n) = c.market.at(by.idx()) { let l = &mut c.market.list[n]; l.moved = date; l.shock -= 0.12 * (price / l.last).min(1.0); }
    let acc = f.acc;
    if !home { c.econ.ledger.pay(acc, c.econ.fx_dealer, loan, Flow::AssetSale); }
    let c = w.country_mut(to);
    let Some(n) = c.market.at(p.firm.idx()) else { return vec![] };
    let l = c.market.list.remove(n);
    let Country { firms, econ, market, regions, .. } = c;
    let hub = market.hub.unwrap_or(econ.bank);
    let total = p.price * econ.m.fx;
    let paid = if home { econ.ledger.pay(acc, hub, total, Flow::AssetSale) } else { econ.ledger.pay(econ.fx_dealer, hub, total, Flow::AssetSale) };
    let mut till = Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    till.pay_out(&l.own, &l.abroad, paid, hub);
    let due = till.bills;
    let owners = std::mem::take(&mut firms[p.firm.idx()].owners);
    for (e, s) in &owners { if let EntityRef::Firm(o) = e && o.country() == to { let a = firms[o.idx()].acc; econ.ledger.pay(hub, a, paid * s, Flow::AssetSale); } }
    let h: Vec<f64> = regions.iter().map(|r| if r.occupied_by.is_none() { r.groups.iter().map(|g| g.size).sum() } else { 0.0 }).collect();
    let all = h.iter().sum::<f64>().max(1e-9);
    let rest = econ.ledger.balance(hub);
    if rest > 0.0 { funds::give(&mut econ.ledger, regions, &h, all, hub, rest); }
    let f = &mut firms[p.firm.idx()];
    if let Some(pot) = market.pot { econ.ledger.pay(pot, f.acc, l.pot, Flow::Other); }
    f.owners = vec![(EntityRef::Firm(by), 1.0)];
    f.ownership = if home { Ownership::Private } else { Ownership::Foreign };
    market.month.takeovers += 1.0;
    if p.hostile { market.month.hostile += 1.0; }
    let (a, b) = (EntityRef::Firm(by), EntityRef::Firm(p.firm));
    let big = (total / econ.m.gdp * 400.0).min(1.0);
    let mut impacts = vec![(b, if p.hostile { -0.1 } else { 0.1 }, 0.0)];
    for (e, s) in owners { impacts.push((e, 0.3 * s, total * s * BID)); }
    let mut x = note("cause.market.takeover", args! {"firm" => b, "buyer" => a}, Event::new(if p.hostile { "market.hostile_takeover" } else { "market.takeover" }, 22.0 + 28.0 * big).country(to).entity(b).entity(a).args(args! {"firm" => b, "buyer" => a, "price" => total.round(), "premium" => (BID * 100.0).round() as i64}));
    if !home && let Some(e) = &mut x.event { e.countries.push(from); }
    x.impacts = impacts;
    outs[to.i()].notes.push(x);
    due
}

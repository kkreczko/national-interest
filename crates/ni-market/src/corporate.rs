use crate::{rules::{Rules, rules}, belief, funds, month::note, setup};
use ni_core::{ledger::Ledger, model::market::*, prelude::*};
use ni_economy::{firms::{Note, Out, Remit}, shares, stat::Stat};
use std::collections::BTreeMap;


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

fn fits(rule: &Rules, c: &Country, v: f64) -> bool {
    (c.market.abroad[2] + v) * v.signum() <= rule.corporate.room * c.econ.m.gdp
}
pub fn entry(rule: &Rules, gdp: f64, net: f64) -> f64 { (rule.corporate.room * gdp + net).max(0.0) }
pub fn part(most: f64, cost: f64) -> f64 { if cost > 0.0 { most.max(0.0) / cost } else { f64::INFINITY } }
fn takes(rule: &Rules, c: &Country) -> f64 { entry(rule, c.econ.m.gdp, c.market.abroad[2]) / c.econ.m.fx.max(1e-12) }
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
    let rule = rules(ctx.data);
    let origins = w.market.origins.clone();
    let pull: Vec<f64> = origins.iter().map(|o| shares::weight(st, ctx.data, w.country(*o))).collect();
    let mut due = vec![];
    let kin = std::mem::take(&mut w.market.kin);
    let mut room: Vec<f64> = w.countries.iter().map(|c| takes(rule, c)).collect();
    for n in 0..w.countries.len() {
        if !w.countries[n].alive() { continue; }
        let to = w.countries[n].id;
        let away = shares::spread(&pull, to, &origins, w.countries[n].market.foreign);
        due.extend(crate::act::sales(rule, st, w, n, &away, &mut outs[n]));
        let c = &mut w.countries[n];
        if !c.alive() || c.market.city[0].is_empty() || c.market.closed > 0 { continue; }
        rate(rule, c);
        let date = outs[n].date;
        c.market.offers.retain(|o| date.months_since(o.3) < rule.corporate.offer_months);
        let (bills, sent) = debut(rule, c, ctx.data, &w.minds, &away, &kin, &room, &mut outs[n]);
        due.extend(bills);
        due.extend(raise(rule, c, &w.minds, &mut outs[n]));
        if let Some((f, usd)) = sent { returns(outs, w, to, Remit::Sale(f), usd); room[f.country().i()] = takes(rule, w.country(f.country())); }
        room[n] = takes(rule, &w.countries[n]);
    }
    w.market.kin = kin;
    due.extend(bids(rule, st, w, outs));
    bills(w, due);
    for x in outs.iter().flat_map(|o| &o.notes).filter(|x| x.mind.is_some()) {
        let (what, who) = match x.key.as_str() { "cause.market.ipo" => (LIST, "firm"), "cause.market.takeover" => (TAKEOVER, "buyer"), _ => (ISSUE, "firm") };
        if let Some(Ok(EntityRef::Firm(f))) = x.args[who].as_str().map(str::parse) { w.minds.came(f, what); }
    }
}

pub fn rate(rule: &Rules, c: &mut Country) {
    let y = c.econ.m.gdp.max(1e-9);
    for l in &mut c.market.list {
        let f = &c.firms[l.firm as usize];
        let cover = (f.pnl_avg.profit() + f.pnl_avg.interest) / f.pnl_avg.interest.max(1e-9);
        let lever = f.debt / l.capital.max(1e-9);
        let size = (f.revenue_y / (rule.corporate.size_usual * y)).max(1e-3).ln().clamp(rule.corporate.size_range[0], rule.corporate.size_range[1]);
        let score = (rule.corporate.rate_base + rule.corporate.rate_cover[0] * (cover.clamp(rule.corporate.rate_cover[1], rule.corporate.rate_cover[2]) / rule.corporate.rate_cover[3]).ln() - rule.corporate.rate_lever[0] * (lever - rule.corporate.rate_lever[1]).max(-rule.corporate.rate_lever[1]) + rule.corporate.rate_size * size - rule.corporate.rate_swing[0] * ((l.var * WEEKS_PER_YEAR).sqrt() - rule.corporate.rate_swing[1])).clamp(0.0, 1.0);
        l.rating = if l.rating <= 0.0 { score.max(rule.corporate.rating_least) } else { (l.rating + (score - l.rating) * rule.corporate.rating_pace).max(rule.corporate.rating_least) };
    }
}

pub fn spell(rule: &Rules, f: &Firm, date: Date) -> i32 { let n = 12 * rule.corporate.whim_years; (date.0 + (f.id.0 % n) as i32).div_euclid(n as i32) }
fn whim(rule: &Rules, c: &Country, f: &Firm, date: Date) -> f64 {
    let n = spell(rule, f, date);
    let own = (ni_core::rng::mix(f.id.0 as u64 ^ 0x51ab ^ n as u64 * 0x9e3779b9) >> 11) as f64 / (1u64 << 53) as f64;
    match c.market.kept.get(&(f.id.idx() as u32)) { Some((k, least)) if *k == n => least + (1.0 - least).max(0.0) * own, _ => own }
}
pub fn settle(rule: &Rules, c: &mut Country, d: &GameData, date: Date) {
    let kept = floats(rule, c, d, date).into_iter().filter(|x| x.0 > 0.0).map(|(wish, n)| { let f = &c.firms[n]; (n as u32, (spell(rule, f, date), whim(rule, c, f, date) + wish / rule.corporate.list_whim)) }).collect();
    c.market.kept = kept;
}
pub fn ripe(rule: &Rules, f: &Firm, date: Date) -> bool { f.since.map_or(f.profit_hist.len() as i32, |s| date.months_since(s)) >= rule.corporate.history_least }

fn usual(rule: &Rules, c: &Country) -> (f64, f64, f64) {
    let m = &c.market;
    let sum = |f: &dyn Fn(&Listing, &Firm) -> f64| m.list.iter().map(|l| f(l, &c.firms[l.firm as usize])).sum::<f64>();
    let (sales, profit) = (sum(&|_, f| f.revenue_y).max(1e-9), sum(&|_, f| f.profit_y.max(0.0)).max(1e-9));
    let (heavy, flows) = if m.list.is_empty() { (rule.corporate.bare[0], rule.corporate.bare[1]) } else { ((sum(&|l, _| l.capital) / sales).clamp(rule.corporate.heavy[0], rule.corporate.heavy[1]), (sum(&|l, _| l.flow) / profit).clamp(rule.corporate.flows[0], rule.corporate.flows[1])) };
    (heavy, flows, if m.list.is_empty() { rule.corporate.typical * c.econ.m.gdp } else { sales / m.list.len() as f64 })
}

pub fn floats(rule: &Rules, c: &Country, d: &GameData, date: Date) -> Vec<(f64, usize)> {
    if c.market.city[0].is_empty() || c.market.closed > 0 { return vec![]; }
    let warm = belief::shift(rule, c);
    let (heavy, _, typical) = usual(rule, c);
    let mut out = vec![];
    for f in c.firms.iter().filter(|f| !f.bankrupt && matches!(f.ownership, Ownership::Private | Ownership::Foreign) && f.profit_y > 0.0 && d.industries[f.industry.i()].sector != "public" && ripe(rule, f, date)) {
        if f.ownership == Ownership::Foreign && !f.owners.iter().any(|o| matches!(o.0, EntityRef::Firm(_)) && o.1 > 0.5) { continue; }
        if c.market.at(f.id.idx()).is_some() || c.market.offers.iter().any(|o| o.0 == f.id) { continue; }
        let size = (f.revenue_y / typical.max(1e-9)).max(1e-3).ln();
        let hungry = (f.debt / (heavy * f.revenue_y).max(1e-9)).clamp(0.0, 1.0);
        let far = if f.ownership == Ownership::Foreign { rule.corporate.far } else { 0.0 };
        out.push((warm + c.market.mind.lean + rule.corporate.private + rule.corporate.list_size[0] * size.min(rule.corporate.list_size[1]) + rule.corporate.list_debt * hungry - rule.corporate.cost - far - rule.corporate.list_whim * whim(rule, c, f, date), f.id.idx()));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    out
}
pub fn rooms(rule: &Rules, w: &World) -> Vec<f64> { w.countries.iter().map(|c| takes(rule, c)).collect() }
pub fn debutant(rule: &Rules, c: &Country, kin: &setup::Kin, room: &[f64], date: Date, list: &[(f64, usize)]) -> Option<usize> {
    list.iter().filter(|x| x.0 > 0.0).map(|x| x.1).find(|n| offered(rule, c, kin, room, *n, date).2 >= rule.corporate.least)
}

fn offered(rule: &Rules, c: &Country, kin: &setup::Kin, room: &[f64], n: usize, date: Date) -> (Listing, Option<FirmId>, f64) {
    let (heavy, flows, _) = usual(rule, c);
    let f = &c.firms[n];
    let mut l = Listing { firm: n as u32, since: date, moved: date, capital: heavy * f.revenue_y, flow: flows * f.profit_y, var: rule.act.debut[2], last: f.revenue_y, rating: rule.corporate.rating_first, ..Default::default() };
    l.kin = setup::near(kin, f.id);
    l.earn = f.profit_y - rule.month.wear * l.capital + l.kin;
    l.dividend = rule.corporate.dividend * l.flow;
    let parent = f.owners.iter().find_map(|o| if let EntityRef::Firm(x) = o.0 && o.1 > 0.5 { Some(x) } else { None });
    l.fair = belief::fair(rule, c, &l, f);
    let price = belief::fair(rule, c, &Listing { last: l.fair, ..l.clone() }, f) * belief::shift(rule, c).exp();
    let within = |sold: f64, most: f64, across: f64| sold.min(part(most, price * rule.corporate.opening * across / (1.0 - rule.corporate.fresh * rule.corporate.opening * sold)));
    let most = entry(rule, c.econ.m.gdp, c.market.abroad[2]);
    let sold = match parent {
        Some(p) if p.country() != c.id => {
            let (leaves, home) = (rule.corporate.room * c.econ.m.gdp - c.market.abroad[2], 1.0 - rule.corporate.fresh);
            within(within(rule.corporate.spin, leaves.min(room[p.country().i()] * c.econ.m.fx.max(1e-12)), home), most, c.market.foreign - home)
        }
        Some(_) => within(rule.corporate.spin, most, c.market.foreign),
        None => within(rule.corporate.sold, most, c.market.foreign),
    };
    (l, parent, sold)
}
pub fn appraise(rule: &Rules, c: &Country, kin: &setup::Kin, room: &[f64], n: usize, date: Date) -> (f64, f64, f64) {
    let (mut l, _, sold) = offered(rule, c, kin, room, n, date);
    l.last = l.fair;
    l.fair = belief::fair(rule, c, &l, &c.firms[n]);
    let value = l.fair * belief::shift(rule, c).exp() / (1.0 - rule.corporate.fresh * rule.corporate.opening * sold.clamp(0.0, 1.0));
    (value, sold.max(0.0), value * rule.corporate.opening * sold.max(0.0) * rule.corporate.fresh)
}
pub fn proceeds(rule: &Rules, f: &Firm, l: &Listing, q: f64) -> (f64, f64) { let got = q * l.last / (1.0 - q) * rule.corporate.cut; (got, (rule.corporate.retired * got).min(f.debt)) }

fn debut(rule: &Rules, c: &mut Country, d: &GameData, minds: &Minds, away: &[f64], kin: &setup::Kin, room: &[f64], out: &mut Out) -> (Vec<(usize, f64)>, Option<(FirmId, f64)>) {
    let warm = belief::shift(rule, c);
    let mut ready = floats(rule, c, d, out.date);
    let board = |n: usize| minds.board(FirmId::new(c.id, n), out.date);
    let led = ready.iter().map(|x| x.1).find(|n| board(*n).is_some_and(|b| b.ask(LIST).is_some()) && offered(rule, c, kin, room, *n, out.date).2 >= rule.corporate.least);
    ready.retain(|x| board(x.1).is_none());
    let mind = led.and_then(board).map(|b| b.decision);
    let Some(n) = led.or_else(|| debutant(rule, c, kin, room, out.date, &ready)) else { return (vec![], None) };
    let (mut l, parent, sold) = offered(rule, c, kin, room, n, out.date);
    list(rule, c, n, &mut l, parent, sold, warm, away, mind, out)
}

#[allow(clippy::too_many_arguments)]
fn list(rule: &Rules, c: &mut Country, n: usize, l: &mut Listing, parent: Option<FirmId>, sold: f64, warm: f64, away: &[f64], mind: Option<u32>, out: &mut Out) -> (Vec<(usize, f64)>, Option<(FirmId, f64)>) {
    let home = shares::holders(c, out.date.year());
    let f = &mut c.firms[n];
    let held = shares::blocks(f);
    let keep = held.min(1.0 - sold);
    if held > keep { for o in &mut f.owners { o.1 *= keep / held; } }
    shares::open_line(l, &home, away, sold.min(1.0 - keep));
    let (home, away) = (l.own, l.abroad.clone());
    let left = (1.0 - keep - sold).max(0.0);
    l.own[0] += left;
    l.base[0] += left;
    l.fair = belief::fair(rule, c, &l, &c.firms[n]);
    l.fair = belief::fair(rule, c, &Listing { last: l.fair, ..l.clone() }, &c.firms[n]);
    let taken: f64 = home.iter().chain(&away).filter(|v| **v > 0.0).sum();
    let value = l.fair * warm.exp() / (1.0 - rule.corporate.fresh * rule.corporate.opening * taken.min(1.0));
    let (h, all) = funds::heads(c);
    let Country { firms, econ, market, regions, .. } = c;
    let f = &mut firms[n];
    let hub = market.hub.unwrap_or(econ.bank);
    let before = econ.ledger.balance(econ.fx_dealer);
    let mut till = Till { ledger: &mut econ.ledger, books: &market.books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    let got = till.collect(&home, &away, value * rule.corporate.opening, hub);
    let due = till.bills;
    let mut sent = None;
    let fresh = econ.ledger.pay(hub, f.acc, got * rule.corporate.fresh, Flow::AssetSale);
    l.once = fresh;
    match parent.filter(|p| p.country() != c.id || !firms[p.idx()].bankrupt) {
        Some(p) if p.country() != c.id => { let q = econ.ledger.pay(hub, econ.fx_dealer, got - fresh, Flow::AssetSale); sent = Some((p, q / econ.m.fx.max(1e-12))); }
        Some(p) => {
            let x = &mut firms[p.idx()];
            let q = econ.ledger.pay(hub, x.acc, got - fresh, Flow::AssetSale);
            let back = econ.ledger.retire(x.acc, (rule.corporate.parent_debt * q).min(x.debt), Flow::Repayment);
            x.debt -= back;
            econ.loans -= back;
            market.windfall(p.idx(), q - back);
        }
        None => { funds::give(&mut econ.ledger, regions, &h, all, hub, got - fresh); }
    }
    market.abroad[2] += econ.ledger.balance(econ.fx_dealer) - before;
    let f = &mut firms[n];
    f.ownership = Ownership::Listed;
    setup::units(f, value);
    setup::price(f, l, value);
    market.month.ipos += 1.0;
    market.month.raised += got;
    let who = EntityRef::Firm(f.id);
    let big = (value / econ.m.gdp * rule.corporate.loud_size).min(1.0);
    out.notes.push(Note { mind, ..note("cause.market.ipo", args! {"firm" => who}, Event::new("market.ipo", rule.corporate.loud_debut[0] + rule.corporate.loud_debut[1] * big).country(c.id).entity(who).args(args! {"firm" => who, "value" => value.round(), "raised" => got.round()})) });
    market.add(l.clone());
    (due, sent)
}

pub fn placed(rule: &Rules, gdp: f64, net: f64, l: &Listing, q: f64) -> f64 {
    let away: f64 = portion(l, 1.0).1.iter().sum();
    let k = (q / (1.0 - q)).min(part(entry(rule, gdp, net), away * l.last * rule.corporate.cut));
    k / (1.0 + k)
}
pub fn issued(rule: &Rules, gdp: f64, net: f64, l: &Listing, q: f64) -> Option<f64> {
    let most = placed(rule, gdp, net, l, q);
    (most >= q.min(rule.corporate.raise[1] / (1.0 + rule.corporate.raise[1])) * (1.0 - 1e-9)).then_some(most)
}
#[allow(clippy::too_many_arguments)]
fn place(rule: &Rules, econ: &mut Econ, books: &[Book; BOOKS], hub: Option<Acc>, net: &mut f64, f: &mut Firm, l: &mut Listing, q: f64, due: &mut Vec<(usize, f64)>) -> f64 {
    let hub = hub.unwrap_or(econ.bank);
    let before = econ.ledger.balance(econ.fx_dealer);
    let price = l.last / (1.0 - q) * rule.corporate.cut;
    l.scale(1.0 - q);
    for o in &mut f.owners { o.1 *= 1.0 - q; }
    f.shares /= 1.0 - q;
    let (home, away) = portion(l, q);
    let mut till = Till { ledger: &mut econ.ledger, books, dealer: econ.fx_dealer, fx: econ.m.fx.max(1e-12), bills: vec![] };
    let got = till.collect(&home, &away, price, hub);
    due.extend(till.bills);
    *net += econ.ledger.balance(econ.fx_dealer) - before;
    add(l, &home, &away);
    l.once += econ.ledger.pay(hub, f.acc, got, Flow::AssetSale);
    l.last += got;
    f.share_price = l.last / f.shares.max(1e-12);
    got
}

pub fn may_raise(rule: &Rules, f: &Firm, l: &Listing, date: Date) -> bool { !f.bankrupt && date.months_since(l.moved) >= rule.corporate.rest_months && l.last > 0.0 }
pub fn need(rule: &Rules, warm: f64, f: &Firm, l: &Listing) -> Option<(f64, bool)> {
    let worth = (l.last + f.debt) / l.capital.max(1e-9);
    let strained = f.debt > rule.corporate.strained[0] * l.capital && l.last > rule.corporate.strained[1] * f.debt;
    let dear = warm + l.belief > rule.corporate.dear[0] && worth > rule.corporate.dear[1] && f.debt > rule.corporate.dear[2] * l.capital;
    if !strained && !dear { return None; }
    let q = if strained { (rule.corporate.raise[0] * f.debt / l.last).clamp(rule.corporate.raise[1], rule.corporate.raise[2]) } else { rule.corporate.raise_dear };
    Some((q / (1.0 + q), strained))
}

fn raise(rule: &Rules, c: &mut Country, minds: &Minds, out: &mut Out) -> Vec<(usize, f64)> {
    let warm = belief::shift(rule, c);
    let id = c.id;
    let Country { firms, econ, market, .. } = c;
    let mut due = vec![];
    for l in &mut market.list {
        let f = &mut firms[l.firm as usize];
        if !may_raise(rule, f, l, out.date) { continue; }
        let need = need(rule, warm, f, l);
        let board = minds.board(f.id, out.date);
        let (q, strained) = match board { Some(b) => { let Some(q) = b.share() else { continue }; (q, need.is_some_and(|n| n.1)) } None => { let Some(n) = need else { continue }; n } };
        let Some(q) = issued(rule, econ.m.gdp, market.abroad[2], l, q) else { continue };
        let got = place(rule, econ, &market.books, market.hub, &mut market.abroad[2], f, l, q, &mut due);
        let back = econ.ledger.retire(f.acc, (rule.corporate.retired * got).min(f.debt), Flow::Repayment);
        f.debt -= back;
        econ.loans -= back;
        l.once = (l.once - back).max(0.0);
        l.belief -= rule.corporate.issue_news;
        l.moved = out.date;
        market.month.issues += 1.0;
        market.month.raised += got;
        let who = EntityRef::Firm(f.id);
        out.notes.push(Note { mind: board.map(|b| b.decision), ..note(if strained { "cause.market.rescue_issue" } else { "cause.market.issue" }, args! {"firm" => who}, Event::new("market.issue", rule.corporate.loud_issue[0] + rule.corporate.loud_issue[1] * (got / econ.m.gdp * rule.corporate.loud_issue[2]).min(1.0)).country(id).entity(who).args(args! {"firm" => who, "raised" => got.round(), "share" => (q * 100.0).round() as i64})) });
    }
    due
}

pub struct Prey { pub firm: FirmId, industry: IndustryId, pub price: f64, pub hostile: bool }

pub fn preys(rule: &Rules, w: &World) -> Vec<Prey> {
    let date = w.date;
    let mut prey: Vec<Prey> = vec![];
    for c in w.countries.iter().filter(|c| c.alive() && c.market.closed == 0) {
        let warm = belief::shift(rule, c);
        let fx = c.econ.m.fx.max(1e-12);
        for l in &c.market.list {
            let f = &c.firms[l.firm as usize];
            if f.bankrupt || f.ownership == Ownership::State || l.golden || date.months_since(l.moved) < rule.corporate.rest_months || date.months_since(l.since) < rule.corporate.rest_months { continue; }
            let worth = l.fair * warm.min(rule.corporate.warm_most).exp() * (1.0 + rule.corporate.gain);
            let price = l.last * (1.0 + rule.corporate.bid);
            if price > worth { continue; }
            let held = shares::blocks(f);
            let glad = price > rule.corporate.glad * l.fair;
            if held > 0.5 && !glad { continue; }
            if held <= 0.5 || glad { prey.push(Prey { firm: f.id, industry: f.industry, price: price / fx, hostile: held > rule.corporate.hostile && !glad }); }
        }
    }
    prey.sort_by(|a, b| b.price.total_cmp(&a.price).then(a.firm.cmp(&b.firm)));
    prey
}
fn admitted(rule: &Rules, st: &Stat, w: &World, c: &Country, p: &Prey) -> bool {
    let to = w.country(p.firm.country());
    c.id == to.id || to.policies[st.p.foreign_ownership] >= rule.corporate.admit[0] && w.diplomacy.score(c.id, to.id) >= rule.corporate.admit[1] && fits(rule, c, p.price * c.econ.m.fx.max(1e-12)) && fits(rule, to, -p.price * to.econ.m.fx)
}
fn appetite(rule: &Rules, c: &Country, l: &Listing, p: &Prey, date: Date) -> Option<f64> {
    let (f, fx) = (&c.firms[l.firm as usize], c.econ.m.fx.max(1e-12));
    if f.bankrupt || f.id == p.firm || f.industry != p.industry || date.months_since(l.moved) < rule.corporate.rest_months { return None; }
    let cap = l.last / fx;
    if cap < rule.corporate.afford[0] * p.price || (f.debt / fx + p.price) > rule.corporate.afford[1] * l.capital / fx + rule.corporate.afford[2] * cap || l.rating < rule.corporate.afford[3] { return None; }
    Some(l.rating + rule.corporate.appetite[0] * l.belief + rule.corporate.appetite[1] * (cap / p.price).ln().min(rule.corporate.appetite[2]) + if c.id == p.firm.country() { rule.corporate.appetite[3] } else { 0.0 })
}
fn settles(rule: &Rules, w: &World, p: &Prey) -> bool {
    let mut parts: BTreeMap<CountryId, f64> = BTreeMap::new();
    for (e, s) in &w.firm(p.firm).owners { if let Some(k) = home(e).filter(|k| *k != p.firm.country() && *s > 0.0) { *parts.entry(k).or_default() += s; } }
    parts.iter().all(|(k, s)| fits(rule, w.country(*k), -p.price * s * w.country(*k).econ.m.fx))
}
fn buyer(rule: &Rules, st: &Stat, w: &World, p: &Prey, minds: Option<&Minds>) -> Option<(FirmId, Option<u32>)> {
    if !settles(rule, w, p) { return None; }
    let mut best: Option<(bool, f64, FirmId, Option<u32>)> = None;
    for c in w.countries.iter().filter(|c| c.alive() && admitted(rule, st, w, c, p)) {
        for l in &c.market.list {
            let Some(score) = appetite(rule, c, l, p, w.date) else { continue };
            let id = c.firms[l.firm as usize].id;
            let board = minds.and_then(|m| m.board(id, w.date));
            if board.is_some_and(|b| b.prey() != Some(p.firm)) { continue; }
            let led = board.is_some();
            if best.is_none_or(|b| led && !b.0 || led == b.0 && score > b.1) { best = Some((led, score, id, board.map(|b| b.decision))); }
        }
    }
    best.map(|b| (b.2, b.3))
}
pub fn reach(rule: &Rules, st: &Stat, w: &World, by: FirmId, preys: &[Prey]) -> Vec<(FirmId, f64, bool)> {
    let c = w.country(by.country());
    let Some(l) = c.market.of(by.idx()) else { return vec![] };
    preys.iter().filter(|p| settles(rule, w, p) && appetite(rule, c, l, p, w.date).is_some() && admitted(rule, st, w, c, p)).map(|p| (p.firm, p.price, p.hostile)).collect()
}
pub fn hunted(rule: &Rules, st: &Stat, w: &World, by: FirmId, preys: &[Prey]) -> Option<FirmId> {
    let mut busy = std::collections::BTreeSet::new();
    preys.iter().find(|p| if busy.contains(&p.firm.country()) { false } else { let b = buyer(rule, st, w, p, None); if b.is_some() { busy.insert(p.firm.country()); } b.is_some_and(|b| b.0 == by) }).map(|p| p.firm)
}

fn bids(rule: &Rules, st: &Stat, w: &mut World, outs: &mut [Out]) -> Vec<(usize, f64)> {
    let mut due = vec![];
    let mut busy = std::collections::BTreeSet::new();
    for p in preys(rule, w) {
        let to = p.firm.country();
        if busy.contains(&to) { continue; }
        let Some((by, mind)) = buyer(rule, st, w, &p, Some(&w.minds)) else { continue };
        busy.insert(to);
        due.extend(merge(rule, w, by, mind, &p, outs));
    }
    due
}

fn merge(rule: &Rules, w: &mut World, by: FirmId, mind: Option<u32>, p: &Prey, outs: &mut [Out]) -> Vec<(usize, f64)> {
    let (from, to, date) = (by.country(), p.firm.country(), w.date);
    let home = from == to;
    let c = w.country_mut(from);
    let price = p.price * c.econ.m.fx;
    let mut due = vec![];
    let f = &mut c.firms[by.idx()];
    let fresh = match c.market.at(by.idx()) { Some(n) => { let l = &mut c.market.list[n]; let q = (rule.corporate.in_shares * price / l.last).min(rule.corporate.shares_most); let q = placed(rule, c.econ.m.gdp, c.market.abroad[2], l, q / (1.0 + q)); let got = place(rule, &mut c.econ, &c.market.books, c.market.hub, &mut c.market.abroad[2], f, l, q, &mut due); l.once = (l.once - got).max(0.0); got } None => 0.0 };
    let loan = c.econ.ledger.issue(f.acc, (price - fresh).max(0.0), Flow::Loan);
    f.debt += loan;
    c.econ.loans += loan;
    let loan = loan + fresh;
    if let Some(n) = c.market.at(by.idx()) { let l = &mut c.market.list[n]; l.moved = date; l.shock -= rule.corporate.bid_news * (price / l.last).min(1.0); }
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
    market.offers.retain(|o| date.months_since(o.3) < rule.corporate.offer_months);
    if p.hostile { market.month.hostile += 1.0; }
    let (a, b) = (EntityRef::Firm(by), EntityRef::Firm(p.firm));
    let big = (total / econ.m.gdp * rule.corporate.loud_size).min(1.0);
    let mut impacts = vec![(b, if p.hostile { rule.corporate.taken_feel[0] } else { rule.corporate.taken_feel[1] }, 0.0)];
    for (e, s) in owners { impacts.push((e, rule.corporate.bid_feel * s, total * s * rule.corporate.bid)); }
    let mut x = note("cause.market.takeover", args! {"firm" => b, "buyer" => a}, Event::new(if p.hostile { "market.hostile_takeover" } else { "market.takeover" }, rule.corporate.loud_bid[0] + rule.corporate.loud_bid[1] * big).country(to).entity(b).entity(a).args(args! {"firm" => b, "buyer" => a, "price" => total.round(), "premium" => (rule.corporate.bid * 100.0).round() as i64}));
    if !home && let Some(e) = &mut x.event { e.countries.push(from); }
    x.impacts = impacts;
    x.mind = mind;
    outs[to.i()].notes.push(x);
    w.market.fills.extend(fills);
    for (who, usd) in sent { returns(outs, w, to, who, usd); }
    due
}

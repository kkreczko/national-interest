use crate::firms::Remit;
use ni_core::{ledger::AccKind, prelude::*};

const PEOPLE: u8 = 6;

pub struct Shut { n: usize, bits: Vec<bool> }
impl Shut {
    pub fn by_law(w: &World, d: &GameData) -> Shut {
        let n = w.countries.len();
        let mut s = Shut { n, bits: vec![false; n * n] };
        for c in w.countries.iter().filter(|c| c.alive()) {
            for m in &c.measures {
                if let LawOp::Embargo { country, good, on: true } = &m.op && covers(good) && let Some(x) = d.find_country(country) { s.close(c.id, x); }
            }
        }
        s
    }
    pub fn new(w: &World, d: &GameData) -> Shut {
        let mut s = Shut::by_law(w, d);
        for x in w.wars.iter().filter(|x| x.until.is_none()) { for a in &x.attackers { for b in &x.defenders { s.close(*a, *b); } } }
        s
    }
    fn close(&mut self, a: CountryId, b: CountryId) { if a != b { self.bits[a.i() * self.n + b.i()] = true; self.bits[b.i() * self.n + a.i()] = true; } }
    pub fn between(&self, a: CountryId, b: CountryId) -> bool { self.bits[a.i() * self.n + b.i()] }
}
pub fn covers(good: &Option<String>) -> bool { good.as_deref().is_none_or(|g| g == "finance") }
pub fn barred(w: &World, a: CountryId, b: CountryId) -> bool {
    bans(w, a, b) || bans(w, b, a)
}
pub fn bans(w: &World, by: CountryId, on: CountryId) -> bool { let iso = &w.country(on).iso3; w.country(by).measures.iter().any(|m| matches!(&m.op, LawOp::Embargo { country, good, on: true } if country == iso && covers(good))) }
pub fn fight(w: &World, a: CountryId, b: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a))) }
pub fn closed(w: &World, a: CountryId, b: CountryId) -> bool { barred(w, a, b) || fight(w, a, b) }

fn owner(r: &Remit) -> EntityRef { match r { Remit::Firm(f) | Remit::Sale(f) => EntityRef::Firm(*f), Remit::Country(c) => EntityRef::Country(*c), Remit::People(c) => EntityRef::Group(*c, PEOPLE) } }
pub fn of(e: &EntityRef) -> Option<CountryId> { match e { EntityRef::Firm(f) => Some(f.country()), EntityRef::Country(c) | EntityRef::Group(c, _) => Some(*c), _ => None } }
pub fn home(r: &Remit) -> CountryId { match r { Remit::Firm(f) | Remit::Sale(f) => f.country(), Remit::Country(c) | Remit::People(c) => *c } }

pub fn lock(w: &mut World, by: CountryId, to: EntityRef, usd: f64) {
    let since = w.date;
    let e = &mut w.country_mut(by).econ;
    let acc = match e.x.locked { Some(a) => a, None => { let a = e.ledger.open(AccKind::Locked, false); e.x.locked = Some(a); a } };
    let sum = e.ledger.pay(e.fx_dealer, acc, usd * e.m.fx, Flow::Dividend);
    if sum <= 0.0 { return; }
    match w.trade.held.iter_mut().find(|h| h.by == by && h.to == to) { Some(h) => h.sum += sum, None => w.trade.held.push(Held { by, to, sum, since, told: false }) }
}
pub fn sift(w: &mut World, by: CountryId, list: &mut Vec<(Remit, f64)>, shut: &Shut) {
    list.retain(|(to, usd)| { let stays = shut.between(by, home(to)); if stays { lock(w, by, owner(to), *usd); } !stays });
}

pub fn total(w: &World, by: CountryId, x: CountryId) -> f64 { w.trade.held.iter().filter(|h| h.by == by && of(&h.to) == Some(x)).map(|h| h.sum).sum::<f64>() / w.country(by).econ.m.fx.max(1e-12) }
fn arrive(w: &mut World, to: EntityRef, usd: f64) {
    let Some(k) = of(&to) else { return };
    let c = w.country_mut(k);
    let v = usd * c.econ.m.fx;
    if let EntityRef::Group(..) = to { crate::shares::inherit(c, v, Flow::Dividend); return; }
    let to = match to { EntityRef::Firm(f) => c.firms.get(f.idx()).filter(|x| !x.bankrupt).map_or(c.econ.bank, |x| x.acc), _ => c.econ.gov };
    let got = c.econ.ledger.pay(c.econ.fx_dealer, to, v, Flow::Dividend);
    if to == c.econ.gov { c.econ.x.enter("dividends", got, Flow::Dividend); }
}
fn take(w: &mut World, by: CountryId, x: CountryId, part: f64, mut give: impl FnMut(&mut World, EntityRef, f64)) -> f64 {
    let Some(acc) = w.country(by).econ.x.locked else { return 0.0 };
    let have = w.country(by).econ.ledger.balance(acc);
    let all: f64 = w.trade.held.iter().filter(|h| h.by == by).map(|h| h.sum).sum();
    let k = (have / all.max(1e-12)).min(1.0);
    let list: Vec<(EntityRef, f64)> = w.trade.held.iter().filter(|h| h.by == by && of(&h.to) == Some(x)).map(|h| (h.to, part * k * h.sum)).collect();
    for h in w.trade.held.iter_mut().filter(|h| h.by == by && of(&h.to) == Some(x)) { h.sum *= 1.0 - part; }
    w.trade.held.retain(|h| h.sum > 1e-9);
    let fx = w.country(by).econ.m.fx.max(1e-12);
    let mut sum = 0.0;
    for (to, v) in list { sum += v / fx; give(w, to, v); }
    sum
}
pub fn release(w: &mut World, by: CountryId, x: CountryId) -> f64 {
    take(w, by, x, 1.0, |w, to, v| {
        let e = &mut w.country_mut(by).econ;
        let Some(acc) = e.x.locked else { return };
        let usd = e.ledger.pay(acc, e.fx_dealer, v, Flow::Dividend) / e.m.fx.max(1e-12);
        arrive(w, to, usd);
    })
}
pub fn seize(w: &mut World, by: CountryId, x: CountryId, part: f64, repaid: bool) -> f64 {
    take(w, by, x, part.clamp(0.0, 1.0), |w, to, v| {
        let e = &mut w.country_mut(by).econ;
        let Some(acc) = e.x.locked else { return };
        let got = e.ledger.pay(acc, e.gov, v, Flow::Seizure);
        e.x.enter("held_taken", got, Flow::Seizure);
        let usd = got / e.m.fx.max(1e-12);
        if !repaid { return; }
        let Some(k) = of(&to) else { return };
        let c = w.country_mut(k);
        let (gov, dealer, sum) = (c.econ.gov, c.econ.fx_dealer, usd * c.econ.m.fx);
        let paid = match to {
            EntityRef::Firm(f) => { let acc = c.firms.get(f.idx()).filter(|x| !x.bankrupt).map_or(c.econ.bank, |x| x.acc); c.econ.ledger.pay(gov, acc, sum, Flow::Seizure) }
            EntityRef::Group(..) => { c.econ.ledger.pay(gov, dealer, sum, Flow::Seizure); crate::shares::inherit(c, sum, Flow::Seizure) }
            _ => 0.0,
        };
        c.econ.x.enter("owners_repaid", -paid, Flow::Seizure);
    })
}
pub fn part_ways(w: &mut World, gone: CountryId, heir: CountryId) {
    let owners: std::collections::BTreeSet<CountryId> = w.trade.held.iter().filter(|h| h.by == gone).filter_map(|h| of(&h.to)).collect();
    for x in owners { release(w, gone, x); }
    for h in &mut w.trade.held { match &mut h.to { EntityRef::Country(c) | EntityRef::Group(c, _) if *c == gone => *c = heir, _ => {} } }
}

pub fn earnings(w: &mut World) {
    let n = w.countries.len();
    let origins = &w.market.origins;
    let mut t = vec![vec![0.0f32; n]; n];
    for c in w.countries.iter().filter(|c| c.alive()) {
        let fx = c.econ.m.fx.max(1e-12);
        for f in c.firms.iter().filter(|f| !f.bankrupt && f.profit_y > 0.0) {
            let year = f.profit_y / fx;
            for (e, s) in &f.owners { if let Some(x) = of(e).filter(|x| *x != c.id) { t[x.i()][c.id.i()] += (year * s) as f32; } }
            let Some(l) = c.market.of(f.id.idx()) else { continue };
            let fit = (1.0 - crate::shares::blocks(f)) / l.lines().max(1e-9);
            for (o, s) in origins.iter().zip(&l.abroad).filter(|x| *x.0 != c.id) { t[o.i()][c.id.i()] += (year * (s * fit).max(0.0)) as f32; }
        }
    }
    w.trade.earn = t;
}
pub fn earned(w: &World, owner: CountryId, host: CountryId) -> f64 { w.trade.earn.get(owner.i()).and_then(|r| r.get(host.i())).copied().unwrap_or(0.0) as f64 }

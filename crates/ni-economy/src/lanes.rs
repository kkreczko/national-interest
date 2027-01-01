use crate::{net, stat::Stat};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;

pub const HULL: f64 = 45.0;
pub const SHIP: f64 = 55.0;
const DAY: f64 = 0.06;
const PACE: f64 = 650.0;
const TURN: f64 = 10.0;
const FREE: f64 = 0.03;
const LINE: f64 = 60.0;
const WEEK: f64 = 7.0;
const STEEP: f64 = 3.0;
pub const AIR: f64 = 5000.0;
const CARE: f64 = 6.3;
const GUARDS: f64 = 0.1;

fn markup(k: Peril) -> f64 { if k == Peril::Piracy { 3.0 } else { 10.0 } }
fn lot(m: Mode) -> f64 { match m { Mode::Sea => SHIP, Mode::Rail => 2.0, Mode::Road => 0.02, _ => 10.0 } }
fn hull(m: Mode) -> f64 { if m == Mode::Sea { HULL } else { 0.0 } }
pub fn class(c: Cargo) -> usize { usize::from(c != Cargo::General) }
pub fn demurrage(days: f64) -> f64 { days * DAY * 1e3 / SHIP }
pub fn queue(w: &mut World, days: f64) {
    let n = w.network.edges.len();
    if w.lanes.queue.len() != n { w.lanes.queue = vec![0.0; n]; }
    for (q, e) in w.lanes.queue.iter_mut().zip(&w.network.edges) {
        if !e.narrow { continue; }
        let u = net::usable(e);
        *q = if u < 0.05 { 0.0 } else { (*q + days * (e.load / u - 1.0)).clamp(0.0, LINE) };
    }
}
pub fn siege(w: &World, i: u32) -> f64 {
    let (Some(cut), Some(e)) = (w.warfare.cuts.get(&i), w.network.edges.get(i as usize)) else { return 0.0 };
    let part = (cut / (1.0 - e.damage + cut).max(1e-9)).clamp(0.0, 1.0);
    if part < 0.95 { part } else { 0.0 }
}
pub fn fresh(w: &World, i: u32) -> f64 { (1.0 - (1.0 - siege(w, i)) / (1.0 - w.warfare.known.get(&i).copied().unwrap_or(0.0)).max(1e-9)).max(0.0) }
pub fn wait(stop: f64) -> f64 { stop / (1.0 - stop + FREE) * TURN * DAY * 1e3 / SHIP }

const RESOLVE: f64 = 1.2;
const BOXES: f64 = 1000.0;
const DARK: f64 = 4.0;
pub fn nerve(w: &World, r: &Route) -> f64 {
    match r.cargo {
        Cargo::Lng => 0.0011,
        Cargo::Liquid => 0.0068 * if w.lanes.dark.get(r.from.i()) == Some(&true) { DARK } else { 1.0 },
        _ => if crate::frontier::density(r) > BOXES { 0.0021 } else { 0.0068 },
    }
}
pub fn shunning(w: &World, risk: &Risk, r: &Route, edges: &[u32]) -> f64 {
    if risk.calm() { return 0.0; }
    let x: f64 = edges.iter().filter(|i| w.network.edges[**i as usize].mode == Mode::Sea).map(|i| risk.premium(w, *i, r.from, r.to)).sum();
    if x <= 0.0 { 0.0 } else { 1.0 / (1.0 + (nerve(w, r) / x).powf(RESOLVE)) }
}
pub fn refuses(w: &World, risk: &Risk, r: &Route, edges: &[u32]) -> bool {
    let draw = mix(mix(u64::from(r.from.0) << 32 | u64::from(r.to.0) << 8 | r.cargo as u64)) % 1000;
    shunning(w, risk, r, edges) > (draw as f64 + 0.5) / 1000.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Share { pub premium: f64, pub stop: f64, pub days: f64, pub lost: f64, pub ransom: f64, pub fee: f64 }
impl Share {
    fn add(&mut self, o: &Share) {
        self.stop = 1.0 - (1.0 - self.stop) * (1.0 - o.stop);
        for (a, b) in [(&mut self.premium, o.premium), (&mut self.days, o.days), (&mut self.lost, o.lost), (&mut self.ransom, o.ransom), (&mut self.fee, o.fee)] { *a += b; }
    }
    pub fn dear(&self, mode: Mode, dense: f64) -> f64 { self.premium * (hull(mode) * 1e3 / lot(mode) + dense) + self.fee }
    pub fn price(&self, mode: Mode, dense: f64) -> f64 { self.dear(mode, dense) + wait(self.stop) }
}

#[derive(Default)]
pub struct Risk { all: BTreeMap<u32, Share>, some: BTreeMap<u32, Vec<(usize, Share)>>, goods: BTreeMap<u32, Vec<usize>> }
impl Risk {
    pub fn new(w: &World) -> Self {
        let mut r = Risk::default();
        for (i, q) in w.lanes.queue.iter().enumerate().filter(|q| *q.1 > 0.25) { r.all.entry(i as u32).or_default().add(&Share { days: *q, fee: demurrage(*q), ..Share::default() }); }
        for i in w.warfare.cuts.keys() { let stop = fresh(w, *i); if stop > 0.01 { r.all.entry(*i).or_default().add(&Share { stop, ..Share::default() }); } }
        for (k, d) in w.lanes.dangers.iter().enumerate() {
            let edges: Vec<u32> = match d.spot { LaneSpot::Edge(i) => vec![i], LaneSpot::Node(_) => (0..w.network.edges.len() as u32).filter(|i| w.covers(d.spot, *i)).collect() };
            let flow = |i: &u32| { let t = w.traffic(*i); t.ships.max(t.usual) };
            let ships: f64 = edges.iter().map(flow).sum::<f64>().max(1.0);
            let p = (d.hits / ships).min(0.5);
            for i in edges {
                let Some(e) = w.network.edges.get(i as usize) else { continue };
                let t = w.traffic(i);
                let worth = hull(e.mode) + if t.ships > 0.0 { t.value / t.ships } else { 1.5 * lot(e.mode) };
                let cost = p * (d.loss * worth + d.ransom + d.days * DAY);
                let open = d.goods.is_empty();
                let premium = (markup(d.kind) * cost / worth).min(0.15);
                let armed = e.mode == Mode::Sea && matches!(d.kind, Peril::Piracy | Peril::War | Peril::Raid | Peril::Mines);
                let care = if armed { (CARE * premium * HULL).min(0.5 * GUARDS) * 1e3 / SHIP } else { 0.0 };
                let s = Share { premium, stop: if open { d.stop } else { 0.0 }, days: if open { d.days * (p + d.stop).min(1.0) } else { 0.0 }, lost: p * d.loss, ransom: p * d.ransom, fee: care };
                if d.whole() { r.all.entry(i).or_default().add(&s); } else { r.some.entry(i).or_default().push((k, s)); }
                if !open { r.goods.entry(i).or_default().push(k); }
            }
        }
        r
    }
    pub fn stamp(&self, w: &World) -> u64 {
        let mut plain = self.all.clone();
        for (i, q) in w.lanes.queue.iter().enumerate().filter(|q| *q.1 > 0.25) { if let Some(s) = plain.get_mut(&(i as u32)) { s.fee += demurrage((*q / WEEK).round() * WEEK) - demurrage(*q); s.days = 0.0; } }
        plain.retain(|_, s| s.price(Mode::Sea, 2500.0) > 1e-6);
        let step = |s: &Share| ((1.0 + s.price(Mode::Sea, 2500.0)).ln() * 6.0).round() as u64;
        let h = plain.iter().fold(plain.len() as u64, |h, (i, s)| mix(h ^ (u64::from(*i) << 12 | step(s))));
        self.some.iter().fold(h, |h, (i, v)| v.iter().fold(h, |h, (k, s)| mix(h ^ (u64::from(*i) << 24 | (*k as u64) << 12 | step(s)))))
    }
    pub fn calm(&self) -> bool { self.all.is_empty() && self.some.is_empty() }
    pub fn split(&self) -> bool { !self.some.is_empty() }
    pub fn base(&self, i: u32) -> Option<&Share> { self.all.get(&i) }
    pub fn extra(&self, w: &World, i: u32, from: CountryId, to: CountryId) -> Share {
        let mut s = Share::default();
        for (k, x) in self.some.get(&i).into_iter().flatten() { if w.lanes.dangers[*k].aims(from, to) { s.add(x); } }
        s
    }
    pub fn premium(&self, w: &World, i: u32, from: CountryId, to: CountryId) -> f64 { self.base(i).map_or(0.0, |s| s.premium) + if self.split() { self.extra(w, i, from, to).premium } else { 0.0 } }
    pub fn marked(&self, edges: &[u32]) -> bool { self.split() && edges.iter().any(|e| self.some.contains_key(e)) }
}

pub fn month(w: &mut World) {
    let today = w.date;
    w.lanes.dangers.retain(|d| d.until.is_none_or(|u| u >= today));
    count(w);
}

fn count(w: &mut World) {
    let n = w.network.edges.len();
    let mut kt = vec![0.0; n];
    let mut value = vec![0.0; n];
    let mut work = [0.0; 2];
    for r in &w.trade.routes {
        if r.load <= 0.0 { continue; }
        for i in &r.edges {
            let e = &w.network.edges[*i as usize];
            kt[*i as usize] += 4.0 * r.load;
            value[*i as usize] += 4.0 * r.value;
            if e.mode == Mode::Sea { work[class(r.cargo)] += r.load * (e.km + w.lanes.queue.get(*i as usize).copied().unwrap_or(0.0) * PACE); }
        }
    }
    let first = w.lanes.traffic.len() != n;
    if first { w.lanes.traffic = vec![Traffic::default(); n]; }
    let troubled: Vec<bool> = if w.lanes.dangers.is_empty() { vec![] } else { (0..n as u32).map(|i| w.dangers(i).next().is_some()).collect() };
    for (i, t) in w.lanes.traffic.iter_mut().enumerate() {
        let e = &w.network.edges[i];
        t.kt = kt[i];
        t.value = value[i];
        t.ships = kt[i] / lot(e.mode) / if e.mode == Mode::Sea && w.lanes.scale > 0.0 { w.lanes.scale } else { 1.0 };
        let shut = net::usable(e) < 0.7 || troubled.get(i) == Some(&true);
        t.usual = if first || t.usual <= 0.0 { t.ships } else { t.usual + (t.ships - t.usual) / if shut { 120.0 } else { 18.0 } };
        t.shunned = (1.0 - t.ships / t.usual.max(1e-9)).clamp(0.0, 1.0);
    }
    for (f, k) in w.lanes.fleets.iter_mut().zip(work) {
        if k <= 0.0 { continue; }
        if f.room <= 0.0 { *f = Fleetage { room: k, work: k, trend: 0.0, rate: 1.0 }; continue; }
        f.trend += ((k / f.work.max(1e-9)).ln().clamp(-0.1, 0.1) - f.trend) / 36.0;
        f.work = k;
        f.room *= 1.0 + f.trend.clamp(-0.004, 0.01) + ((k / f.room).ln() / 30.0).clamp(-0.005, 0.01);
        let to = (k / f.room).powf(STEEP).clamp(0.4, 8.0);
        f.rate += (to - f.rate) * 0.4;
    }
}

pub fn sky(w: &World, c: CountryId) -> f64 { 1.0 - w.lanes.sky.get(c.i()).copied().unwrap_or(0.0) }

pub fn assess(st: &Stat, w: &mut World, risk: &Risk) {
    let wr = &*w;
    let new: Vec<(f64, Share, Vec<(GoodId, f64)>)> = wr.trade.routes.par_iter().map(|r| {
        let (mut sum, mut km, mut held) = (Share::default(), 0.0, vec![]);
        let dense = crate::frontier::density(r);
        let mut dear = 0.0;
        for i in &r.edges {
            let e = &wr.network.edges[*i as usize];
            if e.mode == Mode::Sea { km += e.km; }
            if risk.calm() { continue; }
            let mut s = risk.base(*i).copied().unwrap_or_default();
            s.add(&risk.extra(wr, *i, r.from, r.to));
            dear += s.dear(e.mode, dense) / dense;
            sum.add(&s);
            for k in risk.goods.get(i).into_iter().flatten() {
                let d = &wr.lanes.dangers[*k];
                if d.stop <= 0.0 || !d.aims(r.from, r.to) { continue; }
                for g in &d.goods { match held.iter_mut().find(|h: &&mut (GoodId, f64)| h.0 == *g) { Some(h) => h.1 = 1.0 - (1.0 - h.1) * (1.0 - d.stop), None => held.push((*g, d.stop)) } }
            }
        }
        sum.premium = dear;
        (km / PACE + sum.days, sum, held)
    }).collect();
    for (r, (days, s, held)) in w.trade.routes.iter_mut().zip(new) {
        let was = r.days;
        if was > 0.0 && days > was + 0.5 { r.late = (r.late + (days - was) / 7.0).min(8.0); }
        (r.days, r.risk, r.stop, r.lost, r.held) = (days, s.premium, 1.0 - (1.0 - s.stop) * (1.0 - if risk.calm() { 0.0 } else { r.shy }), s.lost, held);
    }
    skies(w, risk);
    losses(st, w, risk);
}

fn skies(w: &mut World, risk: &Risk) {
    w.lanes.sky.clear();
    let n = w.network.regions;
    if risk.calm() && w.warfare.cuts.is_empty() { return; }
    let mut sum = vec![(0.0, 0.0); w.countries.len()];
    for (i, e) in w.network.edges.iter().enumerate().filter(|(_, e)| e.mode == Mode::Sea && (e.a < n) != (e.b < n)) {
        let c = w.region_loc[e.a.min(e.b) as usize].0;
        let siege: f64 = w.dangers(i as u32).filter(|d| d.kind == Peril::Blockade && d.goods.is_empty() && d.on.is_none_or(|o| o == c)).map(|d| d.stop).fold(w.warfare.cuts.get(&(i as u32)).map_or(0.0, |v| (v - w.warfare.known.get(&(i as u32)).copied().unwrap_or(0.0)).max(0.0)), f64::max);
        sum[c.i()].0 += siege * e.capacity;
        sum[c.i()].1 += e.capacity;
    }
    w.lanes.sky = sum.into_iter().map(|(a, b)| if b > 0.0 { (a / b).min(1.0) } else { 0.0 }).collect();
}

fn losses(st: &Stat, w: &mut World, risk: &Risk) {
    let mut due = vec![];
    for (i, t) in w.lanes.traffic.iter_mut().enumerate() {
        let i = i as u32;
        let mut s = risk.all.get(&i).copied().unwrap_or_default();
        for (_, x) in risk.some.get(&i).into_iter().flatten() { s.add(x); }
        (t.premium, t.lost, t.ransom) = (s.premium, s.lost * t.value, s.ransom * t.ships);
        if t.ransom > 0.0 { due.push((i, t.ransom)); }
    }
    let _ = st;
    for (i, sum) in due {
        let to = w.dangers(i).filter(|d| d.ransom > 0.0).find_map(|d| match (d.by, d.spot) {
            (Some(EntityRef::Country(c)), _) => Some(c),
            (Some(EntityRef::Region(r)), _) => Some(w.owner(r)),
            (Some(EntityRef::Gang(g)), _) => w.gangs.get(g.i()).map(|g| g.home),
            (_, LaneSpot::Node(n)) if n < w.network.regions => Some(w.owner(RegionId(n))),
            _ => None,
        });
        let mut pay: Vec<(CountryId, f64)> = vec![];
        for r in w.trade.routes.iter().filter(|r| r.load > 0.0 && r.edges.contains(&i)) { match pay.iter_mut().find(|p| p.0 == r.to) { Some(p) => p.1 += r.value, None => pay.push((r.to, r.value)) } }
        let all: f64 = pay.iter().map(|p| p.1).sum::<f64>().max(1e-9);
        let mut got = 0.0;
        for (c, v) in pay {
            let c = w.country_mut(c);
            let fx = c.econ.m.fx;
            let home = c.capital;
            let Some(a) = c.regions.iter().find(|r| r.id == home).and_then(|r| r.econ.small_acc) else { continue };
            got += c.econ.ledger.pay(a, c.econ.fx_dealer, sum * v / all * fx, Flow::Crime) / fx;
        }
        let Some(c) = to else { continue };
        let c = w.country_mut(c);
        if let Some(a) = c.econ.x.crime { c.econ.ledger.pay(c.econ.fx_dealer, a, got * c.econ.m.fx, Flow::Crime); }
    }
}

pub fn late(r: &Route) -> f64 { (0.5 * r.late).min(0.5).min(r.late) }

pub fn offshore(w: &World, i: u32) -> bool {
    let n = w.network.regions;
    let Some(e) = w.network.edges.get(i as usize).filter(|e| matches!(e.mode, Mode::PipelineOil | Mode::PipelineGas | Mode::Power) && e.a < n && e.b < n) else { return false };
    let coast = |x: u16| w.region(RegionId(x)).coastal;
    coast(e.a) && coast(e.b) && !w.network.edges.iter().any(|x| matches!(x.mode, Mode::Road | Mode::Rail) && ((x.a, x.b) == (e.a, e.b) || (x.b, x.a) == (e.a, e.b)))
}
pub fn repair(w: &World, i: u32) -> (f64, f64) {
    let Some(e) = w.network.edges.get(i as usize) else { return (1.0, 0.0) };
    match (e.mode, offshore(w, i)) {
        (Mode::Sea, _) => (8.0, 20.0 * e.capacity.min(400.0)),
        (Mode::PipelineOil | Mode::PipelineGas, true) => (6.5, 90.0),
        (Mode::Power, true) => (6.5, 110.0),
        (Mode::PipelineOil | Mode::PipelineGas, false) => (1.5, 15.0),
        (Mode::Power, false) => (3.0, 25.0),
        (Mode::Rail, _) => (3.0, 40.0),
        (Mode::Road, _) => (4.0, 60.0),
    }
}
pub fn mended(months: f64, hit: f64, left: f64) -> f64 { (hit / months).max(0.02).min(left) }
pub fn dues(w: &World, r: &Route) -> f64 { r.edges.iter().map(|e| w.network.edges[*e as usize].dues).sum::<f64>() / w.lanes.scale.max(0.1) }
pub fn collect(w: &mut World) {
    let mut now: BTreeMap<CountryId, f64> = BTreeMap::new();
    for r in w.trade.routes.iter().filter(|r| r.load > 0.0) {
        for e in &r.edges {
            let e = &w.network.edges[*e as usize];
            if e.dues <= 0.0 { continue; }
            if let Some(k) = e.keeper { *now.entry(w.region_loc[k.i()].0).or_default() += e.dues / w.lanes.scale.max(0.1) * r.load / 1e3 * WEEKS_PER_MONTH as f64; }
        }
    }
    let usd = |w: &World, c: CountryId| { let m = &w.country(c).econ.m; m.gdp / m.fx.max(1e-12) };
    if w.lanes.dues.is_empty() { w.lanes.dues = now.iter().map(|(c, v)| Dues { to: *c, now: *v, usual: *v, gdp: usd(w, *c) }).collect(); }
    for c in now.keys() { if !w.lanes.dues.iter().any(|d| d.to == *c) { let gdp = usd(w, *c); w.lanes.dues.push(Dues { to: *c, now: 0.0, usual: 0.0, gdp }); } }
    let list = w.lanes.dues.clone();
    for (k, d) in list.into_iter().enumerate() {
        let got = now.get(&d.to).copied().unwrap_or(0.0);
        w.lanes.dues[k].now = got;
        if !w.country(d.to).alive() { continue; }
        let more = got - d.usual * usd(w, d.to) / d.gdp.max(1e-9);
        let c = w.country_mut(d.to);
        let (gov, dealer, fx) = (c.econ.gov, c.econ.fx_dealer, c.econ.m.fx);
        let paid = if more >= 0.0 { c.econ.ledger.pay(dealer, gov, more * fx, Flow::Fee) } else { -c.econ.ledger.pay(gov, dealer, -more * fx, Flow::Fee) };
        c.econ.x.enter("canal_dues", paid, Flow::Fee);
        c.econ.x.month_exports += paid;
    }
}
fn hosts(w: &World, i: usize) -> Vec<CountryId> {
    let e = &w.network.edges[i];
    let mut v: Vec<CountryId> = [e.a, e.b].into_iter().filter(|x| *x < w.network.regions).map(|x| w.region_loc[x as usize].0).collect();
    v.dedup();
    v
}

pub fn mend(w: &mut World) {
    let n = w.network.regions;
    let lost: std::collections::BTreeSet<RegionId> = w.warfare.occupations.iter().map(|o| o.region).collect();
    let fire = w.fire(|_| true);
    let at_war = |a: CountryId, b: CountryId| w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a)));
    let mut left: BTreeMap<u32, f64> = BTreeMap::new();
    for x in &w.lanes.wounds { *left.entry(x.edge).or_default() += x.left; }
    let mut work: Vec<(usize, f64, f64)> = vec![];
    for (i, e) in w.network.edges.iter().enumerate().filter(|(_, e)| e.damage > 0.0) {
        let cut = w.warfare.cuts.get(&(i as u32)).copied().unwrap_or(0.0);
        let real = (e.damage - cut - fire.broken(e)).max(0.0);
        if real <= 1e-4 { continue; }
        let ends = hosts(w, i);
        if ends.is_empty() || [e.a, e.b].iter().any(|x| *x < n && lost.contains(&RegionId(*x))) { continue; }
        if let [a, b] = ends[..] && (at_war(a, b) || w.diplomacy.score(a, b) < -70.0) { continue; }
        let (months, cost) = repair(w, i as u32);
        let base: f64 = w.lanes.wounds.iter().filter(|x| x.edge == i as u32).map(|x| x.hit).sum::<f64>().max(real);
        work.push((i, mended(months, base, real), cost));
    }
    w.lanes.mended = 0.0;
    for (i, step, cost) in work {
        let ends = hosts(w, i);
        let mut paid = 0.0;
        for c in &ends {
            let c = w.country_mut(*c);
            let (fx, home, gov) = (c.econ.m.fx, c.capital, c.econ.gov);
            let bill = step * cost * fx / ends.len() as f64;
            let Some(a) = c.regions.iter().find(|r| r.id == home).and_then(|r| r.econ.small_acc) else { continue };
            paid += c.econ.ledger.pay(gov, a, bill, Flow::GovInvestment) / fx;
        }
        w.lanes.mended += paid;
        let share = (paid / (step * cost).max(1e-12)).clamp(0.3, 1.0);
        w.network.edges[i].damage = (w.network.edges[i].damage - step * share).max(0.0);
        let mut rest = step * share;
        for x in w.lanes.wounds.iter_mut().filter(|x| x.edge == i as u32) { let v = x.left.min(rest); x.left -= v; rest -= v; x.paid += paid / ends.len().max(1) as f64; x.cost = cost * x.hit; }
    }
    let edges = &w.network.edges;
    w.lanes.wounds.retain(|x| x.left > 1e-3 && edges.get(x.edge as usize).is_some_and(|e| e.damage > 1e-3));
}

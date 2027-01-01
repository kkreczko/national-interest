use crate::{lanes::{self, Risk}, net, stat::*};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeSet;

pub struct Bans { all: Vec<bool>, good: BTreeSet<(u16, u16, u16)>, n: usize, export: BTreeSet<(u16, u16)>, tech: Vec<bool>, free: Vec<bool>, rub: Vec<f64>, pub tariffs: Vec<Vec<(Option<u16>, Option<u16>, f64)>>, pub gates: Option<crate::frontier::Gates> }
impl Bans {
    pub fn new(d: &GameData, w: &World) -> Self {
        let n = w.countries.len();
        let mut b = Bans { all: vec![false; n * n], good: BTreeSet::new(), n, export: BTreeSet::new(), tech: vec![false; n * n], free: vec![false; n * n], rub: vec![0.0; n * n], tariffs: vec![vec![]; n], gates: crate::frontier::Gates::new(d, w) };
        let ctl = d.policy("export_controls");
        for c in &w.countries {
            for m in &c.measures {
                match &m.op {
                    LawOp::Embargo { country, good, on: true } => if let Some(k) = d.find_country(country) {
                        for (x, y) in [(c.id.0, k.0), (k.0, c.id.0)] { match good.as_ref().and_then(|g| d.find_good(g)) { Some(g) => { b.good.insert((x, y, g.0)); } None => b.all[x as usize * n + y as usize] = true } }
                    },
                    LawOp::Ban { subject, on: true, months, .. } if *months <= w.date.months_since(m.since) => if let Some(g) = d.find_good(subject) { b.export.insert((c.id.0, g.0)); },
                    LawOp::ExportBan { good, on: true } => if let Some(g) = d.find_good(good) { b.export.insert((c.id.0, g.0)); },
                    LawOp::Tariff { country, good, rate } => b.tariffs[c.id.i()].push((country.as_ref().and_then(|k| d.find_country(k)).map(|x| x.0), good.as_ref().and_then(|g| d.find_good(g)).map(|x| x.0), *rate)),
                    _ => {}
                }
            }
            let lim = -100.0 + 90.0 * c.policy(ctl);
            for k in 0..n { if k != c.id.i() && w.diplomacy.score(c.id, CountryId(k as u16)) < lim { b.tech[k * n + c.id.i()] = true; } }
            if c.in_bloc("EU") { for k in w.countries.iter().filter(|k| k.id != c.id && k.in_bloc("EU")) { b.free[c.id.i() * n + k.id.i()] = true; } }
        }
        let signed = |x: &CountryId| d.countries[x.i()].blocs.iter().any(|b| b == "EU");
        for t in &w.diplomacy.treaties {
            if matches!(t.kind, TreatyKind::FreeTrade | TreatyKind::CustomsUnion) { let shared = t.members.iter().filter(|x| signed(x)).count() >= 10; let out = |x: &CountryId| shared && signed(x) && !w.country(*x).in_bloc("EU"); for x in &t.members { for y in &t.members { if x != y && !out(x) && !out(y) { b.free[x.i() * n + y.i()] = true; } } } }
        }
        for (name, cost) in [("EU", 0.1), ("EAEU", 0.05), ("GCC", 0.04)] {
            let old: Vec<bool> = d.countries.iter().map(|c| c.blocs.iter().any(|k| k == name)).collect();
            let now: Vec<bool> = w.countries.iter().map(|c| c.in_bloc(name)).collect();
            if old == now { continue; }
            for x in 0..n { for y in 0..n { if x != y { let k = x * n + y; let gap = f64::from(u8::from(old[x] && old[y])) - f64::from(u8::from(now[x] && now[y])); b.rub[k] += cost * gap * if gap > 0.0 && b.free[k] { 0.5 } else { 1.0 }; } } }
        }
        for (x, y, _) in &w.diplomacy.broken { for (x, y) in [(x.i(), y.i()), (y.i(), x.i())] { b.rub[x * n + y] += 0.12; } }
        b
    }
    pub fn friction(&self, importer: usize, exporter: usize) -> f64 { self.rub[importer * self.n + exporter].clamp(-0.1, 0.4) }
    pub fn banned(&self, importer: usize, exporter: usize, g: usize) -> bool { self.all[importer * self.n + exporter] || self.export.contains(&(exporter as u16, g as u16)) || (!self.good.is_empty() && self.good.contains(&(importer as u16, exporter as u16, g as u16))) }
    pub fn tech(&self, importer: usize, exporter: usize) -> bool { self.tech[importer * self.n + exporter] }
    pub fn duty(&self, general: f64, importer: usize, exporter: usize, g: usize, food: bool) -> f64 {
        let base = if self.free[importer * self.n + exporter] { 0.0 } else if food { general * 1.6 } else { general };
        let special = self.tariffs[importer].iter().filter(|(c, t, _)| c.is_none_or(|c| c as usize == exporter) && t.is_none_or(|t| t as usize == g)).map(|x| x.2).fold(0.0, f64::max);
        base.max(special)
    }
}

pub fn find_route(routes: &[Route], from: CountryId, cargo: Cargo, to: CountryId) -> Option<usize> { routes.binary_search_by(|r| (r.from, r.cargo, r.to).cmp(&(from, cargo, to))).ok() }

struct Atlas<'a> { n: usize, at: Vec<u32>, deals: Vec<Vec<&'a Contract>> }
impl<'a> Atlas<'a> {
    fn new(w: &'a World) -> Self {
        let n = w.countries.len();
        let mut at = vec![u32::MAX; n * n * 5];
        for (i, r) in w.trade.routes.iter().enumerate() { at[(r.from.i() * n + r.to.i()) * 5 + r.cargo as usize] = i as u32; }
        let mut deals = vec![vec![]; n];
        for k in w.trade.contracts.iter().filter(|k| k.until > w.date) { deals[k.to.i()].push(k); }
        Atlas { n, at, deals }
    }
    fn route(&self, from: CountryId, cargo: Cargo, to: CountryId) -> Option<usize> { Some(self.at[(from.i() * self.n + to.i()) * 5 + cargo as usize]).filter(|i| *i != u32::MAX).map(|i| i as usize) }
    fn deal(&self, from: CountryId, to: CountryId, g: usize) -> Option<&Contract> { self.deals[to.i()].iter().find(|k| k.from == from && k.good.i() == g).copied() }
}

#[derive(Default)]
pub struct Way { pub open: f64, pub cost: f64, pub toll: f64, pub risk: f64, pub lost: f64, pub lng: f64, pub air: f64, pub main: Option<usize>, pub alt: Option<usize> }
fn pass(r: &Route, g: usize) -> f64 { r.open * (1.0 - r.stop) * (1.0 - lanes::late(r)) * r.held.iter().find(|h| h.0.i() == g).map_or(1.0, |h| 1.0 - h.1) }
pub fn way(st: &Stat, w: &World, from: CountryId, to: CountryId, g: usize) -> Way { way_by(st, w, from, to, g, |cargo| find_route(&w.trade.routes, from, cargo, to)) }
fn way_by(st: &Stat, w: &World, from: CountryId, to: CountryId, g: usize, find: impl Fn(Cargo) -> Option<usize>) -> Way {
    let Some(cargo) = st.cargo(g) else { return Way { open: 1.0, ..Default::default() } };
    let r = find(cargo);
    let get = |i: Option<usize>| i.map(|i| &w.trade.routes[i]).filter(|r| r.open > 0.0 && r.cost < 1e9);
    if cargo != Cargo::PipeGas {
        let sea = get(r).map_or(Way::default(), |x| Way { open: pass(x, g), cost: x.cost, toll: x.toll, risk: x.risk, lost: x.lost, ..Default::default() });
        let fly = if cargo == Cargo::General && sea.open < 0.98 && ![(from, to), (to, from)].iter().any(|(a, b)| w.borders.level(*a, *b, Lane::Air) == Bar::Closed) { st.fly[g] * lanes::sky(w, from) * lanes::sky(w, to) } else { 0.0 };
        let wing = (1.0 - sea.open).max(0.0) * fly;
        if wing <= 0.0 { return Way { main: r, ..sea }; }
        let open = sea.open + wing;
        let k = sea.open / open;
        return Way { open, cost: k * sea.cost + (1.0 - k) * lanes::AIR, toll: k * sea.toll, risk: k * sea.risk, lost: k * sea.lost, lng: 0.0, air: 1.0 - k, main: r, alt: None };
    }
    let sea = find(Cargo::Lng);
    let pipe = get(r).map_or((0.0, 0.0), |x| (pass(x, g), x.cost));
    let toll = get(r).map_or(0.0, |x| x.toll);
    let (a, b) = (&w.country(from).econ.x, &w.country(to).econ.x);
    let ship = get(sea).map_or((0.0, 0.0), |x| ((1.0 - pipe.0) * pass(x, g) * plants(a, b), x.cost));
    let open = pipe.0 + ship.0;
    let (risk, lost) = get(sea).map_or((0.0, 0.0), |x| if open > 0.0 { (x.risk * ship.0 / open, x.lost * ship.0 / open) } else { (0.0, 0.0) });
    Way { open, risk, lost, air: 0.0, cost: if open > 0.0 { (pipe.0 * pipe.1 + ship.0 * ship.1) / open } else { 0.0 }, toll: if open > 0.0 { toll * pipe.0 / open } else { 0.0 }, lng: if open > 0.0 { ship.0 / open } else { 0.0 }, main: r, alt: sea }
}

fn room(cap: f64, need: f64) -> f64 { if cap <= 0.0 { 0.0 } else if need <= cap { 1.0 } else { cap / need } }
fn plants(from: &EconX, to: &EconX) -> f64 { room(from.lng_out, from.lng_need[1]) * room(to.lng_in, to.lng_need[0]) }
fn untried(w: &World, from: &Country, to: &Country) -> bool { find_route(&w.trade.routes, from.id, Cargo::PipeGas, to.id).is_none() }

pub fn offer(st: &Stat, w: &World, e: usize, g: usize) -> f64 {
    if st.sigma[g] < 3.5 || st.sec[st.makers[g][0].0] != Sec::Mining { return 1.0; }
    let exp = &w.countries[e].econ;
    let own = exp.x.pd[g] / crate::money::invoice(exp, true).max(1e-12);
    (w.trade.world_price.get(g).copied().unwrap_or(1.0) / own.max(1e-9)).powf(0.7).clamp(0.5, 2.0)
}

pub fn landed(st: &Stat, w: &World, bans: &Bans, tariff: f64, c: usize, e: usize, g: usize, cost: f64, evade: bool) -> (f64, f64, f64) {
    let (imp, exp) = (&w.countries[c].econ, &w.countries[e].econ);
    let raw = st.sigma[g] >= 3.5;
    let fob = exp.x.pd[g] / crate::money::invoice(exp, raw) * crate::money::invoice(imp, raw) * if evade { 1.35 } else { offer(st, w, e, g) };
    let duty = if st.illegal[g] || evade { 0.0 } else { fob * bans.duty(tariff, c, e, g, st.food[g]) };
    let tonnes = if g == st.id.electricity { exp.x.gwh } else { st.tonnes[g] };
    (fob, duty, tonnes * cost * imp.x.haul * crate::growth::gain(&imp.x, crate::growth::Gain::Haul) / 1e6 * imp.m.fx * imp.price[st.id.freight].max(0.2 * imp.x.price0[st.id.freight] * imp.m.cpi) / imp.m.fx.max(1e-9))
}

fn sensitive(d: &GameData, g: usize) -> bool { matches!(d.goods[g].id.as_str(), "semiconductors" | "advanced_chips" | "chip_equipment" | "advanced_weapons" | "aircraft" | "robots" | "instruments" | "nuclear_fuel" | "drones" | "military_vehicles" | "warships" | "composites") }

pub struct Shipped { rise: Vec<f64>, bill: Vec<f64>, duty: Vec<f64>, freight: Vec<f64>, qty: Vec<f64>, by: Vec<(u16, u16, f64, f64, f64)>, routes: Vec<(usize, f64, f64)>, usd: f64, lng: Vec<(u16, f64)> }

pub fn ship(st: &Stat, d: &GameData, w: &mut World, bans: &Bans, frozen: bool) {
    let tariff = d.policy("tariff_general");
    let wr = &*w;
    let atlas = Atlas::new(wr);
    let res: Vec<Shipped> = (0..wr.countries.len()).into_par_iter().map(|c| {
        let mut s = Shipped { rise: vec![0.0; st.ng], bill: vec![0.0; st.ng], duty: vec![0.0; st.ng], freight: vec![0.0; st.ng], qty: vec![0.0; st.ng], by: vec![], routes: vec![], usd: 0.0, lng: vec![] };
        let me = &wr.countries[c];
        let t = me.policy(tariff);
        for g in 0..st.ng {
            for ((e, _), q) in wr.trade.shares[c][g].iter().zip(&wr.trade.plan[c][g]) {
                let q = *q as f64 * wr.country(*e).econ.x.ex_fill[g];
                if q <= 0.0 { continue; }
                let way = way_by(st, wr, *e, me.id, g, |k| atlas.route(*e, k, me.id));
                let evade = bans.banned(c, e.i(), g);
                let (fob, duty, freight) = landed(st, wr, bans, t, c, e.i(), g, way.cost, evade);
                let fob = atlas.deal(*e, me.id, g).map_or(fob, |k| fob * 0.3 + 0.7 * k.price * me.econ.m.fx);
                let kept = if st.illegal[g] { 1.0 - me.econ.x.shadow.interdiction } else { 1.0 - bans.friction(c, e.i()).max(0.0) };
                s.qty[g] += q * kept * (1.0 - way.lost);
                s.rise[g] += q * wr.country(*e).econ.x.lift.get(g).copied().unwrap_or(0.0);
                s.bill[g] += fob * q * (1.0 + way.toll);
                s.duty[g] += duty * q;
                s.freight[g] += (freight + way.risk * fob) * q;
                let usd = fob * q / me.econ.m.fx;
                let raw = st.sigma[g] >= 3.5;
                let seller = &wr.country(*e).econ;
                let kept = (seller.m.fx / crate::money::invoice(seller, raw) * crate::money::invoice(&me.econ, raw) / me.econ.m.fx).clamp(0.3, 3.0) * if evade { 1.0 } else { offer(st, wr, e.i(), g) };
                s.by.push((e.0, g as u16, q, usd, q * kept));
                if !st.illegal[g] { s.usd += usd * (1.0 + way.toll); }
                let load = if g == st.id.electricity { q * wr.country(*e).econ.x.gwh } else { q * st.tonnes[g] / 1000.0 };
                if let Some(r) = way.main { s.routes.push((r, load * (1.0 - way.lng - way.air), usd * (1.0 - way.lng - way.air))); }
                if let Some(r) = way.alt && way.lng > 0.0 { s.routes.push((r, load * way.lng, usd * way.lng)); s.lng.push((e.0, q * way.lng)); }
            }
        }
        s
    }).collect();
    let mut paid = vec![vec![0.0; st.ng]; w.countries.len()];
    for r in &mut w.trade.routes { r.load = 0.0; r.value = 0.0; }
    for (c, s) in res.into_iter().enumerate() {
        for (r, kt, usd) in &s.routes { let r = &mut w.trade.routes[*r]; r.load += kt; r.value += usd; }
        for (e, g, q, usd, worth) in &s.by { paid[*e as usize][*g as usize] += worth; if !st.illegal[*g as usize] { w.trade.flow[c][*e as usize] += *usd as f32; } let wp = &mut w.trade.world_value[*g as usize]; wp.0 += q; wp.1 += usd; }
        let one = w.countries[c].regions.len() == 1;
        let me = &mut w.countries[c];
        for g in 0..st.ng {
            let q = s.qty[g];
            let sent: f64 = q;
            if st.illegal[g] { me.econ.x.shadow.seized += s.bill[g] * me.econ.x.shadow.interdiction; }
            me.econ.x.import_qty[g] = q;
            me.econ.x.import_bill[g] = s.bill[g];
            me.econ.x.import_duty[g] = s.duty[g];
            me.econ.x.import_freight[g] = s.freight[g];
            if q > 0.0 && !frozen { let x = &mut me.econ.x; if x.rise.len() != st.ng { x.rise = vec![0.0; st.ng]; } x.rise[g] = 0.5 * x.rise[g] + 0.5 * s.rise[g] / q; }
            if q > 0.0 { let l = (s.bill[g] + s.duty[g] + s.freight[g]) / q; let x = &mut me.econ.x.landed[g]; *x = if *x > 0.0 { *x * 0.5 + l * 0.5 } else { l }; }
            if q > 0.0 && !frozen && !st.illegal[g] && let Some(p) = &mut me.why.prices { crate::why::land(p, st, g, crate::money::invoice(&me.econ, st.sigma[g] >= 3.5), s.bill[g] / q, s.duty[g] / q, s.freight[g] / q, me.econ.x.landed[g]); }
            if !frozen && me.why.on() && !st.illegal[g] { crate::why::flow(&mut me.why, st, g, 1, s.bill[g]); }
            if st.storable[g] && sent > 0.0 {
                me.econ.x.book.imported[g] += q;
                if one { me.regions[0].econ.stock[g] += q; } else {
                    let sum: f64 = me.regions.iter().map(|r| r.econ.demand[g] * (1.0 - r.damage)).sum();
                    let n = me.regions.len() as f64;
                    for r in &mut me.regions { r.econ.stock[g] += if sum > 0.0 { q * r.econ.demand[g] * (1.0 - r.damage) / sum } else { q / n }; }
                }
            }
        }
        me.econ.x.month_imports += s.usd * me.econ.m.fx;
        if !frozen && let Some(p) = &mut me.why.prices { crate::why::came(p, st, &s.by); }
    }
    for (e, qs) in paid.into_iter().enumerate() {
        let c = &mut w.countries[e];
        let (dealer, Some(m)) = (c.econ.fx_dealer, c.econ.x.merchant) else { continue };
        for (g, q) in qs.into_iter().enumerate() {
            if q <= 0.0 { continue; }
            let v = c.econ.ledger.pay(dealer, m, q * c.econ.x.pd[g], Flow::Export);
            c.econ.x.pool[g] += v;
            c.econ.x.ex_paid[g] = v;
            if !st.illegal[g] { c.econ.x.month_exports += v; if !frozen { crate::why::flow(&mut c.why, st, g, 0, v); } }
        }
    }
    load_network(w, frozen);
    crate::frontier::ration(w);
}

const BATCH: usize = 2048;
fn tally<T: Sync, const K: usize>(n: usize, list: &[T], add: impl Fn(&T, &mut [Vec<f64>; K]) + Sync) -> [Vec<f64>; K] {
    let parts: Vec<[Vec<f64>; K]> = list.par_chunks(BATCH).map(|v| { let mut out = std::array::from_fn(|_| vec![0.0; n]); for x in v { add(x, &mut out); } out }).collect();
    let mut sum: [Vec<f64>; K] = std::array::from_fn(|_| vec![0.0; n]);
    for p in parts { for (s, x) in sum.iter_mut().zip(p) { for (a, b) in s.iter_mut().zip(x) { *a += b; } } }
    sum
}

fn ration(w: &World, own: &[f64], asked: Vec<f64>) -> Vec<f64> {
    let edges = &w.network.edges;
    let n = edges.len();
    let room: Vec<f64> = edges.iter().zip(own).enumerate().map(|(i, (e, o))| {
        let all = net::limit(e) / (1.0 - lanes::siege(w, i as u32));
        (all - o).max(0.2 * all)
    }).chain(edges.iter().enumerate().map(|(i, e)| net::limit(e) * net::tank(w, i))).collect();
    let mut part = vec![1.0f64; 2 * n];
    let put = |use_: &mut Vec<f64>, r: &Route, kt: f64| { if kt == 0.0 { return; } let gwh = if r.cargo == Cargo::Liquid { 11.63 } else { 14.5 }; for e in &r.edges { use_[net::slot(w, r.cargo, *e)] += net::edge_flow(edges[*e as usize].mode, kt, gwh); } };
    let full: Vec<bool> = asked.iter().zip(&room).map(|(a, c)| a > c).collect();
    let held: Vec<&Route> = w.trade.routes.par_iter().filter(|r| r.load > 0.0 && r.edges.iter().any(|e| full[net::slot(w, r.cargo, *e)])).collect();
    let mut base = asked.clone();
    let [gone] = tally(2 * n, &held, |r, [v]| put(v, r, net::wanted(r)));
    for (b, x) in base.iter_mut().zip(gone) { *b = (*b - x).max(0.0); }
    for k in 0..3 {
        let mut use_ = if k == 0 { asked.clone() } else { base.clone() };
        if k > 0 { let [more] = tally(2 * n, &held, |r, [v]| put(v, r, net::wanted(r) * r.edges.iter().map(|e| part[net::slot(w, r.cargo, *e)]).fold(1.0, f64::min))); for (a, b) in use_.iter_mut().zip(more) { *a += b; } }
        for ((p, u), c) in part.iter_mut().zip(use_).zip(&room) { if u > 0.0 { *p = (p.max(1e-3) * c / u).min(1.0); } else if *c <= 0.0 { *p = 0.0; } }
    }
    part
}

pub(crate) fn load_network(w: &mut World, frozen: bool) {
    let count = w.network.edges.len();
    let wr = &*w;
    let [mut use_, asked] = tally(2 * count, &wr.trade.routes, |r, [now, full]| {
        if r.load <= 0.0 { return; }
        let gwh = match r.cargo { Cargo::Liquid => 11.63, _ => 14.5 };
        let more = net::wanted(r) / r.load;
        for e in &r.edges { let x = net::edge_flow(wr.network.edges[*e as usize].mode, r.load, gwh); now[*e as usize] += x; full[net::slot(wr, r.cargo, *e)] += x * more; }
    });
    use_.truncate(count);
    let n = w.network.regions as usize;
    let mut cap = vec![0.0; n];
    for e in &w.network.edges { if matches!(e.mode, Mode::Road | Mode::Rail) { for x in [e.a, e.b] { if (x as usize) < n { cap[x as usize] += e.capacity * net::usable(e); } } } }
    let ship: Vec<f64> = (0..n).map(|r| { let s = w.region(RegionId(r as u16)).econ.shipped; (s[0] + s[1]) * WEEKS_PER_YEAR / 1000.0 }).collect();
    let mut own = vec![0.0; w.network.edges.len()];
    for (i, e) in w.network.edges.iter().enumerate() {
        if matches!(e.mode, Mode::Road | Mode::Rail) { for x in [e.a, e.b] { let x = x as usize; if x < n && cap[x] > 0.0 { own[i] += 0.5 * ship[x] * e.capacity * net::usable(e) / cap[x]; } } }
    }
    for (u, o) in use_.iter_mut().zip(&own) { *u += o; }
    for (e, u) in w.network.edges.iter_mut().zip(use_) { let l = if e.capacity > 0.0 { u / e.capacity } else { 0.0 }; e.load += (l - e.load) * 0.5; }
    if frozen { return; }
    lanes::queue(w, 365.0 / WEEKS_PER_YEAR);
    let part = ration(w, &own, asked);
    let edges = &w.network.edges;
    let n = edges.len();
    let queue = &w.lanes.queue;
    let regions = w.network.regions;
    let rate = [w.lanes.fleets[0].rate, w.lanes.fleets[1].rate];
    w.trade.routes.par_iter_mut().for_each(|r| {
        r.late = (r.late - lanes::late(r)).max(0.0);
        if r.edges.is_empty() { return; }
        let (mut open, mut cost) = (1.0f64, 0.0);
        for i in &r.edges {
            let e = &edges[*i as usize];
            let u = net::usable(e);
            open = open.min(if u <= 0.0 { 0.0 } else { part[if r.cargo == Cargo::Liquid && matches!(e.mode, Mode::Road | Mode::Rail) { *i as usize + n } else { *i as usize }].max(0.02) });
            cost += net::edge_cost(r.cargo, e, regions).unwrap_or(0.0) * if e.mode == Mode::Sea { rate[lanes::class(r.cargo)] } else { 1.0 } * (1.0 + 1.2 * (e.load / u.max(0.05) - 0.9).clamp(0.0, 1.8)) + lanes::demurrage(queue.get(*i as usize).copied().unwrap_or(0.0));
        }
        r.open = if open <= 0.0 { 0.0 } else { r.open + (open - r.open) * 0.35 };
        r.cost = cost;
    });
}

pub fn order(st: &Stat, d: &GameData, w: &mut World, bans: &Bans, choose: bool) {
    if choose { choose_suppliers(st, d, w, bans); }
    let wr = &*w;
    let atlas = Atlas::new(wr);
    let mut plans: Vec<(Vec<Vec<f32>>, f64, Vec<(usize, usize, f64)>)> = (0..wr.countries.len()).into_par_iter().map(|c| {
        let me = &wr.countries[c];
        let mut lng = 0.0;
        let mut asked = vec![];
        let p = (0..st.ng).map(|g| {
            let q = me.econ.x.order[g];
            wr.trade.shares[c][g].iter().enumerate().map(|(k, (e, s))| {
                if q <= 0.0 { return 0.0; }
                let way = way_by(st, wr, *e, me.id, g, |k| atlas.route(*e, k, me.id));
                let mut o = q * *s as f64 * if st.roaming[g] { (1.0 - me.econ.x.felt().borders) * (1.0 - wr.country(*e).econ.x.felt().borders) } else { 1.0 };
                if let Some(k) = atlas.deal(*e, me.id, g) { o = o.max(k.weekly); }
                if bans.banned(c, e.i(), g) { o = o.min(q * *s as f64 * evasion(wr, *e)); }
                if way.alt.is_some_and(|r| wr.trade.routes[r].cost < 1e9) && me.econ.x.lng_in > 0.0 && wr.country(*e).econ.x.lng_out > 0.0 {
                    let pipe = way.main.map_or(0.0, |r| if wr.trade.routes[r].cost < 1e9 { pass(&wr.trade.routes[r], g) } else { 0.0 });
                    lng += o * (1.0 - pipe);
                    asked.push((k, e.i(), o * (1.0 - pipe)));
                    return (o * pipe) as f32;
                }
                (o * way.open) as f32
            }).collect::<Vec<f32>>()
        }).collect();
        (p, lng, asked)
    }).collect();
    let wanted = berth(st, w, &mut plans);
    outbid(st, w, &mut plans);
    let plans = plans;
    let mut orders = vec![vec![0.0; st.ng]; w.countries.len()];
    for (c, (p, _, _)) in plans.iter().enumerate() {
        for g in 0..st.ng { for ((e, _), q) in w.trade.shares[c][g].iter().zip(&p[g]) { orders[e.i()][g] += *q as f64; } }
    }
    for (c, (o, n)) in w.countries.iter_mut().zip(orders.into_iter().zip(wanted)) { c.econ.x.ex_order = o; c.econ.x.lng_need[1] = n; }
    w.trade.plan = plans.into_iter().enumerate().map(|(c, (p, lng, _))| { w.countries[c].econ.x.lng_need[0] = lng; p }).collect();
}

fn berth(st: &Stat, w: &World, plans: &mut [(Vec<Vec<f32>>, f64, Vec<(usize, usize, f64)>)]) -> Vec<f64> {
    let g = st.id.gas;
    let landed: Vec<f64> = plans.iter().zip(&w.countries).map(|(p, c)| room(c.econ.x.lng_in, p.1)).collect();
    let mut wanted = vec![0.0; w.countries.len()];
    for (p, k) in plans.iter().zip(&landed) { for (_, e, q) in &p.2 { wanted[*e] += q * k; } }
    for (c, p) in plans.iter_mut().enumerate() {
        for (n, e, q) in &p.2 {
            let sea = find_route(&w.trade.routes, w.countries[*e].id, Cargo::Lng, w.countries[c].id).map_or(0.0, |r| pass(&w.trade.routes[r], g));
            p.0[g][*n] += (q * landed[c] * room(w.countries[*e].econ.x.lng_out, wanted[*e]) * sea) as f32;
        }
    }
    wanted
}

const LINKED: f64 = 0.1;
const REVIEW: i32 = 3;
pub fn parity(st: &Stat, w: &mut World) {
    let raw: Vec<bool> = (0..st.ng).map(|g| st.sigma[g] >= 3.5 && st.storable[g] && !st.illegal[g] && g != st.id.gas).collect();
    let link = |c: &Country, g: usize| { let x = &c.econ.x; ((x.import_qty[g] + x.ex_out[g]) / (x.dem[g] + x.dem_ex[g]).max(1e-9) / LINKED).min(1.0) };
    let world: Vec<f64> = (0..st.ng).map(|g| {
        if !raw[g] { return 0.0; }
        let (a, b) = w.countries.iter().fold((0.0, 0.0), |s, c| { let k = link(c, g) * c.econ.x.dem[g]; (s.0 + k * crate::week::premium(st, &c.econ.x, g), s.1 + k) });
        if b > 0.0 { a / b } else { 0.0 }
    }).collect();
    for c in &mut w.countries {
        let v = (0..st.ng).map(|g| if raw[g] { let own = crate::week::premium(st, &c.econ.x, g); own + link(c, g) * (world[g] - own) } else { -1.0 }).collect();
        c.econ.x.parity = v;
    }
}

fn outbid<T: Sync + Send>(st: &Stat, w: &World, plans: &mut [(Vec<Vec<f32>>, f64, T)]) {
    let bid: Vec<Vec<f64>> = w.countries.par_iter().map(|c| (0..st.ng).map(|g| c.econ.price[g] / c.econ.m.fx.max(1e-12) * c.econ.x.parity.get(g).map_or(1.0, |v| if *v >= 0.0 { (crate::week::premium(st, &c.econ.x, g) - v).max(0.0).exp() } else { 1.0 })).collect()).collect();
    let seen = &*plans;
    let sums: Vec<Vec<(f64, f64)>> = (0..st.ng).into_par_iter().map(|g| {
        if !st.storable[g] || st.illegal[g] { return vec![]; }
        let tight: Vec<bool> = w.countries.iter().map(|c| c.econ.x.ex_order[g] > 1e-9 && c.econ.x.ex_fill[g] < 0.97).collect();
        if !tight.iter().any(|t| *t) { return vec![]; }
        let mut sum = vec![(0.0, 0.0); w.countries.len()];
        for (c, p) in seen.iter().enumerate() { for ((e, _), q) in w.trade.shares[c][g].iter().zip(&p.0[g]) { if tight[e.i()] { sum[e.i()].0 += *q as f64; sum[e.i()].1 += *q as f64 * bid[c][g]; } } }
        sum
    }).collect();
    plans.par_iter_mut().enumerate().for_each(|(c, p)| {
        for (g, sum) in sums.iter().enumerate().filter(|x| !x.1.is_empty()) {
            for ((e, _), q) in w.trade.shares[c][g].iter().zip(&mut p.0[g]) {
                let (all, paid) = sum[e.i()];
                if paid <= 0.0 { continue; }
                *q *= (bid[c][g] * all / paid).clamp(0.25, 1.0 / w.countries[e.i()].econ.x.ex_fill[g].max(0.25)) as f32;
            }
        }
    });
}

pub fn evasion(w: &World, e: CountryId) -> f64 { 0.02 + 0.08 * w.country(e).econ.x.shadow.transit }

#[derive(serde::Deserialize)]
struct Habit { pace: f64, pace_raw: f64, leave: f64, leave_below: f64, doubt: f64 }
fn habit(d: &GameData) -> &'static Habit { d.table(|d| crate::tables::read(d, "suppliers")) }

#[allow(clippy::too_many_arguments)]
pub fn score(st: &Stat, d: &GameData, w: &World, bans: &Bans, tariff: f64, c: usize, e: usize, g: usize, pref: f64) -> f64 {
    let (me, them) = (&w.countries[c], &w.countries[e]);
    let way = way(st, w, them.id, me.id, g);
    let evade = bans.banned(c, e, g);
    let (a, b, f) = landed(st, w, bans, tariff, c, e, g, way.cost, evade);
    let x = &them.econ.x;
    let rel = w.diplomacy.rel(me.id, them.id);
    let mut s = pref * ((a * (1.0 + way.toll + way.risk) * (-x.chase.worth).exp() + b + f) / (1.0 - bans.friction(c, e)) / me.econ.m.fx).max(1e-3).powf(-st.sigma[g]) * x.knowhow[st.makers[g][0].0].powf(1.5) * x.range.max(0.01) * (0.006 * (rel.score - rel.base)).exp() * (0.02 + 0.98 * way.open) * (1.0 - habit(d).doubt * (1.0 - x.ex_fill[g]));
    if g == st.id.gas && way.open <= 0.0 && !untried(w, them, me) { return 0.0; }
    if let Some(k) = &bans.gates { s *= k.factor(st, c, e, g); }
    if evade { s *= evasion(w, them.id); }
    if bans.tech(c, e) && sensitive(d, g) { s *= 0.15; }
    s
}

pub fn able(st: &Stat, c: &Country) -> Vec<f64> {
    let x = &c.econ.x;
    crate::month::capacity(st, c).iter().enumerate().map(|(g, cap)| {
        let home = x.dem[g] + x.dem_ex[g];
        let store = if st.storable[g] { (c.regions.iter().map(|r| r.econ.stock[g]).sum::<f64>() - home * (1.0 + st.cover[g])).max(0.0) } else { 0.0 };
        (cap - home * (1.0 - x.mu[g])).max(0.0).max(x.ex_out[g]) + store
    }).collect()
}

pub fn split(wish: &[f64], most: &[f64]) -> Vec<f64> {
    let mut full = vec![false; wish.len()];
    loop {
        let left = 1.0 - most.iter().zip(&full).filter(|v| *v.1).map(|v| v.0).sum::<f64>();
        let sum: f64 = wish.iter().zip(&full).filter(|v| !*v.1).map(|v| v.0).sum();
        let part = |i: usize| if full[i] { most[i] } else if sum > 0.0 { wish[i] / sum * left.max(0.0) } else { 0.0 };
        let over: Vec<usize> = (0..wish.len()).filter(|i| !full[*i] && part(*i) > most[*i]).collect();
        if over.is_empty() { return (0..wish.len()).map(part).collect(); }
        for i in over { full[i] = true; }
    }
}

fn choose_suppliers(st: &Stat, d: &GameData, w: &mut World, bans: &Bans) {
    let n = w.countries.len();
    let top: Vec<Vec<(usize, f64)>> = (0..st.ng).into_par_iter().map(|g| {
        let mut v: Vec<(usize, f64)> = w.countries.iter().enumerate().map(|(i, c)| (i, c.econ.x.ex_out[g] * (1.0 + (c.econ.x.ex_fill[g] - 0.9).max(-0.5)))).filter(|x| x.1 > 0.0).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(8);
        let s: f64 = v.iter().map(|x| x.1).sum();
        v.iter_mut().for_each(|x| x.1 /= s.max(1e-12));
        v
    }).collect();
    let (tariff, habit) = (d.policy("tariff_general"), habit(d));
    let wr = &*w;
    let shown: Vec<Vec<f64>> = wr.countries.par_iter().map(|c| able(st, c)).collect();
    type Out = (Vec<Vec<(CountryId, f32)>>, Vec<Vec<(CountryId, f32)>>, bool);
    let new: Vec<Out> = (0..n).into_par_iter().map(|c| {
        let me = &wr.countries[c];
        let mut added = false;
        let (mut shares, mut prefs) = (wr.trade.shares[c].clone(), wr.trade.pref[c].clone());
        for g in 0..st.ng {
            if shares[g].is_empty() { continue; }
            let t = me.policy(tariff);
            let score = |e: usize, pref: f64| -> f64 { score(st, d, wr, bans, t, c, e, g, pref) };
            let base: f64 = prefs[g].iter().map(|p| p.1 as f64).sum();
            let mut tgt: Vec<f64> = prefs[g].iter().map(|p| score(p.0.i(), p.1 as f64)).collect();
            let mut sum: f64 = tgt.iter().sum();
            let healthy: f64 = base * me.econ.x.import_ref[g].max(1e-9).powf(-st.sigma[g]);
            if sum < 0.7 * healthy && prefs[g].len() < 60 {
                for (e, s) in &top[g] {
                    if *e == c || prefs[g].iter().any(|p| p.0.i() == *e) || prefs[g].len() >= 60 { continue; }
                    let p = 0.12 * base * s;
                    if score(*e, p) < 0.01 * sum { continue; }
                    prefs[g].push((CountryId(*e as u16), p as f32));
                    shares[g].push((CountryId(*e as u16), 0.0));
                    let v = score(*e, p);
                    tgt.push(v);
                    sum += v;
                    added = true;
                }
            }
            if sum <= 0.0 { continue; }
            let speed = if st.sigma[g] >= 3.5 { habit.pace_raw } else { habit.pace };
            let most: Vec<f64> = shares[g].iter().map(|s| { let (asked, able) = (wr.country(s.0).econ.x.ex_order[g], shown[s.0.i()][g]); let room = if g == st.id.gas && way(st, wr, s.0, me.id, g).lng > 0.5 { plants(&wr.country(s.0).econ.x, &me.econ.x) } else { 1.0 }; if asked > able || room < 1.0 { s.1 as f64 * (able / asked.max(1e-12)).min(room) } else { f64::INFINITY } }).collect();
            for (s, to) in shares[g].iter_mut().zip(split(&tgt, &most)) { let k = if to < habit.leave_below * s.1 as f64 { habit.leave } else { speed }; s.1 += ((to - s.1 as f64) * k) as f32; }
            let z: f32 = shares[g].iter().map(|s| s.1).sum();
            if z > 0.0 { shares[g].iter_mut().for_each(|s| s.1 /= z); }
            for (p, s) in prefs[g].iter_mut().zip(&shares[g]) { p.1 += ((s.1 as f64 * base * 0.5 + p.1 as f64 * 0.5 - p.1 as f64) * 0.01) as f32; }
        }
        (shares, prefs, added)
    }).collect();
    let mut added = false;
    let (mut s, mut p) = (vec![], vec![]);
    for (a, b, c) in new { s.push(a); p.push(b); added |= c; }
    w.trade.shares = s;
    w.trade.pref = p;
    lanes::month(w);
    w.lanes.dark = (0..w.countries.len()).map(|e| (0..w.countries.len()).any(|c| c != e && bans.banned(c, e, st.id.crude) && !bans.export.contains(&(e as u16, st.id.crude as u16)))).collect();
    let risk = Risk::new(w);
    let choked = w.trade.routes.iter().any(|r| r.load > 0.0 && r.open < 0.9 && !r.edges.is_empty());
    let now = risk.stamp(w);
    let shaken = now != w.lanes.stamp;
    w.lanes.stamp = now;
    let scope = if shaken || choked && w.date.0 % REVIEW == 0 { Some(net::Scope::All) } else { net::scope(w).or_else(|| added.then(|| net::Scope::Hurt(vec![false; w.network.edges.len()]))) };
    if let Some(scope) = scope { net::reroute(st, w, scope, &risk); }
    lanes::assess(st, w, &risk);
}

pub fn bilateral(st: &Stat, d: &GameData, w: &World, s: &mut [crate::calib::Solved]) {
    let n = s.len();
    let pos: Vec<(f64, f64)> = w.countries.iter().map(|c| { let g: f64 = c.regions.iter().map(|r| d.regions[r.id.i()].gdp_share).sum::<f64>().max(1e-9); c.regions.iter().fold((0.0, 0.0), |a, r| { let k = d.regions[r.id.i()].gdp_share / g; (a.0 + r.lat * k, a.1 + r.lon * k) }) }).collect();
    let km = |a: usize, b: usize| { let (p, q) = (pos[a], pos[b]); let (la, lb) = (p.0.to_radians(), q.0.to_radians()); let h = ((la - lb) / 2.0).sin().powi(2) + la.cos() * lb.cos() * ((p.1 - q.1).to_radians() / 2.0).sin().powi(2); 12742.0 * h.sqrt().min(1.0).asin() };
    let bans = Bans::new(d, w);
    let link = |cargo: Cargo| -> Vec<bool> {
        let nodes = w.network.edges.iter().map(|e| e.a.max(e.b) as usize + 1).max().unwrap_or(0).max(w.network.regions as usize);
        let mut root: Vec<usize> = (0..nodes).collect();
        fn find(r: &mut Vec<usize>, x: usize) -> usize { let mut x = x; while r[x] != x { r[x] = r[r[x]]; x = r[x]; } x }
        let mut touched = vec![false; nodes];
        for e in &w.network.edges { if net::usable(e) > 0.05 && net::edge_cost(cargo, e, w.network.regions).is_some() { let (a, b) = (find(&mut root, e.a as usize), find(&mut root, e.b as usize)); root[a] = b; touched[e.a as usize] = true; touched[e.b as usize] = true; } }
        let comp: Vec<BTreeSet<usize>> = w.countries.iter().map(|c| c.regions.iter().filter(|r| touched[r.id.i()]).map(|r| find(&mut root, r.id.i())).collect()).collect();
        (0..n * n).map(|k| !comp[k / n].is_disjoint(&comp[k % n])).collect()
    };
    let (gas, ships, power) = (crate::gas::ways(d), link(Cargo::Lng), link(Cargo::Power));
    let near: Vec<f64> = (0..n * n).map(|k| km(k / n, k % n)).collect();
    let known: Vec<(usize, usize, f64)> = d.extra("economy/partners.json").and_then(|v| v[d.start.to_string()].as_object().cloned()).into_iter().flatten().filter_map(|(c, v)| Some((d.find_country(&c)?, v))).flat_map(|(c, v)| v.as_object().cloned().unwrap_or_default().into_iter().filter_map(move |(e, q)| Some((c.i(), d.find_country(&e)?.i(), q.as_f64()?)))).collect();
    let mut lean = vec![1.0; n * n];
    let passes = if known.is_empty() { 1 } else { 5 };
    let mut tables = vec![];
    for pass in 0..passes {
        tables = spread(st, d, w, s, &near, gas, &ships, &power, &bans, &lean);
        if pass + 1 == passes { break; }
        for c in known.iter().map(|k| k.0).collect::<BTreeSet<_>>() {
            let mut got = vec![0.0; n];
            for g in (0..st.ng).filter(|g| st.storable[*g]) { for (e, q) in &tables[g][c] { got[e.i()] += s[c].m[g] * *q as f64; } }
            let all: f64 = got.iter().sum::<f64>().max(1e-9);
            for (_, e, q) in known.iter().filter(|k| k.0 == c) { let v = &mut lean[c * n + e]; *v = (*v * (q / (got[*e] / all).max(1e-4)).powf(1.2).clamp(0.2, 5.0)).clamp(0.05, 25.0); }
        }
    }
    for (g, t) in tables.into_iter().enumerate() { for (c, v) in t.into_iter().enumerate() { s[c].shares[g] = v; } }
}

#[allow(clippy::too_many_arguments)]
fn spread(st: &Stat, d: &GameData, w: &World, s: &[crate::calib::Solved], near: &[f64], gas: &crate::gas::Ways, ships: &[bool], power: &[bool], bans: &Bans, lean: &[f64]) -> Vec<Vec<Vec<(CountryId, f32)>>> {
    let n = s.len();
    let shipped = |e: usize, c: usize| ships[c * n + e] && gas.shipped(e, c);
    (0..st.ng).into_par_iter().map(|g| {
        let gamma = if g == st.id.electricity { 2.0 } else if g == st.id.gas { 1.3 } else if !st.storable[g] { 0.7 } else if st.sigma[g] >= 5.0 { 0.75 } else { 1.3 };
        let mut a: Vec<Vec<f64>> = (0..n).map(|c| (0..n).map(|e| {
            if c == e || s[e].e[g] <= 0.0 || s[c].m[g] <= 0.0 { return 0.0; }
            let km = if g == st.id.gas && gas.piped(c, e) { gas.along(e, c).unwrap_or(near[c * n + e]) } else { near[c * n + e] };
            let mut k = s[e].e[g] * (km + 300.0).powf(-gamma) * if g == st.id.gas { 1.0 } else { lean[c * n + e] };
            let (x, y) = (&w.countries[c], &w.countries[e]);
            for (b, f) in [("EU", 1.7), ("EAEU", 2.0), ("GCC", 1.4)] { if x.in_bloc(b) && y.in_bloc(b) { k *= f; } }
            k *= (w.diplomacy.score(x.id, y.id) * 0.012).exp();
            if bans.banned(c, e, g) { k *= 0.02; }
            if bans.tech(c, e) && sensitive(d, g) { k *= 0.15; }
            if g == st.id.gas { k *= if gas.piped(c, e) { 5.0 } else if shipped(e, c) { 1.0 } else { 0.0 }; }
            if g == st.id.electricity { k *= if power[c * n + e] { 1.0 } else { 1e-4 }; }
            k
        }).collect()).collect();
        for round in 0..44 {
            for c in 0..n { let t: f64 = a[c].iter().sum(); if t > 0.0 { let k = s[c].m[g] / t; a[c].iter_mut().for_each(|x| *x *= k); } }
            for e in 0..n { let t: f64 = (0..n).map(|c| a[c][e]).sum(); if t > 0.0 { let k = (s[e].e[g] / t).clamp(0.02, 50.0); for row in a.iter_mut() { row[e] *= k; } } }
            if g == st.id.gas {
                let most = |all: f64, room: f64| if all > room { room / all } else { 1.0 };
                for e in 0..n { let k = most((0..n).filter(|c| shipped(e, *c)).map(|c| a[c][e]).sum(), gas.sells[e]); if k < 1.0 { for c in (0..n).filter(|c| shipped(e, *c)) { a[c][e] *= k; } } }
                for c in 0..n { let k = most((0..n).filter(|e| shipped(*e, c)).map(|e| a[c][e]).sum(), gas.lands[c]); if k < 1.0 { for e in (0..n).filter(|e| shipped(*e, c)) { a[c][e] *= k; } } }
            }
            if round == 14 {
                let mut keep = vec![false; n * n];
                for c in 0..n {
                    let mut v: Vec<usize> = (0..n).filter(|e| a[c][*e] > 0.0).collect();
                    v.sort_by(|x, y| a[c][*y].total_cmp(&a[c][*x]).then(x.cmp(y)));
                    let sum: f64 = a[c].iter().sum();
                    for (k, e) in v.into_iter().enumerate().take(12) { if k == 0 || a[c][e] > 0.004 * sum { keep[c * n + e] = true; } }
                }
                for e in 0..n {
                    let mut v: Vec<usize> = (0..n).filter(|c| a[*c][e] > 0.0).collect();
                    v.sort_by(|x, y| a[*y][e].total_cmp(&a[*x][e]).then(x.cmp(y)));
                    for c in v.into_iter().take(7) { keep[c * n + e] = true; }
                }
                for c in 0..n { for e in 0..n { if !keep[c * n + e] { a[c][e] = 0.0; } } }
            }
        }
        a.into_iter().map(|row| { let t: f64 = row.iter().sum(); let mut v: Vec<(CountryId, f32)> = row.iter().enumerate().filter(|x| *x.1 > 0.0).map(|(e, x)| (CountryId(e as u16), (x / t) as f32)).collect(); v.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0))); v }).collect()
    }).collect()
}

pub fn reachable(st: &Stat, w: &mut World) {
    let wr = &*w;
    let kept: Vec<Vec<Option<Vec<f64>>>> = (0..wr.countries.len()).into_par_iter().map(|c| (0..st.ng).map(|g| {
        let to = CountryId(c as u16);
        let part: Vec<f64> = wr.trade.shares[c][g].iter().map(|(from, q)| if way(st, wr, *from, to, g).open > 0.0 { f64::from(*q) } else { 0.0 }).collect();
        let (all, whole) = (part.iter().sum::<f64>(), wr.trade.shares[c][g].iter().map(|v| f64::from(v.1)).sum::<f64>());
        (all > 1e-6 && all < whole - 1e-6).then(|| part.into_iter().map(|q| q * whole / all).collect())
    }).collect()).collect();
    for (c, goods) in kept.into_iter().enumerate() {
        for (g, part) in goods.into_iter().enumerate() {
            let Some(part) = part else { continue };
            let sum: f64 = w.trade.plan[c][g].iter().map(|q| f64::from(*q)).sum();
            let whole: f64 = part.iter().sum();
            for (n, q) in part.iter().enumerate() {
                w.trade.shares[c][g][n].1 = *q as f32;
                w.trade.pref[c][g][n].1 = *q as f32;
                w.trade.plan[c][g][n] = (sum * q / whole.max(1e-12)) as f32;
            }
        }
    }
}

pub fn variety(st: &Stat, w: &mut World) {
    for c in &mut w.countries {
        let x = &mut c.econ.x;
        let size = if x.tfp_index > 0.0 { x.tfp_index } else { 1.0 } * x.labor_force;
        if x.force0 <= 0.0 || x.range <= 0.0 { x.range = 1.0; x.force0 = size / (1.0 + x.rate_gap.clamp(-0.03, 0.12)); }
        if size > 0.0 && x.force0 > 0.0 { x.range += ((size / x.force0).clamp(0.05, 20.0) - x.range) / 12.0; }
    }
    let wr = &*w;
    let v: Vec<Vec<f64>> = (0..wr.countries.len()).into_par_iter().map(|c| (0..st.ng).map(|g| {
        let (mut a, mut b) = (0.0, 0.0);
        for (e, s) in &wr.trade.shares[c][g] { a += *s as f64 * wr.countries[e.i()].econ.x.range; b += *s as f64; }
        if b > 0.0 { a / b } else { 1.0 }
    }).collect()).collect();
    for (c, v) in w.countries.iter_mut().zip(v) { c.econ.x.rivals = v; }
}

pub fn anchor(st: &Stat, d: &GameData, w: &mut World, bans: &Bans) {
    let tariff = d.policy("tariff_general");
    let wr = &*w;
    let out: Vec<(Vec<Vec<(CountryId, f32)>>, Vec<f64>)> = (0..wr.countries.len()).into_par_iter().map(|c| {
        let me = &wr.countries[c];
        let mut refs = vec![1.0; st.ng];
        let v = (0..st.ng).map(|g| {
            let raw: Vec<(CountryId, f64)> = wr.trade.shares[c][g].iter().map(|(e, s)| (*e, *s as f64 / score(st, d, wr, bans, me.policy(tariff), c, e.i(), g, 1.0).max(1e-9))).collect();
            let sum: f64 = raw.iter().map(|r| r.1).sum();
            if sum > 0.0 { refs[g] = sum.powf(1.0 / st.sigma[g]); }
            raw.into_iter().map(|(e, v)| (e, v as f32)).collect()
        }).collect();
        (v, refs)
    }).collect();
    for (c, (v, r)) in out.into_iter().enumerate() { w.trade.pref[c] = v; w.countries[c].econ.x.import_ref = r; }
}

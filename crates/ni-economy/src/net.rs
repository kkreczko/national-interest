use crate::{lanes::{self, Risk}, stat::Stat};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::{cmp::Reverse, collections::BinaryHeap};

fn tariff(cargo: Cargo, mode: Mode) -> Option<(f64, f64)> {
    Some(match (cargo, mode) {
        (Cargo::General, Mode::Road) => (0.07, 0.0), (Cargo::General, Mode::Rail) => (0.03, 3.0), (Cargo::General, Mode::Sea) => (0.004, 8.0),
        (Cargo::Liquid, Mode::PipelineOil) => (0.008, 0.0), (Cargo::Liquid, Mode::Sea) => (0.004, 4.0), (Cargo::Liquid, Mode::Rail) => (0.035, 3.0), (Cargo::Liquid, Mode::Road) => (0.1, 0.0),
        (Cargo::PipeGas, Mode::PipelineGas) => (0.015, 0.0), (Cargo::Lng, Mode::Sea) => (0.008, 60.0), (Cargo::Power, Mode::Power) => (8.5, 0.0),
        _ => return None,
    })
}
pub fn edge_cost(cargo: Cargo, e: &Edge, regions: u16) -> Option<f64> {
    if cargo == Cargo::Lng && e.shoal { return None; }
    let (km, port) = tariff(cargo, e.mode)?;
    Some(km * e.km.max(1.0) + if e.mode == Mode::Sea && (e.a < regions) != (e.b < regions) { port } else { 0.0 })
}
pub fn landlocked(n: &Network, node: u16) -> bool { let mut ways = n.edges.iter().filter(|e| e.mode == Mode::Sea && (e.a == node || e.b == node)).peekable(); ways.peek().is_some() && ways.all(|e| e.shoal) }
pub fn usable(e: &Edge) -> f64 { if e.closed { 0.0 } else { ((1.0 - e.damage) * (1.0 - e.hold)).clamp(0.0, 1.0) } }

pub fn wear(n: &Network) -> Vec<u8> { n.edges.iter().map(|e| (usable(e) * 4.0).round() as u8).collect() }

pub enum Scope { All, Hurt(Vec<bool>) }
pub fn scope(w: &World) -> Option<Scope> {
    let (was, now) = (&w.trade.wear, wear(&w.network));
    if was.len() != now.len() || w.borders.stamp() != w.trade.net_stamp || was.iter().zip(&now).any(|(a, b)| *a == 0 && *b > 0) { return Some(Scope::All); }
    let hurt: Vec<bool> = was.iter().zip(&now).map(|(a, b)| b < a).collect();
    hurt.contains(&true).then_some(Scope::Hurt(hurt))
}

pub(crate) fn busy(e: &Edge) -> f64 { 1.0 + (1.0 - usable(e)) * 3.0 + (e.load - 1.0).clamp(0.0, 1.5) * 1.5 }

pub fn fare(w: &World, cargo: Cargo, i: u32) -> Option<f64> {
    let e = &w.network.edges[i as usize];
    Some(edge_cost(cargo, e, w.network.regions)? * if e.mode == Mode::Sea { w.lanes.fleets[lanes::class(cargo)].rate } else { 1.0 })
}
fn voyage(cargo: Cargo) -> f64 { match cargo { Cargo::Liquid => 0.0009, Cargo::Lng => 0.003, _ => 0.0022 } }
fn sail(w: &World, cargo: Cargo, i: u32) -> Option<f64> {
    let e = &w.network.edges[i as usize];
    let full = fare(w, cargo, i)?;
    Some(if e.mode == Mode::Sea { full - (tariff(cargo, e.mode)?.0 - voyage(cargo)) * e.km.max(1.0) * w.lanes.fleets[lanes::class(cargo)].rate } else { full })
}
pub fn price(w: &World, risk: &Risk, cargo: Cargo, i: u32) -> Option<f64> {
    let e = &w.network.edges[i as usize];
    let dense = if cargo == Cargo::General { 2500.0 } else { 550.0 };
    Some(sail(w, cargo, i)? * busy(e) + e.dues + risk.base(i).map_or(0.0, |s| s.price(e.mode, dense)))
}

pub(crate) struct Graph { pub(crate) adj: Vec<Vec<(u16, u32, f64)>>, pub(crate) ashore: u16 }
impl Graph {
    pub(crate) fn place(&self, x: u16) -> u16 { if x >= self.ashore { x - self.ashore } else { x } }
    pub(crate) fn nearest(&self, dist: &[f64], ends: &[u16]) -> Option<u16> {
        ends.iter().filter(|h| **h < self.ashore).flat_map(|h| [*h, *h + self.ashore]).filter(|h| dist.get(*h as usize).is_some_and(|d| d.is_finite())).min_by(|a, b| dist[*a as usize].total_cmp(&dist[*b as usize]))
    }
}
fn graph(w: &World, risk: &Risk, cargo: Cargo) -> Graph {
    let n = w.network.regions as usize;
    let nodes = w.network.edges.iter().map(|e| e.a.max(e.b) as usize + 1).max().unwrap_or(0).max(n);
    let mut adj = vec![vec![]; nodes + n];
    for (i, e) in w.network.edges.iter().enumerate() {
        let u = usable(e);
        if u < 0.05 { continue; }
        if let Some(c) = price(w, risk, cargo, i as u32) {
            for (a, b) in [(e.a, e.b), (e.b, e.a)] {
                if e.mode == Mode::Sea { adj[a as usize].push((if (b as usize) < n { b + nodes as u16 } else { b }, i as u32, c)); continue; }
                adj[a as usize].push((b, i as u32, c));
                if (a as usize) < n { adj[a as usize + nodes].push((b, i as u32, c)); }
            }
        }
    }
    Graph { adj, ashore: nodes as u16 }
}
fn dijkstra(g: &Graph, sources: &[u16]) -> (Vec<f64>, Vec<(u16, u32)>) {
    let mut dist = vec![f64::INFINITY; g.adj.len()];
    let mut prev = vec![(u16::MAX, u32::MAX); g.adj.len()];
    let mut heap = BinaryHeap::new();
    let key = |d: f64| (d * 1e4) as u64;
    for s in sources { if (*s as usize) < dist.len() { dist[*s as usize] = 0.0; heap.push(Reverse((0u64, *s))); } }
    while let Some(Reverse((k, u))) = heap.pop() {
        let du = dist[u as usize];
        if k > key(du) { continue; }
        for (v, e, c) in &g.adj[u as usize] {
            let nd = du + c;
            if nd + 1e-9 < dist[*v as usize] { dist[*v as usize] = nd; prev[*v as usize] = (u, *e); heap.push(Reverse((key(nd), *v))); }
        }
    }
    (dist, prev)
}

pub(crate) fn hubs(st: &Stat, c: &Country, cargo: Cargo, export: bool) -> Vec<u16> {
    if !c.alive() { return vec![]; }
    let g = match cargo { Cargo::PipeGas | Cargo::Lng => Some(st.id.gas), Cargo::Liquid => Some(st.id.crude), _ => None };
    let mut made = vec![0.0; c.regions.len()];
    if export && let Some(g) = g { for p in &c.econ.plants { if st.makers[g].iter().any(|m| m.0 == p.industry.i()) { made[p.region as usize] += p.capacity; } } }
    if made.iter().sum::<f64>() <= 0.0 { for (r, x) in c.regions.iter().zip(&mut made) { *x = r.econ.gdp_y; } }
    if cargo == Cargo::Lng && c.regions.iter().zip(&made).any(|(r, x)| r.coastal && *x > 0.0) { for (r, x) in c.regions.iter().zip(&mut made) { if !r.coastal { *x = 0.0; } } }
    let mut ix: Vec<usize> = (0..made.len()).collect();
    ix.sort_by(|a, b| made[*b].total_cmp(&made[*a]).then(a.cmp(b)));
    let top = made[ix[0]];
    ix.into_iter().take(4).filter(|i| made[*i] >= 0.25 * top).map(|i| c.regions[i].id.0).collect()
}

pub fn reroute(st: &Stat, w: &mut World, scope: Scope, risk: &Risk) {
    let mut need: Vec<(CountryId, Cargo, CountryId)> = w.trade.pref.par_iter().enumerate().flat_map_iter(|(to, goods)| {
        let to = CountryId(to as u16);
        let mut own: Vec<(CountryId, Cargo, CountryId)> = goods.iter().enumerate().filter_map(|(g, sup)| st.cargo(g).map(|k| (k, sup))).flat_map(|(k, sup)| sup.iter().flat_map(move |(from, _)| [Some((*from, k, to)), (k == Cargo::PipeGas).then_some((*from, Cargo::Lng, to))].into_iter().flatten())).collect();
        own.sort_unstable();
        own.dedup();
        own
    }).collect();
    need.par_sort_unstable();
    let old = |k: &(CountryId, Cargo, CountryId)| crate::trade::find_route(&w.trade.routes, k.0, k.1, k.2);
    if let Scope::Hurt(hurt) = &scope { need.retain(|k| old(k).is_none_or(|i| w.trade.routes[i].edges.iter().any(|e| hurt[*e as usize]))); }
    let fresh = match scope {
        Scope::All => None,
        Scope::Hurt(_) if need.is_empty() => { w.trade.wear = wear(&w.network); return; }
        Scope::Hurt(_) => Some(need.clone()),
    };
    let kinds = [Cargo::General, Cargo::Liquid, Cargo::PipeGas, Cargo::Lng, Cargo::Power];
    let graphs: Vec<Graph> = kinds.iter().map(|k| graph(w, risk, *k)).collect();
    let mut jobs: Vec<((CountryId, Cargo), Vec<CountryId>)> = vec![];
    for (f, k, t) in need { match jobs.last_mut() { Some(j) if j.0 == (f, k) => j.1.push(t), _ => jobs.push(((f, k), vec![t])) } }
    let wr = &*w;
    let routes: Vec<Vec<Route>> = jobs.par_iter().map(|((from, cargo), tos)| {
        let gi = kinds.iter().position(|k| k == cargo).unwrap_or(0);
        let (dist, prev) = dijkstra(&graphs[gi], &hubs(st, wr.country(*from), *cargo, true));
        tos.iter().map(|to| {
            let end = graphs[gi].nearest(&dist, &hubs(st, wr.country(*to), *cargo, false));
            let (cost0, open, load, value, late, days) = crate::trade::find_route(&wr.trade.routes, *from, *cargo, *to).map(|k| &wr.trade.routes[k]).map_or((0.0, 1.0, 0.0, 0.0, 0.0, -1.0), |r| (r.cost0, r.open, r.load, r.value, r.late, r.days));
            let mut r = Route { from: *from, to: *to, cargo: *cargo, edges: vec![], cost: f64::MAX, cost0, open: 0.0, load, value, toll: 0.0, risk: 0.0, stop: 0.0, shy: 0.0, held: vec![], lost: 0.0, days, late };
            if let Some(end) = end && dist[end as usize].is_finite() {
                let mut at = end;
                while prev[at as usize].1 != u32::MAX { let (p, e) = prev[at as usize]; r.edges.push(e); at = p; }
                r.edges.reverse();
                r.cost = dist[end as usize];
                r.open = if open > 0.0 { open } else { 1.0 };
            } else if r.cost0 <= 0.0 && !matches!(cargo, Cargo::PipeGas | Cargo::Lng | Cargo::Power) {
                r.cost0 = 400.0; r.cost = 400.0; r.open = 1.0;
            }
            r
        }).collect()
    }).collect();
    let mut routes: Vec<Route> = routes.into_iter().flatten().collect();
    let crowd = crate::frontier::crowding(w);
    crate::frontier::divert(st, w, risk, &kinds, &graphs, &mut routes, &crowd);
    let mut left = Left::new(w);
    crate::frontier::widen(st, w, risk, &kinds, &graphs, &mut routes, &crowd, &left.spare);
    crate::frontier::shy(st, w, risk, &kinds, &graphs, &mut routes, &crowd);
    let all = (0..routes.len()).collect();
    let full = settle(w, risk, &mut routes, all, &crowd, &mut left);
    let other = crate::frontier::around(st, w, risk, &kinds, &graphs, &mut routes, full, &crowd, &left.room);
    settle(w, risk, &mut routes, other, &crowd, &mut left);
    let wr = &*w;
    routes.par_iter_mut().filter(|r| !r.edges.is_empty() && r.cost < 1e9).for_each(|r| {
        r.cost = r.edges.iter().map(|i| fare(wr, r.cargo, *i).unwrap_or(0.0) * busy(&wr.network.edges[*i as usize]) + wr.lanes.queue.get(*i as usize).map_or(0.0, |q| lanes::demurrage(*q))).sum();
        if r.cost0 <= 0.0 { r.cost0 = r.cost; }
    });
    if let Some(fresh) = fresh { routes.extend(std::mem::take(&mut w.trade.routes).into_iter().filter(|r| fresh.binary_search(&(r.from, r.cargo, r.to)).is_err())); routes.sort_by_key(|r| (r.from, r.cargo, r.to)); }
    w.trade.routes = routes;
    crate::frontier::price(w, &crowd);
    w.trade.net_stamp = w.borders.stamp();
    w.trade.wear = wear(&w.network);
}

pub(crate) fn limit(e: &Edge) -> f64 { e.capacity * usable(e) * if e.narrow || matches!(e.mode, Mode::PipelineOil | Mode::PipelineGas | Mode::Power) { 1.0 } else { 1.4 } }
pub(crate) fn bulk(w: &World, r: &Route, i: u32) -> f64 { freight(w, r.cargo, wanted(r), i) }
const TANKS: [f64; 2] = [0.1, 0.3];
fn wheels(m: Mode) -> bool { matches!(m, Mode::Road | Mode::Rail) }
pub(crate) fn tank(w: &World, i: usize) -> f64 { w.lanes.tank.get(i).copied().unwrap_or(0.0).max(TANKS[usize::from(w.network.edges[i].mode == Mode::Rail)]) }
pub(crate) fn slot(w: &World, cargo: Cargo, i: u32) -> usize { let i = i as usize; if cargo == Cargo::Liquid && wheels(w.network.edges[i].mode) { i + w.network.edges.len() } else { i } }
pub(crate) fn tanks(w: &mut World) {
    let mut use_ = vec![0.0; w.network.edges.len()];
    for r in w.trade.routes.iter().filter(|r| r.cargo == Cargo::Liquid && r.load > 0.0) { for i in &r.edges { use_[*i as usize] += bulk(w, r, *i); } }
    w.lanes.tank = w.network.edges.iter().zip(use_).map(|(e, u)| if wheels(e.mode) && e.capacity > 0.0 { (u / e.capacity / 0.85).min(1.0) } else { 0.0 }).collect();
}
pub(crate) fn spare(w: &World) -> Vec<f64> {
    let n = w.network.edges.len();
    let mut left: Vec<f64> = w.network.edges.iter().map(|e| limit(e) - e.load * e.capacity).chain(w.network.edges.iter().enumerate().map(|(i, e)| limit(e) * tank(w, i))).collect();
    for r in w.trade.routes.iter().filter(|r| r.load > 0.0) {
        let missing = 1.0 - r.open.clamp(0.02, 1.0);
        if missing <= 0.0 && r.cargo != Cargo::Liquid { continue; }
        for e in &r.edges { let k = slot(w, r.cargo, *e); left[k] -= bulk(w, r, *e) * if k >= n { 1.0 } else { missing }; }
    }
    left
}
pub(crate) fn pinched(w: &World, r: &Route, spare: &[f64]) -> bool { r.load > 0.0 && r.open < 0.9 && r.edges.iter().any(|e| spare[slot(w, r.cargo, *e)] < 0.0) }
pub(crate) fn wanted(r: &Route) -> f64 { r.load / r.open.clamp(0.02, 1.0) }
pub(crate) fn bears(w: &World, cargo: Cargo, kt: f64, i: u32) -> f64 {
    let e = &w.network.edges[i as usize];
    e.capacity * usable(e) * if slot(w, cargo, i) == i as usize { 1.0 } else { tank(w, i as usize) } / freight(w, cargo, kt, i).max(1e-9)
}
pub(crate) fn freight(w: &World, cargo: Cargo, kt: f64, i: u32) -> f64 { edge_flow(w.network.edges[i as usize].mode, kt, if cargo == Cargo::Liquid { 11.63 } else { 14.5 }) }
pub(crate) fn narrowest(w: &World, r: &Route, edges: &[u32]) -> f64 { edges.iter().map(|e| bears(w, r.cargo, wanted(r), *e)).fold(f64::MAX, f64::min) }

pub(crate) const BETTER: f64 = 0.97;
fn whole(w: &World, k: usize) -> f64 { let n = w.network.edges.len(); if k < n { let e = &w.network.edges[k]; e.capacity * usable(e) } else { whole(w, k - n) * tank(w, k - n) } }
struct Left { room: Vec<f64>, spare: Vec<f64> }
impl Left {
    fn new(w: &World) -> Self {
        let (edges, spare) = (&w.network.edges, spare(w));
        let n = edges.len();
        Self { room: (0..2 * n).map(|k| whole(w, k) + if k < n { -edges[k].load * edges[k].capacity } else { spare[k] - limit(&edges[k - n]) * tank(w, k - n) }).collect(), spare }
    }
}

fn settle(w: &World, risk: &Risk, new: &mut [Route], mut order: Vec<usize>, crowd: &[f64], left: &mut Left) -> Vec<usize> {
    let edges = &w.network.edges;
    let Left { room, spare } = left;
    let mut full = vec![];
    let places = |r: &Route, e: u32| [e as usize, slot(w, r.cargo, e)].into_iter().take(if slot(w, r.cargo, e) == e as usize { 1 } else { 2 });
    let flow = |r: &Route, e: usize| edge_flow(edges[e].mode, wanted(r), if r.cargo == Cargo::Liquid { 11.63 } else { 14.5 });
    order.sort_by(|a, b| new[*b].load.total_cmp(&new[*a].load).then(a.cmp(b)));
    for i in order {
        let r = &new[i];
        let Some(k) = crate::trade::find_route(&w.trade.routes, r.from, r.cargo, r.to) else { continue };
        let was = &w.trade.routes[k];
        if was.edges.is_empty() || was.edges == r.edges || was.edges.iter().any(|e| usable(&edges[*e as usize]) < 0.05) { continue; }
        let rules = w.borders.passage(r.from, r.to);
        let dense = crate::frontier::density(r);
        let Some((_, kept)) = crate::frontier::charge(w, risk, (r.from, r.to), &was.edges, dense, &rules, crowd) else { continue };
        let moved = crate::frontier::charge(w, risk, (r.from, r.to), &r.edges, dense, &rules, crowd).map_or(0.0, |x| x.1);
        let cost: f64 = was.edges.iter().map(|e| price(w, risk, r.cargo, *e).unwrap_or(0.0)).sum();
        let tight = |r: &Route, other: &Route, add: bool| r.edges.iter().flat_map(|e| places(r, *e).map(move |k| (*e, k))).map(|(e, k)| { let extra = if add && !other.edges.contains(&e) { flow(r, e as usize) } else { 0.0 }; (extra - room[k]) / whole(w, k).max(1e-9) }).fold(-1.0, f64::max);
        let after = tight(r, was, true);
        let stuck = was.edges.iter().any(|e| w.lanes.queue.get(*e as usize).is_some_and(|q| *q > 5.0)) || narrowest(w, r, &was.edges) < narrowest(w, r, &r.edges).min(1.0);
        let lost = r.edges.is_empty() || !r.cost.is_finite() || r.cost >= 1e9;
        let flees = pinched(w, was, spare) && r.edges.iter().all(|e| was.edges.contains(e) || spare[slot(w, r.cargo, *e)] >= 0.25 * bulk(w, r, *e));
        let scared = lanes::refuses(w, risk, r, &was.edges) && !lanes::refuses(w, risk, r, &r.edges);
        let cheaper = r.cost + moved < BETTER * (cost + kept);
        if !lost && (flees || scared || (cheaper || narrowest(w, r, &was.edges) < 0.5 * narrowest(w, r, &r.edges).min(1.0)) && (stuck || after <= 0.0 || after < tight(was, r, false) - 0.1)) {
            for e in &r.edges { for k in places(r, *e) { room[k] -= flow(r, *e as usize); } spare[slot(w, r.cargo, *e)] -= bulk(w, r, *e); }
            for e in &was.edges { for k in places(r, *e) { room[k] += flow(r, *e as usize); } spare[slot(w, r.cargo, *e)] += bulk(w, r, *e); }
        } else { if !lost && cheaper { full.push(i); } new[i].edges = was.edges.clone(); new[i].cost = cost; }
    }
    full
}

const SEABORNE: [(i32, f64); 5] = [(2000, 5984.0), (2008, 8231.0), (2014, 9842.0), (2022, 12027.0), (2027, 12900.0)];

fn haul(w: &World) -> Vec<f64> {
    let edges = &w.network.edges;
    let mut v = vec![0.0; edges.len()];
    for r in &w.trade.routes { if r.load > 0.0 { for e in &r.edges { let e = *e as usize; if edges[e].mode == Mode::Sea { v[e] += edge_flow(Mode::Sea, r.load, 1.0); } } } }
    v
}

pub fn spread(st: &Stat, w: &mut World, rounds: usize) {
    let held = w.lanes.queue.clone();
    for _ in 0..rounds {
        let flow = haul(w);
        let mut over = false;
        for (e, f) in w.network.edges.iter_mut().zip(&flow) { if e.mode == Mode::Sea && e.capacity > 0.0 { e.load = f / e.capacity; over |= e.narrow && e.load > 1.05 * usable(e).max(0.05); } }
        if !over { break; }
        lanes::queue(w, 30.0);
        let risk = Risk::new(w);
        reroute(st, w, Scope::All, &risk);
    }
    w.lanes.queue = held;
    let flow = haul(w);
    for (e, f) in w.network.edges.iter_mut().zip(&flow) { if e.mode == Mode::Sea && e.capacity > 0.0 { e.load = f / e.capacity; } }
}

pub fn fit(st: &Stat, w: &mut World, start: i32) {
    let all: f64 = w.trade.routes.iter().filter(|r| r.load > 0.0 && r.edges.iter().any(|e| w.network.edges[*e as usize].mode == Mode::Sea)).map(|r| edge_flow(Mode::Sea, r.load, 1.0)).sum();
    let k = SEABORNE.iter().rposition(|v| v.0 <= start).unwrap_or(0);
    let real = SEABORNE.get(k + 1).map_or(SEABORNE[k].1, |b| { let a = SEABORNE[k]; a.1 + (b.1 - a.1) * (f64::from(start - a.0) / f64::from(b.0 - a.0)).clamp(0.0, 1.0) });
    let scale = (all / real).max(0.1);
    for e in w.network.edges.iter_mut().filter(|e| e.mode == Mode::Sea) { e.capacity *= scale; }
    w.lanes.scale = scale;
    spread(st, w, 8);
    w.lanes.queue.clear();
    for _ in 0..8 { crate::trade::load_network(w, true); }
}

pub fn expand(w: &mut World) {
    let will: Vec<f64> = w.countries.iter().map(|c| { c.econ.x.upkeep.fresh.clamp(0.1, 1.6) * (0.4 + 0.6 * c.politics.stability).min(1.0) }).collect();
    let (n, loc) = (w.network.regions, &w.region_loc);
    let home = |x: u16| if x < n { Some(loc[x as usize].0) } else { None };
    for e in w.network.edges.iter_mut().filter(|e| !e.closed && e.capacity > 0.0 && e.load > 0.8) {
        let ends = [home(e.a), home(e.b)];
        let own: Vec<f64> = ends.iter().flatten().map(|c| will[c.i()]).collect();
        let k = if own.is_empty() { 1.0 } else { own.iter().copied().fold(f64::MAX, f64::min) };
        let friends = match ends { [Some(a), Some(b)] if a != b => (0.5 + w.diplomacy.score(a, b) / 100.0).clamp(0.0, 1.0), _ => 1.0 };
        let grow = (0.3 * (e.load - 0.8)).min(0.12) * k * friends / 12.0;
        e.capacity *= 1.0 + grow;
        e.load /= 1.0 + grow;
    }
}

pub fn edge_flow(kind: Mode, kt: f64, gwh_per_kt: f64) -> f64 {
    match kind { Mode::Road | Mode::Rail | Mode::Sea => kt * WEEKS_PER_YEAR / 1000.0, Mode::PipelineOil | Mode::PipelineGas => kt * gwh_per_kt * WEEKS_PER_YEAR / 1000.0, Mode::Power => kt * 1000.0 / (8760.0 / WEEKS_PER_YEAR) }
}

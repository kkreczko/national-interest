use crate::{lanes::Risk, net::{self, Graph}, stat::Stat};
use ni_core::prelude::*;
use rayon::prelude::*;
use std::{cmp::Reverse, collections::BinaryHeap};

const AIRLIFT: f64 = 1800.0;
const AIR_ROOM: f64 = 0.12;
const QUEUE: f64 = 60.0;
const LARGEST: usize = 300;

pub fn density(r: &Route) -> f64 {
    let known = r.load > 1e-9 && r.value > 0.0;
    match r.cargo {
        Cargo::Power => if known { r.value * 1e6 / r.load } else { 6.0e4 },
        k => if known { r.value * 1e3 / r.load } else if k == Cargo::General { 2500.0 } else { 550.0 },
    }.clamp(20.0, 2.0e5)
}

struct Land<'a> { w: &'a World, regions: u16 }
impl Land<'_> {
    fn owner(&self, x: u16) -> Option<CountryId> { (x < self.regions).then(|| self.w.region_loc[x as usize].0) }
    fn step(&self, p: &Rules, from: CountryId, to: CountryId, u: u16, v: u16, dense: f64, crowd: &[f64]) -> Option<(f64, f64)> {
        let (a, b) = (self.owner(u), self.owner(v));
        if a == b { return Some((0.0, 0.0)); }
        if a.is_none() || b.is_none() { if let Some(h) = a.or(b) && p.docks.contains(&h) { return None; } }
        let Some(h) = b.filter(|h| *h != from && *h != to) else { return Some((0.0, 0.0)) };
        if p.barred.contains(&h) { return None; }
        let rate = p.fees.iter().find(|f| f.0 == h).map_or(0.0, |f| f.1);
        let wait = if p.permits.iter().any(|f| f.0 == h) { QUEUE * crowd.get(h.i()).copied().unwrap_or(0.0) } else { 0.0 };
        Some((rate, rate * dense + wait))
    }
}

pub fn charge(w: &World, risk: &Risk, (from, to): (CountryId, CountryId), edges: &[u32], dense: f64, p: &Rules, crowd: &[f64]) -> Option<(f64, f64)> {
    let mut sum = (0.0, 0.0);
    if risk.marked(edges) { sum.1 = edges.iter().map(|i| risk.extra(w, *i, from, to).price(w.network.edges[*i as usize].mode, dense)).sum(); }
    if p.free() { return Some(sum); }
    let land = Land { w, regions: w.network.regions };
    for (u, v) in w.trail(from, edges) { let x = land.step(p, from, to, u, v, dense, crowd)?; sum.0 += x.0; sum.1 += x.1; }
    Some(sum)
}

pub fn crowding(w: &World) -> Vec<f64> {
    let mut out = vec![0.0; w.countries.len()];
    if !w.borders.live().any(|o| o.level == Bar::Quota) { return out; }
    for (c, x) in used(w).into_iter().enumerate() { if let Some(q) = x.1 { out[c] = (x.0 / q.max(1e-6) - 0.9).clamp(0.0, 8.0); } }
    out
}
fn used(w: &World) -> Vec<(f64, Option<f64>)> {
    let mut out: Vec<(f64, Option<f64>)> = vec![(0.0, None); w.countries.len()];
    for o in w.borders.live().filter(|o| o.matter == Lane::Transit && o.level == Bar::Quota) { let q = &mut out[o.by.i()].1; *q = Some(q.map_or(o.quota, |x| x.min(o.quota))); }
    for r in w.trade.routes.iter().filter(|r| r.load > 0.0 && matches!(r.cargo, Cargo::General | Cargo::Liquid)) {
        let p = w.borders.passage(r.from, r.to);
        if p.permits.is_empty() { continue; }
        for h in w.hosts(r) { if p.permits.iter().any(|x| x.0 == h) { out[h.i()].0 += r.load; } }
    }
    out
}

#[derive(Clone, Copy)]
struct Need<'a> { cargo: Cargo, kt: f64, ends: &'a [u16], room: Option<(&'a [f64], &'a Route)>, most: f64 }
impl Need<'_> {
    fn fits(&self, w: &World, e: u32) -> bool {
        let flow = net::freight(w, self.cargo, self.kt, e);
        net::bears(w, self.cargo, self.kt, e) >= 1.0 && self.room.is_none_or(|(room, was)| room[net::slot(w, self.cargo, e)] + if was.edges.contains(&e) { net::bulk(w, was, e) } else { 0.0 } >= flow)
    }
}

#[allow(clippy::too_many_arguments)]
fn search(w: &World, risk: &Risk, g: &Graph, sources: &[u16], from: CountryId, to: Option<CountryId>, p: &Rules, dense: f64, crowd: &[f64], need: Option<Need>, bar: f64) -> (Vec<f64>, Vec<(u16, u32)>) {
    let land = Land { w, regions: w.network.regions };
    let mut dist = vec![f64::INFINITY; g.adj.len()];
    let mut prev = vec![(u16::MAX, u32::MAX); g.adj.len()];
    let mut heap = BinaryHeap::new();
    let key = |d: f64| (d * 1e4) as u64;
    for s in sources { if (*s as usize) < dist.len() { dist[*s as usize] = 0.0; heap.push(Reverse((0u64, *s))); } }
    while let Some(Reverse((k, u))) = heap.pop() {
        let du = dist[u as usize];
        if k > key(du) { continue; }
        if need.is_some_and(|n| du >= n.most || n.ends.contains(&g.place(u))) { break; }
        for (v, e, c) in &g.adj[u as usize] {
            if need.is_some_and(|n| !n.fits(w, *e)) { continue; }
            if bar < f64::MAX && risk.premium(w, *e, from, to.unwrap_or(from)) > bar { continue; }
            let Some((_, more)) = land.step(p, from, from, g.place(u), g.place(*v), dense, crowd) else { continue };
            let nd = du + c + more + to.map_or(0.0, |to| risk.extra(w, *e, from, to).price(w.network.edges[*e as usize].mode, dense));
            if nd + 1e-9 < dist[*v as usize] { dist[*v as usize] = nd; prev[*v as usize] = (u, *e); heap.push(Reverse((key(nd), *v))); }
        }
    }
    (dist, prev)
}

pub(crate) fn widen(st: &Stat, w: &World, risk: &Risk, kinds: &[Cargo], graphs: &[Graph], routes: &mut [Route], crowd: &[f64], spare: &[f64]) {
    let old = &*routes;
    let stuck = |r: &Route| crate::trade::find_route(&w.trade.routes, r.from, r.cargo, r.to).map(|k| &w.trade.routes[k]).filter(|was| net::pinched(w, was, spare));
    let mut list: Vec<usize> = old.par_iter().enumerate().filter(|(_, r)| r.load > 0.0 && !r.edges.is_empty() && (stuck(r).is_some() || net::narrowest(w, r, &r.edges) < 1.0)).map(|x| x.0).collect();
    let mut all: std::collections::BTreeMap<(CountryId, Cargo), f64> = Default::default();
    for r in &w.trade.routes { *all.entry((r.to, r.cargo)).or_default() += net::wanted(r); }
    let weight = |i: usize| net::wanted(&old[i]) / all.get(&(old[i].to, old[i].cargo)).copied().unwrap_or(0.0).max(1e-9);
    list.sort_by(|a, b| old[*b].load.total_cmp(&old[*a].load).then(a.cmp(b)));
    let mut rest = list.split_off(list.len().min(LARGEST));
    rest.sort_by(|a, b| weight(*b).total_cmp(&weight(*a)).then(a.cmp(b)));
    rest.truncate(LARGEST);
    list.extend(rest);
    let found: Vec<(usize, Vec<u32>, f64)> = list.into_par_iter().filter_map(|i| {
        let r = &old[i];
        let was = stuck(r);
        let g = &graphs[kinds.iter().position(|k| *k == r.cargo).unwrap_or(0)];
        let p = w.borders.passage(r.from, r.to);
        let ends = net::hubs(st, w.country(r.to), r.cargo, false);
        for part in [1.0, 0.5, 0.25] {
            if was.is_none() && net::narrowest(w, r, &r.edges) >= part { return None; }
            let (dist, prev) = search(w, risk, g, &net::hubs(st, w.country(r.from), r.cargo, true), r.from, Some(r.to), &p, density(r), crowd, Some(Need { cargo: r.cargo, kt: part * net::wanted(r), ends: &ends, room: was.map(|was| (spare, was)), most: f64::MAX }), f64::MAX);
            let Some(mut at) = g.nearest(&dist, &ends) else { continue };
            let mut edges = vec![];
            while prev[at as usize].1 != u32::MAX { let (q, e) = prev[at as usize]; edges.push(e); at = q; }
            edges.reverse();
            let cost = edges.iter().map(|e| net::price(w, risk, r.cargo, *e).unwrap_or(0.0)).sum();
            return Some((i, edges, cost));
        }
        None
    }).collect();
    for (i, edges, cost) in found { let r = &mut routes[i]; r.edges = edges; r.cost = cost; }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn around(st: &Stat, w: &World, risk: &Risk, kinds: &[Cargo], graphs: &[Graph], routes: &mut [Route], full: Vec<usize>, crowd: &[f64], room: &[f64]) -> Vec<usize> {
    let old = &*routes;
    let found: Vec<(usize, Vec<u32>, f64)> = full.into_par_iter().filter_map(|i| {
        let r = &old[i];
        let g = &graphs[kinds.iter().position(|k| *k == r.cargo).unwrap_or(0)];
        let (p, ends, dense) = (w.borders.passage(r.from, r.to), net::hubs(st, w.country(r.to), r.cargo, false), density(r));
        let most = net::BETTER * (r.cost + charge(w, risk, (r.from, r.to), &r.edges, dense, &p, crowd)?.1);
        let (dist, prev) = search(w, risk, g, &net::hubs(st, w.country(r.from), r.cargo, true), r.from, Some(r.to), &p, dense, crowd, Some(Need { cargo: r.cargo, kt: net::wanted(r), ends: &ends, room: Some((room, r)), most }), f64::MAX);
        let mut at = g.nearest(&dist, &ends).filter(|x| dist[*x as usize] < most)?;
        let mut edges = vec![];
        while prev[at as usize].1 != u32::MAX { let (q, e) = prev[at as usize]; edges.push(e); at = q; }
        edges.reverse();
        if crate::lanes::refuses(w, risk, r, &edges) { return None; }
        let cost = edges.iter().map(|e| net::price(w, risk, r.cargo, *e).unwrap_or(0.0)).sum();
        Some((i, edges, cost))
    }).collect();
    found.into_iter().map(|(i, edges, cost)| { let r = &mut routes[i]; r.edges = edges; r.cost = cost; i }).collect()
}

pub(crate) fn divert(st: &Stat, w: &World, risk: &Risk, kinds: &[Cargo], graphs: &[Graph], routes: &mut [Route], crowd: &[f64]) {
    if w.borders.live().next().is_none() && !risk.split() { return; }
    let mut jobs: Vec<(CountryId, Cargo, Rules, Option<CountryId>, Vec<usize>)> = vec![];
    for (i, r) in routes.iter().enumerate() {
        if r.edges.is_empty() { continue; }
        let p = w.borders.passage(r.from, r.to);
        if charge(w, risk, (r.from, r.to), &r.edges, density(r), &p, crowd).is_some_and(|x| x.1 <= 0.0) { continue; }
        let one = risk.split().then_some(r.to);
        match jobs.iter_mut().rev().take_while(|j| j.0 == r.from && j.1 == r.cargo).find(|j| j.2 == p && j.3 == one) { Some(j) => j.4.push(i), None => jobs.push((r.from, r.cargo, p, one, vec![i])) }
    }
    let old = &*routes;
    let found: Vec<Vec<(usize, Vec<u32>, f64)>> = jobs.par_iter().map(|(from, cargo, p, one, list)| {
        let g = &graphs[kinds.iter().position(|k| k == cargo).unwrap_or(0)];
        let (value, load) = list.iter().fold((0.0, 0.0), |a, i| (a.0 + density(&old[*i]) * (old[*i].load + 1e-6), a.1 + old[*i].load + 1e-6));
        let (dist, prev) = search(w, risk, g, &net::hubs(st, w.country(*from), *cargo, true), *from, *one, p, value / load, crowd, None, f64::MAX);
        list.iter().map(|i| {
            let end = g.nearest(&dist, &net::hubs(st, w.country(old[*i].to), *cargo, false));
            let Some(mut at) = end else { return (*i, vec![], f64::MAX) };
            let mut edges = vec![];
            while prev[at as usize].1 != u32::MAX { let (q, e) = prev[at as usize]; edges.push(e); at = q; }
            edges.reverse();
            let cost = edges.iter().map(|e| net::price(w, risk, *cargo, *e).unwrap_or(0.0)).sum();
            (*i, edges, cost)
        }).collect()
    }).collect();
    for (i, edges, cost) in found.into_iter().flatten() { let r = &mut routes[i]; if edges.is_empty() { r.open = 0.0; } r.edges = edges; r.cost = cost; }
    for r in routes.iter_mut().filter(|r| r.edges.is_empty() && r.cost >= 1e9 && r.cargo == Cargo::General) {
        if w.borders.touches(r.from) || w.borders.touches(r.to) { r.cost = AIRLIFT; r.open = AIR_ROOM; }
    }
}

const WARY: f64 = 0.15;
type Fleet = (CountryId, Cargo, Rules, Option<CountryId>, u64, Vec<usize>);
pub(crate) fn shy(st: &Stat, w: &World, risk: &Risk, kinds: &[Cargo], graphs: &[Graph], routes: &mut [Route], crowd: &[f64]) {
    if risk.calm() { return; }
    let mut jobs: Vec<Fleet> = vec![];
    for (i, r) in routes.iter().enumerate() {
        if r.edges.is_empty() || crate::lanes::shunning(w, risk, r, &r.edges) < 0.01 { continue; }
        let (p, one, bar) = (w.borders.passage(r.from, r.to), risk.split().then_some(r.to), (WARY * crate::lanes::nerve(w, r)).to_bits());
        match jobs.iter_mut().rev().take_while(|j| j.0 == r.from && j.1 == r.cargo).find(|j| j.2 == p && j.3 == one && j.4 == bar) { Some(j) => j.5.push(i), None => jobs.push((r.from, r.cargo, p, one, bar, vec![i])) }
    }
    let old = &*routes;
    let found: Vec<Vec<(usize, Option<(Vec<u32>, f64)>)>> = jobs.par_iter().map(|(from, cargo, p, one, bar, list)| {
        let g = &graphs[kinds.iter().position(|k| k == cargo).unwrap_or(0)];
        let (value, load) = list.iter().fold((0.0, 0.0), |a, i| (a.0 + density(&old[*i]) * (old[*i].load + 1e-6), a.1 + old[*i].load + 1e-6));
        let (dist, prev) = search(w, risk, g, &net::hubs(st, w.country(*from), *cargo, true), *from, *one, p, value / load, crowd, None, f64::from_bits(*bar));
        list.iter().map(|i| {
            let Some(mut at) = g.nearest(&dist, &net::hubs(st, w.country(old[*i].to), *cargo, false)) else { return (*i, None) };
            let mut edges = vec![];
            while prev[at as usize].1 != u32::MAX { let (q, e) = prev[at as usize]; edges.push(e); at = q; }
            edges.reverse();
            let cost: f64 = edges.iter().map(|e| net::price(w, risk, *cargo, *e).unwrap_or(0.0)).sum();
            (*i, (cost - old[*i].cost < density(&old[*i])).then_some((edges, cost)))
        }).collect()
    }).collect();
    for (i, way) in found.into_iter().flatten() {
        let r = &mut routes[i];
        match way {
            Some((edges, cost)) => if crate::lanes::refuses(w, risk, r, &r.edges) { r.edges = edges; r.cost = cost; },
            None => r.shy = crate::lanes::shunning(w, risk, r, &r.edges),
        }
    }
}

pub fn price(w: &mut World, crowd: &[f64]) {
    let kept = w.network.edges.iter().any(|e| e.dues > 0.0);
    if !kept && w.borders.live().next().is_none() && w.trade.routes.iter().all(|r| r.toll == 0.0) { return; }
    let calm = Risk::default();
    let wr = &*w;
    let tolls: Vec<f64> = wr.trade.routes.par_iter().map(|r| charge(wr, &calm, (r.from, r.to), &r.edges, density(r), &wr.borders.passage(r.from, r.to), crowd).map_or(0.0, |x| x.0) + crate::lanes::dues(wr, r) / density(r)).collect();
    for (r, t) in w.trade.routes.iter_mut().zip(tolls) { r.toll = t; }
}

pub fn ration(w: &mut World) {
    if !w.borders.live().any(|o| o.level == Bar::Quota) { return; }
    let used = used(w);
    let wr = &*w;
    let cap: Vec<f64> = wr.trade.routes.par_iter().map(|r| {
        if r.edges.is_empty() || r.load <= 0.0 || !matches!(r.cargo, Cargo::General | Cargo::Liquid) { return 1.0; }
        let p = wr.borders.passage(r.from, r.to);
        if p.permits.is_empty() { return 1.0; }
        wr.hosts(r).into_iter().filter(|h| p.permits.iter().any(|x| x.0 == *h)).map(|h| { let (load, q) = used[h.i()]; (r.open.max(0.02) * (q.unwrap_or(f64::MAX) / load.max(1e-9)).min(1.25)).clamp(0.0, 1.0) }).fold(1.0, f64::min)
    }).collect();
    for (r, k) in w.trade.routes.iter_mut().zip(cap) { r.open = r.open.min(k); }
}

pub struct Gates { n: usize, trips: [usize; 2], folk: Vec<f64>, sky: Vec<f64>, haul: Vec<f64> }
impl Gates {
    pub fn new(d: &GameData, w: &World) -> Option<Self> {
        if !w.borders.active() { return None; }
        let n = w.countries.len();
        let place: Vec<(f64, f64)> = w.countries.iter().map(|c| c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map_or((0.0, 0.0), |r| (r.lat, r.lon))).collect();
        let km = |a: usize, b: usize| { let (p, q) = (place[a], place[b]); let (x, y) = (p.0.to_radians(), q.0.to_radians()); (x.sin() * y.sin() + x.cos() * y.cos() * (p.1 - q.1).to_radians().cos()).clamp(-1.0, 1.0).acos() * 6371.0 };
        let mut g = Gates { n, trips: [d.good("hospitality").i(), d.good("passenger_transport").i()], folk: vec![1.0; n * n], sky: vec![1.0; n * n], haul: w.borders.haul.iter().map(|h| if h.norm > 1e-6 { ((h.value + 0.05 * h.norm) / (1.05 * h.norm)).clamp(0.15, 1.5) } else { 1.0 }).collect() };
        for o in w.borders.live() {
            let Some(t) = o.on else { continue };
            let (h, t) = (o.by.i(), t.i());
            match (o.matter, o.level) {
                (Lane::People, Bar::Checks | Bar::Closed) => for k in [h * n + t, t * n + h] { g.folk[k] = g.folk[k].min(if o.level == Bar::Closed { 0.3 } else { 0.75 }); },
                (Lane::Air, Bar::Closed) => for x in (0..n).filter(|x| *x != t) {
                    let k = if x == h { 0.35 } else { let bend = (km(t, h) + km(h, x)) / km(t, x).max(50.0); if bend < 1.2 { 0.75 + 0.25 * ((bend - 1.0) / 0.2).clamp(0.0, 1.0) } else { 1.0 } };
                    for k2 in [x * n + t, t * n + x] { g.sky[k2] = g.sky[k2].min(k); }
                },
                _ => {}
            }
        }
        Some(g)
    }
    pub fn factor(&self, st: &Stat, buyer: usize, seller: usize, g: usize) -> f64 {
        if st.cargo(g).is_some() { return 1.0; }
        let k = buyer * self.n + seller;
        if g == st.id.freight { return self.haul.get(seller).copied().unwrap_or(1.0); }
        if self.trips.contains(&g) { self.folk[k] * self.sky[k] } else { self.sky[k].sqrt() }
    }
}

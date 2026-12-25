use crate::book::*;
use ni_core::prelude::*;
use std::{cmp::Reverse, collections::BinaryHeap};

pub struct Lines { pub reach: Vec<f64>, pub flow: Vec<f64> }

pub fn friendly(w: &World, x: &War, s: usize, c: CountryId) -> bool {
    match side_of(x, c) { Some(k) => k == s, None => { let lead = members(x, s)[0]; [TreatyKind::Alliance, TreatyKind::DefensePact, TreatyKind::Transit].into_iter().any(|k| w.diplomacy.treaty(lead, c, k)) } }
}

pub fn trace(w: &World, b: &Book, x: &War, s: usize, blockade: f64) -> Lines {
    let n = w.network.regions as usize;
    let nodes = w.network.edges.iter().map(|e| e.a.max(e.b) as usize + 1).max().unwrap_or(n).max(n);
    let open: Vec<bool> = (0..nodes).map(|i| i >= n || friendly(w, x, s, holder(w, RegionId(i as u16)))).collect();
    let mut links: Vec<Vec<(usize, f64, f64)>> = vec![vec![]; nodes];
    let mut put = |a: usize, b: usize, cost: f64, cap: f64| { links[a].push((b, cost, cap)); links[b].push((a, cost, cap)); };
    for e in &w.network.edges {
        let (a, z) = (e.a as usize, e.b as usize);
        if !open[a] || !open[z] { continue; }
        let sea = a >= n || z >= n;
        let (rate, cap) = match e.mode { Mode::Rail if !sea => (0.5, e.capacity.max(3.0)), Mode::Road if !sea => (1.0, e.capacity.max(5.0)), Mode::Sea => (0.18, e.capacity * (1.0 - blockade)), _ => continue };
        let cap = cap * (1.0 - e.damage);
        if cap > 0.05 { put(a, z, e.km * rate * (1.0 + 2.0 * e.damage) + if sea { 60.0 } else { 0.0 }, cap); }
    }
    for (a, v) in b.borders.iter().enumerate() { for y in v { let z = y.to.i(); if a < z && open[a] && open[z] { put(a, z, apart(w, RegionId(a as u16), y.to) * 1.6, 1.5); } } }
    for c in members(x, s) {
        let co = w.country(*c);
        let lift = 14.0 * co.military.projection * (1.0 - blockade);
        for o in w.warfare.occupations.iter().filter(|o| o.by == *c && w.region(o.region).coastal) {
            if let Some(q) = co.regions.iter().filter(|r| r.coastal && r.occupied_by.is_none()).min_by(|p, q| apart(w, p.id, o.region).total_cmp(&apart(w, q.id, o.region)).then(p.id.cmp(&q.id))) { put(q.id.i(), o.region.i(), apart(w, q.id, o.region) * 0.18 + 60.0, lift); }
        }
    }
    let mut cost = vec![f64::MAX; nodes];
    let mut heap = BinaryHeap::new();
    let mut hubs = vec![];
    for m in members(x, s) {
        let c = w.country(*m);
        let hub = if friendly(w, x, s, holder(w, c.capital)) { Some(c.capital) } else { c.regions.iter().filter(|r| r.occupied_by.is_none()).max_by(|p, q| p.pop.total().total_cmp(&q.pop.total())).map(|r| r.id) };
        if let Some(h) = hub { hubs.push(h.i()); let base = if *m == members(x, s)[0] { 0.0 } else { 150.0 }; if base < cost[h.i()] { cost[h.i()] = base; heap.push(Reverse(((base * 16.0) as u64, h.i()))); } }
    }
    while let Some(Reverse((k, i))) = heap.pop() {
        if k > (cost[i] * 16.0) as u64 { continue; }
        for (j, c, _) in &links[i] { let t = cost[i] + c; if t < cost[*j] - 0.05 { cost[*j] = t; heap.push(Reverse(((t * 16.0) as u64, *j))); } }
    }
    let reach: Vec<f64> = cost[..n].iter().map(|c| if *c == f64::MAX { 0.0 } else { (-c / 4500.0).exp() }).collect();
    let mut flow: Vec<f64> = (0..n).map(|i| links[i].iter().map(|(j, _, cap)| cap * if *j < n { reach[*j] } else if cost[*j] < f64::MAX { (-cost[*j] / 4500.0).exp() * 0.6 } else { 0.0 }).sum()).collect();
    for h in hubs {
        let inner: f64 = w.network.edges.iter().filter(|e| (e.a as usize == h || e.b as usize == h) && matches!(e.mode, Mode::Rail | Mode::Road)).map(|e| e.capacity.max(3.0) * (1.0 - e.damage)).sum();
        flow[h] = flow[h].max(inner.max(3.0) * reach[h]);
    }
    Lines { reach, flow }
}

pub fn level(l: &Lines, w: &World, r: RegionId, men: f64, own: bool) -> f64 {
    let i = r.i();
    if l.reach[i] <= 0.0 { return 0.0; }
    let need = men * 3.0e-5;
    let pipe = (l.flow[i] * 0.2 / need.max(1e-6)).min(1.0);
    let hostile = if own { 0.0 } else { w.warfare.occupations.iter().find(|o| o.region == r).map_or(0.05, |o| 0.35 * o.resistance) };
    (l.reach[i] * (0.3 * (l.flow[i] * 2.0).min(1.0) + 0.7 * pipe) * (1.0 - hostile)).clamp(0.0, 1.0)
}

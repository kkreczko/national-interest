use crate::{init::uref, stat::*};
use ni_core::prelude::*;

#[derive(serde::Deserialize)]
struct Rule { staff: std::collections::BTreeMap<String, f64>, taken: std::collections::BTreeMap<String, f64>, resisted: f64, helped: [f64; 2], staff_bound: [f64; 2], savings: f64, plate: f64, plate_pace: f64 }
fn rule(d: &GameData) -> &'static Rule { d.table(|d| crate::tables::read(d, "occupation")) }

pub fn month(st: &Stat, d: &GameData, w: &mut World) {
    grid(w);
    spoils(st, d, w);
}

pub fn grid(w: &mut World) {
    let n = w.network.regions as usize;
    let mut sum = vec![(0.0, 0.0); n];
    let mut home = vec![usize::MAX; n];
    for (i, c) in w.countries.iter().enumerate() { for r in &c.regions { if let Some(h) = home.get_mut(r.id.i()) { *h = i; } } }
    let inside = |e: &Edge| { let at = |v: u16| home.get(v as usize).copied().unwrap_or(usize::MAX); at(e.a) == at(e.b) && at(e.a) != usize::MAX };
    for e in w.network.edges.iter().filter(|e| e.mode == Mode::Power && inside(e)) {
        for v in [e.a as usize, e.b as usize] { if v < n { sum[v].0 += e.capacity * e.damage.clamp(0.0, 1.0); sum[v].1 += e.capacity; } }
    }
    for c in &mut w.countries {
        let hit: Vec<f64> = c.regions.iter().map(|r| { let (a, b) = sum[r.id.i()]; if b > 0.0 { a / b } else { 0.0 } }).collect();
        let x = &mut c.econ.x;
        if x.grid0.len() != hit.len() { x.grid0 = hit.clone(); }
        x.grid = hit.iter().zip(&x.grid0).map(|(h, z)| ((1.0 - 0.8 * h) / (1.0 - 0.8 * z)).min(1.0)).collect();
    }
}

pub fn wired(x: &EconX, r: usize) -> f64 { x.grid.get(r).copied().unwrap_or(1.0) }

pub fn taking(d: &GameData, o: &ni_core::model::forces::Occupation) -> (f64, f64) {
    let q = rule(d);
    let (work, cut) = (q.staff[o.rule.id()], q.taken[o.rule.id()]);
    ((work * (1.0 - q.resisted * o.resistance) * (q.helped[0] + q.helped[1] * o.collaboration)).clamp(q.staff_bound[0], q.staff_bound[1]), cut)
}

fn reach(st: &Stat, w: &World, of: usize, by: CountryId, g: usize) -> f64 {
    let (c, b) = (&w.countries[of], w.country(by));
    let mu = c.econ.x.mu[g].clamp(0.0, 1.0);
    let made = |only: bool| c.econ.plants.iter().filter(|p| st.makers[g].iter().any(|m| m.0 == p.industry.i()) && (!only || c.regions[p.region as usize].occupied_by == Some(by))).map(|p| p.capacity).sum::<f64>();
    let all = made(false);
    let near = if all > 0.0 { made(true) / all } else { 0.0 };
    let list = &w.trade.shares[of][g];
    let far: f64 = list.iter().map(|(e, s)| f64::from(*s) * if *e == by { 1.0 } else { crate::trade::way(st, w, *e, by, g).open }).sum::<f64>() / list.iter().map(|v| f64::from(v.1)).sum::<f64>().max(1e-9);
    let direct = (1.0 - mu) * near + mu * far.min(1.0);
    let world: f64 = w.countries.iter().map(|c| st.makers[g].iter().map(|m| c.econ.x.output[m.0]).sum::<f64>()).sum();
    let own: f64 = st.makers[g].iter().map(|m| b.econ.x.output[m.0]).sum();
    (direct + (1.0 - direct) * (own / world.max(1e-9))).clamp(0.0, 1.0)
}

pub struct Taken { pub inputs: f64, pub staff: f64, pub scarce: Option<usize> }
pub fn taken(st: &Stat, d: &GameData, w: &World, o: &ni_core::model::forces::Occupation, i: usize) -> Taken { taken_by(d, w, st, o, i, &mut Known::new()) }
type Known = std::collections::BTreeMap<(usize, CountryId, usize), f64>;
fn taken_by(d: &GameData, w: &World, st: &Stat, o: &ni_core::model::forces::Occupation, i: usize, known: &mut Known) -> Taken {
    let of = w.region_loc[o.region.i()].0.i();
    let months = f64::from(w.date.0 - o.since.0).max(0.0);
    let mut t = Taken { inputs: 1.0, staff: taking(d, o).0.powf(1.0 + d.industries[i].skills[2]), scarce: None };
    for (g, _) in &d.industries[i].inputs {
        let g = g.i();
        if !st.storable[g] { continue; }
        let hard = if d.goods[g].id == "chip_equipment" { 1.0 } else { st.crit[g] };
        let left = (1.0 - months * 4.0 / st.cover[g].max(0.1)).max(0.0);
        let v = 1.0 - (1.0 - known.entry((of, o.by, g)).or_insert_with(|| reach(st, w, of, o.by, g)).max(left)) * hard;
        if v < t.inputs { t.inputs = v; t.scarce = Some(g); }
    }
    t
}

fn spoils(st: &Stat, d: &GameData, w: &mut World) {
    for c in &mut w.countries { c.econ.x.spoils = [0.0; 2]; }
    let list = w.warfare.occupations.clone();
    let mut known = Known::new();
    for o in &list {
        let (ci, ri) = w.region_loc[o.region.i()];
        let (ci, ri) = (ci.i(), ri as usize);
        if ci == o.by.i() || w.countries[ci].regions[ri].occupied_by != Some(o.by) { continue; }
        let cut = taking(d, o).1;
        let kinds: std::collections::BTreeSet<usize> = w.countries[ci].econ.plants.iter().filter(|p| p.region as usize == ri).map(|p| p.industry.i()).collect();
        let runs: std::collections::BTreeMap<usize, f64> = kinds.into_iter().map(|i| { let t = taken_by(d, w, st, o, i, &mut known); (i, t.staff * t.inputs) }).collect();
        let c = &mut w.countries[ci];
        let lit = wired(&c.econ.x, ri);
        let whole = 1.0 - 0.8 * c.regions[ri].damage;
        let mut goods = vec![0.0; st.ng];
        let (mut worth, mut usual, mut earned) = (0.0, 0.0, 0.0);
        for p in c.econ.plants.iter_mut().filter(|p| p.region as usize == ri) {
            let i = p.industry.i();
            if st.sec[i] == Sec::Illegal { continue; }
            let work = runs[&i] * lit;
            p.utilization = work * whole;
            for (k, (g, _)) in d.industries[i].outputs.iter().enumerate() {
                let q = p.capacity * c.econ.x.mix[i][k] * work * whole * 4.0;
                let value = c.econ.x.pd[g.i()] / c.econ.m.fx * d.industries[i].value_added();
                worth += q * value;
                let full = p.capacity * c.econ.x.mix[i][k] * uref(st, i) * 4.0 * value;
                usual += full;
                earned += if st.storable[g.i()] { q * value } else { full * lit * whole };
                if st.storable[g.i()] { goods[g.i()] += q * cut * d.industries[i].value_added(); }
            }
        }
        let fx = c.econ.m.fx;
        c.econ.x.spoils[1] += worth;
        let left = if usual > 0.0 { earned / usual } else { taking(d, o).0 * whole } * (1.0 - cut);
        let plate = left.clamp(0.0, 1.0).powf(rule(d).plate);
        let e = &mut c.regions[ri].econ;
        for k in 0..10 { if e.fed0[k] > 0.0 { e.fed[k] += (e.fed0[k] * plate - e.fed[k]) * rule(d).plate_pace; } }
        let mut cash = 0.0;
        for k in 0..10 { let a = c.regions[ri].groups[k].acc; let v = c.econ.ledger.balance(a).max(0.0) * rule(d).savings * cut; cash += c.econ.ledger.pay(a, c.econ.fx_dealer, v, Flow::Seizure) / fx; }
        let b = &mut w.countries[o.by.i()];
        let mut got = cash;
        let free: Vec<usize> = (0..b.regions.len()).filter(|r| b.regions[*r].occupied_by.is_none()).collect();
        if free.is_empty() { continue; }
        for (g, q) in goods.iter().enumerate() {
            if *q <= 0.0 { continue; }
            let all: f64 = free.iter().map(|r| b.regions[*r].econ.demand[g]).sum();
            for r in &free { let s = if all > 0.0 { b.regions[*r].econ.demand[g] / all } else { 1.0 / free.len() as f64 }; b.regions[*r].econ.stock[g] += q * s; }
            got += q * b.econ.x.pd[g] / b.econ.m.fx;
        }
        let (dealer, gov, rate) = (b.econ.fx_dealer, b.econ.gov, b.econ.m.fx);
        let v = b.econ.ledger.pay(dealer, gov, cash * rate, Flow::Seizure);
        let _ = v;
        b.econ.x.spoils[0] += got;
    }
}

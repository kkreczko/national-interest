use crate::stat::*;
use ni_core::{model::forces::Grip, prelude::*};

pub fn month(st: &Stat, d: &GameData, w: &mut World) {
    grid(w);
    spoils(st, d, w);
}

fn grid(w: &mut World) {
    let n = w.network.regions as usize;
    let mut sum = vec![(0.0, 0.0); n];
    for e in w.network.edges.iter().filter(|e| e.mode == Mode::Power) {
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

pub fn taking(o: &ni_core::model::forces::Occupation) -> (f64, f64) {
    let (work, cut) = match o.rule { Grip::Mild => (0.75, 0.2), Grip::Firm => (0.6, 0.4), Grip::Harsh => (0.45, 0.75) };
    ((work * (1.0 - 0.8 * o.resistance) * (0.7 + 0.6 * o.collaboration)).clamp(0.02, 0.9), cut)
}

fn spoils(st: &Stat, d: &GameData, w: &mut World) {
    for c in &mut w.countries { c.econ.x.spoils = [0.0; 2]; }
    let list = w.warfare.occupations.clone();
    for o in &list {
        let (ci, ri) = w.region_loc[o.region.i()];
        let (ci, ri) = (ci.i(), ri as usize);
        if ci == o.by.i() || w.countries[ci].regions[ri].occupied_by != Some(o.by) { continue; }
        let (work, cut) = taking(o);
        let c = &mut w.countries[ci];
        let whole = 1.0 - 0.8 * c.regions[ri].damage;
        let mut goods = vec![0.0; st.ng];
        let mut worth = 0.0;
        for p in c.econ.plants.iter_mut().filter(|p| p.region as usize == ri) {
            let i = p.industry.i();
            if st.sec[i] == Sec::Illegal { continue; }
            p.utilization = work * whole;
            for (k, (g, _)) in d.industries[i].outputs.iter().enumerate() {
                let q = p.capacity * c.econ.x.mix[i][k] * work * whole * 4.0;
                worth += q * c.econ.x.pd[g.i()] / c.econ.m.fx * d.industries[i].value_added();
                if st.storable[g.i()] { goods[g.i()] += q * cut * d.industries[i].value_added(); }
            }
        }
        let fx = c.econ.m.fx;
        c.econ.x.spoils[1] += worth;
        let mut cash = 0.0;
        for k in 0..10 { let a = c.regions[ri].groups[k].acc; let v = c.econ.ledger.balance(a).max(0.0) * 0.012 * cut; cash += c.econ.ledger.pay(a, c.econ.fx_dealer, v, Flow::Seizure) / fx; }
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

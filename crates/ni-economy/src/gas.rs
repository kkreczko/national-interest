use ni_core::prelude::*;
use std::{cmp::Reverse, collections::{BTreeMap, BinaryHeap}};

#[derive(serde::Deserialize, Default)]
struct Plant { #[serde(default)] sells: f64, #[serde(default)] lands: f64 }
#[derive(serde::Deserialize)]
struct Register { starts: BTreeMap<String, BTreeMap<String, Plant>> }
#[derive(serde::Deserialize, Clone, Copy, Default)]
pub struct Flows { pub r#use: f64, pub output: f64, pub imports: f64, pub exports: f64 }
#[derive(serde::Deserialize)]
struct Uses { starts: BTreeMap<String, BTreeMap<String, BTreeMap<String, Flows>>> }

pub struct Ways { pub pipe: Vec<Option<usize>>, pub sells: Vec<f64>, pub lands: Vec<f64>, pub record: Vec<Option<Flows>>, along: Vec<f64>, through: Vec<f64> }

impl Ways {
    pub fn sold(&self, c: usize) -> bool { self.pipe[c].is_some() || self.sells[c] > 0.0 }
    pub fn landed(&self, c: usize) -> bool { self.pipe[c].is_some() || self.lands[c] > 0.0 }
    pub fn piped(&self, a: usize, b: usize) -> bool { self.pipe[a].is_some() && self.pipe[a] == self.pipe[b] }
    pub fn along(&self, a: usize, b: usize) -> Option<f64> { Some(self.along[a * self.pipe.len() + b]).filter(|km| km.is_finite()) }
    pub fn shipped(&self, from: usize, to: usize) -> bool { !self.piped(from, to) && self.sells[from] > 0.0 && self.lands[to] > 0.0 }
    pub fn both(&self, c: usize) -> f64 { self.record[c].filter(|r| r.r#use > 0.0).map_or(0.0, |r| r.imports.min(r.exports).max(self.through[c]) / r.r#use) }
}

fn read<T: serde::de::DeserializeOwned>(d: &GameData, file: &str) -> T { serde_json::from_value(d.extra(file).unwrap_or_else(|| panic!("data/{file} is missing"))).unwrap_or_else(|e| panic!("data/{file}: {e}")) }

pub fn ways(d: &GameData) -> &'static Ways { d.table(load) }

fn lengths(d: &GameData) -> Vec<f64> {
    let (n, home) = (d.countries.len(), d.regions.iter().map(|r| d.find_country(&r.iso3).map(|c| c.i())).collect::<Vec<_>>());
    let mut next = vec![vec![]; d.regions.len()];
    for e in d.network.edges.iter().filter(|e| e.mode == "pipeline_gas" && e.capacity > 0.0) {
        if let (Some(a), Some(b)) = (d.find_region(&e.a), d.find_region(&e.b)) { next[a.i()].push((b.i(), e.km)); next[b.i()].push((a.i(), e.km)); }
    }
    let mut out = vec![f64::INFINITY; n * n];
    for (from, row) in out.chunks_mut(n).enumerate() {
        let mut far = vec![f64::INFINITY; home.len()];
        let mut line = BinaryHeap::new();
        for r in (0..home.len()).filter(|r| home[*r] == Some(from) && !next[*r].is_empty()) { far[r] = 0.0; line.push((Reverse(0), r)); }
        while let Some((Reverse(km), r)) = line.pop() {
            if km > far[r] as u64 { continue; }
            for (to, more) in &next[r] { let v = far[r] + more; if v < far[*to] { far[*to] = v; line.push((Reverse(v as u64), *to)); } }
        }
        for (r, c) in home.iter().enumerate() { if let Some(c) = c { row[*c] = row[*c].min(far[r]); } }
    }
    out
}

fn load(d: &GameData) -> Ways {
    let year = d.start.to_string();
    let (plants, uses): (Register, Uses) = (read(d, "world/lng.json"), read(d, "world/energy_use.json"));
    let units = 1e3 / crate::calib::gwh_gas(d);
    let plant = |iso: &str| plants.starts.get(&year).and_then(|v| v.get(iso));
    let mut root: Vec<usize> = (0..d.regions.len()).collect();
    fn top(r: &[usize], mut x: usize) -> usize { while r[x] != x { x = r[x]; } x }
    for e in d.network.edges.iter().filter(|e| e.mode == "pipeline_gas" && e.capacity > 0.0) {
        if let (Some(a), Some(b)) = (d.find_region(&e.a), d.find_region(&e.b)) { let (a, b) = (top(&root, a.i()), top(&root, b.i())); root[a] = b; }
    }
    let mut nets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, r) in d.regions.iter().enumerate() { if let Some(c) = d.find_country(&r.iso3) { let v = nets.entry(top(&root, i)).or_default(); if !v.contains(&c.i()) { v.push(c.i()); } } }
    let mut pipe = vec![None; d.countries.len()];
    for (net, on) in nets.iter().filter(|n| n.1.len() > 1) { for c in on { pipe[*c] = Some(*net); } }
    let n = d.countries.len();
    let (mut bought, mut sold) = (vec![0.0; n], vec![0.0; n]);
    for (c, row) in crate::customs::customs(d).gas.iter().flat_map(|way| way.iter().enumerate()) { for (e, q) in row { bought[c] += q; sold[*e] += q; } }
    Ways {
        through: bought.iter().zip(&sold).map(|(a, b)| a.min(*b)).collect(),
        pipe, along: lengths(d),
        sells: d.countries.iter().map(|c| plant(&c.iso3).map_or(0.0, |p| p.sells * units)).collect(),
        lands: d.countries.iter().map(|c| plant(&c.iso3).map_or(0.0, |p| p.lands * units)).collect(),
        record: d.countries.iter().map(|c| uses.starts.get(&year).and_then(|v| v.get(&c.iso3)).and_then(|v| v.get("natural_gas")).copied()).collect(),
    }
}

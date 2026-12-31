use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize, Default)]
struct Plant { #[serde(default)] sells: f64, #[serde(default)] lands: f64 }
#[derive(serde::Deserialize)]
struct Register { starts: BTreeMap<String, BTreeMap<String, Plant>> }
#[derive(serde::Deserialize, Clone, Copy, Default)]
pub struct Flows { pub r#use: f64, pub output: f64, pub imports: f64, pub exports: f64 }
#[derive(serde::Deserialize)]
struct Uses { starts: BTreeMap<String, BTreeMap<String, BTreeMap<String, Flows>>> }

pub struct Ways { pub pipe: Vec<Option<usize>>, pub sells: Vec<f64>, pub lands: Vec<f64>, pub record: Vec<Flows> }

impl Ways {
    pub fn sold(&self, c: usize) -> bool { self.pipe[c].is_some() || self.sells[c] > 0.0 }
    pub fn landed(&self, c: usize) -> bool { self.pipe[c].is_some() || self.lands[c] > 0.0 }
    pub fn piped(&self, a: usize, b: usize) -> bool { self.pipe[a].is_some() && self.pipe[a] == self.pipe[b] }
    pub fn shipped(&self, from: usize, to: usize) -> bool { !self.piped(from, to) && self.sells[from] > 0.0 && self.lands[to] > 0.0 }
    pub fn both(&self, c: usize) -> f64 { let r = self.record[c]; if r.r#use > 0.0 { r.imports.min(r.exports) / r.r#use } else { 0.0 } }
}

fn read<T: serde::de::DeserializeOwned>(d: &GameData, file: &str) -> T { serde_json::from_value(d.extra(file).unwrap_or_else(|| panic!("data/{file} is missing"))).unwrap_or_else(|e| panic!("data/{file}: {e}")) }

pub fn ways(d: &GameData) -> &'static Ways { d.table(load) }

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
    Ways {
        pipe,
        sells: d.countries.iter().map(|c| plant(&c.iso3).map_or(0.0, |p| p.sells * units)).collect(),
        lands: d.countries.iter().map(|c| plant(&c.iso3).map_or(0.0, |p| p.lands * units)).collect(),
        record: d.countries.iter().map(|c| uses.starts.get(&year).and_then(|v| v.get(&c.iso3)).and_then(|v| v.get("natural_gas")).copied().unwrap_or_default()).collect(),
    }
}

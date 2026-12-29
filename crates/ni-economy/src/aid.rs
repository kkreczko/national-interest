use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
struct Book { budget: f64, starts: BTreeMap<String, Record> }
#[derive(serde::Deserialize)]
struct Record { rich: f64, common: BTreeMap<String, f64>, from: BTreeMap<String, Donor> }
#[derive(serde::Deserialize)]
struct Donor { common: f64, to: BTreeMap<String, f64> }

pub struct Plan { pub budget: f64, rich: f64, given: Vec<f64>, got: Vec<f64>, rows: Vec<Vec<(usize, f64)>>, was: Vec<bool>, known: bool }

pub fn plan(d: &GameData) -> &'static Plan {
    d.table(|d| {
        let book: Book = crate::tables::read(d, "aid");
        let n = d.countries.len();
        let mut p = Plan { budget: book.budget, rich: f64::INFINITY, given: vec![0.0; n], got: vec![0.0; n], rows: vec![vec![]; n], was: vec![false; n], known: false };
        let Some(r) = book.starts.get(&d.start.to_string()) else { return p };
        (p.known, p.rich) = (true, r.rich);
        let at = |i: &str| d.find_country(i).map(|c| c.i());
        let common: f64 = r.common.values().sum::<f64>().max(1e-9);
        for (iso, v) in &r.from {
            let Some(i) = at(iso) else { continue };
            let mut row = vec![0.0; n];
            for (to, x) in &v.to { if let Some(k) = at(to) { row[k] += x; } }
            for (to, x) in &r.common { if let Some(k) = at(to) { row[k] += v.common * x / common; } }
            p.given[i] = row.iter().sum();
            for (k, x) in row.iter().enumerate() { p.got[k] += x; }
            p.rows[i] = row.into_iter().enumerate().filter(|x| x.1 > 0.0).map(|(k, x)| (k, x / p.given[i])).collect();
        }
        for (k, c) in d.countries.iter().enumerate() { p.was[k] = p.got[k] > 0.0 && c.ind("gdp_musd") * 1000.0 / c.ind("population").max(1.0) >= p.rich; }
        p
    })
}

pub fn start(d: &GameData, i: usize, pol: &mut [f64]) {
    let p = plan(d);
    if !p.known { return; }
    let k = d.policy("spend_foreign_aid").i();
    pol[k] = (p.given[i] / d.countries[i].ind("gdp_musd").max(1e-9)).min(d.policies[k].max);
}

pub fn budgeted(d: &GameData, c: &Country) -> f64 { let p = plan(d); p.got.get(c.id.i()).map_or(0.0, |v| v * p.budget * c.econ.m.fx) }

pub fn split(d: &GameData, w: &World, sent: &[f64]) -> Vec<f64> {
    let p = plan(d);
    let mut give = vec![0.0; w.countries.len()];
    let pc = |c: &Country| c.econ.m.gdp / c.econ.m.fx / c.population().max(1e-9);
    let prices = d.find_country("USA").and_then(|i| w.countries.get(i.i())).map_or(1.0, |c| c.econ.m.cpi);
    let poor: Vec<bool> = w.countries.iter().map(|c| c.alive() && pc(c) < p.rich * prices).collect();
    let open: Vec<bool> = w.countries.iter().enumerate().map(|(k, c)| poor[k] || c.alive() && p.was.get(k).copied().unwrap_or(false)).collect();
    let mut loose = 0.0;
    for (i, v) in sent.iter().enumerate().filter(|x| *x.1 > 0.0) {
        match p.rows.get(i) {
            Some(row) if !row.is_empty() => for (k, x) in row { if open[*k] && *k != i { give[*k] += v * x; } else { loose += v * x; } },
            _ => loose += v,
        }
    }
    let need: Vec<f64> = w.countries.iter().zip(&poor).map(|(c, open)| if *open { c.population().powf(0.85) * (6.0 / pc(c).max(0.3)).powf(1.3).min(20.0) } else { 0.0 }).collect();
    let sum: f64 = need.iter().sum();
    if sum > 0.0 { for (g, n) in give.iter_mut().zip(&need) { *g += loose * n / sum; } }
    give
}

pub fn hand(d: &GameData, c: &mut Country, usd: f64) {
    let v = usd * c.econ.m.fx;
    if v <= 0.0 { return; }
    let part = plan(d).budget;
    let free: Vec<usize> = (0..c.regions.len()).filter(|r| c.regions[*r].occupied_by.is_none()).collect();
    let heads: f64 = free.iter().flat_map(|r| c.regions[*r].groups.iter().map(|g| g.size)).sum();
    let Country { regions, econ, .. } = c;
    let state = if heads > 0.0 { v * part } else { v };
    let got = econ.ledger.pay(econ.fx_dealer, econ.gov, state, Flow::ForeignAid);
    econ.x.enter("aid_received", got, Flow::ForeignAid);
    if heads > 0.0 { for r in free { for g in &regions[r].groups { econ.ledger.pay(econ.fx_dealer, g.acc, (v - state) * g.size / heads, Flow::ForeignAid); } } }
}

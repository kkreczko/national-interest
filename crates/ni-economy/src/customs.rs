use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Rows { Like(String), Own(BTreeMap<String, (f64, BTreeMap<String, f64>)>) }

#[derive(serde::Deserialize)]
struct Gas { pipe: BTreeMap<String, BTreeMap<String, f64>>, ship: BTreeMap<String, BTreeMap<String, f64>>, open: BTreeMap<String, f64> }

#[derive(serde::Deserialize)]
struct Book { left_out: f64, gas: Gas, goods: BTreeMap<String, Rows>, sold: BTreeMap<String, BTreeMap<String, f64>>, customs: BTreeMap<String, [f64; 2]> }

#[derive(Default)]
pub struct Flow { pub group: usize, pub bought: Vec<f64>, pub sold: Vec<f64>, pub from: Vec<Vec<(usize, f64)>>, pub open: Vec<f64> }

pub struct Customs { pub whole: Vec<Option<[f64; 2]>>, pub gas: [Vec<Vec<(usize, f64)>>; 2], pub goods: Vec<Option<Flow>> }

pub fn customs(d: &GameData) -> &'static Customs {
    d.table(|d| {
        let n = d.countries.len();
        let Some(book) = d.extra(&format!("economy/pairs/{}.json", d.start)) else { return Customs { whole: vec![None; n], gas: [vec![vec![]; n], vec![vec![]; n]], goods: d.goods.iter().map(|_| None).collect() } };
        let book: Book = serde_json::from_value(book).expect("data/economy/pairs");
        let find = |iso: &str| d.find_country(iso).map(|c| c.i());
        let row = |parts: &BTreeMap<String, f64>| parts.iter().filter_map(|(e, q)| Some((find(e)?, *q))).collect::<Vec<_>>();
        let heat = |way: &BTreeMap<String, BTreeMap<String, f64>>| d.countries.iter().map(|c| way.get(&c.iso3).map(&row).unwrap_or_default()).collect::<Vec<_>>();
        let gas = [heat(&book.gas.pipe), heat(&book.gas.ship)];
        let goods = d.goods.iter().map(|good| {
            let key = match book.goods.get(&good.id)? { Rows::Like(k) => k, Rows::Own(_) => &good.id };
            let Rows::Own(rows) = book.goods.get(key)? else { return None };
            let mut flow = Flow { group: d.good(key).i(), bought: vec![0.0; n], sold: vec![0.0; n], from: vec![vec![]; n], open: vec![book.left_out; n] };
            for (iso, (whole, parts)) in rows {
                let Some(c) = find(iso) else { continue };
                flow.bought[c] = *whole;
                flow.from[c] = row(parts);
            }
            for (iso, v) in book.sold.get(key).into_iter().flatten() { if let Some(c) = find(iso) { flow.sold[c] = *v; } }
            if good.id == "natural_gas" {
                for (c, def) in d.countries.iter().enumerate() {
                    let open = book.gas.open.get(&def.iso3).copied().unwrap_or(0.0);
                    let (mut all, mut from): (f64, BTreeMap<usize, f64>) = (0.0, BTreeMap::new());
                    for (e, q) in gas.iter().flat_map(|way| &way[c]) { *from.entry(*e).or_default() += q; all += q; }
                    (flow.from[c], flow.open[c]) = (from.into_iter().map(|(e, q)| (e, q / all * (1.0 - open))).collect(), if all > 0.0 { open } else { 1.0 });
                }
            }
            Some(flow)
        }).collect();
        Customs { whole: d.countries.iter().map(|c| book.customs.get(&c.iso3).copied()).collect(), gas, goods }
    })
}

use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize, Default, Clone)]
struct Row { #[serde(default, rename = "use")] used: f64, #[serde(default)] output: f64, #[serde(default)] imports: f64, #[serde(default)] exports: f64 }

#[derive(serde::Deserialize)]
struct Book { starts: BTreeMap<String, BTreeMap<String, BTreeMap<String, Row>>> }

#[derive(Clone, Copy, Default)]
pub struct Fuel { pub used: f64, pub passed: f64 }

pub const CARRIERS: [&str; 3] = ["natural_gas", "coal", "oil"];

pub fn fuels(d: &GameData) -> &'static Vec<[Option<Fuel>; 3]> {
    d.table(|d| {
        let none = vec![[None; 3]; d.countries.len()];
        let Some(book) = d.extra("world/energy_use.json") else { return none };
        let book: Book = serde_json::from_value(book).expect("data/world/energy_use.json");
        let Some(rows) = book.starts.get(&d.start.to_string()) else { return none };
        let made = CARRIERS.map(|k| rows.values().filter_map(|r| r.get(k)).map(|r| r.output).sum::<f64>().max(1e-9));
        d.countries.iter().map(|c| std::array::from_fn(|n| {
            let row = rows.get(&c.iso3)?;
            let passed = row.get(if n == 2 { "crude_oil" } else { CARRIERS[n] }).map_or(0.0, |r| r.imports.min(r.exports));
            row.get(CARRIERS[n]).map(|r| Fuel { used: r.used / made[n], passed: passed / made[n] })
        })).collect()
    })
}

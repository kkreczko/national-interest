use ni_core::prelude::*;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Deserialize)]
struct Culture { male: Vec<String>, female: Vec<String>, last: Vec<String> }
#[derive(Deserialize)]
struct Map { countries: BTreeMap<String, BTreeMap<String, f64>>, continents: BTreeMap<String, BTreeMap<String, f64>>, denied: Vec<String> }
struct Shelf { map: Map, cultures: BTreeMap<String, Culture> }

fn shelf(d: &GameData) -> &'static Shelf {
    static S: OnceLock<Shelf> = OnceLock::new();
    S.get_or_init(|| {
        let map: Map = serde_json::from_value(d.extra("people/cultures.json").expect("brak pliku data/people/cultures.json")).expect("data/people/cultures.json");
        let used: std::collections::BTreeSet<String> = map.countries.values().chain(map.continents.values()).flat_map(|m| m.keys().cloned()).collect();
        let cultures = used.into_iter().filter_map(|k| Some((k.clone(), serde_json::from_value(d.extra(&format!("people/names/{k}.json"))?).ok()?))).collect();
        Shelf { map, cultures }
    })
}
fn form(s: &str, female: bool, pl: bool) -> String {
    let s = match s.split_once('|') { Some((a, b)) => if pl { a } else { b }, None => s };
    match s.split_once('/') { Some((m, f)) => if female { f } else { m }, None => s }.to_string()
}
pub fn person(d: &GameData, c: CountryId, pl: bool, rng: &mut Rng) -> (String, bool) {
    let s = shelf(d);
    let def = &d.countries[c.i()];
    let female = rng.chance(0.42);
    let Some(mix) = s.map.countries.get(&def.iso3).or_else(|| s.map.continents.get(&def.continent)) else { return (String::new(), female) };
    let v: Vec<f64> = mix.values().copied().collect();
    let Some(k) = mix.keys().nth(rng.weighted(&v).unwrap_or(0)).and_then(|k| s.cultures.get(k)) else { return (String::new(), female) };
    for _ in 0..8 {
        let (Some(a), Some(b)) = (rng.pick(if female { &k.female } else { &k.male }), rng.pick(&k.last)) else { break };
        let n = format!("{} {}", form(a, female, pl), form(b, female, pl));
        if !s.map.denied.contains(&n) { return (n, female); }
    }
    (String::new(), female)
}

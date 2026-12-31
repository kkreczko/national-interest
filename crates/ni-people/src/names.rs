use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(serde::Deserialize, Default)]
struct Culture { male: Vec<String>, female: Vec<String>, last: Vec<String>, #[serde(default)] denied: Vec<String> }
type Weights = BTreeMap<String, f64>;
#[derive(serde::Deserialize)]
struct Map { countries: BTreeMap<String, Weights>, nations: BTreeMap<String, Weights>, continents: BTreeMap<String, Weights>, denied: Vec<String> }
pub struct Names { map: Map, cultures: BTreeMap<String, Culture>, media: BTreeMap<String, Vec<String>> }

pub fn names(d: &GameData) -> &'static Names {
    d.table(|d| {
        fn get<T: serde::de::DeserializeOwned>(d: &GameData, p: &str) -> T {
            let v = d.extra(p).unwrap_or_else(|| panic!("missing or broken file data/{p}"));
            serde_json::from_value(v).unwrap_or_else(|e| panic!("data/{p}: {e}"))
        }
        let map: Map = get(d, "people/cultures.json");
        let used: BTreeSet<&String> = map.countries.values().chain(map.continents.values()).flat_map(|m| m.keys()).collect();
        let own: BTreeSet<&String> = map.nations.values().flat_map(|m| m.keys()).collect();
        let cultures = used.into_iter().map(|k| (k.clone(), get(d, &format!("people/names/{k}.json")))).chain(own.into_iter().map(|k| (k.clone(), get(d, &format!("people/names/nations/{k}.json"))))).collect();
        Names { cultures, media: get(d, "people/media.json"), map }
    })
}

fn form(s: &str, female: bool) -> String {
    both(|l| { let s = spelled(s, l); s.split_once('/').map_or(s, |(m, f)| if female { f } else { m }).to_string() })
}

impl Names {
    fn weights(&self, d: &CountryDef) -> &Weights {
        self.map.countries.get(&d.iso3).or_else(|| self.map.countries.get(d.kin.as_deref()?)).or_else(|| self.map.continents.get(&d.continent)).unwrap_or_else(|| self.map.continents.values().next().expect("cultures.json: continents"))
    }
    pub fn drawn(&self, d: &CountryDef) -> &Weights { self.map.nations.get(&d.iso3).unwrap_or_else(|| self.weights(d)) }
    pub fn culture(&self, d: &CountryDef, rng: &mut Rng) -> &str {
        let w = self.drawn(d);
        let v: Vec<f64> = w.values().copied().collect();
        w.keys().nth(rng.weighted(&v).unwrap_or(0)).map_or("english", String::as_str)
    }
    pub fn person(&self, culture: &str, female: bool, rng: &mut Rng) -> (String, String, String) {
        let c = &self.cultures[culture];
        for _ in 0..8 {
            let first = self.first(culture, female, rng);
            let raw = rng.pick(&c.last).expect("surnames").clone();
            let last = form(&raw, female);
            if !self.real(culture, &first, &last) { return (first, last, raw); }
        }
        (form(&c.male[0], female), form(&c.last[0], female), c.last[0].clone())
    }
    pub fn real(&self, culture: &str, first: &str, last: &str) -> bool {
        ["pl", "en"].iter().any(|l| { let name = format!("{} {}", spelled(first, l), spelled(last, l)); self.map.denied.contains(&name) || self.cultures[culture].denied.contains(&name) })
    }
    pub fn kin(&self, culture: &str, raw: &str, female: bool, rng: &mut Rng) -> (String, String) {
        let last = form(raw, female);
        let mut first = self.first(culture, female, rng);
        for _ in 0..8 { if !self.real(culture, &first, &last) { break; } first = self.first(culture, female, rng); }
        (first, last)
    }
    pub fn first(&self, culture: &str, female: bool, rng: &mut Rng) -> String {
        let c = &self.cultures[culture];
        form(rng.pick(if female { &c.female } else { &c.male }).expect("first names"), female)
    }
    pub fn media(&self, d: &CountryDef, city: &str) -> Vec<String> {
        let main = self.weights(d).iter().max_by(|a, b| a.1.total_cmp(b.1)).map_or("", |x| x.0.as_str());
        self.media.get(&d.iso3).or_else(|| self.media.get(main)).or_else(|| self.media.get("default")).into_iter().flatten().map(|s| s.replace("{city}", city)).collect()
    }
}

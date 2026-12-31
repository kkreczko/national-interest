use super::Date;
use crate::data::{CountryDef, GameData, RegionDef};
use crate::ids::CountryId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Refuge {
    #[serde(default)]
    pub danger: Vec<f64>,
    #[serde(default)]
    pub base: Vec<f64>,
    #[serde(default)]
    pub dry: Vec<f64>,
    #[serde(default)]
    pub rot0: f64,
    #[serde(default)]
    pub displaced: f64,
    #[serde(default)]
    pub out: Vec<(CountryId, f64)>,
    #[serde(default)]
    pub hosted: Vec<(CountryId, f64)>,
    #[serde(default)]
    pub counted: Vec<(CountryId, f64)>,
    #[serde(default)]
    pub known: f64,
    #[serde(default)]
    pub fought: bool,
    #[serde(default)]
    pub at_war: bool,
    #[serde(default)]
    pub strain: f64,
    #[serde(default)]
    pub closed: f64,
    #[serde(default)]
    pub camps: f64,
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub left_y: f64,
    #[serde(default)]
    pub came_y: f64,
    #[serde(default)]
    pub back_y: f64,
    #[serde(default)]
    pub settled: f64,
    #[serde(default)]
    pub year: f64,
    #[serde(default)]
    pub blood: f64,
    #[serde(default)]
    pub told: BTreeMap<String, Date>,
}

impl Refuge {
    pub fn abroad(&self) -> f64 { self.out.iter().map(|x| x.1).sum() }
    pub fn guests(&self) -> f64 { self.hosted.iter().map(|x| x.1).sum() }
    pub fn early(&self, from: CountryId) -> f64 { self.counted.iter().find(|x| x.0 == from).map_or(0.0, |x| x.1) }
    pub fn above(&self) -> f64 { (self.guests() - self.known).max(0.0) }
    pub fn worst(&self) -> f64 { self.danger.iter().fold(0.0, |a: f64, b| a.max(*b)) }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Shelter { pub people: f64, pub before: f64, pub came: f64 }
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Beyond { pub grown: f64, pub active: f64, pub jobless: f64 }
type Pairs<T> = BTreeMap<i32, BTreeMap<String, BTreeMap<String, T>>>;
#[derive(Clone, Debug, Default, Deserialize)]
pub struct RefugeBook { pub starts: Pairs<Shelter>, pub beyond: Pairs<Beyond> }

impl RefugeBook {
    pub fn pair(&self, start: i32, host: &str, home: &str) -> Option<Shelter> { self.starts.get(&start)?.get(host)?.get(home).copied() }
    pub fn admit(&self, start: i32, countries: &mut [CountryDef], regions: &mut [RegionDef]) {
        for (host, homes) in self.beyond.get(&start).into_iter().flatten() {
            let Some(c) = countries.iter_mut().find(|c| c.iso3 == *host) else { continue };
            let (people, force) = (c.ind("population"), c.ind("labor_force"));
            let [mut more, mut hands, mut idle] = [0.0; 3];
            for (home, b) in homes {
                let n = self.pair(start, host, home).map_or(0.0, |x| x.people);
                more += n;
                hands += n * b.grown * b.active;
                idle += n * b.grown * b.active * b.jobless;
            }
            if people <= 0.0 || more <= 0.0 { continue; }
            let k = 1.0 + more / people;
            c.ind.insert("unemployment".into(), (c.ind("unemployment") * force + idle) / (force + hands).max(1.0));
            c.ind.insert("labor_force".into(), force + hands);
            c.ind.insert("population".into(), people * k);
            c.ind.insert("gdp_pc_ppp".into(), c.ind("gdp_pc_ppp") / k);
            for r in regions.iter_mut().filter(|r| r.iso3 == *host) { r.population *= k; r.city_pop *= k; }
        }
    }
}

pub fn refuge_book(d: &GameData) -> &'static RefugeBook {
    d.table(|d| serde_json::from_value(d.extra("society/refugees.json").expect("data/society/refugees.json is missing")).expect("data/society/refugees.json"))
}

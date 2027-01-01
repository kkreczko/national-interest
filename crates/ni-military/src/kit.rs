use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
pub struct RoleDef { pub id: String, pub price: f64, pub range: f64, pub air: f64, pub ground: f64, pub wear: f64, pub risk: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct ShipDef { pub id: String, pub price: f64, pub surface: f64, pub under: f64, pub lift: f64, pub guard: f64, pub wear: f64, pub build: i32 }
#[derive(Clone, Debug, Deserialize)]
pub struct StoreDef { pub id: String, pub price: f64, pub share: f64, pub field: String, pub reach: f64, pub bang: f64, pub dodge: f64, pub year: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct TargetDef { pub id: String, pub civil: f64, pub odium: f64, #[serde(default)] pub wreck: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct NukeDef { pub legs: [f64; 4], pub boats: f64, pub doctrine: Doctrine, pub growth: f64 }
#[derive(Deserialize)]
struct AirRow { lag: f64, skill: f64, planes: BTreeMap<String, [f64; 5]> }
#[derive(Deserialize)]
struct AirFile { starts: [i32; 5], roles: Vec<RoleDef>, countries: BTreeMap<String, AirRow> }
#[derive(Deserialize)]
struct SeaRow { lag: f64, skill: f64, ships: BTreeMap<String, [f64; 5]>, ports: BTreeMap<String, f64> }
#[derive(Deserialize)]
struct StraitRow { id: String, edge: [String; 2], keys: Vec<String>, #[serde(default)] warships: Vec<i32> }
#[derive(Deserialize)]
struct SeaFile { ships: Vec<ShipDef>, countries: BTreeMap<String, SeaRow>, straits: Vec<StraitRow> }
#[derive(Deserialize)]
struct StrikeFile { mend: f64, stores: Vec<StoreDef>, targets: Vec<TargetDef>, countries: BTreeMap<String, BTreeMap<String, [f64; 5]>>, nuclear: BTreeMap<String, NukeDef>, programs: BTreeMap<String, [f64; 5]> }

#[derive(Clone, Debug)]
pub struct AirForce { pub lag: f64, pub skill: f64, pub planes: [f64; 8] }
#[derive(Clone, Debug)]
pub struct Navy { pub lag: f64, pub skill: f64, pub ships: Hulls, pub ports: Vec<(RegionId, f64)> }
#[derive(Clone, Debug)]
pub struct Strait { pub id: String, pub seas: [u16; 2], pub keys: Vec<CountryId>, pub shut: bool }
#[derive(Default)]
pub struct Kit {
    pub roles: Vec<RoleDef>, pub ships: Vec<ShipDef>, pub stores: Vec<StoreDef>, pub targets: Vec<TargetDef>,
    pub air: BTreeMap<String, AirForce>, pub navy: BTreeMap<String, Navy>, pub depot: BTreeMap<String, Stores>, pub nukes: BTreeMap<String, NukeDef>,
    pub programs: BTreeMap<String, f64>, pub mend: f64, pub straits: Vec<Strait>, pub power: Vec<IndustryId>, pub fuel: Vec<IndustryId>, pub arms: Vec<IndustryId>, pub drones: usize, pub seas: Vec<String>,
}

fn parse<T: serde::de::DeserializeOwned>(d: &GameData, k: &str) -> Result<T, String> { serde_json::from_value(d.extra(k).ok_or(format!("missing file {k}"))?).map_err(|e| format!("{k}: {e}")) }

pub fn load(d: &GameData) -> Result<Kit, String> {
    let (air, sea, strike): (AirFile, SeaFile, StrikeFile) = (parse(d, "military/air.json")?, parse(d, "military/navy.json")?, parse(d, "military/strategic.json")?);
    let at = (0..5).min_by_key(|i| (air.starts[*i] - d.start).abs()).unwrap_or(4);
    let n = d.regions.len() as u16;
    let sea_ix = |k: &str| d.network.basins.iter().position(|b| b.id == k).map(|i| n + i as u16).ok_or(format!("unknown sea {k}"));
    let pick = |m: &BTreeMap<String, [f64; 5]>, k: &str| m.get(k).map_or(0.0, |v| v[at]);
    let trade = |v: &[&str]| v.iter().filter_map(|k| d.industries.iter().position(|x| x.id == *k)).map(|i| IndustryId(i as u16)).collect::<Vec<_>>();
    Ok(Kit {
        air: air.countries.iter().map(|(k, v)| (k.clone(), AirForce { lag: v.lag, skill: v.skill, planes: std::array::from_fn(|i| pick(&v.planes, Craft::ALL[i].id())) })).collect(),
        navy: sea.countries.iter().map(|(k, v)| (k.clone(), Navy { lag: v.lag, skill: v.skill, ships: std::array::from_fn(|i| pick(&v.ships, Ship::ALL[i].id())), ports: v.ports.iter().filter_map(|(r, s)| Some((d.find_region(r)?, *s))).collect() })).collect(),
        depot: strike.countries.iter().map(|(k, v)| (k.clone(), std::array::from_fn(|i| pick(v, Store::ALL[i].id())))).collect(),
        straits: sea.straits.iter().map(|s| Ok(Strait { id: s.id.clone(), seas: [sea_ix(&s.edge[0])?, sea_ix(&s.edge[1])?], keys: s.keys.iter().filter_map(|k| d.find_country(k)).collect(), shut: s.warships.contains(&d.start) })).collect::<Result<_, String>>()?,
        roles: air.roles, ships: sea.ships, stores: strike.stores, targets: strike.targets, mend: strike.mend, nukes: strike.nuclear, programs: strike.programs.iter().map(|(k, v)| (k.clone(), v[at])).collect(),
        power: d.industries.iter().enumerate().filter(|x| x.1.id.starts_with("power_")).map(|x| IndustryId(x.0 as u16)).collect(),
        fuel: trade(&["oil_refining", "nuclear_fuel_ind"]), arms: trade(&["arms_ind", "advanced_arms", "aerospace"]), drones: d.good("drones").i(), seas: d.network.basins.iter().map(|x| x.id.clone()).collect(),
    })
}

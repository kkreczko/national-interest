use crate::kit::{self, Kit};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

pub const KM_PER_CELL: f64 = 2.0;
pub const ERA: [&str; 8] = ["land", "land", "land", "missiles", "missiles", "air", "land", "land"];

#[derive(Clone, Debug, Deserialize)]
pub struct GearDef { pub id: String, pub price: f64, pub good: String, pub share: f64, pub wear: f64, pub soft: f64, pub hard: f64, pub armor: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct ArmDef { pub id: String, pub men: f64, pub soft: f64, pub hard: f64, pub range: f64, pub speed: f64, pub pieces: usize, pub need: Gear }
#[derive(Deserialize)]
struct Arms { gear: Vec<GearDef>, arms: Vec<ArmDef> }
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Ground { pub hills: f64, pub forest: f64, pub town: f64, pub river: f64, pub low: f64 }
#[derive(Clone, Copy, Debug)]
pub struct Border { pub to: RegionId, pub km: f64, pub river: f64, pub climb: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Order { pub mix: String, pub land: f64, pub lag: f64, pub fleet: BTreeMap<String, f64>, pub stock: BTreeMap<String, f64>, pub experience: f64, pub overseas: f64 }
#[derive(Default, Deserialize)]
struct Orders { year: i32, mixes: BTreeMap<String, BTreeMap<String, f64>>, countries: BTreeMap<String, Order> }

#[derive(Clone, Debug, Deserialize)]
pub struct Posts { pub forward: f64, pub half: f64, pub reserve: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Plans { pub monthly: f64, pub posts: Posts }

pub struct Book {
    pub gear: Vec<GearDef>, pub arms: Vec<ArmDef>, pub ground: Vec<Ground>, pub borders: Vec<Vec<Border>>,
    pub orders: BTreeMap<String, Order>, pub mixes: BTreeMap<String, [f64; 10]>, pub fresh: bool,
    pub goods: Vec<usize>, pub shells: usize, pub fuel: usize, pub missiles: usize, pub kit: Kit, pub rates: crate::need::Rates, pub ranks: crate::need::Ranks, pub plans: Plans, pub field: crate::field::Rules, pub home: &'static HomeRules,
}

fn load(d: &GameData) -> Result<Book, String> {
    let get = |k: &str| d.extra(k).ok_or(format!("missing file {k}"));
    let arms: Arms = serde_json::from_value(get("military/arms.json")?).map_err(|e| format!("military/arms.json: {e}"))?;
    let orders: Orders = serde_json::from_value(get("military/orders.json")?).map_err(|e| format!("military/orders.json: {e}"))?;
    let t = get("military/terrain.json")?;
    let mut ground = vec![Ground::default(); d.regions.len()];
    for x in t["regions"].as_array().into_iter().flatten() {
        if let Some(r) = x["id"].as_str().and_then(|k| d.find_region(k)) { ground[r.i()] = serde_json::from_value(x.clone()).map_err(|e| format!("military/terrain.json: {e}"))?; }
    }
    let mut borders = vec![vec![]; d.regions.len()];
    for x in t["borders"].as_array().into_iter().flatten() {
        let (Some(a), Some(b)) = (x[0].as_str().and_then(|k| d.find_region(k)), x[1].as_str().and_then(|k| d.find_region(k))) else { continue };
        let (km, river, climb) = (x[2].as_f64().unwrap_or(20.0), x[3].as_f64().unwrap_or(0.0), x[4].as_f64().unwrap_or(0.3));
        borders[a.i()].push(Border { to: b, km, river, climb });
        borders[b.i()].push(Border { to: a, km, river, climb });
    }
    for v in &mut borders { v.sort_by_key(|x| x.to); }
    let mixes = orders.mixes.iter().map(|(k, m)| (k.clone(), std::array::from_fn(|i| m.get(Arm::ALL[i].id()).copied().unwrap_or(0.0)))).collect();
    let good = |k: &str| d.good(k).i();
    Ok(Book {
        kit: kit::load(d)?, rates: serde_json::from_value(get("military/needs.json")?).map_err(|e| format!("military/needs.json: {e}"))?,
        ranks: serde_json::from_value(get("military/people.json")?).map_err(|e| format!("military/people.json: {e}"))?,
        home: home_rules(d),
        field: serde_json::from_value(get("military/field.json")?).map_err(|e| format!("military/field.json: {e}"))?,
        plans: serde_json::from_value(get("military/plans.json")?).map_err(|e| format!("military/plans.json: {e}"))?,
        goods: arms.gear.iter().map(|g| good(&g.good)).collect(), gear: arms.gear, arms: arms.arms, ground, borders, orders: orders.countries, mixes,
        fresh: (d.start - orders.year).abs() <= 8, shells: good("small_arms"), fuel: good("motor_fuels"), missiles: good("advanced_weapons"),
    })
}
pub fn book(d: &GameData) -> &'static Book { d.table(|d| load(d).unwrap_or_else(|e| panic!("military data: {e}"))) }

pub fn age(year: f64) -> f64 { ((year - 2000.0) / 40.0).clamp(-2.5, 2.0).exp() }
pub fn wheels(u: &Unit) -> f64 { (u.gear[6] / u.need[6].max(1.0)).min(1.0) }
pub fn skill(u: &Unit) -> f64 { 0.5 + 0.6 * u.training + 0.4 * u.experience }
pub fn fire(b: &Book, u: &Unit) -> [f64; 3] {
    let a = &b.arms[u.arm.i()];
    let crew = (u.men / u.full.max(1.0)).clamp(0.0, 1.1);
    let size = u.full / a.men;
    let mut out = [a.soft * size * crew, a.hard * size * crew, 0.0];
    for (i, g) in b.gear.iter().enumerate() {
        let n = u.gear[i] * age(u.year[i]) * crew.min(1.0).sqrt();
        out[0] += n * g.soft;
        out[1] += n * g.hard;
        out[2] += n * g.armor;
    }
    out
}
pub fn above(b: &Book, u: &Unit) -> [f64; 2] {
    let all = fire(b, u);
    let crew = (u.men / u.full.max(1.0)).clamp(0.0, 1.1);
    let mut out = [0.0; 2];
    for (i, g) in b.gear.iter().enumerate().filter(|x| b.field.above[x.0]) {
        let n = u.gear[i] * age(u.year[i]) * crew.min(1.0).sqrt();
        out[0] += n * g.soft;
        out[1] += n * g.hard;
    }
    [out[0] / all[0].max(1e-9), out[1] / all[1].max(1e-9)]
}
pub fn power(b: &Book, u: &Unit) -> f64 {
    let f = fire(b, u);
    (f[0] + 0.7 * f[1]) / 400.0 * skill(u) * (0.35 + 0.65 * u.morale) * (0.25 + 0.75 * u.org) * (0.2 + 0.8 * u.supply.min(0.3 + u.ammo))
}
pub fn edge(c: &Country) -> f64 { c.tech.effect("military.land").clamp(0.5, 2.0).sqrt() }
pub fn worth(b: &Book, g: &Gear, y: &Gear) -> f64 { (0..8).map(|i| g[i] * b.gear[i].price * age(y[i])).sum() }
pub fn equipped(b: &Book, u: &Unit) -> f64 {
    let (mut a, mut n) = (0.0, 0.0);
    for i in 0..8 { let v = b.gear[i].price.sqrt() * u.need[i].sqrt(); a += v * (u.gear[i] / u.need[i].max(1e-9)).min(1.0); n += v; }
    a / f64::max(n, 1e-9)
}

pub fn holder(w: &World, r: RegionId) -> CountryId { w.region(r).occupied_by.unwrap_or(w.region_loc[r.i()].0) }
pub fn side_of(x: &War, c: CountryId) -> Option<usize> { if x.attackers.contains(&c) { Some(0) } else if x.defenders.contains(&c) { Some(1) } else { None } }
pub fn members(x: &War, s: usize) -> &Vec<CountryId> { if s == 0 { &x.attackers } else { &x.defenders } }
pub fn fights(w: &World, c: CountryId) -> impl Iterator<Item = (usize, &War)> { w.wars.iter().enumerate().filter(move |(_, x)| x.until.is_none() && side_of(x, c).is_some()) }
pub fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    (la.sin() * lb.sin() + la.cos() * lb.cos() * (a.1 - b.1).to_radians().cos()).clamp(-1.0, 1.0).acos() * 6371.0
}
pub fn apart(w: &World, a: RegionId, b: RegionId) -> f64 { let (x, y) = (w.region(a), w.region(b)); km((x.lat, x.lon), (y.lat, y.lon)) }
pub fn cref(c: CountryId) -> EntityRef { EntityRef::Country(c) }
pub fn mean<'a>(units: impl Iterator<Item = &'a Unit>, f: impl Fn(&Unit) -> f64) -> f64 {
    let (mut a, mut n) = (0.0, 0.0);
    for u in units { a += f(u) * u.men; n += u.men; }
    if n > 0.0 { a / n } else { 0.0 }
}

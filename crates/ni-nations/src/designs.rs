use crate::power::*;
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Rules { pub ally: f64, pub grave: f64, pub months: i32 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/designs.json").expect("nations/designs.json")).expect("nations/designs.json")) }

pub fn grievance(w: &World, d: &GameData, of: CountryId, on: CountryId) -> f64 {
    let k = rules(d);
    1.0 - w.info.unmasked.iter().filter(|u| u.against == of && u.by == on && w.date.months_since(u.date) < k.months).map(|u| 1.0 - u.weight).product::<f64>()
}
pub fn solidarity(w: &World, d: &GameData, of: CountryId, on: CountryId) -> f64 {
    let k = rules(d);
    w.info.unmasked.iter().filter(|u| u.by == on && u.against != of && u.weight > k.grave && w.date.months_since(u.date) < k.months && allied(w, of, u.against)).map(|u| k.ally * u.weight).fold(0.0, f64::max)
}

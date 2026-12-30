use super::Date;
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
    pub fought: bool,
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
    pub fn fresh(&self) -> f64 { (self.guests() - self.counted.iter().map(|x| x.1).sum::<f64>()).max(0.0) }
    pub fn worst(&self) -> f64 { self.danger.iter().fold(0.0, |a: f64, b| a.max(*b)) }
}

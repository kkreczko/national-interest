use crate::data::GameData;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LendRules {
    pub law: f64,
    pub law_span: [f64; 2],
    pub direct: f64,
    pub direct_span: [f64; 2],
    pub built: f64,
    pub starts: BTreeMap<String, BTreeMap<String, f64>>,
}

pub fn lend_rules(d: &GameData) -> &'static LendRules { d.table(|d| serde_json::from_value(d.extra("economy/lenders.json").expect("data/economy/lenders.json")).expect("data/economy/lenders.json")) }

impl super::Bureaus {
    pub fn turned(&self, span: [f64; 2]) -> f64 { if self.ready { (self.fair - self.fair0).clamp(span[0], span[1]) } else { 0.0 } }
}

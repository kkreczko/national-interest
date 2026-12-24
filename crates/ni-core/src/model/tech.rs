use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TECH_FIELDS: [&str; 16] = ["energy", "materials", "machinery", "electronics", "computing", "biotech", "agriculture", "transport", "space", "land", "air", "naval", "missiles", "nuclear", "cyber", "sensors"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tech {
    #[serde(default)]
    pub level: BTreeMap<String, f64>,
}
impl Tech {
    pub fn year(&self, field: &str) -> f64 { self.level.get(field).copied().unwrap_or(2000.0) }
}

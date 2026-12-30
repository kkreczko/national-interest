use ni_core::prelude::*;
use serde::{Deserialize, de::DeserializeOwned};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrimeRules {
    pub base: f64,
    pub money: [f64; 2],
    pub rich: f64,
    pub jobless: [f64; 2],
    pub unequal: [f64; 2],
    pub shadow: f64,
    pub police: [f64; 2],
    pub honest: f64,
    pub powers: f64,
    pub gangs: f64,
    pub drug_programme: f64,
    pub guns: f64,
    pub damage: f64,
    pub goal_least: f64,
    pub months: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IllsRules {
    pub goods: Vec<String>,
    pub market_bound: [f64; 2],
    pub market: f64,
    pub slump: f64,
    pub worn: f64,
    pub shield_least: f64,
    pub mood: [f64; 3],
    pub habit: [f64; 2],
    pub prevent: [f64; 2],
    pub punish: [f64; 2],
    pub addiction_most: f64,
    pub addiction_months: f64,
    pub resist_start: [f64; 3],
    pub resist_start_bound: [f64; 2],
    pub resist_growth: f64,
    pub resist_prevent: f64,
    pub resist_farm: [f64; 2],
    pub resist_tools: [f64; 3],
    pub resist_law: [f64; 2],
    pub resist_fight: [f64; 2],
    pub resist_bound: [f64; 2],
    pub elder_ages: [usize; 4],
    pub elder_service: [f64; 2],
    pub elder_nurses: [f64; 3],
    pub elder_bound: [f64; 2],
    pub elder_months: f64,
    pub burden_addiction: [f64; 3],
    pub burden_resist: f64,
    pub burden_elder: f64,
    pub news_addiction: [f64; 3],
    pub news_resist: [f64; 3],
    pub news_elder: [f64; 3],
}

fn load<T: DeserializeOwned>(d: &GameData, file: &str) -> T {
    let mut v = d.extra(file).unwrap_or_else(|| panic!("data/{file} is missing"));
    if let Some(o) = v.as_object_mut() { o.remove("sources"); }
    serde_json::from_value(v).unwrap_or_else(|e| panic!("data/{file}: {e}"))
}
pub fn crime_rules(d: &GameData) -> &'static CrimeRules { d.table(|d| load(d, "society/crime_rules.json")) }
pub fn ills_rules(d: &GameData) -> &'static IllsRules { d.table(|d| load(d, "society/ills_rules.json")) }

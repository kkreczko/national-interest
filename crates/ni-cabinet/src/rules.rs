use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeskRules {
    pub kept_deeds: usize,
    pub kept_studies: usize,
    pub kept_matters: usize,
    pub settled: i32,
    pub answer: [i32; 2],
    pub news: [f64; 3],
    pub cost: f64,
    pub pact_cost: f64,
    pub pact_growth: f64,
    pub pact_stability: f64,
    pub oppose: f64,
    pub amend: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrdersRules {
    pub deficit_cap: f64,
    pub defence_floor: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MindsRules {
    pub warn: f64,
    pub press: f64,
    pub relief: f64,
    pub resign: f64,
    pub calm: f64,
    pub kept: usize,
    pub sore: [f64; 4],
    pub outspoken: f64,
    pub again: i32,
    pub taste: f64,
    pub budget: f64,
    pub trifle: f64,
    pub hurt_act: f64,
    pub hurt_most: f64,
    pub hurt_barred: f64,
    pub barred_most: f64,
    pub hurt_refused: f64,
    pub strain_most: f64,
    pub strain_gone: f64,
    pub leaver: f64,
    pub asks_honest: f64,
    pub goes_loyal: f64,
    pub leak: [f64; 2],
    pub leak_scandal: f64,
    pub leak_relief: f64,
    pub memory_warned: f64,
    pub memory_refused: f64,
    pub memory_left: f64,
    pub news_warn: f64,
    pub news_relief: f64,
    pub news_leak: f64,
    pub news_resign: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PurseRules {
    pub blur: f64,
    pub told: f64,
    pub taken_back: f64,
    pub response: f64,
    pub tighten: f64,
    pub tighten_most: f64,
    pub held_most: f64,
    pub pinned: [f64; 2],
    pub relief: f64,
    pub relief_all: f64,
    pub pact_inflation: f64,
    pub pact_expected: f64,
    pub pact_deficit: f64,
    pub pact_months: i32,
    pub pact_rest: i32,
    pub news_pact: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StakesRules {
    pub money: f64,
    pub budget: f64,
    pub capital: f64,
    pub reform: f64,
    pub odds: f64,
    pub timid: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SteerRules {
    pub reserve: f64,
    pub most_open: usize,
    pub most_moves: usize,
    pub rank: [f64; 3],
    pub own: BTreeMap<String, Vec<String>>,
    pub no_office: f64,
    pub scale: f64,
    pub growth: [f64; 3],
    pub prices: [f64; 3],
    pub jobs: [f64; 2],
    pub order: [f64; 2],
    pub army: [f64; 3],
    pub alliances: [f64; 2],
    pub election: [f64; 2],
    pub programme: [f64; 2],
    pub bias: f64,
    pub bias_honest: f64,
    pub again: i32,
    pub object: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewRules {
    pub least: f64,
    pub budget: f64,
    pub figure: f64,
    pub said: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub desk: DeskRules,
    pub orders: OrdersRules,
    pub minds: MindsRules,
    pub purse: PurseRules,
    pub stakes: StakesRules,
    pub steer: SteerRules,
    pub view: ViewRules,
    pub forms: Forms,
}
impl Rules {
    fn load(d: &GameData) -> Rules {
        let mut v = d.extra("cabinet/rules.json").expect("data/cabinet/rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).unwrap_or_else(|e| panic!("data/cabinet/rules.json: {e}"))
    }
}
pub fn rules(d: &GameData) -> &'static Rules { d.table(Rules::load) }

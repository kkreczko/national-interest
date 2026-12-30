use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoodsRules {
    pub trace: f64,
    pub elasticity: f64,
    pub reach: f64,
    pub pull: f64,
    pub stride: f64,
    pub held: [f64; 2],
    pub heap: f64,
    pub heap_span: [f64; 2],
    pub flood: f64,
    pub news: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandRules {
    pub army: f64,
    pub debt: f64,
    pub support: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoneyRules {
    pub credibility: f64,
    pub bank_paid: f64,
    pub purse_taken: f64,
    pub panic: f64,
    pub trust_bank: f64,
    pub firms_fear: f64,
    pub homes_fear: f64,
    pub crash_mood: f64,
    pub mania_mood: f64,
    pub windfall: f64,
    pub news_debt: f64,
    pub news_purse: f64,
    pub news_crash: f64,
    pub news_mania: f64,
    pub news_firm: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureRules {
    pub drought: [f64; 3],
    pub rain: [f64; 2],
    pub heat: [f64; 3],
    pub frost: f64,
    pub ash: [f64; 2],
    pub near_slope: f64,
    pub near_base: f64,
    pub near_reach: f64,
    pub near_less: f64,
    pub near_aim: f64,
    pub veil_size: [f64; 6],
    pub veil_cold: [f64; 6],
    pub veil_rise: f64,
    pub veil_months: f64,
    pub veil_least: f64,
    pub veil_end: [f64; 2],
    pub fall_size: f64,
    pub fall_reach: f64,
    pub fall_grow: f64,
    pub fall_far: f64,
    pub fall_core: f64,
    pub fall_most: f64,
    pub hit_size: f64,
    pub hit_base: f64,
    pub hit_grow: f64,
    pub hit_most: f64,
    pub dead: f64,
    pub dead_grow: f64,
    pub dead_care: f64,
    pub mood: f64,
    pub mood_most: f64,
    pub news_base: f64,
    pub news_grow: f64,
    pub news_most: f64,
    pub ash_month: f64,
    pub ash_grow: f64,
    pub ash_strength: f64,
    pub ash_most: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewsRules {
    pub kept_silence: f64,
    pub claim: f64,
    pub reach: f64,
    pub reach_most: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TechRules {
    pub years: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoliticsRules {
    pub rising_least: f64,
    pub health: f64,
    pub stress: f64,
    pub secret_age: i32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderRules {
    pub clarity: [f64; 3],
    pub ruler_influence: f64,
    pub ruler_wealth: f64,
    pub heir_influence: f64,
    pub heir_wealth: f64,
    pub leader_influence: f64,
    pub leader_wealth: f64,
    pub child_from: i32,
    pub child_now: i32,
    pub child_gap: [i32; 2],
    pub sibling_gap: i32,
    pub heir_gap: i32,
    pub successor_gap: i32,
    pub successor_age: i32,
    pub adult: i32,
    pub support_least: f64,
    pub news: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarRules {
    pub kept: f64,
    pub kit_most: f64,
    pub reliability: f64,
    pub legs: [f64; 4],
    pub news_army: f64,
    pub news_heads: f64,
    pub strikes: usize,
    pub alone: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleRules {
    pub crowd: f64,
    pub lost_fear: f64,
    pub lost_fear_most: f64,
    pub lost_shock: f64,
    pub lost_shock_most: f64,
    pub lost_mood: f64,
    pub lost_mood_most: f64,
    pub taken: f64,
    pub cohesion: f64,
    pub cohesion_least: f64,
    pub news_base: f64,
    pub news_grow: f64,
    pub news_most: f64,
    pub news_arrived: f64,
    pub news_moved: f64,
    pub anger: [f64; 6],
    pub fear: [f64; 2],
    pub hope: [f64; 4],
    pub hope_most: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiseaseRules {
    pub lethal_most: f64,
    pub seeded: f64,
    pub news_over: f64,
    pub news_vaccine: f64,
    pub news_gone: f64,
    pub life: [f64; 2],
    pub maker_year: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogRules {
    pub news: f64,
    pub shown: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomeRules {
    pub poor: f64,
    pub rich: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub goods: GoodsRules,
    pub land: LandRules,
    pub money: MoneyRules,
    pub nature: NatureRules,
    pub news: NewsRules,
    pub tech: TechRules,
    pub politics: PoliticsRules,
    pub order: OrderRules,
    pub war: WarRules,
    pub people: PeopleRules,
    pub disease: DiseaseRules,
    pub log: LogRules,
    pub income: IncomeRules,
    pub forms: Forms,
}
impl Rules {
    fn load(d: &GameData) -> Rules {
        let mut v = d.extra("god/rules.json").expect("data/god/rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).unwrap_or_else(|e| panic!("data/god/rules.json: {e}"))
    }
}
pub fn rules(d: &GameData) -> &'static Rules { d.table(Rules::load) }

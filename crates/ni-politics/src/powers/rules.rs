use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CourtRules {
    pub floor: f64,
    pub bench: [f64; 2],
    pub harsh: BTreeMap<String, f64>,
    pub move_from: f64,
    pub rights: [f64; 2],
    pub tax_from: f64,
    pub tax: [f64; 2],
    pub seized: f64,
    pub state_rule: [f64; 2],
    pub closed: [f64; 2],
    pub other_rule: f64,
    pub vested_from: f64,
    pub vested_ease: [f64; 2],
    pub guarantee: f64,
    pub ban_death: f64,
    pub ban_right: f64,
    pub ban_other: [f64; 2],
    pub limit_right: f64,
    pub limit_other: f64,
    pub good: f64,
    pub ban_party: f64,
    pub decree: [f64; 2],
    pub named: f64,
    pub named_most: usize,
    pub bias: f64,
    pub constitution: [f64; 4],
    pub reading: f64,
    pub views_doctrine: f64,
    pub views: [f64; 2],
    pub government: f64,
    pub fear: [f64; 2],
    pub pressure: [f64; 2],
    pub appointed: [f64; 2],
    pub reason_shown: f64,
    pub quorum: f64,
    pub doctrine: [f64; 2],
    pub harmed: f64,
    pub slow: [f64; 3],
    pub doctrine_due: i32,
    pub due: [i32; 2],
    pub cases_kept: usize,
    pub stuck: i32,
    pub obey_by: i32,
    pub struck_capital: f64,
    pub obeyed: f64,
    pub defy_legitimacy: [f64; 2],
    pub defy_mood: [f64; 2],
    pub defy_independence: f64,
    pub defy_authority: f64,
    pub authority_least: f64,
    pub defy_views: [f64; 2],
    pub defy_views_bounds: [f64; 2],
    pub defy_judges: f64,
    pub defiant: [f64; 4],
    pub defiant_autocrat: f64,
    pub named_age: i32,
    pub fit: [f64; 5],
    pub fit_relation: f64,
    pub assured: f64,
    pub commission: [f64; 2],
    pub named_by: [f64; 2],
    pub own_camp: f64,
    pub judge_influence: f64,
    pub grateful: [f64; 2],
    pub leaves_at: i32,
    pub authority_to: [f64; 2],
    pub authority_pace: f64,
    pub vacancy: i32,
    pub consent_least: f64,
    pub pick: [f64; 2],
    pub loud_case: f64,
    pub loud_stuck: f64,
    pub loud_struck: f64,
    pub loud_upheld: f64,
    pub loud_obeyed: f64,
    pub loud_defied: f64,
    pub loud_named: f64,
    pub loud_left: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresidentRules {
    pub limit: f64,
    pub trust: [f64; 2],
    pub campaign: f64,
    pub weight: [f64; 2],
    pub full_size: f64,
    pub own_camp: f64,
    pub relations: f64,
    pub rivalry: [f64; 3],
    pub voters: [f64; 2],
    pub constitution: [f64; 2],
    pub fear: f64,
    pub leverage: f64,
    pub reason_shown: f64,
    pub agreed: f64,
    pub neutral: f64,
    pub merit: f64,
    pub senate: [f64; 4],
    pub senate_own: f64,
    pub veto_office: [f64; 2],
    pub office: [f64; 5],
    pub feud_fades: f64,
    pub refused_kept: i32,
    pub initiative_powers: f64,
    pub bills_most: usize,
    pub initiative: [f64; 4],
    pub idea: [f64; 2],
    pub refusals_kept: i32,
    pub veto_feud: f64,
    pub veto_buzz: [f64; 4],
    pub offer_trust: [f64; 3],
    pub offer_bounds: [f64; 2],
    pub offer_law: [f64; 3],
    pub offer_office: [f64; 3],
    pub offer_region: [f64; 6],
    pub offer_bill: [f64; 3],
    pub loud_bill: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeskRules {
    pub dearest: f64,
    pub favour: f64,
    pub reserve: f64,
    pub bought: f64,
    pub loud_upper: [f64; 2],
    pub loud_threat: [f64; 2],
    pub deal_capital: f64,
    pub deal_kept: f64,
    pub deal_backing: f64,
    pub deal_months: i32,
    pub deal_feud: f64,
    pub loud_deal: f64,
    pub judge_capital: f64,
    pub judge_outsider: f64,
    pub judge_pliant: f64,
    pub loud_blocked: f64,
    pub pack_trust: f64,
    pub pack_capital: [f64; 2],
    pub pack_legitimacy: f64,
    pub pack_authority: [f64; 2],
    pub pack_independence: f64,
    pub pack_relation: f64,
    pub loud_packed: f64,
    pub obey_capital: f64,
    pub defy_capital: f64,
    pub region_capital: f64,
    pub region_share: f64,
    pub region_money: [f64; 3],
    pub region_yields: f64,
    pub region_memory: f64,
    pub force_capital: [f64; 2],
    pub force_legitimacy: f64,
    pub force_relation: f64,
    pub force_months: i32,
    pub force_memory: f64,
    pub loud_forced: f64,
    pub signed_worth: [f64; 2],
    pub withdrawn_worth: f64,
    pub obeyed_worth: [f64; 2],
    pub defied_worth: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecreeRules {
    pub capital: f64,
    pub tariff_power: f64,
    pub autocrat: [f64; 3],
    pub emergency: [f64; 2],
    pub strong_power: f64,
    pub strong: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseRules {
    pub chance_spread: f64,
    pub constitutional: f64,
    pub region_weight: f64,
    pub party_line: f64,
    pub relation: f64,
    pub independent: [f64; 2],
    pub independent_bounds: [f64; 2],
    pub landslide: f64,
    pub renewed: [f64; 2],
    pub loud_election: f64,
    pub others_leave: f64,
    pub appointed_most: f64,
    pub appointed_pace: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionsRules {
    pub incumbent: f64,
    pub ruling: f64,
    pub goodwill: [f64; 4],
    pub first_vote: [i32; 2],
    pub term: i32,
    pub relation: [f64; 3],
    pub calm_from: f64,
    pub strain_capital: f64,
    pub loud_election: f64,
    pub news_most: usize,
    pub skill: [f64; 2],
    pub resistance: f64,
    pub federal_least: f64,
    pub refuses: [f64; 3],
    pub refusals_kept: usize,
    pub loud_refuses: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelsRules {
    pub size: u32,
    pub soft: [f64; 2],
    pub cold: f64,
    pub influence: f64,
    pub lasts: i32,
    pub loud: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub court: CourtRules,
    pub president: PresidentRules,
    pub desk: DeskRules,
    pub decree: DecreeRules,
    pub house: HouseRules,
    pub regions: RegionsRules,
    pub panels: PanelsRules,
}
pub fn rules(d: &GameData) -> &'static Rules {
    d.table(|d| {
        let mut v = d.extra("politics/power_rules.json").expect("data/politics/power_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/power_rules.json does not hold every rule of courts, heads of state and decrees")
    })
}

use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VotesRules {
    pub strain_debt_from: f64,
    pub strain_deficit: [f64; 2],
    pub shown: f64,
    pub budget: [f64; 4],
    pub budget_bounds: [f64; 2],
    pub voters: [f64; 2],
    pub sponsors: [f64; 2],
    pub touched: f64,
    pub lead: f64,
    pub partner: [f64; 3],
    pub friendly: f64,
    pub opposition: [f64; 2],
    pub loyalty: [f64; 3],
    pub relations: f64,
    pub own_bill: f64,
    pub deal: f64,
    pub steep: f64,
    pub discipline: f64,
    pub leverage: f64,
    pub funds: f64,
    pub interest: [f64; 2],
    pub fear: f64,
    pub grudge: [f64; 4],
    pub line_most: f64,
    pub loyal: [f64; 2],
    pub united: [f64; 2],
    pub rebel_from: f64,
    pub rebel_votes: f64,
    pub rebel_most: [u32; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LikingRules {
    pub policy: [f64; 2],
    pub switch: f64,
    pub scale: f64,
    pub scope: [f64; 2],
    pub tariff_axes: [f64; 4],
    pub tariff: [f64; 2],
    pub embargo_axes: [f64; 4],
    pub embargo: [f64; 4],
    pub border_open: f64,
    pub border: [f64; 4],
    pub border_people: [f64; 4],
    pub border_goods: [f64; 4],
    pub export_axes: [f64; 4],
    pub export: f64,
    pub subsidy_axes: [f64; 4],
    pub subsidy: f64,
    pub legal_axes: [f64; 4],
    pub legal: f64,
    pub price_axes: [f64; 4],
    pub price: f64,
    pub nationalize_axes: [f64; 4],
    pub nationalize: [f64; 2],
    pub privatize_axes: [f64; 4],
    pub privatize: f64,
    pub program_axes: [f64; 4],
    pub program: [f64; 2],
    pub cancel_axes: [f64; 4],
    pub cancel: f64,
    pub regime_end: [f64; 3],
    pub regime_open: [f64; 2],
    pub regime_other: [f64; 2],
    pub term: [f64; 3],
    pub institution: f64,
    pub ban_own: f64,
    pub ban: [f64; 4],
    pub chaos: [f64; 2],
    pub most: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageRules {
    pub guarded: [f64; 2],
    pub fair_months: i32,
    pub fair_paid: f64,
    pub seized_below: f64,
    pub same: f64,
    pub absent: f64,
    pub doubt: f64,
    pub overturned: f64,
    pub close: f64,
    pub sure: [f64; 2],
    pub bills_kept: usize,
    pub laws_kept: usize,
    pub rebels_kept: usize,
    pub loud_passed: [f64; 2],
    pub loud_lost: [f64; 2],
    pub loud_other: f64,
    pub lost_capital: f64,
    pub lost_legitimacy: f64,
    pub partner_left: [f64; 2],
    pub helped: f64,
    pub grievance: [f64; 3],
    pub elites: [f64; 3],
    pub relation: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegimeRules {
    pub banned: [f64; 2],
    pub loud_banned: [f64; 3],
    pub returns: f64,
    pub loud_change: f64,
    pub sooner: i32,
    pub ruler_age: i32,
    pub term_least: i32,
    pub term: i32,
    pub veto_override: f64,
    pub powers: [f64; 2],
    pub first_vote: i32,
    pub next_vote: i32,
    pub freed: f64,
    pub clarity: [f64; 3],
    pub seized: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BargainRules {
    pub margin: f64,
    pub trust: [f64; 4],
    pub trust_bounds: [f64; 2],
    pub law: [f64; 3],
    pub office: [f64; 4],
    pub region: [f64; 5],
    pub bill: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub votes: VotesRules,
    pub liking: LikingRules,
    pub passage: PassageRules,
    pub regime: RegimeRules,
    pub bargain: BargainRules,
}
pub fn rules(d: &GameData) -> &'static Rules {
    d.table(|d| {
        let mut v = d.extra("politics/rules.json").expect("data/politics/rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/rules.json does not hold every rule of parliaments, parties and governments")
    })
}

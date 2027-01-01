use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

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
    pub treaty: f64,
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
pub struct PartiesRules {
    pub live_most: usize,
    pub ever_most: usize,
    pub closed_from: f64,
    pub tie: [f64; 2],
    pub opinion: f64,
    pub member: f64,
    pub share: [f64; 2],
    pub new: [f64; 3],
    pub founder_money: [f64; 2],
    pub strongholds: [f64; 2],
    pub courted: f64,
    pub founder_influence: f64,
    pub founder_memory: f64,
    pub patron: [f64; 4],
    pub backers_most: usize,
    pub recruit: [f64; 5],
    pub hidden: [f64; 7],
    pub hidden_bounds: [f64; 2],
    pub launched: f64,
    pub refused_memory: f64,
    pub loud_refused: [f64; 3],
    pub outcry_free: [f64; 2],
    pub outcry_other: f64,
    pub outcry_revolt: [f64; 2],
    pub outcry_groups: [f64; 4],
    pub outcry_abroad: [f64; 2],
    pub merge_keep: [f64; 5],
    pub merge_funds: f64,
    pub merge_after: [f64; 5],
    pub merge_issue: [f64; 2],
    pub merge_memory: f64,
    pub loud_merged: [f64; 3],
    pub buzz_most: f64,
    pub prospects: [f64; 5],
    pub slump_from: f64,
    pub renewal_strain: [f64; 2],
    pub renewal_weight: [f64; 2],
    pub scandal_from: f64,
    pub rename_from: [f64; 3],
    pub rename_pause: i32,
    pub fade: (f64, i32, i32),
    pub fade_back: i32,
    pub fade_left: usize,
    pub loud_dissolved: f64,
    pub crown: [f64; 3],
    pub crown_memory: f64,
    pub crown_rival: f64,
    pub crown_size: [f64; 2],
    pub loud_crown: f64,
    pub renamed: [f64; 3],
    pub loud_renamed: f64,
    pub front: [f64; 3],
    pub loud_front: f64,
    pub counted: [f64; 5],
    pub strain_most: f64,
    pub entered: [f64; 2],
    pub pooled: f64,
    pub revived: [f64; 2],
    pub loud_revived: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundingRules {
    pub age: [i32; 2],
    pub grudge_in_office: f64,
    pub tied: [f64; 4],
    pub fits: [f64; 2],
    pub resolve_by: [f64; 6],
    pub resolve: f64,
    pub place_from: f64,
    pub kind_civic: f64,
    pub kind_issue: [f64; 2],
    pub kind_protest: [f64; 2],
    pub kind_regional: [f64; 2],
    pub kind_union: [f64; 2],
    pub kind_officer: f64,
    pub kind_religious: [f64; 2],
    pub kind_oligarch: f64,
    pub kind_green: [f64; 5],
    pub tilt: BTreeMap<String, Views>,
    pub platform: [f64; 4],
    pub step: [f64; 3],
    pub vacuum: f64,
    pub loud_vacuum: f64,
    pub issue_from: f64,
    pub buzz: [f64; 2],
    pub friends: usize,
    pub share: [f64; 5],
    pub loud_hidden: f64,
    pub loud: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitsRules {
    pub rate: [f64; 7],
    pub band: [f64; 4],
    pub weight: [f64; 3],
    pub share: [f64; 3],
    pub views: [f64; 3],
    pub why: [f64; 3],
    pub buzz: f64,
    pub funds: f64,
    pub voters: f64,
    pub left: [f64; 4],
    pub organisation: f64,
    pub relation: [f64; 2],
    pub memory: f64,
    pub loud: [f64; 5],
    pub strain: [f64; 3],
    pub cohesion: [f64; 8],
    pub cohesion_bounds: [f64; 3],
    pub small: (u32, f64, f64),
    pub glue: [f64; 3],
    pub young: i32,
    pub heat: [f64; 5],
    pub step: [f64; 4],
    pub rift_left: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrossingRules {
    pub nobody: [f64; 2],
    pub held: [f64; 2],
    pub power: f64,
    pub weight: [f64; 6],
    pub strain: [f64; 2],
    pub memory: f64,
    pub loud: [f64; 2],
    pub pause: i32,
    pub polls_least: f64,
    pub will: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllianceRules {
    pub local: [f64; 2],
    pub soon: i32,
    pub camp: [f64; 2],
    pub pride: [f64; 4],
    pub base: [f64; 3],
    pub list: [f64; 3],
    pub merger: [f64; 4],
    pub loud_list: f64,
    pub loud_talks: f64,
    pub in_need: (f64, i32),
    pub list_months: [i32; 2],
    pub old_from: i32,
    pub live_least: usize,
    pub threshold: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StabilityRules {
    pub war: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgendaRules {
    pub handed: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub agenda: AgendaRules,
    pub votes: VotesRules,
    pub liking: LikingRules,
    pub passage: PassageRules,
    pub regime: RegimeRules,
    pub bargain: BargainRules,
    pub parties: PartiesRules,
    pub founding: FoundingRules,
    pub splits: SplitsRules,
    pub crossing: CrossingRules,
    pub alliance: AllianceRules,
    pub stability: StabilityRules,
}
pub fn rules(d: &GameData) -> &'static Rules {
    d.table(|d| {
        let mut v = d.extra("politics/rules.json").expect("data/politics/rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/rules.json does not hold every rule of parliaments, parties and governments")
    })
}

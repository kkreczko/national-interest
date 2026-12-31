use super::{Country, Date, EntityRef, Party, Politics};
use crate::data::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GiftWay { #[default] Open, Quiet, Between, Firm, Abroad }
impl GiftWay {
    pub const OWN: [GiftWay; 4] = [GiftWay::Open, GiftWay::Quiet, GiftWay::Between, GiftWay::Firm];
    pub fn id(self) -> &'static str { match self { GiftWay::Open => "open", GiftWay::Quiet => "quiet", GiftWay::Between => "between", GiftWay::Firm => "firm", GiftWay::Abroad => "abroad" } }
    pub fn parse(s: &str) -> Option<GiftWay> { GiftWay::OWN.into_iter().find(|x| x.id() == s) }
    pub fn hidden(self) -> bool { self != GiftWay::Open }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Gift { pub from: EntityRef, pub sum: f64, pub date: Date, pub way: GiftWay, #[serde(default)] pub shown: f64, #[serde(default)] pub deal: Option<u32> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chest { pub party: u8, pub own: f64, pub gifts: Vec<Gift>, pub votes: [f64; 3], pub seats: [i32; 3], pub audited: bool }
impl Chest {
    pub fn given(&self) -> f64 { self.gifts.iter().map(|g| g.sum).sum() }
    pub fn gap(&self) -> f64 { self.gifts.iter().filter(|g| g.way.hidden()).map(|g| (g.sum - g.shown).max(0.0)).sum() }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BallotRules {
    pub elasticity: [f64; 2],
    pub spread: f64,
    pub floor: f64,
    pub reach: f64,
    pub pot: f64,
    pub pots: BTreeMap<String, f64>,
    pub step: f64,
    pub typical: [f64; 2],
    pub materiality: f64,
    pub audit_months: i32,
    pub audit_evidence: [f64; 2],
    pub laws: BTreeMap<String, (Option<f64>, Option<f64>, bool, bool)>,
    pub settled_months: i32,
    pub ballot_grounds: [f64; 3],
    pub own_seats: f64,
    pub unknown: (Option<f64>, Option<f64>, bool, bool),
}
struct Table { rules: BallotRules, start: BTreeMap<String, f64> }
fn table(d: &GameData) -> &'static Table {
    d.table(|d| {
        let mut v = d.extra("politics/finance.json").expect("data/politics/finance.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        let usual = d.policies[d.policy("party_funding_limits").i()].default;
        let start = d.countries.iter().map(|c| (c.iso3.clone(), d.extra(&format!("politics/{}.json", c.iso3)).and_then(|x| x["policies"]["party_funding_limits"].as_f64()).unwrap_or(usual))).collect();
        Table { rules: serde_json::from_value(v).expect("data/politics/finance.json does not hold every rule of party money"), start }
    })
}
pub fn ballot_rules(d: &GameData) -> &'static BallotRules { &table(d).rules }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartyLaw { pub limit: Option<f64>, pub anonymous: Option<f64>, pub foreign: bool, pub firms: bool }
impl PartyLaw {
    pub fn broken(&self, way: GiftWay, abroad: bool, total: f64) -> Vec<&'static str> {
        let mut v = vec![];
        if way.hidden() && self.anonymous.is_some_and(|x| total > x) { v.push("anonymous"); }
        if self.limit.is_some_and(|x| total > x) { v.push("limit"); }
        if way == GiftWay::Firm && self.firms { v.push("firms"); }
        if abroad && self.foreign { v.push("foreign"); }
        v
    }
    pub fn shown(&self, way: GiftWay, total: f64) -> f64 {
        match way { GiftWay::Open => total, GiftWay::Between => self.limit.map_or(total, |x| x.min(total)), GiftWay::Firm if !self.firms => self.limit.map_or(total, |x| x.min(total)), _ => 0.0 }
    }
}
pub fn head_income(c: &Country) -> f64 { (c.econ.m.gdp / (c.population() * 1000.0).max(1.0)).max(1e-9) }
pub fn party_law(d: &GameData, c: &Country) -> PartyLaw {
    let t = table(d);
    let r = &t.rules;
    let (limit, anonymous, foreign, firms) = *r.laws.get(&c.iso3).unwrap_or(&r.unknown);
    let mut l = PartyLaw { limit: limit.map(|x| x / 1e6), anonymous: anonymous.map(|x| x / 1e6), foreign, firms };
    let now = c.policy(d.policy("party_funding_limits"));
    let moved = ((now - t.start.get(&c.iso3).copied().unwrap_or(now)) / r.step + 1e-9 * (now - 0.5).signum()).trunc() as i32;
    let head = head_income(c);
    for _ in 0..moved.max(0) {
        if !l.foreign { l.foreign = true; } else if l.anonymous.is_none() { l.anonymous = Some(r.typical[1] * head); } else if l.limit.is_none() { l.limit = Some(r.typical[0] * head); } else { l.firms = true; }
    }
    for _ in 0..(-moved).max(0) {
        if l.firms { l.firms = false; } else if l.limit.is_some() { l.limit = None; } else if l.anonymous.is_some() { l.anonymous = None; } else { l.foreign = false; }
    }
    l
}
pub fn campaign_pot(d: &GameData, c: &Country) -> f64 { let r = ballot_rules(d); r.pots.get(&c.iso3).copied().unwrap_or(r.pot) * c.econ.m.gdp }
pub fn campaign_money(d: &GameData, c: &Country) -> Vec<f64> {
    let pot = campaign_pot(d, c);
    let of = |q: &Party| if q.live() { q.funds.max(0.0) } else { 0.0 };
    let all: f64 = c.politics.parties.iter().map(of).sum();
    c.politics.parties.iter().map(|q| if all > 0.0 { pot * of(q) / all } else { 0.0 }).collect()
}
pub fn campaign_weight(d: &GameData, c: &Country, own: f64, gift: f64, side: f64) -> f64 {
    let r = ballot_rules(d);
    let floor = (r.floor * campaign_pot(d, c)).max(1e-12);
    ((own + gift.max(0.0) + floor) / (own + floor)).min(r.reach.exp()).powf((r.elasticity[0] + side * r.spread * r.elasticity[1]).max(0.0))
}
pub fn campaign_room(d: &GameData, c: &Country, party: u8) -> f64 {
    let r = ballot_rules(d);
    let floor = r.floor * campaign_pot(d, c);
    let own = campaign_money(d, c).get(party as usize).copied().unwrap_or(0.0);
    ((own + floor) * (r.reach.exp() - 1.0) - c.politics.given(party)).max(0.0)
}
impl Politics {
    pub fn given(&self, party: u8) -> f64 { self.parties.get(party as usize).map_or(0.0, |q| q.chest.iter().map(|g| g.sum).sum()) }
    pub fn given_by(&self, party: u8, from: EntityRef) -> f64 { self.parties.get(party as usize).map_or(0.0, |q| q.chest.iter().filter(|g| g.from == from).map(|g| g.sum).sum()) }
}

use super::{Country, Penalty};
use crate::{data::GameData, laws::LawOp};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const DRUGS: [&str; 4] = ["cannabis", "cocaine", "synthetic_drugs", "opiates"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dealing { Banned, Spared, Prescribed, Legal }
impl Dealing { pub fn id(self) -> &'static str { match self { Dealing::Banned => "banned", Dealing::Spared => "spared", Dealing::Prescribed => "prescribed", Dealing::Legal => "legal" } } }

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeRules {
    pub street_left: [f64; 2],
    pub street_excise: f64,
    pub street_first: f64,
    pub street_months: f64,
    pub still_first: f64,
    pub still_months: f64,
    pub cases: BTreeMap<String, f64>,
    pub cases_prescribed: f64,
    pub cases_illegal: f64,
    pub cases_banned: f64,
    pub living: f64,
    pub turf: f64,
    pub bribe: f64,
    pub bought: f64,
    pub bought_bound: [f64; 2],
    pub living_bound: [f64; 2],
    pub living_months: f64,
    pub users: f64,
    pub low: f64,
}
pub fn trade_rules(d: &GameData) -> &'static TradeRules {
    d.table(|d| {
        let mut v = d.extra("society/trade_rules.json").expect("data/society/trade_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/society/trade_rules.json does not hold every rule of the banned trades")
    })
}
impl TradeRules {
    pub fn street(&self, way: Dealing, excise: f64) -> f64 { match way { Dealing::Banned | Dealing::Spared => 1.0, Dealing::Prescribed => self.street_left[0], Dealing::Legal => (self.street_left[1] + self.street_excise * excise).min(1.0) } }
    pub fn gloom(&self, use_now: f64) -> f64 { ((1.0 + self.users * use_now * self.low) / (1.0 + self.users * self.low)).ln() }
    pub fn still(&self, months: i32) -> f64 { 1.0 - (1.0 - self.still_first) * (-f64::from(months.max(0)) / self.still_months).exp() }
    pub fn cases(&self, c: &Country, d: &GameData, possession: f64) -> f64 {
        let all: f64 = self.cases.values().sum::<f64>().max(1e-9);
        self.cases.iter().map(|(good, share)| share / all * match dealing(c, d, good) {
            Dealing::Banned => 1.0, Dealing::Spared => 1.0 - possession, Dealing::Prescribed => self.cases_prescribed,
            Dealing::Legal => self.cases_illegal * d.find_good(good).map_or(0.0, |g| c.econ.x.shadow.street(g.i(), 0.0)),
        }).sum::<f64>() + self.cases_banned * c.econ.x.shadow.banned / (c.econ.m.gdp / 12.0).max(1e-9)
    }
}

pub fn dealing(c: &Country, d: &GameData, good: &str) -> Dealing {
    let banned = c.measures.iter().rev().find_map(|m| match &m.op {
        LawOp::Ban { subject, on: true, penalty, .. } if subject == good => Some(match penalty { Penalty::Spared => Dealing::Spared, Penalty::Prescribed => Dealing::Prescribed, _ => Dealing::Banned }),
        _ => None,
    });
    let own = banned.or_else(|| c.measures.iter().rev().find_map(|m| match &m.op { LawOp::GoodLegality { good: g, legal } if g == good => Some(if *legal { Dealing::Legal } else { Dealing::Banned }), _ => None }));
    own.unwrap_or_else(|| if good == "cannabis" { if d.find_policy("cannabis_legal").is_some_and(|p| c.policy(p) > 0.5) { Dealing::Legal } else { Dealing::Banned } } else if d.find_good(good).is_some_and(|g| d.goods[g.i()].category == "illegal") { Dealing::Banned } else { Dealing::Legal })
}

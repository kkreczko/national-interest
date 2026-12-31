use super::Date;
use crate::{data::GameData, ids::RegionId, laws::LawOp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spoken { pub party: u8, pub ops: Vec<LawOp>, pub made: Date, pub gain: [f64; 10] }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stop { pub party: u8, pub region: RegionId, #[serde(default)] pub group: Option<u8>, pub days: f64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Debate { pub date: Date, pub seen: Vec<(u8, f64)>, pub gain: Vec<f64> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hustings {
    pub vote: Date, pub stands: Vec<Spoken>, pub stops: Vec<Stop>,
    #[serde(default)] pub begun: bool, #[serde(default)] pub counted: bool, #[serde(default)] pub away: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub debate: Option<Debate>,
}
impl Hustings {
    pub fn new(vote: Date) -> Hustings { Hustings { vote, stands: vec![], stops: vec![], begun: false, counted: false, away: false, debate: None } }
    pub fn days(&self, party: u8) -> f64 { self.stops.iter().filter(|s| s.party == party).map(|s| s.days).sum() }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailRules { pub months: i32, pub ahead: i32, pub open: usize, pub meet: f64, pub follow: f64, pub view: f64, pub news: f64, pub word: [f64; 2], pub trust: [f64; 2], pub step: f64 }
impl TrailRules { pub fn all_days(&self) -> f64 { self.months as f64 * 365.0 / 12.0 } }
pub fn trail_rules(d: &GameData) -> &'static TrailRules {
    d.table(|d| {
        let mut v = d.extra("politics/trail.json").expect("data/politics/trail.json is missing").clone();
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/trail.json does not hold every rule of a campaign")
    })
}

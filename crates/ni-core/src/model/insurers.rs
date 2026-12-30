use crate::{data::GameData, ledger::Acc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InsurerRules {
    pub pocket: f64,
    pub old: f64,
    pub full: f64,
    pub half: f64,
    pub steep: f64,
    pub mandate: f64,
    pub join: f64,
    pub lapse: f64,
    pub sicker: f64,
    pub costs: f64,
    pub reserve: f64,
    pub mend: f64,
    pub rise: f64,
    pub reach_pace: f64,
    pub handover: i32,
    pub stocks: f64,
    pub build: f64,
    pub public_least: f64,
    pub state_least: f64,
    pub ill: [f64; 2],
    pub catch_up: f64,
    pub books: f64,
}

pub fn insurer_rules(d: &GameData) -> &'static InsurerRules {
    d.table(|d| {
        let mut v = d.extra("society/insurer_rules.json").expect("data/society/insurer_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/society/insurer_rules.json does not hold every rule of the insurers")
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Insurers {
    pub ready: bool,
    pub open: bool,
    pub acc: Option<Acc>,
    pub bill: f64,
    pub pocket: f64,
    pub own: f64,
    pub first: f64,
    pub state: [f64; 10],
    pub holds: [f64; 10],
    pub price: f64,
    pub premiums: f64,
    pub claims: f64,
    pub costs: f64,
    pub unpaid: f64,
    pub balance: f64,
    pub usual: f64,
}
impl Insurers {
    pub fn cover(&self) -> Option<[f64; 10]> { (self.ready && self.open).then(|| std::array::from_fn(|g| self.covered(g))) }
    pub fn covered(&self, g: usize) -> f64 { self.state[g] + (1.0 - self.state[g]) * self.holds[g] }
    pub fn out_of_pocket(&self, cost: &[f64; 10], part: f64, sicker: f64) -> f64 {
        let all = cost.iter().sum::<f64>().max(1e-9);
        let left = |g: usize| cost[g] * (1.0 - self.state[g]) / all;
        let insured = (0..10).map(|g| left(g) * self.holds[g]).sum::<f64>() * sicker;
        let bare = ((0..10).map(left).sum::<f64>() - insured).max(0.0);
        (self.bill * bare).min(self.own) + self.bill * insured * part
    }
    pub fn months(&self) -> f64 { if self.claims > 0.0 { self.balance / self.claims * 12.0 } else { 0.0 } }
}

use super::{Country, Date, Office, Views};
use crate::{data::GameData, ids::*, laws::{LawOp, Measure}};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RollStep {
    Policy { policy: String, from: f64, to: f64, set: f64, need: f64 },
    Measure { full: LawOp, was: Option<LawOp>, need: f64 },
    Institution { institution: String, need: f64 },
}
impl RollStep { pub fn need(&self) -> f64 { match self { RollStep::Policy { need, .. } | RollStep::Measure { need, .. } | RollStep::Institution { need, .. } => *need } } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Drag { pub key: String, pub value: f64, pub who: Option<EntityRef> }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rollout {
    pub law: CauseId, pub title: String, pub since: Date, pub office: Option<Office>, pub steps: Vec<RollStep>,
    pub weight: f64, pub work: f64, pub speed: f64, pub ceiling: f64, pub done: f64, pub told: f64,
    pub touch: f64, pub axes: Views, pub cost: f64, pub drags: Vec<Drag>,
    pub priority: bool, pub local: bool, pub envoy: Option<PersonId>, pub extra: f64,
    pub audited: Option<Date>, pub stolen: f64, pub theft: f64, pub lag: f64, pub stuck: i32, pub noted: bool, pub gossip: f64,
}
impl Default for Rollout {
    fn default() -> Self {
        Rollout { law: CauseId(0), title: String::new(), since: Date(0), office: None, steps: vec![], weight: 0.0, work: 0.0, speed: 0.0, ceiling: 1.0, done: 0.0, told: 0.0, touch: 0.0, axes: [0.0; 4], cost: 0.0, drags: vec![], priority: false, local: false, envoy: None, extra: 0.0, audited: None, stolen: 0.0, theft: 0.0, lag: 0.0, stuck: 0, noted: false, gossip: 0.0 }
    }
}
impl Rollout {
    pub fn reach(&self, need: f64) -> f64 {
        if need <= 0.0 { return 1.0; }
        let limit = 1.0 - (1.0 - self.ceiling) * (need / 4.0).min(1.0);
        (self.work / need).clamp(0.0, 1.0).min(limit)
    }
    pub fn total(&self) -> f64 {
        let n: f64 = self.steps.iter().map(|s| s.need().max(0.05)).sum();
        if n <= 0.0 { return 1.0; }
        self.steps.iter().map(|s| self.reach(s.need()) * s.need().max(0.05)).sum::<f64>() / n
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Delivery {
    pub capacity: f64, pub built: f64, pub wound: f64, pub digital: f64, pub boost: f64,
    pub parts: Vec<(String, f64)>,
    pub list: Vec<Rollout>,
    pub stolen: f64,
}
impl Delivery {
    pub fn goal(&self, policy: &str) -> Option<f64> { self.list.iter().rev().flat_map(|r| &r.steps).find_map(|s| match s { RollStep::Policy { policy: p, to, .. } if p == policy => Some(*to), _ => None }) }
    pub fn full(&self, m: &Measure) -> LawOp {
        let bare = scaled(None, &m.op, 0.0);
        self.list.iter().filter(|r| r.law == m.cause).flat_map(|r| &r.steps).find_map(|s| match s { RollStep::Measure { full, .. } if scaled(None, full, 0.0) == bare => Some(full.clone()), _ => None }).unwrap_or_else(|| m.op.clone())
    }
    pub fn share(&self, law: CauseId) -> f64 { self.list.iter().find(|r| r.law == law).map_or(1.0, |r| r.done) }
    pub fn forget(&mut self, policy: &str) { for r in &mut self.list { r.steps.retain(|s| !matches!(s, RollStep::Policy { policy: p, .. } if p == policy)); } }
}
impl Country {
    pub fn enacted(&self, data: &GameData, p: PolicyId) -> f64 {
        let id = &data.policies[p.i()].id;
        self.politics.delivery.goal(id).or_else(|| self.institutions.phases.iter().rev().find(|f| f.policy == *id).map(|f| f.to)).unwrap_or(self.policies[p.i()])
    }
}

pub fn scaled(was: Option<&LawOp>, full: &LawOp, t: f64) -> LawOp {
    let mut out = full.clone();
    let mix = |a: f64, b: f64| a + (b - a) * t;
    match (&mut out, was) {
        (LawOp::Tariff { rate, .. }, w) => *rate = mix(match w { Some(LawOp::Tariff { rate, .. }) => *rate, _ => 0.0 }, *rate),
        (LawOp::Subsidy { rate, .. }, w) => *rate = mix(match w { Some(LawOp::Subsidy { rate, .. }) => *rate, _ => 0.0 }, *rate),
        (LawOp::Program { budget, .. }, w) => *budget = mix(match w { Some(LawOp::Program { budget, .. }) => *budget, _ => 0.0 }, *budget),
        (LawOp::Levy { rate, amount, .. }, w) => { let (r, a) = match w { Some(LawOp::Levy { rate, amount, .. }) => (*rate, *amount), _ => (0.0, 0.0) }; *rate = mix(r, *rate); *amount = mix(a, *amount); }
        (LawOp::Benefit { amount, .. }, w) => *amount = mix(match w { Some(LawOp::Benefit { amount, .. }) => *amount, _ => 0.0 }, *amount),
        (LawOp::Ban { enforcement, .. }, w) => *enforcement = mix(match w { Some(LawOp::Ban { enforcement, on: true, .. }) => *enforcement, _ => 0.0 }, *enforcement),
        _ => {}
    }
    out
}

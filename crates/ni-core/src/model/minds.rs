use super::{Args, Date};
use crate::{data::GameData, ids::*};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MindKind { State, Cabinet, Bank }
impl MindKind {
    pub const ALL: [MindKind; 3] = [MindKind::State, MindKind::Cabinet, MindKind::Bank];
    pub fn id(self) -> &'static str { match self { MindKind::State => "state", MindKind::Cabinet => "cabinet", MindKind::Bank => "bank" } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach { #[default] None, Powers, Neighbours, All }
impl Reach { pub const ALL: [Reach; 4] = [Reach::None, Reach::Powers, Reach::Neighbours, Reach::All]; }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MindSettings { pub on: bool, pub kinds: BTreeSet<MindKind>, pub reach: Reach, pub every: BTreeMap<MindKind, i32> }
impl MindSettings {
    pub fn is_default(&self) -> bool { *self == MindSettings::default() }
    pub fn asks(&self, k: MindKind) -> bool { self.on && self.kinds.contains(&k) }
    pub fn every(&self, data: &GameData, k: MindKind) -> i32 { self.every.get(&k).copied().unwrap_or(MindRules::of(data).every[&k]).max(1) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decider { #[default] Model, Off, Budget, Silent, Invalid }
impl Decider { pub fn id(self) -> &'static str { match self { Decider::Model => "model", Decider::Off => "off", Decider::Budget => "budget", Decider::Silent => "silent", Decider::Invalid => "invalid" } } }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice { pub action: String, pub params: Value, pub key: String, pub args: Args, pub reason: String, #[serde(skip_serializing_if = "Option::is_none")] pub refused: Option<String> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    #[serde(default)] pub id: u32, pub date: Date, pub country: CountryId, pub actor: EntityRef, pub kind: MindKind, #[serde(default)] pub field: String,
    pub by: Decider, #[serde(default)] pub note: String, #[serde(default)] pub provider: String, #[serde(default)] pub line: String,
    #[serde(default)] pub chosen: Vec<Choice>, #[serde(default)] pub rules: Vec<Choice>,
}
impl Decision {
    pub fn differs(&self) -> bool {
        let words = |v: &[Choice]| v.iter().map(|c| (c.action.clone(), c.params.as_object().into_iter().flatten().filter(|(k, _)| !k.starts_with('_')).map(|(k, x)| format!("{k}={x}")).collect::<BTreeSet<_>>())).collect::<BTreeSet<_>>();
        self.by == Decider::Model && words(&self.chosen) != words(&self.rules)
    }
}

pub const STAFF: &str = "minds.staff";
pub const RATE: &str = "minds.rate";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Minds {
    pub next: u32, pub record: Vec<Decision>, pub lost: u32,
    pub rates: BTreeMap<CountryId, (f64, Date)>,
    pub held: BTreeMap<CountryId, Date>,
    #[serde(skip)] pub taken: BTreeSet<(CountryId, String)>,
}
impl Minds {
    pub fn is_empty(&self) -> bool { self.next == 0 && self.record.is_empty() }
    pub fn rate(&self, c: CountryId, now: Date) -> Option<f64> { self.rates.get(&c).filter(|r| now < r.1).map(|r| r.0) }
    pub fn holds(&self, c: CountryId, now: Date) -> bool { self.held.get(&c).is_some_and(|d| now < *d) }
    pub fn took(&self, c: CountryId, field: &str) -> bool { !self.taken.is_empty() && self.taken.contains(&(c, field.to_string())) }
    pub fn release(&mut self) { self.rates.clear(); self.held.clear(); self.taken.clear(); }
    pub fn file(&mut self, mut d: Decision, every: i32, kept: usize) {
        d.id = self.next;
        self.next += 1;
        let until = d.date.plus(every);
        let model = d.by == Decider::Model;
        match d.kind {
            MindKind::State => { self.held.remove(&d.country); if model { self.held.insert(d.country, until); self.taken.insert((d.country, String::new())); } }
            MindKind::Cabinet => if model { self.taken.insert((d.country, d.field.clone())); },
            MindKind::Bank => { self.rates.remove(&d.country); if let Some(r) = d.chosen.iter().find(|c| model && c.action == RATE && c.refused.is_none()).and_then(|c| c.params["rate"].as_f64()) { self.rates.insert(d.country, (r, until)); } }
        }
        self.record.push(d);
        let extra = self.record.len().saturating_sub(kept);
        self.record.drain(..extra);
        self.lost += extra as u32;
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct NewsRules { pub own: f64, pub other: f64, pub most: usize, pub months: i32, pub past: usize, pub refused_months: i32 }
#[derive(Clone, Debug, Deserialize)]
pub struct BankRules { pub steps: Vec<f64>, pub wide: f64, pub shares: Vec<f64>, pub zone: usize }
#[derive(Clone, Debug, Deserialize)]
pub struct CostRules { pub letters_per_token: f64, pub answer_tokens: BTreeMap<MindKind, f64>, pub sample: usize, pub measured_after: u64 }
#[derive(Clone, Debug, Deserialize)]
pub struct MindRules {
    pub every: BTreeMap<MindKind, i32>, pub every_choices: Vec<i32>, pub moves: BTreeMap<MindKind, usize>, pub options: BTreeMap<MindKind, usize>,
    pub patience_seconds: f64, pub workers: usize, pub kept: usize, pub words: usize, pub answer_limit: BTreeMap<MindKind, u32>, pub news: NewsRules, pub bank: BankRules, pub cost: CostRules,
}
impl MindRules {
    pub fn of(data: &GameData) -> &'static MindRules { data.table(|d| serde_json::from_value(d.extra("llm/minds.json").expect("data/llm/minds.json")).expect("data/llm/minds.json")) }
}

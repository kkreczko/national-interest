use super::{Date, GroupKind, Views};
use crate::{data::GameData, ids::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! kinds { ($name:ident { $($v:ident = $id:literal),* $(,)? }) => {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum $name { #[default] $($v),* }
    impl $name {
        pub const ALL: &'static [$name] = &[$($name::$v),*];
        pub fn id(self) -> &'static str { match self { $($name::$v => $id),* } }
        pub fn parse(s: &str) -> Option<Self> { Self::ALL.iter().copied().find(|x| x.id() == s) }
    }
}}
kinds!(Provider { State = "state", Local = "local", Firms = "firms", Nonprofit = "nonprofit", Nobody = "nobody" });
kinds!(Funding { Taxes = "taxes", Contributions = "contributions", Insurance = "insurance", Pocket = "pocket" });
kinds!(Access { All = "all", Citizens = "citizens", Insured = "insured", Workers = "workers", Poor = "poor" });
kinds!(Rule { Normal = "normal", Open = "open", Licensed = "licensed", Monopoly = "monopoly", State = "state", Private = "private", Closed = "closed" });
kinds!(Penalty { Fine = "fine", Warning = "warning", License = "license", Prison = "prison", Death = "death" });
impl Penalty { pub fn weight(self) -> f64 { match self { Penalty::Warning => 0.1, Penalty::Fine => 0.35, Penalty::License => 0.45, Penalty::Prison => 0.75, Penalty::Death => 1.0 } } }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup { pub provider: Provider, pub funding: Funding, pub access: Access, pub scope: f64 }
impl Default for Setup { fn default() -> Self { Setup { provider: Provider::State, funding: Funding::Taxes, access: Access::All, scope: 1.0 } } }
impl Setup {
    pub fn public(&self) -> f64 {
        if self.provider == Provider::Nobody { return 0.0; }
        let pays = match self.funding { Funding::Taxes | Funding::Contributions => 1.0, Funding::Insurance => 0.5, Funding::Pocket => 0.1 };
        let who = match self.access { Access::All => 1.0, Access::Citizens => 0.98, Access::Insured => 0.95, Access::Workers => 0.9, Access::Poor => 0.4 };
        pays * who * self.scope
    }
    pub fn contributes(&self) -> f64 { if self.provider == Provider::Nobody || self.funding != Funding::Contributions { 0.0 } else if self.access == Access::Poor { 0.5 } else { 1.0 } }
    pub fn market(&self) -> f64 {
        let p = match self.provider { Provider::State => 0.0, Provider::Local => 0.08, Provider::Nonprofit => 0.35, Provider::Firms => 0.8, Provider::Nobody => 1.0 };
        let f = match self.funding { Funding::Taxes => 0.0, Funding::Contributions => 0.08, Funding::Insurance => 0.6, Funding::Pocket => 1.0 };
        let a = match self.access { Access::All => 0.0, Access::Citizens => 0.08, Access::Insured => 0.25, Access::Workers => 0.35, Access::Poor => 0.6 };
        if self.provider == Provider::Nobody { return 1.7; }
        0.8 * p + 0.6 * f + 0.4 * a + 0.4 * (1.0 - self.scope)
    }
    pub fn presence(&self) -> f64 { match self.provider { Provider::Nobody => 0.0, Provider::Firms => 0.5, Provider::Nonprofit => 0.7, _ => self.scope.min(1.0) } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Institution {
    pub now: Setup,
    pub before: Option<Setup>,
    pub since: Date,
    pub until: Option<Date>,
    pub cause: Option<CauseId>,
    pub base: f64,
    pub service: f64,
    pub quality: f64,
    pub disorder: f64,
    pub awaits: [f64; 2],
    pub turned: f64,
    pub staff: f64,
    pub morale: f64,
    pub vested: f64,
    pub covered: [f64; 10],
    pub usual: [f64; 10],
}
impl Institution {
    pub fn hand_over(&mut self, date: Date) -> [f64; 2] {
        let left = self.until.map_or(0, |u| u.months_since(date).max(0)) as f64 + 1.0;
        let now = self.awaits.map(|v| v / left);
        for (v, x) in self.awaits.iter_mut().zip(now) { *v -= x; }
        now
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Phase { pub policy: String, pub from: f64, pub to: f64, pub since: Date, pub months: i32, pub cause: CauseId }
impl Phase {
    pub fn done(&self, date: Date) -> f64 { (date.months_since(self.since) as f64 / self.months.max(1) as f64).clamp(0.0, 1.0) }
    pub fn walk(phases: &mut Vec<Phase>, date: Date) -> Vec<(String, f64)> {
        let mut now: Vec<(String, f64)> = vec![];
        for f in phases.iter() {
            let step = (f.to - f.from) * f.done(date);
            match now.iter_mut().find(|x| x.0 == f.policy) { Some(x) => x.1 += step, None => now.push((f.policy.clone(), f.from + step)) }
        }
        let mut running: Vec<String> = vec![];
        phases.retain(|f| { if f.done(date) < 1.0 && !running.contains(&f.policy) { running.push(f.policy.clone()); } running.contains(&f.policy) });
        now
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Payout { pub weights: [f64; 10], pub monthly: f64, pub until: Date, pub cause: CauseId, pub institution: String }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Institutions {
    pub list: BTreeMap<String, Institution>,
    pub base: BTreeMap<String, f64>,
    pub phases: Vec<Phase>,
    pub payouts: Vec<Payout>,
    pub effects: BTreeMap<String, f64>,
    pub mood: [f64; 10],
    pub reasons: Vec<(String, f64, Option<CauseId>)>,
    pub black: BTreeMap<String, f64>,
    pub flows: BTreeMap<String, f64>,
}
impl Institutions { pub fn effect(&self, k: &str) -> f64 { self.effects.get(k).copied().unwrap_or(0.0) } }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SetupDef { pub provider: Option<Provider>, pub funding: Option<Funding>, pub access: Option<Access> }

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct InstitutionDef {
    pub id: String, pub name_pl: String, pub name_en: String, pub office: String,
    pub provider: Provider, pub funding: Funding, pub access: Access, pub sold: Funding,
    pub weight: f64, pub essential: f64, pub need: [f64; 10], pub loss: BTreeMap<String, f64>, pub say: String,
    pub spend: Option<(String, f64)>, pub private: Option<String>, pub contributions: f64, pub guaranteed: bool,
    pub pillar: Option<usize>, pub market: f64, pub staff: f64, pub axes: [f64; 3], pub countries: BTreeMap<String, SetupDef>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MatterDef {
    pub id: String, pub kind: String, pub name_pl: String, pub name_en: String, pub axes: Views, pub say: String, pub economy: String,
    pub effects: BTreeMap<String, f64>, pub groups: BTreeMap<String, f64>, pub links: BTreeMap<String, f64>, pub constitutional: bool,
    pub demand: f64, pub share: f64, pub shares: BTreeMap<String, f64>, pub visible: f64,
    pub take: f64, pub count: f64, pub rate: f64, pub amount: f64, pub avoid: f64, pub payers: BTreeMap<String, f64>, pub firms: BTreeMap<String, f64>, pub start: f64,
    pub eligible: BTreeMap<String, f64>, pub pillar: Option<usize>,
    pub unit: String, pub side: String, pub free: f64, pub strict: f64, pub default: f64, pub price: Option<String>,
}
impl MatterDef { pub fn covers(&self, iso: &str) -> f64 { self.shares.get(iso).copied().unwrap_or(self.share) } }
pub fn by_group(m: &BTreeMap<String, f64>) -> [f64; 10] { std::array::from_fn(|i| m.get(GroupKind::ALL[i].id()).copied().unwrap_or(0.0)) }

#[derive(Clone, Debug, Default)]
pub struct LawBook { pub institutions: Vec<InstitutionDef>, pub matters: Vec<MatterDef> }
impl LawBook {
    pub fn institution(&self, id: &str) -> Option<&InstitutionDef> { self.institutions.iter().find(|x| x.id == id) }
    pub fn matter(&self, kind: &str, id: &str) -> Option<&MatterDef> { self.matters.iter().find(|x| x.kind == kind && x.id == id) }
    pub fn of(&self, kind: &str) -> impl Iterator<Item = &MatterDef> { self.matters.iter().filter(move |x| x.kind == kind) }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReformRules {
    pub upset: f64,
    pub flip: f64,
    pub fade: f64,
    pub harm: f64,
    pub morale: f64,
    pub shock: f64,
    pub spread: f64,
    pub hospitals: f64,
    pub follow: f64,
    pub recover: f64,
}
impl ReformRules {
    pub fn hospital_loss(&self, lost: f64, turned: f64) -> f64 { lost + (self.hospitals * turned - lost) / self.follow }
    pub fn settled(&self, turned: f64, handed: f64) -> f64 { (turned * (1.0 - 1.0 / self.recover) + handed).min(1.0) }
}
pub fn reform_rules(d: &GameData) -> &'static ReformRules {
    d.table(|d| {
        let mut v = d.extra("politics/reform_rules.json").expect("data/politics/reform_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/politics/reform_rules.json does not hold every rule of a reform")
    })
}

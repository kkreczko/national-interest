use super::{Date, Person, PersonId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ill { pub kind: String, pub since: Date, pub grade: f64 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vitals {
    pub ills: Vec<Ill>, pub away: Option<Date>, pub since: Option<Date>, pub leave: bool, pub seeded: bool, pub hush: bool, pub open: bool, pub gossip: f64, pub wear: f64,
}
impl Person {
    pub fn fit(&self, now: Date) -> bool { self.active() && self.vitals.away.is_none_or(|d| d <= now) }
    pub fn burden(&self) -> f64 { (self.vitals.ills.iter().map(|i| i.grade).fold(0.0, f64::max) + 0.25 * self.vitals.ills.len().saturating_sub(1) as f64 * 0.4 + 0.5 * self.vitals.wear).min(1.0) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Acting { pub who: Option<PersonId>, pub name: String, pub title: String, pub since: Date, pub until: Option<Date>, pub told: bool }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rival { pub person: PersonId, pub base: String, pub force: f64, pub backed: f64 }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contest { pub kind: String, pub since: Date, pub until: Date, pub rivals: Vec<Rival>, pub old: String }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Regency { pub council: Vec<PersonId>, pub until: Date }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Succession {
    pub acting: Option<Acting>, pub blessed: Option<PersonId>, pub since: Option<Date>, pub testament: Option<PersonId>, pub backing: f64,
    pub contest: Option<Contest>, pub regency: Option<Regency>, pub strain: f64,
}

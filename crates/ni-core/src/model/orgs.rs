use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const BODIES: [&str; 5] = ["un", "fund", "trade", "atom", "court"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Standing { #[default] Out, Member, Suspended }
impl Standing { pub fn id(self) -> &'static str { match self { Standing::Out => "out", Standing::Member => "member", Standing::Suspended => "suspended" } } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Body { pub standing: Vec<Standing>, pub head: Option<PersonId>, pub head_since: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat { pub country: CountryId, pub group: String, pub from: Date, pub until: Date }

pub type Why = Vec<(String, f64)>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ballot { pub country: CountryId, pub vote: i8, pub veto: bool, pub score: f64, pub why: Why }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Push { pub by: CountryId, pub on: CountryId, pub weight: f64, pub means: String, pub date: Date }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage { #[default] Tabled, Passed, Failed, Vetoed, Withdrawn }
impl Stage { pub fn id(self) -> &'static str { match self { Stage::Tabled => "tabled", Stage::Passed => "passed", Stage::Failed => "failed", Stage::Vetoed => "vetoed", Stage::Withdrawn => "withdrawn" } } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Draft {
    pub id: u32, pub kind: String, pub scope: String, pub assembly: bool,
    pub target: CountryId, pub victim: Option<CountryId>, pub sponsor: Option<CountryId>,
    pub matter: String, pub gravity: f64,
    pub tabled: Date, pub vote_on: Date, pub closed: Option<Date>, pub stage: Stage,
    pub pushes: Vec<Push>, pub cast: Vec<(CountryId, i8)>, pub warned: Vec<CountryId>,
    pub ballots: Vec<Ballot>, pub yes: u32, pub no: u32,
    pub lifts: Option<u32>, pub cause: Option<CauseId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Evader { pub country: CountryId, pub since: Date, pub trace: f64, pub known: Option<Date> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SanctionRegime {
    pub id: u32, pub target: CountryId, pub scope: String, pub since: Date, pub review: Date, pub ended: Option<Date>,
    pub cause: CauseId, pub evaders: Vec<Evader>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mandate { pub target: CountryId, pub kind: String, pub since: Date, pub until: Date, pub backers: Vec<CountryId>, pub cause: CauseId }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Mission {
    pub id: u32, pub host: CountryId, pub other: Option<CountryId>, pub since: Date, pub review: Date, pub ended: Option<Date>, pub fate: String,
    pub wanted: f64, pub troops: Vec<(CountryId, f64)>, pub dead: f64, pub calm: i32, pub cause: Option<CauseId>,
}
impl Mission { pub fn strength(&self) -> f64 { self.troops.iter().map(|x| x.1).sum() } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Condition { pub key: String, pub from: f64, pub target: f64, pub due: Date, pub firm: Option<FirmId>, pub met: bool }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanPhase { #[default] Asked, Active, Held, Repaying, Closed, Refused, Broken }
impl LoanPhase { pub fn id(self) -> &'static str { match self { LoanPhase::Asked => "asked", LoanPhase::Active => "active", LoanPhase::Held => "held", LoanPhase::Repaying => "repaying", LoanPhase::Closed => "closed", LoanPhase::Refused => "refused", LoanPhase::Broken => "broken" } } }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Programme {
    pub id: u32, pub country: CountryId, pub asked: Date, pub since: Date, pub total: f64, pub drawn: f64, pub owed: f64, pub paid: u32, pub strikes: u32,
    pub next: Date, pub phase: LoanPhase, pub conditions: Vec<Condition>, pub ballots: Vec<Ballot>, pub support: f64, pub lenders: Vec<(CountryId, f64)>, pub cause: Option<CauseId>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DevLoan { pub id: u32, pub country: CountryId, pub sector: String, pub total: f64, pub drawn: f64, pub owed: f64, pub since: Date, pub halted: bool, pub closed: bool, pub cause: CauseId }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Trial { #[default] Watch, Inquiry, Indicted, Closed }
impl Trial { pub fn id(self) -> &'static str { match self { Trial::Watch => "watch", Trial::Inquiry => "inquiry", Trial::Indicted => "indicted", Trial::Closed => "closed" } } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Custody { #[default] Wanted, Detained, Convicted, Acquitted, Dead }
impl Custody { pub fn id(self) -> &'static str { match self { Custody::Wanted => "wanted", Custody::Detained => "detained", Custody::Convicted => "convicted", Custody::Acquitted => "acquitted", Custody::Dead => "dead" } } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Suspect { pub person: PersonId, pub indicted: Date, pub fate: Custody, pub since: Date }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Dossier {
    pub id: u32, pub country: CountryId, pub victim: Option<CountryId>, pub since: Date, pub stage: Trial, pub evidence: f64, pub limit: f64,
    pub referred: bool, pub supplied: Vec<(CountryId, f64)>, pub facts: Why, pub suspects: Vec<Suspect>, pub indicted: Option<Date>, pub cause: Option<CauseId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Entry { #[default] Full, Limited, Barred }
impl Entry { pub fn id(self) -> &'static str { match self { Entry::Full => "full", Entry::Limited => "limited", Entry::Barred => "expel" } } }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Safeguard { pub access: Entry, pub doubt: f64, pub reported: Option<Date>, pub since: Date }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dispute { #[default] Heard, Upheld, Dismissed, Settled, Retaliation }
impl Dispute { pub fn id(self) -> &'static str { match self { Dispute::Heard => "heard", Dispute::Upheld => "upheld", Dispute::Dismissed => "dismissed", Dispute::Settled => "settled", Dispute::Retaliation => "retaliation" } } }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TradeCase { pub id: u32, pub from: CountryId, pub to: CountryId, pub since: Date, pub due: Date, pub state: Dispute, pub why: Why, pub cause: Option<CauseId> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Forecast { pub kind: String, pub scope: String, pub yes: u32, pub vetoes: Vec<CountryId>, pub passes: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Issue { pub key: String, pub target: CountryId, pub victim: Option<CountryId>, pub gravity: f64, pub options: Vec<Forecast> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Orgs {
    pub ready: bool, pub next: u32,
    pub bodies: BTreeMap<String, Body>,
    pub permanent: Vec<CountryId>, pub seats: Vec<Seat>, pub served: BTreeMap<CountryId, Date>, pub running: BTreeMap<CountryId, Date>,
    pub drafts: Vec<Draft>, pub regimes: Vec<SanctionRegime>, pub mandates: Vec<Mandate>, pub missions: Vec<Mission>,
    pub programmes: Vec<Programme>, pub loans: Vec<DevLoan>, pub quota: Vec<f64>,
    pub dossiers: Vec<Dossier>, pub accepted: Vec<CountryId>,
    pub safeguards: Vec<Safeguard>, pub disputes: Vec<TradeCase>,
    pub isolation: Vec<f64>, pub vetoes: Vec<u32>, pub arrears: Vec<f64>, pub withheld: Vec<bool>, pub treasury: f64,
    pub closed_polls: Vec<bool>,
    pub agenda: Vec<Issue>,
}
impl Orgs {
    pub fn standing(&self, body: &str, c: CountryId) -> Standing { self.bodies.get(body).and_then(|b| b.standing.get(c.i())).copied().unwrap_or_default() }
    pub fn member(&self, body: &str, c: CountryId) -> bool { self.standing(body, c) == Standing::Member }
    pub fn council(&self, now: Date) -> Vec<CountryId> { self.permanent.iter().copied().filter(|c| self.member("un", *c)).chain(self.seats.iter().filter(|s| s.from <= now && now <= s.until).map(|s| s.country)).collect() }
    pub fn isolated(&self, c: CountryId) -> f64 { self.isolation.get(c.i()).copied().unwrap_or(0.0) }
    pub fn wanted(&self, p: PersonId) -> bool { self.dossiers.iter().any(|d| d.suspects.iter().any(|s| s.person == p && s.fate == Custody::Wanted)) }
    pub fn mandated(&self, target: CountryId, kind: &str, now: Date) -> Option<&Mandate> { self.mandates.iter().find(|m| m.target == target && m.kind == kind && m.until > now) }
}

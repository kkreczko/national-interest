use super::{Date, Views};
use crate::{ids::*, laws::LawOp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Regime { #[default] Parliamentary, SemiPresidential, Presidential, ConstitutionalMonarchy, AbsoluteMonarchy, OneParty, Theocracy, Junta, Autocracy }
impl Regime {
    pub fn democratic(self) -> bool { matches!(self, Regime::Parliamentary | Regime::SemiPresidential | Regime::Presidential | Regime::ConstitutionalMonarchy) }
    pub fn needs_majority(self) -> bool { matches!(self, Regime::Parliamentary | Regime::SemiPresidential | Regime::ConstitutionalMonarchy) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Party {
    pub name_pl: String, pub name_en: String, pub short: String, pub color: String,
    pub views: Views,
    pub leader: Option<PersonId>,
    #[serde(default)] pub leader_name: String,
    #[serde(default)] pub leader_female: bool,
    pub vote: f64, pub seats: u32, pub polls: f64,
    pub funds: f64, pub cohesion: f64, pub banned: bool,
    #[serde(default)] pub relation: f64,
    #[serde(default)] pub appeal: f64,
    #[serde(default)] pub strongholds: Vec<(RegionId, f64)>,
    #[serde(default)] pub outcast: bool,
    #[serde(default)] pub initiative: f64,
    #[serde(default)] pub founded: Option<Date>,
    #[serde(default)] pub dissolved: Option<Date>,
    #[serde(default)] pub pending: Option<Date>,
    #[serde(default)] pub origin: Origin,
    #[serde(default)] pub heir: Option<u8>,
    #[serde(default)] pub list: Option<u8>,
    #[serde(default)] pub former: Vec<(Date, String, String)>,
    #[serde(default)] pub history: Vec<f32>,
    #[serde(default)] pub drivers: BTreeMap<String, f64>,
    #[serde(default)] pub issues: BTreeMap<String, f64>,
    #[serde(default)] pub courted: [f64; 10],
    #[serde(default)] pub local: Vec<(RegionId, f64)>,
    #[serde(default)] pub core: Views,
    #[serde(default)] pub organisation: f64,
    #[serde(default)] pub buzz: f64,
    #[serde(default)] pub taint: f64,
    #[serde(default)] pub rift: f64,
    #[serde(default)] pub strain: f64,
    #[serde(default)] pub cells: f64,
    #[serde(default)] pub fading: i32,
    #[serde(default)] pub word: [f64; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub chest: Vec<super::Gift>,
}
impl Party {
    pub fn live(&self) -> bool { !self.banned && self.dissolved.is_none() && self.pending.is_none() }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Origin {
    pub kind: String,
    #[serde(default)] pub founder: Option<PersonId>,
    #[serde(default)] pub founder_name: String,
    #[serde(default)] pub from: Vec<u8>,
    #[serde(default)] pub issue: Option<String>,
    #[serde(default)] pub region: Option<RegionId>,
    #[serde(default)] pub group: Option<u8>,
    #[serde(default)] pub cause: Option<CauseId>,
    #[serde(default)] pub front: Option<OpId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Office { HeadOfState, HeadOfGovernment, Finance, Foreign, Interior, Defense, Justice, Economy, Education, Health, Energy, IntelligenceChief, ArmyChief, CentralBankGovernor, Speaker, OppositionLeader }
impl Office {
    pub const ALL: [Office; 16] = [Office::HeadOfState, Office::HeadOfGovernment, Office::Finance, Office::Foreign, Office::Interior, Office::Defense, Office::Justice, Office::Economy, Office::Education, Office::Health, Office::Energy, Office::IntelligenceChief, Office::ArmyChief, Office::CentralBankGovernor, Office::Speaker, Office::OppositionLeader];
    pub const CABINET: [Office; 9] = [Office::Finance, Office::Foreign, Office::Interior, Office::Defense, Office::Justice, Office::Economy, Office::Education, Office::Health, Office::Energy];
    pub fn id(self) -> &'static str {
        match self {
            Office::HeadOfState => "head_of_state", Office::HeadOfGovernment => "head_of_government", Office::Finance => "finance", Office::Foreign => "foreign", Office::Interior => "interior", Office::Defense => "defense",
            Office::Justice => "justice", Office::Economy => "economy", Office::Education => "education", Office::Health => "health", Office::Energy => "energy", Office::IntelligenceChief => "intelligence_chief",
            Office::ArmyChief => "army_chief", Office::CentralBankGovernor => "central_bank_governor", Office::Speaker => "speaker", Office::OppositionLeader => "opposition_leader",
        }
    }
    pub fn parse(s: &str) -> Option<Office> { Office::ALL.into_iter().find(|o| o.id() == s) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillStage { #[default] Draft, Debate, Passed, Rejected, Withdrawn }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VoteResult {
    pub yes: u32, pub no: u32, pub needed: u32,
    pub by_party: Vec<u32>,
    pub rebels: Vec<(PersonId, bool, String)>,
    pub veto_overridden: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bill {
    pub id: u32, pub title: String, pub text: String, pub ops: Vec<LawOp>,
    pub unsupported: Vec<String>,
    pub proposer: EntityRef, pub stage: BillStage, pub introduced: Date, pub vote_on: Date,
    pub support: Vec<(u8, f64)>,
    pub cause: Option<CauseId>,
    #[serde(default)] pub government: f64,
    #[serde(default)] pub result: Option<VoteResult>,
    #[serde(default)] pub path: super::Path,
    #[serde(default)] pub promises: Vec<(PersonId, f64)>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Law { pub title: String, pub ops: Vec<LawOp>, pub date: Date, pub cause: CauseId, pub previous: Vec<LawOp>, #[serde(default)] pub decree: bool, #[serde(default)] pub repealed: bool }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Government {
    pub since: Date, pub until: Option<Date>, pub leader: PersonId, pub coalition: Vec<u8>, pub promises: Vec<String>, pub start: BTreeMap<String, f64>, pub fall: Option<String>, pub score: Option<f64>,
    #[serde(default)] pub leader_name: String,
    #[serde(default)] pub grades: Vec<(String, f64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Voting { #[default] Proportional, Majoritarian, Mixed }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chamber { pub name_pl: String, pub name_en: String, pub voting: Voting, pub threshold: f64,
    pub constitutional: f64,
    #[serde(default)] pub districts: Option<f64>,
    #[serde(default)] pub door: Option<[f64; 2]> }
impl Chamber { pub fn district_part(&self) -> f64 { self.districts.unwrap_or(match self.voting { Voting::Proportional => 0.0, Voting::Mixed => 0.5, Voting::Majoritarian => 1.0 }) } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Presidency {
    pub person: Option<PersonId>, pub name: String, pub female: bool, pub party: Option<u8>, pub next: Date, pub term_months: i32,
    pub powers: f64, pub veto_override: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Heir { pub person: Option<PersonId>, pub name: String, pub female: bool, pub born: i32 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ruler { pub person: Option<PersonId>, pub name: String, pub female: bool, pub born: i32, pub heir: Option<Heir>,
    pub clarity: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PledgeKind { Law { ops: Vec<LawOp> }, Office { office: Office }, Region { region: RegionId, money: f64 }, Bill { bill: u32 }, Figure { figure: String, value: f64, from: f64, weight: f64 } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pledge { pub to: Option<u8>, #[serde(default, skip_serializing_if = "Option::is_none")] pub who: Option<PersonId>, #[serde(flatten)] pub what: PledgeKind, pub made: Date, pub due: Date, pub kept: Option<bool> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plot { pub since: Date,
    pub strength: f64, pub exposure: f64,
    pub pillar: u8, pub members: Vec<PersonId>, pub foreign: Option<CountryId> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElectionKind { Parliament, President, Congress }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Election { pub date: Date, pub kind: ElectionKind, pub votes: Vec<f64>, pub seats: Vec<u32>, pub turnout: f64,
    pub fraud: f64, pub winner: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub chests: Vec<super::Chest>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub night: Option<Box<super::Night>> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Politics {
    pub regime: Regime,
    pub parties: Vec<Party>,
    pub offices: Vec<(Office, PersonId)>,
    #[serde(default)] pub resigned: Vec<PersonId>,
    #[serde(default)] pub left: Vec<PersonId>,
    #[serde(default)] pub quit: Vec<PersonId>,
    pub seats_total: u32,
    pub government: Government,
    pub past: Vec<Government>,
    pub term_months: i32,
    pub next_election: Option<Date>,
    pub capital: f64, pub capital_gain: f64,
    pub approval: f64, pub stability: f64, pub legitimacy: f64,
    pub pillars: [f64; 4],
    pub coup_risk: f64,
    pub bills: Vec<Bill>, pub laws: Vec<Law>, pub next_bill: u32,
    pub delegated: Vec<String>,

    #[serde(default)] pub chamber: Chamber,
    #[serde(default)] pub powers: super::Powers,
    #[serde(default)] pub presidency: Option<Presidency>,
    #[serde(default)] pub ruler: Option<Ruler>,
    #[serde(default)] pub portfolio: Vec<(Office, u8)>,
    #[serde(default)] pub pledges: Vec<Pledge>,
    #[serde(default)] pub elections: Vec<Election>,
    #[serde(default)] pub emergency: Option<Date>,
    #[serde(default)] pub martial: bool,
    #[serde(default)] pub waiting: [bool; 2],
    #[serde(default)] pub last_address: Option<Date>,
    #[serde(default)] pub forming: Option<Date>,
    #[serde(default)] pub plot: Option<Plot>,
    #[serde(default)] pub revolt: f64,
    #[serde(default)] pub grievances: [f64; 10],
    #[serde(default)] pub pillar_power: [f64; 4],
    #[serde(default)] pub fourth: String,
    #[serde(default)] pub norms: Vec<f64>,
    #[serde(default)] pub center: Views,
    #[serde(default)] pub anchors: BTreeMap<String, f64>,
    #[serde(default)] pub unmet: f64,
    #[serde(default)] pub roster: BTreeMap<PersonId, u8>,
    #[serde(default)] pub delivery: super::Delivery,
    #[serde(default)] pub succession: super::Succession,
    #[serde(default)] pub crisis: super::CrisisBook,
    #[serde(default)] pub cabinet: super::Cabinet,
    #[serde(default)] pub audience: super::Audience,
    #[serde(default)] pub tenure: super::Tenure,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub trail: Option<super::Hustings>,
}
impl Politics {
    pub fn holder(&self, o: Office) -> Option<PersonId> { self.offices.iter().find(|x| x.0 == o).map(|x| x.1) }
    pub fn leader(&self) -> PersonId { self.government.leader }
    pub fn vacate(&mut self, x: PersonId) {
        let leads = |o: Office| matches!(o, Office::HeadOfGovernment | Office::HeadOfState);
        if self.offices.iter().any(|y| y.1 == x && leads(y.0)) { if !self.quit.contains(&x) { self.quit.push(x); } return; }
        if self.holder(Office::OppositionLeader) == Some(x) { for q in self.parties.iter_mut().filter(|q| q.leader == Some(x)) { q.leader = None; q.leader_name.clear(); } }
        let held = self.offices.len();
        self.offices.retain(|y| y.1 != x);
        if self.offices.len() < held { self.resigned.push(x); }
    }
    pub fn governing(&self, party: u8) -> bool { self.government.coalition.contains(&party) }
    pub fn coalition_seats(&self) -> u32 { self.government.coalition.iter().filter_map(|i| self.parties.get(*i as usize)).map(|p| p.seats).sum() }
}

use super::{Date, Views};
use crate::{ids::*, laws::LawOp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Regime { Parliamentary, SemiPresidential, Presidential, ConstitutionalMonarchy, AbsoluteMonarchy, OneParty, Theocracy, Junta, Autocracy }
impl Regime {
    /// Czy władza zależy od wolnych wyborów.
    pub fn democratic(self) -> bool { matches!(self, Regime::Parliamentary | Regime::SemiPresidential | Regime::Presidential | Regime::ConstitutionalMonarchy) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Party {
    pub name_pl: String, pub name_en: String, pub short: String, pub color: String,
    pub views: Views,
    pub leader: Option<PersonId>,
    /// Udział w głosach i mandatach 0..1 oraz bieżące sondaże.
    pub vote: f64, pub seats: u32, pub polls: f64,
    pub funds: f64, pub cohesion: f64, pub banned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Office { HeadOfState, HeadOfGovernment, Finance, Foreign, Interior, Defense, Justice, Economy, Education, Health, Energy, IntelligenceChief, ArmyChief, CentralBankGovernor, Speaker, OppositionLeader }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BillStage { Draft, Debate, Passed, Rejected, Withdrawn }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bill {
    pub id: u32, pub title: String, pub text: String, pub ops: Vec<LawOp>,
    /// Fragmenty, których gra nie umie wykonać; pokazujemy je autorowi.
    pub unsupported: Vec<String>,
    pub proposer: EntityRef, pub stage: BillStage, pub introduced: Date, pub vote_on: Date,
    /// Uzgodnione głosy frakcji: (partia, poparcie 0..1).
    pub support: Vec<(u8, f64)>,
    pub cause: Option<CauseId>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Law { pub title: String, pub ops: Vec<LawOp>, pub date: Date, pub cause: CauseId, pub previous: Vec<LawOp> }

/// Rząd to okres władzy; gracz prowadzi państwo przez kolejne rządy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Government { pub since: Date, pub until: Option<Date>, pub leader: PersonId, pub coalition: Vec<u8>, pub promises: Vec<String>, pub start: std::collections::BTreeMap<String, f64>, pub fall: Option<String>, pub score: Option<f64> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Politics {
    pub regime: Regime,
    pub parties: Vec<Party>,
    pub offices: Vec<(Office, PersonId)>,
    pub seats_total: u32,
    pub government: Government,
    pub past: Vec<Government>,
    pub term_months: i32,
    pub next_election: Option<Date>,
    /// Kapitał polityczny: bieżący i miesięczny przyrost.
    pub capital: f64, pub capital_gain: f64,
    pub approval: f64, pub stability: f64, pub legitimacy: f64,
    /// Poparcie filarów władzy 0..1: wojsko, służby, elity gospodarcze, duchowieństwo lub aparat partii.
    pub pillars: [f64; 4],
    pub coup_risk: f64,
    pub bills: Vec<Bill>, pub laws: Vec<Law>, pub next_bill: u32,
    /// Dziedziny oddane ministrom.
    pub delegated: Vec<String>,
}
impl Politics {
    pub fn holder(&self, o: Office) -> Option<PersonId> { self.offices.iter().find(|x| x.0 == o).map(|x| x.1) }
    pub fn leader(&self) -> PersonId { self.government.leader }
}

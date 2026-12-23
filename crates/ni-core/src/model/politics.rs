use super::{Date, Views};
use crate::{ids::*, laws::LawOp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Regime { #[default] Parliamentary, SemiPresidential, Presidential, ConstitutionalMonarchy, AbsoluteMonarchy, OneParty, Theocracy, Junta, Autocracy }
impl Regime {
    /// Czy władza zależy od wolnych wyborów.
    pub fn democratic(self) -> bool { matches!(self, Regime::Parliamentary | Regime::SemiPresidential | Regime::Presidential | Regime::ConstitutionalMonarchy) }
    /// Czy rząd musi mieć większość w parlamencie.
    pub fn needs_majority(self) -> bool { matches!(self, Regime::Parliamentary | Regime::SemiPresidential | Regime::ConstitutionalMonarchy) }
}

/// Partia, a w ustrojach bez wolnych wyborów także frakcja dworu, armii lub partii rządzącej.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Party {
    pub name_pl: String, pub name_en: String, pub short: String, pub color: String,
    pub views: Views,
    /// Lider jako postać. `ni-people` tworzy go z `leader_name`; bez postaci zostaje samo nazwisko.
    pub leader: Option<PersonId>,
    #[serde(default)] pub leader_name: String,
    #[serde(default)] pub leader_female: bool,
    /// Udział w głosach i mandatach 0..1 oraz bieżące sondaże.
    pub vote: f64, pub seats: u32, pub polls: f64,
    pub funds: f64, pub cohesion: f64, pub banned: bool,
    /// Stosunek do obecnego rządu −1..1.
    #[serde(default)] pub relation: f64,
    /// Siła marki niezależna od poglądów (organizacja, wiarygodność); wzorcowana na starcie z sondaży.
    #[serde(default)] pub appeal: f64,
    /// Regiony, w których partia jest wyraźnie silniejsza lub słabsza.
    #[serde(default)] pub strongholds: Vec<(RegionId, f64)>,
    /// Partia, z którą inne nie chcą rządzić.
    #[serde(default)] pub outcast: bool,
    /// Zbierana inicjatywa: przy 1 partia zgłasza własny projekt.
    #[serde(default)] pub initiative: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Office { HeadOfState, HeadOfGovernment, Finance, Foreign, Interior, Defense, Justice, Economy, Education, Health, Energy, IntelligenceChief, ArmyChief, CentralBankGovernor, Speaker, OppositionLeader }
impl Office {
    pub const ALL: [Office; 16] = [Office::HeadOfState, Office::HeadOfGovernment, Office::Finance, Office::Foreign, Office::Interior, Office::Defense, Office::Justice, Office::Economy, Office::Education, Office::Health, Office::Energy, Office::IntelligenceChief, Office::ArmyChief, Office::CentralBankGovernor, Office::Speaker, Office::OppositionLeader];
    /// Teki dzielone między partie rządzące.
    pub const CABINET: [Office; 9] = [Office::Finance, Office::Foreign, Office::Interior, Office::Defense, Office::Justice, Office::Economy, Office::Education, Office::Health, Office::Energy];
    /// Identyfikator w parametrach i kluczach tekstów `office.<id>`.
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

/// Wynik głosowania zapisany przy projekcie.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VoteResult {
    pub yes: u32, pub no: u32, pub needed: u32,
    /// Głosy za według indeksu partii.
    pub by_party: Vec<u32>,
    /// Posłowie, którzy zagłosowali wbrew własnej partii: (osoba, za, klucz powodu).
    pub rebels: Vec<(PersonId, bool, String)>,
    /// Weto głowy państwa: `Some(true)` = odrzucone przez parlament.
    pub veto_overridden: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bill {
    pub id: u32, pub title: String, pub text: String, pub ops: Vec<LawOp>,
    /// Fragmenty, których gra nie umie wykonać; pokazujemy je autorowi.
    pub unsupported: Vec<String>,
    pub proposer: EntityRef, pub stage: BillStage, pub introduced: Date, pub vote_on: Date,
    /// Uzgodnione głosy frakcji: (partia, poparcie 0..1).
    pub support: Vec<(u8, f64)>,
    pub cause: Option<CauseId>,
    /// Stanowisko rządu −1..1 (własny projekt = 1).
    #[serde(default)] pub government: f64,
    #[serde(default)] pub result: Option<VoteResult>,
}
/// `previous` to operacje przywracające stan sprzed ustawy. `decree`: rozporządzenie rządu.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Law { pub title: String, pub ops: Vec<LawOp>, pub date: Date, pub cause: CauseId, pub previous: Vec<LawOp>, #[serde(default)] pub decree: bool, #[serde(default)] pub repealed: bool }

/// Rząd to okres władzy; gracz prowadzi państwo przez kolejne rządy.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Government {
    pub since: Date, pub until: Option<Date>, pub leader: PersonId, pub coalition: Vec<u8>, pub promises: Vec<String>, pub start: BTreeMap<String, f64>, pub fall: Option<String>, pub score: Option<f64>,
    #[serde(default)] pub leader_name: String,
    /// Składniki oceny: (kategoria, 0..100).
    #[serde(default)] pub grades: Vec<(String, f64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Voting { #[default] Proportional, Majoritarian, Mixed }
/// Izba decydująca o ustawach.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chamber { pub name_pl: String, pub name_en: String, pub voting: Voting, pub threshold: f64, /// Większość do zmiany ustroju.
    pub constitutional: f64 }

/// Prezydent wybierany osobno od parlamentu.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Presidency {
    pub person: Option<PersonId>, pub name: String, pub female: bool, pub party: Option<u8>, pub next: Date, pub term_months: i32,
    /// Realna władza 0..1; większość potrzebna do odrzucenia weta (0 = nie ma weta).
    pub powers: f64, pub veto_override: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Heir { pub person: Option<PersonId>, pub name: String, pub female: bool, pub born: i32 }
/// Monarcha, najwyższy przywódca albo dyktator: władza do śmierci lub obalenia.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ruler { pub person: Option<PersonId>, pub name: String, pub female: bool, pub born: i32, pub heir: Option<Heir>, /// Jak jasne są zasady następstwa, 0..1.
    pub clarity: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PledgeKind { Law { ops: Vec<LawOp> }, Office { office: Office }, Region { region: RegionId, money: f64 }, Bill { bill: u32 } }
/// Obietnica dla partii albo (`to: None`) dla wyborców.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pledge { pub to: Option<u8>, #[serde(flatten)] pub what: PledgeKind, pub made: Date, pub due: Date, pub kept: Option<bool> }

/// Trwający spisek. Rośnie z niezadowolenia filarów, a nie z losowania.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plot { pub since: Date, /// Gotowość 0..1 i jak wiele już o nim wiadomo służbom 0..1.
    pub strength: f64, pub exposure: f64, /// Filar przewodzący (indeks jak w `pillars`).
    pub pillar: u8, pub members: Vec<PersonId>, pub foreign: Option<CountryId> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElectionKind { Parliament, President, Congress }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Election { pub date: Date, pub kind: ElectionKind, pub votes: Vec<f64>, pub seats: Vec<u32>, pub turnout: f64, /// Udział głosów dopisanych władzy.
    pub fraud: f64, pub winner: Option<u8> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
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

    #[serde(default)] pub chamber: Chamber,
    #[serde(default)] pub presidency: Option<Presidency>,
    #[serde(default)] pub ruler: Option<Ruler>,
    /// Która partia trzyma którą tekę.
    #[serde(default)] pub portfolio: Vec<(Office, u8)>,
    #[serde(default)] pub pledges: Vec<Pledge>,
    #[serde(default)] pub elections: Vec<Election>,
    /// Stan wyjątkowy do tej daty.
    #[serde(default)] pub emergency: Option<Date>,
    #[serde(default)] pub last_address: Option<Date>,
    /// Trwają rozmowy o nowym rządzie od tej daty; do ich końca rząd tylko administruje.
    #[serde(default)] pub forming: Option<Date>,
    #[serde(default)] pub plot: Option<Plot>,
    /// Narastanie rewolucji 0..1.
    #[serde(default)] pub revolt: f64,
    /// Żal grup społecznych po zmianach prawa 0..1, kolejność jak `GroupKind::ALL`.
    #[serde(default)] pub grievances: [f64; 10],
    /// Realna siła filarów 0..1 i rodzaj czwartego: "clergy" albo "apparatus".
    #[serde(default)] pub pillar_power: [f64; 4],
    #[serde(default)] pub fourth: String,
    /// Wartości polityk, do których kraj jest przyzwyczajony; do nich odnoszą się poglądy partii.
    #[serde(default)] pub norms: Vec<f64>,
    /// Środek sceny politycznej na starcie.
    #[serde(default)] pub center: Views,
    /// Punkty odniesienia wskaźników z pierwszego miesiąca.
    #[serde(default)] pub anchors: BTreeMap<String, f64>,
}
impl Politics {
    pub fn holder(&self, o: Office) -> Option<PersonId> { self.offices.iter().find(|x| x.0 == o).map(|x| x.1) }
    pub fn leader(&self) -> PersonId { self.government.leader }
    pub fn governing(&self, party: u8) -> bool { self.government.coalition.contains(&party) }
    pub fn coalition_seats(&self) -> u32 { self.government.coalition.iter().filter_map(|i| self.parties.get(*i as usize)).map(|p| p.seats).sum() }
}

use super::{Args, Date, Office, Views};
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role { Politician, Mp, Minister, Officer, Spy, Ceo, Owner, Journalist, Editor, UnionLeader, Cleric, Judge, Activist, Scientist, Criminal, Diplomat, Banker, Royal }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifeStatus { Active, Retired, Arrested, Exiled, Missing, Dead }

/// Cechy 0..1.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Traits { pub ambition: f64, pub courage: f64, pub greed: f64, pub integrity: f64, pub loyalty: f64, pub cunning: f64, pub empathy: f64, pub aggression: f64, pub competence: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Memory { pub date: Date, pub about: EntityRef, pub weight: f64, pub cause: Option<CauseId>, pub key: String, pub args: Args }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret { pub key: String, pub args: Args, pub severity: f64, pub known_by: Vec<EntityRef>, pub public: bool, /// Spreparowany kompromat.
    pub fake: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Relative { pub name: String, pub relation: String, pub adult: bool, pub closeness: f64, pub alive: bool, pub person: Option<PersonId> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId, pub country: CountryId,
    pub first: String, pub last: String, pub female: bool, pub born: i32,
    /// Ziarno portretu w kliencie.
    pub face: u32,
    pub roles: Vec<Role>, pub office: Option<Office>, pub party: Option<u8>, pub employer: Option<EntityRef>,
    pub region: Option<RegionId>,
    pub status: LifeStatus,
    pub views: Views, pub traits: Traits,
    /// Nastawienie -1..1 do podmiotów (rządy, osoby, firmy). Brak wpisu = obojętność.
    pub opinion: BTreeMap<EntityRef, f64>,
    pub memories: Vec<Memory>, pub secrets: Vec<Secret>, pub family: Vec<Relative>,
    pub influence: f64, pub wealth: f64, pub stress: f64, pub fear: f64, pub health: f64,
    pub goal: String,
}
impl Person {
    pub fn name(&self) -> String { format!("{} {}", self.first, self.last) }
    pub fn active(&self) -> bool { self.status == LifeStatus::Active }
    pub fn opinion_of(&self, e: EntityRef) -> f64 { self.opinion.get(&e).copied().unwrap_or(0.0) }
    pub fn age(&self, d: Date) -> i32 { d.year() - self.born }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TieKind { Owns, WorksFor, Funds, Owes, Family, Friend, Rival, Leverage, Member, Patron, Agent, Influences, Sympathy }
/// `from` zależy od losu `to` proporcjonalnie do `strength` (−1..1; ujemne = zyskuje na jego stracie).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tie { pub from: EntityRef, pub to: EntityRef, pub kind: TieKind, pub strength: f64, pub since: Date,
    /// Ukryte powiązanie znają tylko państwa z `known_to`.
    pub hidden: bool, pub known_to: Vec<CountryId> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Ties {
    pub list: Vec<Tie>,
    #[serde(skip)]
    by_to: BTreeMap<EntityRef, Vec<u32>>,
    #[serde(skip)]
    by_from: BTreeMap<EntityRef, Vec<u32>>,
}
impl Ties {
    pub fn add(&mut self, t: Tie) {
        let i = self.list.len() as u32;
        self.by_to.entry(t.to).or_default().push(i);
        self.by_from.entry(t.from).or_default().push(i);
        self.list.push(t);
    }
    pub fn retain(&mut self, f: impl FnMut(&Tie) -> bool) { self.list.retain(f); self.reindex(); }
    /// Po wczytaniu zapisu i po usunięciach.
    pub fn reindex(&mut self) {
        self.by_to.clear();
        self.by_from.clear();
        for (i, t) in self.list.iter().enumerate() {
            self.by_to.entry(t.to).or_default().push(i as u32);
            self.by_from.entry(t.from).or_default().push(i as u32);
        }
    }
    /// Kto zależy od `e`.
    pub fn dependents(&self, e: EntityRef) -> impl Iterator<Item = &Tie> { self.by_to.get(&e).into_iter().flatten().map(|i| &self.list[*i as usize]) }
    /// Od kogo zależy `e`.
    pub fn of(&self, e: EntityRef) -> impl Iterator<Item = &Tie> { self.by_from.get(&e).into_iter().flatten().map(|i| &self.list[*i as usize]) }
}

/// Skutek decyzji: `magnitude` −1..1 (dotkliwość dla podmiotu), `money` w mln waluty lokalnej.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Impact { pub target: EntityRef, pub magnitude: f64, pub money: f64, pub cause: CauseId }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpStatus { Preparing, Running, Succeeded, Failed, Aborted }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Insider { pub person: PersonId, /// Numer wersji, którą usłyszał (pułapka na źródło przecieku).
    pub version: u8, pub since: Date }
/// Tajna operacja. `insiders` to wszyscy, którzy o niej wiedzą po stronie zleceniodawcy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Operation {
    pub id: OpId, pub kind: String, pub actor: CountryId, pub target: EntityRef, pub params: serde_json::Value,
    pub insiders: Vec<Insider>, pub status: OpStatus, pub started: Date, pub progress: f64, pub budget: f64,
    pub cause: CauseId,
    /// Obce państwa, które wiedzą (z własnego wywiadu).
    pub detected_by: Vec<CountryId>,
    /// Kto, kiedy i w jakiej wersji wyniósł sprawę do prasy; prawda znana tylko silnikowi.
    pub leak: Option<(PersonId, Date, u8)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Services {
    /// Zdolności 0..1.
    pub foreign: f64, pub counter: f64, pub cyber: f64, pub loyalty: f64,
    /// Zasób na akcje tajne: bieżący i miesięczny przyrost.
    pub points: f64, pub points_gain: f64,
    /// Rozpoznanie innych państw 0..1 wg CountryId; decyduje o dokładności szacunków.
    pub intel: Vec<f32>,
    /// Ustalenia: co państwo wie lub uważa, że wie.
    pub findings: Vec<Finding>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding { pub date: Date, pub about: EntityRef, pub key: String, pub args: Args, pub confidence: f64, /// Prawdziwość znana tylko silnikowi.
    pub truth: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MediaOutlet { pub name: String, pub owner: Option<EntityRef>, pub views: Views, pub reach: f64, pub quality: f64, pub independence: f64, pub journalists: Vec<PersonId> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line { pub player: bool, pub text: String, pub date: Date }
/// Rozmowa. Zobowiązania z niej wynikające działają dopiero po zatwierdzeniu akcji.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Conversation { pub id: u32, pub country: CountryId, pub with: PersonId, pub lines: Vec<Line>, pub pending: Vec<crate::system::Command>, pub closed: bool }

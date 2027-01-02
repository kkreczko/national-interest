use super::{Args, Date, Office, Views};
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role { Politician, Mp, Minister, Officer, Spy, Ceo, Owner, Journalist, Editor, UnionLeader, Cleric, Judge, Activist, Scientist, Criminal, Diplomat, Banker, Royal, Senator, Governor }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifeStatus { Active, Retired, Arrested, Exiled, Missing, Dead }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Traits { pub ambition: f64, pub courage: f64, pub greed: f64, pub integrity: f64, pub loyalty: f64, pub cunning: f64, pub empathy: f64, pub aggression: f64, pub competence: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Memory { pub date: Date,
    pub about: EntityRef, pub weight: f64, pub cause: Option<CauseId>, pub key: String, pub args: Args,
    #[serde(default)] pub via: Vec<EntityRef> }
impl Memory { pub fn new(date: Date, about: EntityRef, weight: f64, key: &str) -> Self { Memory { date, about, weight, cause: None, key: key.into(), args: Args::new(), via: vec![] } } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret { pub key: String, pub args: Args, pub severity: f64, pub known_by: Vec<EntityRef>, pub public: bool,
    pub fake: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Relative { pub name: String, pub relation: String, pub adult: bool, pub closeness: f64, pub alive: bool, pub person: Option<PersonId> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId, pub country: CountryId,
    pub first: String, pub last: String, pub female: bool, pub born: i32,
    pub face: u32,
    pub roles: Vec<Role>, pub office: Option<Office>, pub party: Option<u8>, pub employer: Option<EntityRef>,
    pub region: Option<RegionId>,
    pub status: LifeStatus,
    pub views: Views, pub traits: Traits,
    pub opinion: BTreeMap<EntityRef, f64>,
    pub memories: Vec<Memory>, pub secrets: Vec<Secret>, pub family: Vec<Relative>,
    pub influence: f64, pub wealth: f64, pub stress: f64, pub fear: f64, pub health: f64,
    pub goal: String,
    #[serde(default)] pub last_act: Option<(Date, String)>,
    #[serde(default)] pub vitals: super::Vitals,
    #[serde(default)] pub fortune: super::Fortune,
    #[serde(default)] pub backbench: bool,
    #[serde(default)] pub served: bool,
    #[serde(default)] pub skills: Option<Box<super::Skills>>,
}
pub fn spelled<'a>(name: &'a str, lang: &str) -> &'a str {
    match name.split_once('|') { Some((a, b)) if !a.ends_with(' ') && !b.starts_with(' ') => if lang == "pl" { a } else { b }, _ => name }
}
pub fn both(f: impl Fn(&str) -> String) -> String {
    let (a, b) = (f("pl"), f("en"));
    if a == b { a } else { format!("{a}|{b}") }
}

impl Person {
    pub fn name(&self) -> String { both(|l| self.called(l)) }
    pub fn called(&self, lang: &str) -> String { format!("{} {}", spelled(&self.first, lang), spelled(&self.last, lang)) }
    pub fn governs(&self) -> bool {
        let post = |o: Office| Office::CABINET.contains(&o) || matches!(o, Office::HeadOfState | Office::HeadOfGovernment | Office::Speaker | Office::OppositionLeader);
        self.office.is_some_and(post) || self.roles.iter().any(|r| matches!(r, Role::Mp | Role::Senator | Role::Minister))
    }
    pub fn active(&self) -> bool { self.status == LifeStatus::Active }
    pub fn opinion_of(&self, e: EntityRef) -> f64 { self.opinion.get(&e).copied().unwrap_or(0.0) }
    pub fn age(&self, d: Date) -> i32 { d.year() - self.born }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TieKind { Owns, WorksFor, Funds, Owes, Family, Friend, Rival, Leverage, Member, Patron, Agent, Influences, Sympathy }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tie { pub from: EntityRef, pub to: EntityRef, pub kind: TieKind, pub strength: f64, pub since: Date,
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
    pub fn retarget(&mut self, from: EntityRef, to: EntityRef, f: impl Fn(&Tie) -> bool) -> bool {
        let found: Vec<u32> = self.by_from.get(&from).into_iter().flatten().copied().filter(|i| f(&self.list[*i as usize])).collect();
        for i in &found {
            let old = std::mem::replace(&mut self.list[*i as usize].to, to);
            if let Some(v) = self.by_to.get_mut(&old) { v.retain(|x| x != i); if v.is_empty() { self.by_to.remove(&old); } }
            let v = self.by_to.entry(to).or_default();
            if let Err(at) = v.binary_search(i) { v.insert(at, *i); }
        }
        !found.is_empty()
    }
    pub fn cut(&mut self, from: EntityRef, f: impl Fn(&Tie) -> bool) -> bool {
        let found: Vec<u32> = self.by_from.get(&from).into_iter().flatten().copied().filter(|i| f(&self.list[*i as usize])).collect();
        for i in found.iter().rev() {
            let last = self.list.len() as u32 - 1;
            let gone = self.list.swap_remove(*i as usize);
            Self::drop_index(&mut self.by_to, gone.to, *i);
            Self::drop_index(&mut self.by_from, gone.from, *i);
            if *i != last {
                let (a, b) = { let t = &self.list[*i as usize]; (t.to, t.from) };
                for (map, k) in [(&mut self.by_to, a), (&mut self.by_from, b)] {
                    Self::drop_index(map, k, last);
                    let v = map.entry(k).or_default();
                    if let Err(at) = v.binary_search(i) { v.insert(at, *i); }
                }
            }
        }
        !found.is_empty()
    }
    fn drop_index(map: &mut BTreeMap<EntityRef, Vec<u32>>, k: EntityRef, i: u32) {
        if let Some(v) = map.get_mut(&k) { v.retain(|x| *x != i); if v.is_empty() { map.remove(&k); } }
    }
    pub fn retain(&mut self, f: impl FnMut(&Tie) -> bool) {
        let n = self.list.len();
        self.list.retain(f);
        if self.list.len() != n { self.reindex(); }
    }
    pub fn reindex(&mut self) {
        self.by_to.clear();
        self.by_from.clear();
        for (i, t) in self.list.iter().enumerate() {
            self.by_to.entry(t.to).or_default().push(i as u32);
            self.by_from.entry(t.from).or_default().push(i as u32);
        }
    }
    pub fn dependents(&self, e: EntityRef) -> impl Iterator<Item = &Tie> { self.by_to.get(&e).into_iter().flatten().map(|i| &self.list[*i as usize]) }
    pub fn indices_of(&self, e: EntityRef) -> &[u32] { self.by_from.get(&e).map_or(&[], Vec::as_slice) }
    pub fn of(&self, e: EntityRef) -> impl Iterator<Item = &Tie> { self.by_from.get(&e).into_iter().flatten().map(|i| &self.list[*i as usize]) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Impact { pub target: EntityRef, pub magnitude: f64, pub money: f64, pub cause: CauseId }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpStatus { Preparing, Running, Succeeded, Failed, Aborted }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Insider { pub person: PersonId,
    pub version: u8, pub since: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Operation {
    pub id: OpId, pub kind: String, pub actor: CountryId, pub target: EntityRef, pub params: serde_json::Value,
    pub insiders: Vec<Insider>, pub status: OpStatus, pub started: Date, pub progress: f64, pub budget: f64,
    pub cause: CauseId,
    pub detected_by: Vec<CountryId>,
    pub leak: Option<(PersonId, Date, u8)>,
    #[serde(default)] pub versions: Vec<String>,
    #[serde(default)] pub published: Option<Date>,
    #[serde(default)] pub intercepted: Option<(CountryId, Date)>,
    #[serde(default)] pub case: OpCase,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OpCase { pub hold: Option<OpHold>, pub due: Option<Date>, pub noticed: Option<Date>, pub asks: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OpHold { pub depth: f64, pub since: Date, pub monthly: f64, pub turned: Option<CountryId> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Services {
    pub foreign: f64, pub counter: f64, pub cyber: f64, pub loyalty: f64,
    pub points: f64, pub points_gain: f64,
    pub intel: Vec<f32>,
    pub findings: Vec<Finding>,
    #[serde(default)] pub focus: Vec<CountryId>,
    #[serde(default)] pub watched: Vec<(PersonId, Date)>,
    #[serde(default)] pub dossiers: BTreeMap<PersonId, f32>,
    #[serde(default)] pub pressure: Pressure,
    #[serde(default)] pub guarded: Vec<(EntityRef, Date)>,
    #[serde(default)] pub posts: Vec<f32>,
    #[serde(default)] pub files: BTreeMap<EntityRef, Folder>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pressure {
    pub strike: f64, pub protest: f64, pub support: f64, pub capital_flight: f64,
    #[serde(default)] pub scandal: f64,
    #[serde(default)] pub roused: f64,
    #[serde(default)] pub fund: f64,
    pub conspiracy: f64, pub conspirators: Vec<PersonId>, pub backer: Option<CountryId>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Leaf {
    pub date: Date, pub key: String, #[serde(default)] pub at: Option<u32>, pub args: Args, pub sure: f64,
    pub how: String, #[serde(default)] pub op: Option<OpId>, #[serde(default)] pub breach: f64, #[serde(default)] pub from: Option<EntityRef>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Given { pub date: Date, pub way: String, pub to: EntityRef, pub weight: f64, pub leaves: u32, #[serde(default)] pub op: Option<OpId> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Folder { pub since: Date, pub moved: Date, pub leaves: Vec<Leaf>, #[serde(default)] pub given: Vec<Given> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding { pub date: Date, pub about: EntityRef, pub key: String, pub args: Args, pub confidence: f64,
    pub truth: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MediaOutlet { pub name: String, pub owner: Option<EntityRef>, pub views: Views, pub reach: f64, pub quality: f64, pub independence: f64, pub journalists: Vec<PersonId>,
    #[serde(default)] pub articles: Vec<Article>, #[serde(default)] pub inquiries: Vec<Inquiry> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Article { pub date: Date, pub section: String, pub key: String, pub args: Args,
    pub slant: i8, pub variant: u32, pub author: Option<PersonId>, pub importance: f64, pub event: Option<u32>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub alike: Vec<u32> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Inquiry { pub journalist: PersonId, pub about: EntityRef,
    pub secret: Option<u16>, pub op: Option<OpId>, pub evidence: f64, pub source: Option<PersonId>, pub since: Date,
    #[serde(default)] pub killed: bool }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line { pub player: bool, pub text: String, pub date: Date, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub parts: Vec<Said>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub laid: Vec<String> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Said { pub text: String, pub kind: String, pub topics: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Conversation { pub id: u32, pub country: CountryId, pub with: PersonId, pub lines: Vec<Line>, pub pending: Vec<crate::system::Command>, pub closed: bool }

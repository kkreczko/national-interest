use super::Date;
use crate::{ids::*, ledger::Acc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! named { ($n:ident, $first:ident = $fid:literal $(, $v:ident = $id:literal)*) => {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum $n { #[default] $first $(, $v)* }
    impl $n {
        pub const ALL: &'static [$n] = &[$n::$first $(, $n::$v)*];
        pub fn id(self) -> &'static str { match self { $n::$first => $fid $(, $n::$v => $id)* } }
        pub fn parse(s: &str) -> Option<$n> { Self::ALL.iter().copied().find(|x| x.id() == s) }
    }
}}
named!(Band, Insurgency = "insurgency", Separatist = "separatist", Jihadist = "jihadist", Militia = "militia", Cartel = "cartel", Mercenary = "mercenary");
named!(Course, Cells = "cells", Insurgency = "insurgency", War = "war", Frozen = "frozen", State = "state", Over = "over");
named!(Strategy, Contain = "contain", Force = "force", Hearts = "hearts");
named!(End, Fading = "fading", Defeat = "defeat", Victory = "victory", Settlement = "settlement", Secession = "secession", Disbanded = "disbanded");

impl Course {
    pub fn alive(self) -> bool { self != Course::Over }
    pub fn armed(self) -> bool { matches!(self, Course::Cells | Course::Insurgency | Course::War) }
}
impl Band {
    pub fn rebel(self) -> bool { matches!(self, Band::Insurgency | Band::Separatist | Band::Jihadist) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Base { pub region: RegionId, pub support: [f64; 10], pub hold: f64, pub cap: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Backing {
    pub country: CountryId, pub state: bool, pub money: f64, pub arms: f64, pub training: bool, pub haven: bool, pub troops: f64,
    pub since: Date, pub known: Vec<CountryId>, pub public: bool, pub part: f64, pub dead: f64, pub cause: CauseId, pub chosen: bool,
}
impl Backing { pub fn empty(&self) -> bool { self.money <= 0.0 && self.arms <= 0.0 && !self.training && !self.haven && self.troops <= 0.0 } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Movement {
    pub id: u32, pub name: String, pub band: Band, pub home: CountryId, pub foe: Option<CountryId>, pub leader: Option<PersonId>,
    pub founded: Date, pub phase: Course, pub since: Date, pub opened: Option<Date>, pub seeded: bool,
    pub fighters: f64, pub arms: f64, pub unity: f64, pub acc: Acc, pub faith: Option<u8>, pub state: Option<String>,
    pub bases: Vec<Base>, pub backing: Vec<Backing>, pub income: Vec<(String, f64)>, pub need: f64, pub funded: f64,
    pub dead: [f64; 3], pub recent: [f64; 3], pub year: [f64; 3], pub years: Vec<(i32, [f32; 3])>, pub peak: f64,
    pub atrocities: f64, pub talks: f64, pub truce: Option<Date>, pub accord: Option<Accord>, pub quiet: u16,
    pub why: Vec<(String, f64)>, pub balance: Vec<(String, f64)>, pub odds: f64, pub held: f64,
    pub gang: Option<GangId>, pub parent: Option<u32>, pub country: Option<CountryId>, pub war: Option<u32>, pub claimed: Option<Date>, pub warned: u8,
    pub ended: Option<Date>, pub end: Option<End>, pub cause: CauseId, pub toll0: f64,
    pub tilt: f64, pub room: f64, pub lean: f64, pub grip: f64, pub grudge: f64,
    pub tempo: f64, pub beaten: f64, pub spent: bool,
}
impl Movement {
    pub fn alive(&self) -> bool { self.phase.alive() }
    pub fn against(&self) -> CountryId { self.foe.unwrap_or(self.home) }
    pub fn toll(&self) -> f64 { self.recent.iter().sum() }
    pub fn danger(held: f64, toll: f64) -> f64 { (2.0 * held + ((1.0 + toll).log10() / 4.5 - 0.2).max(0.0)).min(1.2) }
    pub fn killed(&self) -> f64 { self.dead.iter().sum() }
    pub fn base(&self, r: RegionId) -> Option<&Base> { self.bases.iter().find(|b| b.region == r) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Accord { pub since: Date, pub terms: String, pub kept: f64, pub guard: Option<CountryId>, pub men: f64 }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Counter { pub approach: Strategy, pub hearts: f64, pub militias: f64, pub effort: f64, pub men: f64, pub spent: f64, pub since: Date, pub amnesty: Option<Date>, pub chosen: bool }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ferment { pub stock: [f64; 4], pub limit: [f64; 4], pub pace: [f64; 4], pub start: [f64; 4] }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Quarrel {
    pub by: CountryId, pub holder: CountryId, pub region: Option<RegionId>, pub kind: String, pub weight: f64,
    pub heat: f64, pub strain: f64, pub clashes: u16, pub dead: f64, pub year: f64, pub last: Option<Date>, pub opened: Option<Date>, pub crisis: Option<Date>, pub origin: Option<u32>, pub cause: Option<CauseId>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Conflicts {
    pub ready: bool, pub next: u32,
    pub movements: Vec<Movement>, pub stances: BTreeMap<CountryId, Counter>, pub ferment: BTreeMap<RegionId, Ferment>, pub scars: BTreeMap<RegionId, f64>,
    pub excluded: BTreeMap<CountryId, f64>, pub origin: BTreeMap<CountryId, [f64; 7]>, pub harm0: BTreeMap<RegionId, f64>, pub disputes: Vec<Quarrel>, pub spread: [[f64; 2]; 4],
}
impl Conflicts {
    pub fn is_empty(&self) -> bool { !self.ready }
    pub fn id(&mut self) -> u32 { self.next += 1; self.next }
    pub fn get(&self, id: u32) -> Option<&Movement> { self.movements.iter().find(|m| m.id == id) }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Movement> { self.movements.iter_mut().find(|m| m.id == id) }
    pub fn of(&self, c: CountryId) -> impl Iterator<Item = &Movement> { self.movements.iter().filter(move |m| m.alive() && (m.home == c || m.foe == Some(c))) }
    pub fn intensity(&self, c: CountryId) -> f64 { self.movements.iter().filter(|m| m.alive() && m.home == c && m.phase.armed()).map(|m| m.toll()).sum() }
    pub fn held(&self, r: RegionId) -> f64 { self.movements.iter().filter(|m| m.alive() && m.band != Band::Militia).filter_map(|m| m.base(r)).map(|b| b.hold).sum::<f64>().min(1.0) }
}

use super::{Args, Date};
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const GEAR: [&str; 8] = ["tanks", "ifv", "guns", "rockets", "sam", "drones", "trucks", "engineering"];
pub type Gear = [f64; 8];

macro_rules! arms { ($($v:ident = $id:literal),*) => {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Arm { #[default] $($v),* }
    impl Arm {
        pub const ALL: [Arm; 10] = [$(Arm::$v),*];
        pub fn id(self) -> &'static str { match self { $(Arm::$v => $id),* } }
        pub fn parse(s: &str) -> Option<Arm> { Self::ALL.into_iter().find(|a| a.id() == s) }
        pub fn i(self) -> usize { self as usize }
    }
}}
arms!(Infantry = "infantry", Mechanized = "mechanized", Armored = "armored", Artillery = "artillery", AirDefense = "air_defense", Airborne = "airborne", Marine = "marine", Special = "special", Engineer = "engineer", Logistics = "logistics");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Echelon { #[default] Brigade, Division }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Duty { #[default] Reserve, Front, Moving, Garrison, Forming }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Unit {
    pub id: u32, pub number: u16, pub arm: Arm, pub size: Echelon, pub corps: u16,
    pub men: f64, pub full: f64, pub gear: Gear, pub need: Gear, pub year: Gear,
    pub training: f64, pub experience: f64, pub morale: f64, pub org: f64,
    pub supply: f64, pub ammo: f64, pub fuel: f64, pub dug: f64,
    pub region: RegionId, pub sector: Option<u32>, pub duty: Duty,
    pub goal: Option<RegionId>, pub travel: f64, pub battle: Option<u32>,
    pub manual: bool, pub wartime: bool, pub cut: u8, pub commander: Option<PersonId>,
}
impl Unit {
    pub fn ready(&self) -> bool { !matches!(self.duty, Duty::Moving | Duty::Forming) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Corps { pub id: u16, pub commander: Option<PersonId>, pub since: Option<Date>, pub won: u16, pub lost: u16 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Forces {
    pub ready: bool, pub next: u32,
    pub units: Vec<Unit>, pub corps: Vec<Corps>,
    pub other: f64, pub other_gear: f64, pub scale: f64, pub funded: f64,
    pub pool: f64, pub school: Vec<f64>, pub reservists: f64, pub wounded: f64,
    pub stock: Gear, pub stock_year: Gear, pub shop: Gear, pub delivered: Gear,
    pub ammo: f64, pub fuel: f64, pub ammo_used: f64, pub ammo_made: f64,
    pub extra_cost: f64, pub called: f64, pub dead: f64,
    pub staff_off: bool, pub seen: Vec<f64>, pub norm: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Posture { #[default] Hold, Attack, Limited, Withdraw }
impl Posture {
    pub const ALL: [Posture; 4] = [Posture::Hold, Posture::Attack, Posture::Limited, Posture::Withdraw];
    pub fn id(self) -> &'static str { match self { Posture::Hold => "hold", Posture::Attack => "attack", Posture::Limited => "limited", Posture::Withdraw => "withdraw" } }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sector {
    pub id: u32, pub war: u32, pub ends: [RegionId; 2], pub km: f64, pub river: f64, pub hills: f64, pub sea: bool,
    pub posture: [Posture; 2], pub manual: [bool; 2],
    pub power: [f64; 2], pub men: [f64; 2], pub supply: [f64; 2], pub recon: [f64; 2],
    pub air: [f64; 2], pub blockade: [f64; 2],
    pub moved: f64, pub losses: [f64; 2], pub battle: Option<u32>, pub rest: u8,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Hold { pub war: u32, pub side: u8, pub share: f64 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate { #[default] Fighting, Broken, Withdrawn, Destroyed }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task { #[default] Hold, Advance, Support, Reserve, Fallback }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub unit: u32, pub owner: CountryId, pub side: u8, pub arm: Arm,
    pub x: f64, pub y: f64, pub tx: f64, pub ty: f64,
    pub men: f64, pub full: f64, pub soft: f64, pub hard: f64, pub armor: f64, pub range: f64, pub speed: f64,
    pub skill: f64, pub morale: f64, pub org: f64, pub ammo: f64, pub dug: f64, pub seen: f64,
    pub task: Task, pub fate: Fate, pub lost: f64, pub hit: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent { #[default] Defend, Assault, Retreat }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub intent: Intent, pub axis: f64, pub breadth: f64, pub line: f64,
    pub commit: bool, pub reserve_x: f64, pub fire: Option<[f64; 2]>, pub air: bool, pub manual: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Verdict { pub winner: u8, pub reason: String, pub km: f64, pub date: Date, pub factors: Vec<(String, f64)> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Battle {
    pub id: u32, pub war: u32, pub sector: u32, pub region: RegionId, pub attacker: u8, pub lead: [CountryId; 2],
    pub started: Date, pub hour: u32, pub due: u32, pub limit: u32, pub seed: u64, pub limited: bool,
    pub width: f64, pub depth: f64, pub cols: u16, pub rows: u16, pub cells: Vec<u8>,
    pub pieces: Vec<Piece>, pub plans: [Plan; 2],
    pub supply: [f64; 2], pub recon: [f64; 2], pub air: [f64; 2], pub command: [f64; 2], pub commanders: [Option<PersonId>; 2],
    pub mud: f64, pub snow: f64, pub fort: f64, pub front: f64,
    pub men: [f64; 2], pub losses: [f64; 2], pub gear_lost: [Gear; 2], pub civilian: f64, pub ammo_spent: [f64; 2],
    pub log: Vec<(u32, String, Args)>, pub verdict: Option<Verdict>,
}
impl Battle {
    pub fn active(&self) -> bool { self.verdict.is_none() }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grip { Mild, #[default] Firm, Harsh }
impl Grip {
    pub const ALL: [Grip; 3] = [Grip::Mild, Grip::Firm, Grip::Harsh];
    pub fn id(self) -> &'static str { match self { Grip::Mild => "mild", Grip::Firm => "firm", Grip::Harsh => "harsh" } }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Occupation {
    pub region: RegionId, pub by: CountryId, pub since: Date, pub rule: Grip, pub annexed: Option<Date>,
    pub resistance: f64, pub collaboration: f64, pub garrison: f64, pub wanted: f64, pub attacks: f64,
    pub why: Vec<(String, f64)>, pub chosen: bool,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Puppet { pub country: CountryId, pub master: CountryId, pub since: Date }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Warfare {
    pub next: u32,
    pub sectors: Vec<Sector>, pub battles: Vec<Battle>, pub occupations: Vec<Occupation>, pub puppets: Vec<Puppet>,
    pub gains: BTreeMap<RegionId, Hold>, pub works: BTreeMap<RegionId, f64>,
    pub fallen: Vec<(u32, CountryId)>,
    pub links: BTreeMap<RegionId, f64>,
}
impl Warfare {
    pub fn sector(&self, id: u32) -> Option<&Sector> { self.sectors.iter().find(|s| s.id == id) }
    pub fn battle(&self, id: u32) -> Option<&Battle> { self.battles.iter().find(|b| b.id == id) }
    pub fn id(&mut self) -> u32 { self.next += 1; self.next }
}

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
macro_rules! kinds { ($name:ident $n:literal: $first:ident = $fid:literal $(, $v:ident = $id:literal)*) => {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum $name { #[default] $first $(, $v)* }
    impl $name {
        pub const ALL: [$name; $n] = [$name::$first $(, $name::$v)*];
        pub fn id(self) -> &'static str { match self { $name::$first => $fid $(, $name::$v => $id)* } }
        pub fn parse(s: &str) -> Option<$name> { Self::ALL.into_iter().find(|a| a.id() == s) }
        pub fn i(self) -> usize { self as usize }
    }
}}
kinds!(Craft 8: Fighter = "fighter", Strike = "strike", Bomber = "bomber", Transport = "transport", Scout = "scout", Tanker = "tanker", Drone = "drone", Helicopter = "helicopter");
kinds!(Sortie 9: Rest = "rest", Cover = "cover", Support = "support", Interdict = "interdict", Suppress = "suppress", Recon = "recon", Strategic = "strategic", Naval = "naval", Lift = "lift");
kinds!(Ship 6: Carrier = "carrier", NuclearSub = "nuclear_sub", Submarine = "submarine", Escort = "escort", Landing = "landing", Coastal = "coastal");
kinds!(Act 7: Fire = "fire", Shell = "shell", Air = "air", Broken = "broken", Destroyed = "destroyed", Retreat = "retreat", Breach = "breach");
kinds!(SeaTask 6: Port = "port", Patrol = "patrol", Blockade = "blockade", Convoy = "convoy", Hunt = "hunt", Assault = "assault");
kinds!(Store 5: Cruise = "cruise", Ballistic = "ballistic", Drones = "drones", Guided = "guided", Interceptors = "interceptors");
kinds!(Target 8: Energy = "energy", Fuel = "fuel", Transport = "transport", Arms = "arms", Firms = "firms", Command = "command", Airfields = "airfields", Cities = "cities");
kinds!(Doctrine 4: NoFirstUse = "no_first_use", Retaliation = "retaliation", Escalate = "escalate", Warning = "warning");
kinds!(Rung 7: Calm = "calm", Threat = "threat", Alert = "alert", Test = "test", Tactical = "tactical", Counterforce = "counterforce", Cities = "cities");
kinds!(Passage 3: Open = "open", Warships = "warships", Closed = "closed");
pub type Hulls = [f64; 6];
pub type Stores = [f64; 5];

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
pub struct Wing {
    pub id: u32, pub number: u16, pub craft: Craft, pub planes: f64, pub full: f64, pub year: f64,
    pub pilots: f64, pub ready: f64, pub base: RegionId, pub task: Sortie, pub war: Option<u32>, pub manual: bool, pub lost: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fleet {
    pub id: u32, pub number: u16, pub ships: Hulls, pub full: Hulls, pub year: f64, pub crew: f64, pub ready: f64,
    pub port: RegionId, pub sea: Option<u16>, pub mission: SeaTask, pub war: Option<u32>, pub manual: bool, pub lost: Hulls,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Build { pub naval: bool, pub kind: u8, pub n: f64, pub due: Date }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Arsenal {
    pub legs: [f64; 4], pub boats: f64, pub alert: u8, pub doctrine: Doctrine, pub chosen: bool,
    pub material: f64, pub shown: f64, pub signs: f64, pub work: f64, pub growth: f64, pub scares: u16,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ForcePlan { pub since: Date, pub until: Date, pub men: f64, pub spend: [f64; 2], pub line: f64, pub grown: f64, pub kit: f64, pub kitted: f64, pub foe: Option<CountryId>, pub cause: Option<CauseId> }
impl ForcePlan {
    pub fn size(&self) -> f64 { (self.grown * self.kitted).max(1.0) }
    pub fn due(&self, now: Date) -> f64 { let k = (now.months_since(self.since) as f64 / self.until.months_since(self.since).max(1) as f64).clamp(0.0, 1.0); self.spend[0] + (self.spend[1] - self.spend[0]) * k }
    pub fn equipped(&self, now: Date, spend: f64) -> f64 {
        let voted = if self.spend[1] > self.spend[0] { ((spend - self.spend[0]) / (self.due(now) - self.spend[0]).max(1e-6)).clamp(0.0, 1.0) } else { 1.0 };
        let k = (2.0 * now.months_since(self.since) as f64 / self.until.months_since(self.since).max(1) as f64).clamp(0.0, 1.0);
        1.0 + (self.kit - 1.0).max(0.0) * k * voted
    }
    pub fn funded(&self, spend: f64) -> f64 { (spend / self.spend[0].max(1e-4)).max(1.0).sqrt().min(self.men.max(1.0)) }
}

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
    pub disabled: f64, pub returned: f64,
    pub armed: bool, pub wings: Vec<Wing>, pub fleets: Vec<Fleet>, pub yard: Vec<Build>,
    pub stores: Stores, pub made: Stores, pub used: Stores, pub arsenal: Arsenal,
    pub ruin: f64, pub shelter: f64, pub dispersed: bool, pub sky: f64, pub lift: f64,
    pub level: Vec<f64>, pub reserve: f64, pub bill: Vec<f64>, pub order: Vec<f64>, pub lasting: Vec<f64>, pub cash: f64, pub asked: f64, pub granted: f64, pub paid: f64, pub stake: f64, pub fired: f64, pub mourned: Vec<f64>, pub owed: f64, pub draft: f64, pub raw: [f64; 2], pub toll: Vec<(u32, f64)>, pub plan: Option<ForcePlan>,
    pub rate: f64, pub salary: f64, pub wearing: Vec<f64>,
    pub lost: f64, pub joined: f64, pub aided: f64,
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
    pub air: [f64; 2], pub blockade: [f64; 2], pub sky: [f64; 2], pub eyes: [f64; 2], pub landed: Option<Date>,
    pub moved: f64, pub losses: [f64; 2], pub battle: Option<u32>, pub rest: u8, pub fired: [f64; 2],
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Hold { pub war: u32, pub side: u8, pub share: f64 }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Frozen { pub by: CountryId, pub share: f64, pub since: Date }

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
    pub task: Task, pub fate: Fate, pub lost: f64, pub hit: f64, pub own: Option<Plan>, pub above: [f64; 2],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shot { pub hour: u32, pub act: Act, pub side: u8, pub from: Option<u16>, pub to: Option<u16>, pub at: [f32; 2], pub goal: [f32; 2], pub area: f32, pub n: f32 }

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
    #[serde(skip)]
    pub trace: Vec<Shot>,
    pub roads: Vec<Vec<[f32; 2]>>, pub rivers: Vec<Vec<[f32; 2]>>, pub ways: Vec<u8>, pub planes: [f64; 2], pub downed: [f64; 2], pub idle: u32,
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
pub struct Water { pub war: u32, pub sea: u16, pub power: [f64; 2], pub under: [f64; 2], pub air: [f64; 2], pub control: [f64; 2] }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Siege { pub war: u32, pub country: CountryId, pub by: CountryId, pub level: f64, pub since: Date }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gate { pub id: String, pub by: CountryId, pub mode: Passage, pub since: Date, pub cause: CauseId }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Campaign {
    pub id: u32, pub war: u32, pub by: CountryId, pub foe: CountryId, pub target: Target, pub firm: Option<FirmId>, pub effort: f64, pub manual: bool, pub since: Date,
    pub fired: f64, pub stopped: f64, pub planes: f64, pub load: f64, pub damage: f64, pub total: f64, pub civilian: f64, pub cause: CauseId,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Wreck { pub region: RegionId, pub industry: IndustryId, pub firm: Option<FirmId>, pub lost: f64 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ladder {
    pub war: u32, pub who: CountryId, pub foe: CountryId, pub rung: Rung, pub want: Rung, pub since: Date, pub pressure: f64, pub fear: f64,
    pub why: Vec<(String, f64)>, pub steps: Vec<(Date, Rung)>, pub used: u16,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Dust { pub level: f64, pub since: Date, pub by: CountryId }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Warfare {
    pub next: u32,
    pub sectors: Vec<Sector>, pub battles: Vec<Battle>, pub occupations: Vec<Occupation>, pub puppets: Vec<Puppet>,
    pub gains: BTreeMap<RegionId, Hold>, pub lines: BTreeMap<RegionId, Frozen>, pub works: BTreeMap<RegionId, f64>,
    pub fallen: Vec<(u32, CountryId)>,
    pub links: BTreeMap<RegionId, f64>,
    pub waters: Vec<Water>, pub sieges: Vec<Siege>, pub gates: Vec<Gate>, pub cuts: BTreeMap<u32, f64>, pub known: BTreeMap<u32, f64>,
    pub campaigns: Vec<Campaign>, pub wrecks: Vec<Wreck>, pub ladders: Vec<Ladder>,
    pub dust: BTreeMap<RegionId, Dust>, pub soot: f64, pub chill: f64, pub tries: Vec<(u32, u8, Date)>,
    pub blood: BTreeMap<RegionId, [f64; 2]>,
}
pub const GUNS: f64 = 100.0;
pub struct Fire { across: std::collections::BTreeSet<(u16, u16)>, reach: BTreeMap<u16, f64> }
impl Fire {
    pub fn near(&self, r: u16) -> f64 { self.reach.get(&r).copied().unwrap_or(0.0).clamp(0.0, 1.0) }
    pub fn part(&self, e: &super::Edge) -> f64 { if self.across.contains(&(e.a, e.b)) { 1.0 } else { self.near(e.a).max(self.near(e.b)) } }
    pub fn broken(&self, e: &super::Edge) -> f64 { 0.6 * self.part(e) }
}
impl super::World {
    pub fn under(&self, r: &super::Region, by: impl Fn(CountryId) -> bool) -> f64 { if r.occupied_by.is_some_and(&by) { 1.0 } else { self.warfare.lines.get(&r.id).filter(|l| by(l.by)).map_or(0.0, |l| l.share) } }
    pub fn fire(&self, of: impl Fn(&Sector) -> bool) -> Fire {
        let mut f = Fire { across: Default::default(), reach: BTreeMap::new() };
        for s in self.warfare.sectors.iter().filter(|s| s.power[0] > 0.0 && s.power[1] > 0.0 && of(s)) {
            let [a, b] = s.ends;
            f.across.extend([(a.0, b.0), (b.0, a.0)]);
            for r in s.ends { *f.reach.entry(r.0).or_insert_with(|| self.warfare.gains.get(&r).map_or(0.0, |h| h.share)) += s.km * GUNS / self.region(r).area.max(1.0); }
        }
        f
    }
}
impl Warfare {
    pub fn sector(&self, id: u32) -> Option<&Sector> { self.sectors.iter().find(|s| s.id == id) }
    pub fn battle(&self, id: u32) -> Option<&Battle> { self.battles.iter().find(|b| b.id == id) }
    pub fn id(&mut self) -> u32 { self.next += 1; self.next }
    pub fn spill(&mut self, r: RegionId, fighters: f64, civilians: f64) { if fighters + civilians > 0.0 { let b = self.blood.entry(r).or_default(); b[0] += fighters; b[1] += civilians; } }
}

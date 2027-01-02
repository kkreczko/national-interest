use super::Date;
use crate::{ids::*, laws::LawOp};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::{Deref, DerefMut}, sync::OnceLock};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Military {
    pub personnel: f64, pub reserves: f64, pub training: f64, pub morale: f64, pub equipment: f64, pub readiness: f64,
    pub supplies: f64, pub nukes: u32,
    pub nuke_reliability: f64,
    pub projection: f64,
    #[serde(default)] pub mobilization: u8,
    #[serde(default)] pub regular: f64,
    #[serde(default)] pub spend0: f64,
    #[serde(default)] pub nuke_program: f64,
    #[serde(default)] pub tested: Option<Date>,
}
pub const ARMS_WEIGHT: f64 = 0.55;

impl Military {
    pub fn strength(&self) -> f64 {
        (self.personnel / 1000.0).max(0.05).powf(0.45) * (self.equipment / 1000.0).max(0.02).powf(ARMS_WEIGHT) * (0.5 + 0.5 * self.training) * (0.4 + 0.6 * self.morale) * (0.5 + 0.5 * self.supplies) * (0.6 + 0.4 * self.readiness)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Relation {
    pub score: f64,
    #[serde(default)] pub base: f64,
    pub trust: [f64; 2], pub threat: [f64; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TreatyKind { Alliance, DefensePact, NonAggression, FreeTrade, CustomsUnion, IntelSharing, Aid, Transit, BasingRights, ArmsControl }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Treaty { pub kind: TreatyKind, pub members: Vec<CountryId>, pub since: Date, pub until: Option<Date>, pub name: Option<String>, pub secret: bool, #[serde(default)] pub pays: Option<Pays>, #[serde(default, skip_serializing_if = "Option::is_none")] pub scope: Option<Sharing> }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sharing { Threats, Rivals, All }
impl Sharing {
    pub const ALL: [Sharing; 3] = [Sharing::Threats, Sharing::Rivals, Sharing::All];
    pub fn id(self) -> &'static str { match self { Sharing::Threats => "threats", Sharing::Rivals => "rivals", Sharing::All => "all" } }
    pub fn parse(s: &str) -> Option<Sharing> { Sharing::ALL.into_iter().find(|x| x.id() == s) }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tabled { pub by: CountryId, pub to: CountryId, pub file: EntityRef, pub own: bool, pub weight: f64, pub pride: f64, pub date: Date, #[serde(default)] pub op: Option<OpId> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PassedOn { pub date: Date, pub by: CountryId, pub to: CountryId, pub file: EntityRef, pub worth: f64, #[serde(default)] pub op: Option<OpId> }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pays { pub share: f64, pub line: f64 }
impl Treaty {
    pub fn support(&self) -> Option<(CountryId, CountryId, Pays)> { match (self.members.as_slice(), self.pays) { ([from, to], Some(p)) if p.share > 0.0 => Some((*from, *to, p)), _ => None } }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Treaties { list: Vec<Treaty>, #[serde(skip)] pairs: OnceLock<(usize, Vec<u16>)> }
impl Deref for Treaties { type Target = Vec<Treaty>; fn deref(&self) -> &Vec<Treaty> { &self.list } }
impl DerefMut for Treaties { fn deref_mut(&mut self) -> &mut Vec<Treaty> { self.pairs = OnceLock::new(); &mut self.list } }
impl From<Vec<Treaty>> for Treaties { fn from(list: Vec<Treaty>) -> Self { Treaties { list, pairs: OnceLock::new() } } }
impl<'a> IntoIterator for &'a Treaties { type Item = &'a Treaty; type IntoIter = std::slice::Iter<'a, Treaty>; fn into_iter(self) -> Self::IntoIter { self.list.iter() } }
impl<'a> IntoIterator for &'a mut Treaties { type Item = &'a mut Treaty; type IntoIter = std::slice::IterMut<'a, Treaty>; fn into_iter(self) -> Self::IntoIter { self.deref_mut().iter_mut() } }
impl Treaties {
    pub fn bind(&self, a: CountryId, b: CountryId, k: TreatyKind) -> bool {
        let (n, bits) = self.pairs.get_or_init(|| {
            let n = self.list.iter().flat_map(|t| &t.members).map(|m| m.i() + 1).max().unwrap_or(0);
            let mut bits = vec![0u16; n * n];
            for t in &self.list { for x in &t.members { for y in &t.members { bits[x.i() * n + y.i()] |= 1 << t.kind as u16; } } }
            (n, bits)
        });
        a != b && a.i() < *n && b.i() < *n && bits[a.i() * n + b.i()] & (1 << k as u16) != 0
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OfferKind {
    Treaty { treaty: TreatyKind, secret: bool, #[serde(default, skip_serializing_if = "Option::is_none")] scope: Option<Sharing> },
    Contract { good: GoodId, weekly: f64, price: f64, months: i32, sell: bool },
    Peace { war: u32, terms: String, reparations: f64, #[serde(default)] held: Kept },
    CallToArms { war: u32 },
    Land { regions: Vec<RegionId>, price: f64, swap: Vec<RegionId>, ask: bool },
    Union { into: CountryId },
    Truce,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kept { #[default] Return, Reparation, Take }
impl Kept {
    pub const ALL: [&'static str; 3] = ["return", "reparation", "take"];
    pub fn id(self) -> &'static str { Kept::ALL[self as usize] }
    pub fn parse(s: &str) -> Option<Kept> { match s { "return" => Some(Kept::Return), "reparation" => Some(Kept::Reparation), "take" => Some(Kept::Take), _ => None } }
    pub fn usual(terms: &str) -> Kept { if terms == "capitulation" { Kept::Take } else { Kept::Return } }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Offer { pub id: u32, pub from: CountryId, pub to: CountryId, pub what: OfferKind, pub until: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Accession { pub country: CountryId, pub bloc: String, pub progress: f64, pub since: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Refusal { pub country: CountryId, pub bloc: String, pub since: Date, pub bound: Date, pub yes: Option<f64>, pub mood: f64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Threat { #[serde(default)] pub id: u32, pub from: CountryId, pub to: CountryId, pub demand: String, pub action: String, pub params: serde_json::Value, pub made: Date, pub deadline: Date, pub nuclear: bool,
    pub believed: f64, pub resolved: bool, #[serde(default)] pub shown: f64, #[serde(default)] pub raised: bool, #[serde(default)] pub why: Vec<(String, f64)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub defied: bool }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Diplomacy {
    pub n: usize,
    pub rel: Vec<Relation>,
    pub treaties: Treaties,
    pub threats: Vec<Threat>,
    #[serde(default)] pub offers: Vec<Offer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub tabled: Vec<Tabled>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub shared: Vec<PassedOn>,
    #[serde(default)] pub accessions: Vec<Accession>,
    #[serde(default)] pub refusals: Vec<Refusal>,
    #[serde(default)] pub trade_alone: Vec<String>,
    #[serde(default)] pub talks: Vec<Talks>,
    #[serde(default)] pub next_id: u32,
    #[serde(default)] pub resolve: Vec<f64>,
    #[serde(default)] pub broken: Vec<(CountryId, CountryId, Date)>,
    #[serde(default)] pub founded: Vec<Founded>,
    #[serde(default)] pub stands: Vec<Stand>,
    #[serde(default)] pub vows: Vec<Vow>,
    #[serde(default)] pub returned: Vec<(String, CountryId, CountryId, Date)>,
    #[serde(default)] pub neutral: Vec<CountryId>,
    #[serde(default)] pub grudges: Vec<Grudge>,
    #[serde(default)] pub sanctions: Vec<Sanction>,
    #[serde(default)] pub customs: Vec<f64>,
    #[serde(default)] pub scanned: Option<Date>,
    #[serde(default)] pub guards: Vec<Guard>,
    #[serde(default)] pub designs: Vec<[f32; 3]>,
    #[serde(default)] pub marks: Vec<Named>,
    #[serde(default)] pub silences: Vec<(CountryId, CountryId, Date)>,
    #[serde(default)] pub blows: Vec<Slight>,
    #[serde(default)] pub retorts: Vec<Retort>,
    #[serde(default)] pub dreads: Vec<f32>,
    #[serde(default)] pub takings: Vec<Taking>,
    #[serde(default)] pub warnings: Vec<Omen>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Taking { pub by: CountryId, pub on: CountryId, pub yearly: f64, pub cause: CauseId }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Peal { Attack, Coup, Unrest }
impl Peal { pub fn id(self) -> &'static str { match self { Peal::Attack => "attack", Peal::Coup => "coup", Peal::Unrest => "unrest" } } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Omen { pub by: CountryId, pub about: CountryId, pub on: CountryId, pub kind: Peal, pub level: f64, pub sure: f64, pub fresh: Date, pub band: u8, pub since: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Talks { pub sides: [CountryId; 2], pub kind: TreatyKind, pub secret: bool, pub since: Date, pub work: f64, pub done: f64, #[serde(default)] pub agreed: Option<Date>, #[serde(default)] pub bills: [Option<u32>; 2], #[serde(default)] pub assent: [bool; 2], #[serde(default)] pub refused: Option<(CountryId, Date)> }
impl Talks {
    pub fn between(&self, a: CountryId, b: CountryId) -> bool { self.sides == [a, b] || self.sides == [b, a] }
    pub fn pending(&self, c: CountryId, with: CountryId) -> bool { self.between(c, with) && self.agreed.is_some() && self.refused.is_none() && !self.assent[usize::from(self.sides[1] == c)] }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedKind { Listed, Charged }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Named { pub by: CountryId, pub on: CountryId, pub who: EntityRef, pub kind: NamedKind, pub since: Date, pub cause: CauseId }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetortKind { Listed, Charged, Silent, Expelled }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Retort { pub by: CountryId, pub on: CountryId, pub kind: RetortKind, pub date: Date }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlightKind { Expelled, Listed }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Slight { pub by: CountryId, pub on: CountryId, pub kind: SlightKind, pub date: Date, pub settled: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Guard { pub usual: f64, pub want: f64, pub danger: f64, pub before: f64, pub share: f64, pub last: f64, pub foe: Option<CountryId>, #[serde(default)] pub climb: Option<Climb>, pub peace: Option<f64>, pub falling: bool, #[serde(default)] pub army: Option<[f64; 2]> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Climb { pub since: Date, pub from: f64, pub foe: CountryId }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grudge { pub id: u32, pub by: CountryId, pub on: CountryId, pub since: Date, pub until: Option<Date>, pub kind: String, pub rate: f64, pub hit: f64, pub harm: f64, pub aimed: f64, pub grave: bool, pub reply: bool, pub ops: Vec<LawOp>, pub base: f64, pub answer: String, pub answered: Option<Date>, pub cause: CauseId }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Grounds { Demand { demand: String, params: serde_json::Value }, Exposed, War { war: u32 }, Own }
impl Grounds { pub fn id(&self) -> &'static str { match self { Grounds::Demand { .. } => "demand", Grounds::Exposed => "exposed", Grounds::War { .. } => "war", Grounds::Own => "own" } } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sanction { pub by: CountryId, pub on: CountryId, pub scope: String, pub since: Date, pub grounds: Grounds, pub cause: CauseId }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Founded { pub name: String, pub by: CountryId, pub union: bool, pub since: Date, pub invited: Vec<CountryId> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stand { pub country: CountryId, pub bloc: String, pub topic: String, pub support: bool, pub since: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vow { pub from: CountryId, pub about: CountryId, pub what: String, pub since: Date }
impl Diplomacy {
    pub fn new(n: usize) -> Self { Diplomacy { n, rel: vec![Relation::default(); n * (n + 1) / 2], resolve: vec![0.6; n], ..Default::default() } }
    fn ix(&self, a: CountryId, b: CountryId) -> usize { let (lo, hi) = (a.i().min(b.i()), a.i().max(b.i())); hi * (hi + 1) / 2 + lo }
    pub fn rel(&self, a: CountryId, b: CountryId) -> &Relation { &self.rel[self.ix(a, b)] }
    pub fn rel_mut(&mut self, a: CountryId, b: CountryId) -> &mut Relation { let i = self.ix(a, b); &mut self.rel[i] }
    pub fn score(&self, a: CountryId, b: CountryId) -> f64 { if a == b { 100.0 } else { self.rel(a, b).score } }
    pub fn add_score(&mut self, a: CountryId, b: CountryId, d: f64) { if a != b { let r = self.rel_mut(a, b); r.score = (r.score + d).clamp(-100.0, 100.0); } }
    pub fn trust(&self, a: CountryId, b: CountryId) -> f64 { self.rel(a, b).trust[usize::from(a > b)] }
    pub fn trust_mut(&mut self, a: CountryId, b: CountryId) -> &mut f64 { &mut self.rel_mut(a, b).trust[usize::from(a > b)] }
    pub fn design(&self, a: CountryId, b: CountryId) -> [f64; 3] { self.designs.get(a.i() * self.n + b.i()).map_or([0.0; 3], |x| x.map(f64::from)) }
    pub fn dread(&self, a: CountryId, b: CountryId) -> f64 { self.dreads.get(a.i() * self.n + b.i()).copied().map_or(0.0, f64::from) }
    pub fn marked(&self, by: CountryId, who: EntityRef, kind: NamedKind) -> bool { self.marks.iter().any(|m| m.by == by && m.who == who && m.kind == kind) }
    pub fn silent(&self, a: CountryId, b: CountryId) -> bool { self.silences.iter().any(|x| (x.0, x.1) == (a, b) || (x.0, x.1) == (b, a)) }
    pub fn threat(&self, a: CountryId, b: CountryId) -> f64 { self.rel(a, b).threat[usize::from(a > b)] }
    pub fn threat_mut(&mut self, a: CountryId, b: CountryId) -> &mut f64 { &mut self.rel_mut(a, b).threat[usize::from(a > b)] }
    pub fn treaty(&self, a: CountryId, b: CountryId, k: TreatyKind) -> bool { self.treaties.bind(a, b, k) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct War {
    pub name: String, pub attackers: Vec<CountryId>, pub defenders: Vec<CountryId>, pub since: Date, pub until: Option<Date>,
    pub goal: String, pub targets: Vec<RegionId>,
    pub score: f64, pub exhaustion: [f64; 2], pub losses: [f64; 2], pub civilian: f64, pub cause: CauseId,
    #[serde(default)] pub front: Vec<(RegionId, f64)>,
    #[serde(default)] pub outcome: Option<String>,
    #[serde(default)] pub ask: Option<Claimed>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Claimed { pub demand: String, pub params: serde_json::Value, pub price: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AiState {
    pub goals: BTreeMap<String, f64>,
    pub plan: String,
    pub posture: BTreeMap<CountryId, f64>,
    pub log: Vec<(Date, String)>,
    #[serde(default)] pub recent: Vec<(Date, String)>,
}

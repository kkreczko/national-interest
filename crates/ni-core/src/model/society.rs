use crate::ledger::Acc;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Population {
    pub ages: Vec<[f64; 3]>,
    pub health: f64,
    pub births_y: f64, pub deaths_y: f64, pub migration_y: f64,
    #[serde(default)]
    pub faith: super::Creed,
    #[serde(default)]
    pub fallen: f64,
    #[serde(default)]
    pub grief: f64,
    #[serde(default)]
    pub maimed: Vec<f64>,
    #[serde(default)]
    pub town: Vec<f64>,
    #[serde(default)]
    pub slum: f64,
    #[serde(default)]
    pub slum0: f64,
    #[serde(default)]
    pub crime: super::Offence,
    #[serde(default)]
    pub gap: Option<[f64; 3]>,
    #[serde(default)]
    pub moved_y: f64,
    #[serde(default)]
    pub killed: f64,
    #[serde(default)]
    pub tally: [f64; 2],
}
pub const AGE_BANDS: usize = 17;
impl Population {
    pub fn total(&self) -> f64 { self.ages.iter().flatten().sum() }
    pub fn balance(&self) -> f64 { self.total() - self.tally[0] + self.tally[1] }
    pub fn bury(&mut self, dead: f64) { self.killed += dead; self.tally[1] += dead; }
    pub fn cull(&mut self, bands: std::ops::Range<usize>, k: f64) -> f64 {
        let mut dead = 0.0;
        for x in self.ages[bands].iter_mut().flatten() { let d = *x * k; *x -= d; dead += d; }
        self.bury(dead);
        dead
    }
    pub fn townspeople(&self) -> f64 { self.ages.iter().zip(&self.town).map(|(a, s)| a.iter().sum::<f64>() * s).sum() }
    pub fn urban(&self) -> f64 { self.townspeople() / self.total().max(1e-12) }
    pub fn slums(&self) -> f64 { self.slum * self.urban() }
    pub fn housed_share(&self) -> f64 { 1.0 - self.slums() }
    pub fn aged(&self, lo: usize, hi: usize) -> f64 { self.ages.iter().take(hi / 5).skip(lo / 5).flatten().sum() }
}

macro_rules! groups { ($($v:ident = $id:literal),*) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[repr(u8)]
    pub enum GroupKind { $($v),* }
    impl GroupKind {
        pub const ALL: [GroupKind; 10] = [$(GroupKind::$v),*];
        pub fn id(self) -> &'static str { match self { $(GroupKind::$v => $id),* } }
        pub fn i(self) -> usize { self as usize }
    }
}}
groups!(Workers = "workers", Farmers = "farmers", ServiceWorkers = "service_workers", MiddleClass = "middle_class", Professionals = "professionals",
    PublicServants = "public_servants", Entrepreneurs = "entrepreneurs", Students = "students", Retirees = "retirees", Jobless = "jobless");

pub type Views = [f64; 4];
pub fn view_distance(a: &Views, b: &Views) -> f64 { (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 16.0).sqrt() }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub size: f64,
    pub acc: Acc,
    pub income: f64,
    pub spending: f64,
    pub debt: f64,
    #[serde(default)]
    pub income_ref: f64,
    pub views: Views,
    #[serde(default)]
    pub roots: Views,
    #[serde(default)]
    pub shock: f64,
    pub view_spread: f64,
    pub approval: f64, pub mood: f64, pub radicalism: f64, pub fear: f64,
    pub party_support: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Told { pub key: String, pub cause: Option<super::CauseId>, pub value: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Causes {
    pub trust: f64,
    pub trust_by: Vec<f64>,
    pub trust_told: Vec<Told>,
    pub unrest: f64,
    pub unrest_by: Vec<f64>,
    pub unrest_told: Vec<Told>,
}
pub fn tell(list: &mut Vec<Told>, key: &str, value: f64, cause: Option<super::CauseId>) {
    if !value.is_finite() || value == 0.0 { return; }
    match list.iter_mut().find(|t| t.key == key && t.cause == cause) { Some(t) => t.value += value, None => list.push(Told { key: key.into(), cause, value }) }
}
pub fn fade(list: &mut Vec<Told>, share: f64, mut each: impl FnMut(&Told, f64)) {
    for t in list.iter_mut() { let d = -t.value * share; t.value += d; each(t, d); }
    list.retain(|t| t.value.abs() > 1e-5);
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Society {
    #[serde(default)]
    pub causes: Causes,
    pub mood: f64, pub trust: f64, pub cohesion: f64,
    pub education: f64, pub health: f64, pub crime: f64,
    pub graduates: [f64; 4],
    #[serde(default)]
    pub taught: f64,
    #[serde(default)]
    pub made: [Vec<f64>; 2],
    pub issues: Vec<(String, f64)>,
    pub strikes: f64,
    #[serde(default)]
    pub wars: Vec<(u32, f64)>,
    #[serde(default)]
    pub birth_k: f64,
    #[serde(default)]
    pub death_k: f64,
    #[serde(default)]
    pub migration: f64,
    #[serde(default)]
    pub foreign_born: f64,
    #[serde(default)]
    pub drivers: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    pub felt: Vec<Felt>,
    #[serde(default)]
    pub anchor: Option<[f64; 3]>,
    #[serde(default)]
    pub anchor_trust: Option<[f64; 2]>,
    #[serde(default)]
    pub faith: super::Faith,
    #[serde(default)]
    pub response: super::Response,
    #[serde(default)]
    pub ills: super::Ills,
    #[serde(default)]
    pub generations: super::Generations,
    #[serde(default)]
    pub refuge: super::Refuge,
    #[serde(default)]
    pub prisons: super::Prisons,
    #[serde(default)]
    pub folk: super::Folk,
    #[serde(default)]
    pub hospitals: super::Hospitals,
    #[serde(default)]
    pub towns: super::Towns,
    #[serde(default)]
    pub roads: super::Roads,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Felt { pub group: u8, pub source: u64, pub value: f64 }

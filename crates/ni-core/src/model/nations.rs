use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Military {
    pub personnel: f64, pub reserves: f64, pub training: f64, pub morale: f64, pub equipment: f64, pub readiness: f64,
    pub supplies: f64, pub nukes: u32,
    /// Czy głowice i nośniki naprawdę działają, 0..1. Prawdę zna tylko właściciel; reszta ma szacunki wywiadu.
    pub nuke_reliability: f64,
    pub projection: f64,
}

/// Stosunki dwustronne, symetryczne poza `trust` i `threat`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Relation {
    /// −100..100
    pub score: f64,
    pub trust: [f64; 2], pub threat: [f64; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TreatyKind { Alliance, DefensePact, NonAggression, FreeTrade, CustomsUnion, IntelSharing, Aid, Transit, BasingRights, ArmsControl }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Treaty { pub kind: TreatyKind, pub members: Vec<CountryId>, pub since: Date, pub until: Option<Date>, pub name: Option<String>, pub secret: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Threat { pub from: CountryId, pub to: CountryId, pub demand: String, pub action: String, pub params: serde_json::Value, pub made: Date, pub deadline: Date, pub nuclear: bool,
    /// Jak bardzo adresat wierzy, 0..1, i czy sprawa jest zamknięta.
    pub believed: f64, pub resolved: bool }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Diplomacy {
    pub n: usize,
    /// Trójkątna macierz, dostęp przez `rel`.
    pub rel: Vec<Relation>,
    pub treaties: Vec<Treaty>,
    pub threats: Vec<Threat>,
}
impl Diplomacy {
    pub fn new(n: usize) -> Self { Diplomacy { n, rel: vec![Relation::default(); n * (n + 1) / 2], ..Default::default() } }
    fn ix(&self, a: CountryId, b: CountryId) -> usize { let (lo, hi) = (a.i().min(b.i()), a.i().max(b.i())); hi * (hi + 1) / 2 + lo }
    pub fn rel(&self, a: CountryId, b: CountryId) -> &Relation { &self.rel[self.ix(a, b)] }
    pub fn rel_mut(&mut self, a: CountryId, b: CountryId) -> &mut Relation { let i = self.ix(a, b); &mut self.rel[i] }
    pub fn score(&self, a: CountryId, b: CountryId) -> f64 { if a == b { 100.0 } else { self.rel(a, b).score } }
    pub fn add_score(&mut self, a: CountryId, b: CountryId, d: f64) { if a != b { let r = self.rel_mut(a, b); r.score = (r.score + d).clamp(-100.0, 100.0); } }
    /// Zaufanie `a` do `b`.
    pub fn trust(&self, a: CountryId, b: CountryId) -> f64 { self.rel(a, b).trust[usize::from(a > b)] }
    pub fn trust_mut(&mut self, a: CountryId, b: CountryId) -> &mut f64 { &mut self.rel_mut(a, b).trust[usize::from(a > b)] }
    /// Jak bardzo `a` czuje się zagrożone przez `b`.
    pub fn threat(&self, a: CountryId, b: CountryId) -> f64 { self.rel(a, b).threat[usize::from(a > b)] }
    pub fn threat_mut(&mut self, a: CountryId, b: CountryId) -> &mut f64 { &mut self.rel_mut(a, b).threat[usize::from(a > b)] }
    pub fn treaty(&self, a: CountryId, b: CountryId, k: TreatyKind) -> bool { a != b && self.treaties.iter().any(|t| t.kind == k && t.members.contains(&a) && t.members.contains(&b)) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct War {
    pub name: String, pub attackers: Vec<CountryId>, pub defenders: Vec<CountryId>, pub since: Date, pub until: Option<Date>,
    pub goal: String, pub targets: Vec<RegionId>,
    /// Przewaga atakujących −100..100 i zmęczenie stron.
    pub score: f64, pub exhaustion: [f64; 2], pub losses: [f64; 2], pub civilian: f64, pub cause: CauseId,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AiState {
    /// Wagi celów: growth, stability, power, security, prestige, ideology, survival, wealth.
    pub goals: BTreeMap<String, f64>,
    pub plan: String,
    pub posture: BTreeMap<CountryId, f64>,
    /// Ostatnie decyzje z uzasadnieniem (dla obserwatora i porównań).
    pub log: Vec<(Date, String)>,
}

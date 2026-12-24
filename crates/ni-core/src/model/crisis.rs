use super::{Args, Date};
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dispatch { pub hour: f64, pub key: String, pub args: Args, pub source: String, pub sure: f64, pub kind: String }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrisisWord { pub hour: f64, pub role: String, pub topic: String, pub key: String, pub args: Args, pub shift: Vec<(String, f64)> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrisisStep { pub phase: String, pub option: String, pub hour: f64, pub ok: bool, pub odds: f64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crisis {
    pub id: u32, pub kind: String, pub foe: Option<CountryId>, pub region: Option<RegionId>, pub threat: Option<u32>,
    pub cast: BTreeMap<String, PersonId>, pub made: BTreeMap<String, String>,
    pub since: Date, pub phase: String, pub opened: f64, pub hour: f64, pub due: f64, pub stake: f64,
    pub gauges: BTreeMap<String, f64>, pub start: BTreeMap<String, f64>,
    pub feed: Vec<Dispatch>, pub sent: Vec<String>, pub steps: Vec<CrisisStep>, pub words: Vec<CrisisWord>, pub used: Vec<String>,
    pub channel: bool, pub dead: f64, pub cause: CauseId, pub auto: bool,
    pub ending: Option<String>, pub ended: Option<Date>, pub marks: Vec<(String, f64)>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrisisPast { pub kind: String, pub ending: String, pub tone: String, pub date: Date, pub foe: Option<CountryId> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrisisBook { pub next: u32, pub open: Option<Crisis>, pub last: Option<Crisis>, pub past: Vec<CrisisPast>, pub rest: BTreeMap<String, Date>, pub coup: bool }
impl CrisisBook {
    pub fn precedent(&self, now: Date) -> f64 { self.past.iter().map(|p| { let age = now.months_since(p.date).max(0) as f64; let v = match p.tone.as_str() { "soft" => 1.0, "lost" => 0.6, "firm" => -0.8, "clean" => -0.3, _ => 0.0 }; v * 0.5f64.powf(age / 48.0) }).sum::<f64>().clamp(-1.0, 1.0) }
}

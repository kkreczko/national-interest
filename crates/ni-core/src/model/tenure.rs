use super::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionKind { #[default] Censure, Trust, Budget }
impl MotionKind { pub fn id(self) -> &'static str { match self { MotionKind::Censure => "censure", MotionKind::Trust => "trust", MotionKind::Budget => "budget" } } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion { pub kind: MotionKind, pub by: Option<u8>, pub since: Date, pub due: Date, pub next: Vec<u8>, pub hopeless: bool }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Count { pub kind: MotionKind, pub date: Date, pub against: u32, pub support: u32, pub needed: u32, pub fell: bool, pub by: Option<u8> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PartnerBook { pub kept: u32, pub broken: u32, pub credit: f64, pub sore: f64, pub notice: Option<Date>, pub words: BTreeMap<String, f64> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Compact { pub since: Date, pub price: u32, pub notice: Option<Date> }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct No { pub party: u8, pub why: String, pub of: Option<u8> }
impl No { pub fn new(party: u8, why: &str, of: Option<u8>) -> Self { No { party, why: why.into(), of } } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bid { pub date: Date, pub set: Vec<u8>, pub refused: Vec<No>, pub fault: Option<String> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tenure {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub backers: BTreeMap<u8, Compact>,
    pub books: BTreeMap<u8, PartnerBook>,
    pub motion: Option<Motion>,
    pub counts: Vec<Count>,
    pub quiet: Option<Date>,
    pub budget: Option<Date>,
    pub refused: u32,
    pub rolled: bool,
    pub failed: u32,
    pub accords: BTreeMap<u8, f64>,
    pub mine: Option<u8>,
    pub bench: Option<u8>,
    pub voice: f64,
    pub say: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bid: Option<Bid>,
}

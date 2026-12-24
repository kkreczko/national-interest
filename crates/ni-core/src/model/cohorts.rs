use super::Views;
use crate::ids::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind { War, Occupation, Hyperinflation, Slump, Prosperity, Plague, Repression, Revolution, Freedom }
impl MarkKind {
    pub const ALL: [MarkKind; 9] = [MarkKind::War, MarkKind::Occupation, MarkKind::Hyperinflation, MarkKind::Slump, MarkKind::Prosperity, MarkKind::Plague, MarkKind::Repression, MarkKind::Revolution, MarkKind::Freedom];
    pub fn id(self) -> &'static str { ["war", "occupation", "hyperinflation", "slump", "prosperity", "plague", "repression", "revolution", "freedom"][self as usize] }
    pub fn i(self) -> usize { self as usize }
    pub fn parse(k: &str) -> Option<Self> { Self::ALL.into_iter().find(|x| x.id() == k) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark { pub kind: MarkKind, pub weight: f64, pub year: i32, pub about: Option<CountryId>, pub key: String, pub pl: String, pub en: String, #[serde(default)] pub estimated: bool }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cohort {
    pub born: i32,
    pub marks: Vec<Mark>,
    pub weight: [f64; 9],
    pub views: Views,
    pub trust: f64,
    pub protest: f64,
    pub foes: Vec<(CountryId, f64)>,
    pub size: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Generations { pub ready: bool, pub list: Vec<Cohort>, pub live: Vec<(i32, MarkKind, f64)>, pub base: Vec<f64> }
